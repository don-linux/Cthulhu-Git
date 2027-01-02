//! Paints one file's change: both versions side by side or in one column,
//! with the changed words marked, syntax colors and the unchanged stretches
//! folded. The viewer is `rustext-egui`'s diff editor, read-only here.
//!
//! A [`DiffView`] is built on the worker that read the change, which compares
//! the texts. Coloring a long one takes several times as long, so that worker
//! only colors its first lines, and the [`Coloring`] of the change on screen
//! the rest, on workers of its own while it is read.

use std::sync::{Arc, LazyLock};
use std::thread;
use std::time::{Duration, Instant};

use cthulhu_git::git::FileView;
use eframe::egui::{
    self, Align, EventFilter, Id, Key, Label, Layout, Modifiers, RichText, TextStyle, Ui,
};
use rustext_core::style::{LineStyler, StyledSpan};
use rustext_core::{Command, Text};
use rustext_diff::{CollapseOptions, DiffOptions, LineDiff, diff_lines};
use rustext_egui::code_editor::{CurrentLineHighlight, LineNumbers};
use rustext_egui::{
    Action, DiffDocument, DiffEditor, DiffViewConfig, DiffViewMode, EditorTheme, Keymap, ViewConfig,
};
use rustext_syntax::{LanguageRegistry, SyntaxHighlighter, SyntaxTheme};

use super::hover::{Cached, Weight};
use super::task::{Stopped, Task};
use super::theme::{self, Palette, Theme, with_alpha};

/// Narrower than this, two columns of code are too thin to read.
const SIDE_BY_SIDE_WIDTH: f32 = 700.0;

/// How much coloring goes in one part: what ends first.
#[derive(Clone, Copy)]
struct PartSize {
    lines: usize,
    time: Duration,
}

/// The part that comes with the text, so a short file does not flash from plain
/// to colored. It counts lines because the first file of each language takes
/// longer, and that one must not flash either.
const FIRST_PART: PartSize = PartSize {
    lines: 500,
    time: Duration::from_millis(100),
};

/// Each of the others paints a frame, and a worker nobody waits for stops at its
/// next one.
const NEXT_PART: PartSize = PartSize {
    lines: usize::MAX,
    time: Duration::from_millis(15),
};

const COLORS_STOPPED: &str = "The colors stopped unexpectedly.";

/// The changes each list keeps. One can hold two whole files.
pub const KEPT: usize = 32;

/// The memory those changes may hold together. A colored file of 40,000 lines
/// takes over 30 MiB, so their number alone bounds little.
const KEPT_BYTES: usize = 64 * 1024 * 1024;

/// About what the viewer keeps for each line of a side once it is drawn: its
/// rows in both layouts.
const LINE_BYTES: usize = 96;
/// About what a changed stretch and a changed word take, with their marks.
const HUNK_BYTES: usize = 128;
const WORD_BYTES: usize = 256;

/// Every grammar and what its files are called. Loading it takes longer than
/// a frame, so the first worker that needs it does.
static LANGUAGES: LazyLock<LanguageRegistry> = LazyLock::new(LanguageRegistry::new);

static KEYS: LazyLock<Keymap> = LazyLock::new(reading_keys);

/// One file's change, ready to paint. It keeps where the reader scrolled to
/// and what they unfolded.
pub enum DiffView {
    Texts(Box<Compared>),
    Notice(&'static str),
}

pub struct Compared {
    document: DiffDocument,
    old: Colors,
    new: Colors,
    /// What is missing, when the texts are an excerpt of the file.
    excerpt: Option<&'static str>,
    /// Names the language. Each view has an allocation of its own, by which
    /// [`Coloring`] tells one from another.
    path: Arc<str>,
    /// About how many bytes the texts and their comparison hold.
    bytes: usize,
}

/// Two answers with the same content are the same change, wherever the reader
/// is in each.
impl PartialEq for DiffView {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Texts(one), Self::Texts(two)) => {
                one.document.old.text() == two.document.old.text()
                    && one.document.new.text() == two.document.new.text()
                    && one.excerpt == two.excerpt
            }
            (Self::Notice(one), Self::Notice(two)) => one == two,
            _ => false,
        }
    }
}

impl DiffView {
    /// Compares the two texts of `view` and colors their first lines. `path`
    /// names the language.
    pub fn new(view: FileView, path: &str, theme: &Theme) -> Self {
        let (old, new, excerpt) = match view {
            FileView::Texts { old, new } => (old, new, None),
            FileView::Excerpt { old, new, notice } => (old, new, Some(notice)),
            FileView::Notice(notice) => return Self::Notice(notice),
        };
        let options = DiffOptions {
            // The viewer says once that the line endings changed, instead of
            // showing every line twice.
            ignore_line_endings: true,
            ..DiffOptions::default()
        };
        let (old_text, new_text) = (Text::new(&old), Text::new(&new));
        // Comparing a long file takes as long as the first part of its colors,
        // which then costs no wait.
        let (diff, old_colors, new_colors) = thread::scope(|scope| {
            let [old, new] = [&old_text, &new_text]
                .map(|text| scope.spawn(move || Colors::first_part(text, path, theme)));
            let diff = diff_lines(&old_text, &new_text, &options);
            (diff, Colors::joined(old), Colors::joined(new))
        });
        let bytes = weight(&old_text, &new_text, &diff);
        let mut document = DiffDocument::with_diff(&old, &new, diff);
        document.new.config.read_only = true;
        Self::Texts(Box::new(Compared {
            document,
            old: old_colors,
            new: new_colors,
            excerpt,
            path: path.into(),
            bytes,
        }))
    }

    /// Whether there are two versions to put side by side.
    fn has_two_sides(&self) -> bool {
        match self {
            Self::Texts(compared) => {
                !compared.document.old.text().is_empty() && !compared.document.new.text().is_empty()
            }
            Self::Notice(_) => false,
        }
    }
}

fn weight(old: &Text, new: &Text, diff: &LineDiff) -> usize {
    let texts = old.len_bytes() + new.len_bytes();
    let lines = old.line_count() + new.line_count();
    let words: usize = diff.hunks.iter().map(|hunk| hunk.inner_changes.len()).sum();
    texts + lines * LINE_BYTES + diff.hunks.len() * HUNK_BYTES + words * WORD_BYTES
}

/// With the colors it has so far.
impl Weight for DiffView {
    const BUDGET: usize = KEPT_BYTES;

    fn weight(&self) -> usize {
        match self {
            Self::Texts(compared) => compared.bytes + compared.old.bytes + compared.new.bytes,
            Self::Notice(_) => 0,
        }
    }
}

/// The colors of a text that does not change, for the lines that have them so
/// far. The others are plain.
#[derive(Default)]
struct Colors {
    lines: Vec<Vec<StyledSpan>>,
    /// What `lines` hold.
    bytes: usize,
    end: Option<End>,
}

/// Why no more colors come.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Done,
    /// The worker panicked. Another one would too.
    Stopped,
}

/// The colors of the lines after the ones already sent.
struct Part {
    lines: Vec<Vec<StyledSpan>>,
    last: bool,
}

impl Colors {
    fn first_part(text: &Text, path: &str, theme: &Theme) -> Self {
        let mut colors = Self::default();
        color(text, path, theme, 0, FIRST_PART, |part| {
            colors.land(part);
            false
        });
        colors
    }

    /// A panic costs the colors, not the text.
    fn joined(worker: thread::ScopedJoinHandle<'_, Self>) -> Self {
        worker.join().unwrap_or(Self {
            end: Some(End::Stopped),
            ..Self::default()
        })
    }

    fn land(&mut self, part: Part) {
        self.bytes += part
            .lines
            .iter()
            .map(|spans| size_of_val(spans) + spans.capacity() * size_of::<StyledSpan>())
            .sum::<usize>();
        self.lines.extend(part.lines);
        self.end = part.last.then_some(End::Done);
    }

    /// Lands what came since the last frame. `start` colors a text from the
    /// line it is given.
    fn advance(&mut self, task: &mut Option<Task<Part>>, start: impl FnOnce(usize) -> Task<Part>) {
        if self.end.is_some() {
            return;
        }
        let task = task.get_or_insert_with(|| start(self.lines.len()));
        while self.end.is_none()
            && let Some(answer) = task.poll()
        {
            match answer {
                Ok(part) => self.land(part),
                Err(Stopped) => self.end = Some(End::Stopped),
            }
        }
    }
}

impl LineStyler for Colors {
    fn style_line(&mut self, _: &Text, line: usize) -> Vec<StyledSpan> {
        self.lines.get(line).cloned().unwrap_or_default()
    }

    /// The text is read-only. The editor calls this for its first frame.
    fn invalidate_from(&mut self, _: usize) {}
}

/// The coloring of the change on screen, one worker for each side.
///
/// It belongs to the window that shows the change, not to the change, which
/// stays in its cache after the window closes. Dropping it, or showing another
/// change with it, stops the workers. The change keeps the colors it got and
/// asks for the rest when it is shown again.
#[derive(Default)]
pub struct Coloring {
    /// The [`Compared::path`] of the change being colored.
    of: Option<Arc<str>>,
    old: Option<Task<Part>>,
    new: Option<Task<Part>>,
}

impl Coloring {
    fn advance(&mut self, ctx: &egui::Context, shown: &mut Compared) {
        if !self
            .of
            .as_ref()
            .is_some_and(|of| Arc::ptr_eq(of, &shown.path))
        {
            *self = Self {
                of: Some(Arc::clone(&shown.path)),
                ..Self::default()
            };
        }
        let theme = theme::current(ctx);
        let (old_text, new_text) = (shown.document.old.text(), shown.document.new.text());
        for (colors, task, text) in [
            (&mut shown.old, &mut self.old, old_text),
            (&mut shown.new, &mut self.new, new_text),
        ] {
            colors.advance(task, |from| {
                let (text, path) = (text.clone(), Arc::clone(&shown.path));
                Task::stream(ctx, move |wake| {
                    color(&text, &path, theme, from, NEXT_PART, |part| wake.part(part));
                })
            });
        }
    }
}

/// Colors `text` from line `from` on, until `send` returns `false`. The lines
/// before it are read too, one by one: what they leave open, such as a comment,
/// colors the ones after, and the highlighter leaves plain a line too far from
/// the last one it read.
fn color(
    text: &Text,
    path: &str,
    theme: &Theme,
    from: usize,
    size: PartSize,
    mut send: impl FnMut(Part) -> bool,
) {
    let mut lines = Vec::new();
    let language = LANGUAGES.detect(path, &text.line_content(0));
    if !language.is_plain_text() {
        let colors = if theme.dark {
            SyntaxTheme::dark_modern()
        } else {
            SyntaxTheme::light_modern()
        };
        let mut highlighter = SyntaxHighlighter::new(&LANGUAGES, language, colors);
        let mut started = Instant::now();
        for line in 0..=text.last_line() {
            let spans = highlighter.style_line(text, line);
            if line >= from {
                lines.push(spans);
            }
            if lines.len() >= size.lines || started.elapsed() >= size.time {
                let part = Part {
                    lines: std::mem::take(&mut lines),
                    last: false,
                };
                if !send(part) {
                    return;
                }
                started = Instant::now();
            }
        }
    }
    send(Part { lines, last: true });
}

/// VS Code's keys for moving, selecting, copying, finding and folding. The
/// ones that edit would only be refused. Escape and Tab are not here: they
/// close the modal and move the focus, as everywhere else in the window.
fn reading_keys() -> Keymap {
    let mut keys = Keymap::vscode();
    keys.bindings.retain(|binding| match &binding.action {
        Action::Edit(Command::CollapseSelections) => false,
        Action::Edit(command) => !command.edits_text(),
        Action::MovePage { .. }
        | Action::ScrollLine(_)
        | Action::OpenFind
        | Action::FindNext
        | Action::FindPrevious
        | Action::SelectAllMatches
        | Action::GoToLine
        | Action::JumpToBracket
        | Action::NextChange
        | Action::PreviousChange
        | Action::AccessibleDiffViewer => true,
        _ => false,
    });
    keys
}

fn editor_theme(theme: &Theme) -> EditorTheme {
    let palette = &theme.palette;
    let base = if theme.dark {
        EditorTheme::dark()
    } else {
        EditorTheme::light()
    };
    EditorTheme {
        background: palette.input_background,
        foreground: palette.text,
        gutter_background: palette.input_background,
        line_number: palette.text_muted,
        active_line_number: palette.text,
        selection_background: palette.selection,
        inactive_selection_background: palette.selection,
        cursor: palette.accent,
        fold_marker: palette.text_muted,
        fold_placeholder_background: palette.surface_active,
        widget_background: palette.surface,
        widget_border: palette.border,
        error: palette.error,
        warning: palette.warning,
        inserted_line_background: palette.diff_added_fill,
        removed_line_background: palette.diff_removed_fill,
        inserted_text_background: with_alpha(palette.diff_added, CHANGED_WORD_ALPHA),
        removed_text_background: with_alpha(palette.diff_removed, CHANGED_WORD_ALPHA),
        diff_padding_background: palette.surface,
        ..base
    }
}

/// Over the fill of its line, a changed word stands out and stays readable.
const CHANGED_WORD_ALPHA: u8 = 72;

fn layout_id() -> Id {
    Id::unique("cthulhu-git-diff-layout")
}

/// The file's name, the switch between the two layouts, and the change under
/// them. `id` names the file: each one has its own place on screen.
pub fn pane(
    ui: &mut Ui,
    heading: &str,
    id: impl egui::AsIdSalt,
    mut change: Option<Cached<'_, &mut DiffView>>,
    coloring: &mut Coloring,
    palette: &Palette,
) {
    match &mut change {
        Some(Cached::Ready(DiffView::Texts(shown))) => coloring.advance(ui.ctx(), shown),
        _ => *coloring = Coloring::default(),
    }
    let mut layout: DiffViewMode = ui.data(|data| data.get_temp(layout_id()).unwrap_or_default());
    let fits_two = ui.available_width() >= SIDE_BY_SIDE_WIDTH;
    let two_sides = matches!(&change, Some(Cached::Ready(view)) if view.has_two_sides());
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if fits_two && two_sides {
                for (mode, name) in [
                    (DiffViewMode::Inline, "Inline"),
                    (DiffViewMode::SideBySide, "Side by side"),
                ] {
                    if ui.selectable_label(layout == mode, name).clicked() {
                        layout = mode;
                        ui.data_mut(|data| data.insert_temp(layout_id(), mode));
                    }
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let name = RichText::new(heading).strong().color(palette.text);
                ui.add(Label::new(name).truncate().selectable(false));
            });
        });
    });
    match change {
        Some(Cached::Ready(view)) => {
            ui.push_id(id, |ui| match view {
                DiffView::Texts(compared) => {
                    // One column of a file with one version, not a blank half.
                    let layout = if two_sides {
                        layout
                    } else {
                        DiffViewMode::Inline
                    };
                    if let Some(notice) = compared.excerpt {
                        ui.label(RichText::new(notice).color(palette.text_muted));
                    }
                    if [&compared.old, &compared.new]
                        .iter()
                        .any(|colors| colors.end == Some(End::Stopped))
                    {
                        ui.label(RichText::new(COLORS_STOPPED).color(palette.error));
                    }
                    compared_view(ui, compared, layout);
                }
                DiffView::Notice(notice) => {
                    ui.label(RichText::new(*notice).color(palette.text_muted));
                }
            });
        }
        Some(Cached::Failed(message)) => {
            ui.label(RichText::new(message).color(palette.error));
        }
        None => {
            ui.label(RichText::new("Loading…").color(palette.text_muted));
        }
    }
}

fn compared_view(ui: &mut Ui, compared: &mut Compared, mode: DiffViewMode) {
    let Compared {
        document,
        old,
        new,
        excerpt,
        ..
    } = compared;
    close_on_escape(ui, document);
    let config = DiffViewConfig {
        mode,
        collapse_unchanged: Some(CollapseOptions::default()),
        inline_below_width: SIDE_BY_SIDE_WIDTH,
        ..DiffViewConfig::default()
    };
    let view = ViewConfig {
        font_size: TextStyle::Monospace.resolve(ui.style()).size,
        current_line_highlight: CurrentLineHighlight::None,
        // A blinking cursor repaints the window for as long as it has focus.
        cursor_blinking: false,
        scroll_beyond_last_line: false,
        mouse_wheel_zoom: false,
        // The rows of an excerpt are not the lines of the file.
        line_numbers: if excerpt.is_some() {
            LineNumbers::Off
        } else {
            LineNumbers::On
        },
        folding: false,
        bracket_pair_colorization: false,
        lightbulb: false,
        // The cursor starts on the first word, which nobody chose: every `use`
        // of the file would open shaded. Selecting a word still marks it.
        occurrences_highlight: false,
        // Ctrl+click would open an address taken from the repository.
        links: false,
        sticky_scroll: false,
        ..ViewConfig::default()
    };
    let colors = editor_theme(theme::current(ui.ctx()));
    let shown = DiffEditor::new(document, &config, &view, &colors, &KEYS)
        .stylers(old, new)
        .show(ui);
    // The editor keeps Tab for indenting. Here it moves to the next control.
    let filter = EventFilter {
        tab: false,
        horizontal_arrows: true,
        vertical_arrows: true,
        escape: false,
    };
    let sides = shown.old.iter().chain([&shown.new]);
    ui.memory_mut(|memory| {
        for side in sides {
            memory.set_focus_lock_filter(side.response.id, filter);
        }
    });
}

/// Escape closes the search, then the modal: with one key for both, leaving
/// the search would also undo what was staged.
fn close_on_escape(ui: &Ui, document: &mut DiffDocument) {
    let searching = [&document.old_view, &document.new_view]
        .iter()
        .any(|view| view.find.is_open || view.go_to_line.is_open);
    let open = searching || document.shows_accessible_viewer;
    if open && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
        document.close_find();
        document.old_view.go_to_line.is_open = false;
        document.new_view.go_to_line.is_open = false;
        document.shows_accessible_viewer = false;
    }
}

#[cfg(test)]
impl DiffView {
    /// With no color left to come, so a screen paints it without workers
    /// that ask for more frames.
    pub(super) fn settled(mut self) -> Self {
        if let Self::Texts(compared) = &mut self {
            compared.old.end = Some(End::Done);
            compared.new.end = Some(End::Done);
        }
        self
    }
}

#[cfg(test)]
impl Coloring {
    pub(super) fn is_idle(&self) -> bool {
        self.of.is_none()
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::sync::mpsc;

    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use eframe::egui::{Color32, Vec2};
    use rustext_core::style::Rgba;

    use super::*;
    use crate::ui::hover::{Reads, State};
    use crate::ui::test_support::{painted, painted_texts};

    /// A viewer in a modal, as both screens show it.
    struct Reader {
        /// `None` while it is read.
        view: Option<DiffView>,
        coloring: Coloring,
        closed: bool,
    }

    fn texts(old: &str, new: &str) -> FileView {
        FileView::Texts {
            old: old.to_owned(),
            new: new.to_owned(),
        }
    }

    fn reader(view: FileView, width: f32) -> Harness<'static, Reader> {
        let view = DiffView::new(view, "notes.rs", theme::DEFAULT_THEME);
        reader_of(view.settled(), Coloring::default(), width)
    }

    /// Two texts compared, without the colors that come with them.
    fn plain(view: FileView) -> Box<Compared> {
        match DiffView::new(view, "notes.rs", theme::DEFAULT_THEME) {
            DiffView::Texts(mut compared) => {
                compared.old = Colors::default();
                compared.new = Colors::default();
                compared
            }
            DiffView::Notice(notice) => panic!("no lines: {notice}"),
        }
    }

    /// A viewer whose colors are the ones the test sends: the old side's and
    /// the new one's.
    fn reader_colored_by_hand(view: FileView) -> (Harness<'static, Reader>, [Sent; 2]) {
        let compared = plain(view);
        let ((old, for_old), (new, for_new)) = (mpsc::channel(), mpsc::channel());
        let coloring = Coloring {
            of: Some(Arc::clone(&compared.path)),
            old: Some(Task::from_receiver(for_old)),
            new: Some(Task::from_receiver(for_new)),
        };
        let harness = reader_of(DiffView::Texts(compared), coloring, 1000.0);
        (harness, [old, new])
    }

    type Sent = mpsc::Sender<Part>;

    fn reader_of(view: DiffView, coloring: Coloring, width: f32) -> Harness<'static, Reader> {
        let theme = theme::DEFAULT_THEME;
        let reader = Reader {
            view: Some(view),
            coloring,
            closed: false,
        };
        let mut harness = Harness::builder()
            .with_size(Vec2::new(width + 40.0, 500.0))
            .build_ui_state(
                move |ui, reader: &mut Reader| {
                    let modal = egui::Modal::new(Id::unique("modal")).show(ui.ctx(), |ui| {
                        ui.set_min_size(Vec2::new(width, 440.0));
                        ui.set_max_size(Vec2::new(width, 440.0));
                        let change = reader.view.as_mut().map(Cached::Ready);
                        let coloring = &mut reader.coloring;
                        pane(ui, "notes.rs", "notes.rs", change, coloring, &theme.palette);
                    });
                    reader.closed |= modal.should_close();
                },
                reader,
            );
        harness.run_steps(4);
        harness
    }

    fn compared(reader: &mut Reader) -> &mut Compared {
        match &mut reader.view {
            Some(DiffView::Texts(compared)) => compared,
            Some(DiffView::Notice(notice)) => panic!("no lines: {notice}"),
            None => panic!("not read"),
        }
    }

    /// The first three characters of `count` lines, in red.
    fn red(count: usize, last: bool) -> Part {
        let style = rustext_core::style::TextStyle {
            foreground: Some(Rgba::rgb(255, 0, 0)),
            ..Default::default()
        };
        let span = StyledSpan {
            start_column: 0,
            end_column: 3,
            style,
        };
        Part {
            lines: vec![vec![span]; count],
            last,
        }
    }

    fn is_red(harness: &Harness<'_, Reader>, line: &str) -> bool {
        let texts = painted_texts(harness, line);
        assert!(!texts.is_empty(), "{line:?} is not painted");
        texts.iter().any(|text| {
            let mut sections = text.galley.job.sections.iter();
            sections.any(|section| section.format.color == Color32::RED)
        })
    }

    fn shown_sides(harness: &Harness<'_, Reader>) -> usize {
        ["Original", "Modified"]
            .into_iter()
            .filter(|side| harness.query_by_label(side).is_some())
            .count()
    }

    fn press(harness: &mut Harness<'_, Reader>, modifiers: Modifiers, key: Key) {
        harness.key_press_modifiers(modifiers, key);
        harness.run_steps(3);
    }

    fn focus_new_side(harness: &mut Harness<'_, Reader>) {
        harness.get_by_label("Modified").click();
        harness.run_steps(2);
        assert!(harness.get_by_label("Modified").is_focused());
    }

    /// Two columns need the width and two versions. The switch is there only
    /// when it changes something.
    #[test]
    fn two_versions_sit_side_by_side_when_they_fit() {
        // (case, old, new, width, sides, whether there is a switch)
        for case @ (_, old, new, width, sides, switch) in [
            (
                "both, wide",
                "let a = 1;\n",
                "let a = 2;\n",
                1000.0,
                2,
                true,
            ),
            (
                "both, narrow",
                "let a = 1;\n",
                "let a = 2;\n",
                500.0,
                1,
                false,
            ),
            ("a new file", "", "let a = 2;\n", 1000.0, 1, false),
            ("a deleted file", "let a = 1;\n", "", 1000.0, 1, false),
        ] {
            let mut harness = reader(texts(old, new), width);
            assert_eq!(shown_sides(&harness), sides, "{case:?}");
            for text in [old, new] {
                let line = text.trim_end();
                assert!(
                    line.is_empty() || !painted(&harness, line).is_empty(),
                    "{case:?}: {line:?} is not painted"
                );
            }
            assert_eq!(
                harness.query_by_label("Inline").is_some(),
                switch,
                "{case:?}"
            );
            if switch {
                harness.get_by_label("Inline").click();
                harness.run_steps(3);
                assert_eq!(shown_sides(&harness), 1, "{case:?}: still two columns");
            }
        }
    }

    /// 400 lines, of which one changes.
    fn long_file() -> FileView {
        let mut old = String::new();
        for number in 1..=400 {
            let _ = writeln!(old, "line {number};");
        }
        let new = old.replace("line 300;", "line three hundred;");
        texts(&old, &new)
    }

    /// The text does not wait for its colors, and the reader does not lose the
    /// place, the search or what they unfolded when those come.
    #[test]
    fn colors_land_on_a_text_that_is_being_read() {
        let (mut harness, sides) = reader_colored_by_hand(long_file());
        assert!(!is_red(&harness, "line three hundred;"), "nothing was sent");

        let folded = painted(&harness, "296 unchanged lines")[0].center();
        harness.hover_at(folded);
        for pressed in [true, false] {
            harness.event(egui::Event::PointerButton {
                pos: folded,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            harness.step();
        }
        focus_new_side(&mut harness);
        press(&mut harness, Modifiers::COMMAND, Key::F);
        harness.event(egui::Event::Text("line 29".to_owned()));
        harness.run_steps(3);
        // Not at the match the search went to.
        let document = &mut compared(harness.state_mut()).document;
        document.new_view.scroll_offset.y = 900.0;
        harness.run_steps(3);
        let place = |harness: &mut Harness<'_, Reader>| {
            let view = &compared(harness.state_mut()).document.new_view;
            let find = &view.find;
            assert!(find.is_open, "the search closed");
            (view.scroll_offset, find.matches().len())
        };
        let before = place(&mut harness);
        assert!(before.0.y > 0.0 && before.1 > 1, "{before:?}");
        let line = (1..=296)
            .map(|number| format!("line {number};"))
            .find(|line| !painted(&harness, line).is_empty())
            .expect("a line that was folded is on screen");
        assert!(!is_red(&harness, &line), "{line:?}: nothing was sent");

        for side in sides {
            side.send(red(200, false)).expect("the viewer waits");
            side.send(red(200, true)).expect("the viewer waits");
        }
        harness.run_steps(3);
        assert!(is_red(&harness, &line), "{line:?} has no color");
        assert_eq!(place(&mut harness), before);
    }

    /// The change stays in its cache when the reader leaves it, so its workers
    /// have to be told.
    #[test]
    fn only_the_change_on_screen_is_colored() {
        let view = |text: &str| Some(DiffView::Texts(plain(texts("", text))));
        // (case, what replaces the view, whether its workers go on)
        let cases = [
            ("the same change", None, true),
            // Also what a second read brings when the file changed meanwhile.
            ("another change", Some(view("use sea;\n")), false),
            ("one still being read", Some(None), false),
            (
                "a notice",
                Some(Some(DiffView::Notice("Binary file."))),
                false,
            ),
        ];
        for (case, next, goes_on) in cases {
            let (mut harness, sides) = reader_colored_by_hand(texts("a\n", "b\n"));
            if let Some(next) = next {
                harness.state_mut().view = next;
            }
            harness.run_steps(2);
            for side in sides {
                assert_eq!(side.send(red(1, false)).is_ok(), goes_on, "{case:?}");
            }
        }
    }

    /// Long enough that a worker which goes on by itself is still coloring
    /// when the wait ends.
    #[test]
    fn a_worker_nobody_waits_for_stops() {
        let text = Text::new(&"let a = 1;\n".repeat(1_000_000));
        let (ended, end) = mpsc::channel();
        let task = Task::stream(&egui::Context::default(), move |wake| {
            let theme = theme::DEFAULT_THEME;
            color(&text, "notes.rs", theme, 0, NEXT_PART, |part| {
                wake.part(part)
            });
            let _ = ended.send(());
        });
        drop(task);
        end.recv_timeout(Duration::from_secs(10))
            .expect("the worker stopped");
    }

    /// The text is worth reading without its colors.
    #[test]
    fn a_worker_that_panics_leaves_the_text_and_says_so() {
        // (case, what each side sent before its worker ended, whether it says so)
        for (case, part, says) in [
            ("before the first part", None, true),
            ("after a part", Some(red(1, false)), true),
            ("not at all", Some(red(2, true)), false),
        ] {
            let (mut harness, [old, new]) = reader_colored_by_hand(texts("a\n", "use sea;\n"));
            old.send(red(2, true)).expect("the viewer waits");
            if let Some(part) = part {
                new.send(part).expect("the viewer waits");
            }
            drop((old, new));
            harness.run_steps(2);
            let said = harness.query_by_label(COLORS_STOPPED).is_some();
            assert_eq!(said, says, "{case:?}");
            assert_ne!(painted(&harness, "use sea;"), [], "{case:?}");
        }
        // The ones that come with the text.
        let colors = thread::scope(|scope| Colors::joined(scope.spawn(|| panic!("no colors"))));
        assert!(colors.end == Some(End::Stopped), "a first part that panics");
    }

    /// A short file that came plain would flash when its colors land. One line
    /// fits in the first part however slow the machine is.
    #[test]
    fn a_short_file_comes_with_its_colors() {
        let mut harness = reader(texts("let a = 1;\n", "use sea;\n"), 1000.0);
        let Compared { old, new, .. } = compared(harness.state_mut());
        for (side, colors) in [("old", old), ("new", new)] {
            let first = colors.lines.first();
            assert!(first.is_some_and(|spans| !spans.is_empty()), "{side:?}");
        }
    }

    /// The colors of the new side, once every line has its own.
    fn colored(ctx: &egui::Context, shown: &mut Compared) -> Vec<Vec<StyledSpan>> {
        let mut coloring = Coloring::default();
        // A bound for a hung worker, not a speed check: 1000 looks 10 ms apart.
        for _ in 0..1000 {
            coloring.advance(ctx, shown);
            if [&shown.old, &shown.new]
                .iter()
                .all(|side| side.end.is_some())
            {
                return shown.new.lines.clone();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the colors never came");
    }

    /// A change left before its last color gets the ones it misses when it is
    /// shown again. The comment open where it was left colors what follows,
    /// however far from the first line.
    #[test]
    fn a_change_shown_again_gets_the_rest_of_its_colors() {
        let ctx = egui::Context::default();
        // (lines of the comment, the lines it is left at)
        for (comment, left_at) in [(1, 0..=6), (6000, 5500..=5500)] {
            let text = format!(
                "use sea;\n/* rise\n{}*/ let b = 2;\nlet a = 1;\n",
                "let a = 1;\n".repeat(comment)
            );
            let shown = || plain(texts("", &text));
            let whole = colored(&ctx, &mut shown());
            assert_eq!(whole.len(), comment + 5, "a color for each line");
            assert_ne!(
                whole[2],
                whole[comment + 3],
                "a comment has the colors of code"
            );
            for left_at in left_at {
                let mut again = shown();
                again.new.lines = whole[..left_at].to_vec();
                // Two long lists are no use in the message.
                let same = colored(&ctx, &mut again) == whole;
                assert!(same, "{comment} lines of comment, left at {left_at}");
            }
        }
    }

    /// A file of hundreds of lines opens on what changed.
    #[test]
    fn unchanged_lines_are_folded() {
        let harness = reader(long_file(), 1000.0);
        for (line, shown) in [
            ("line three hundred;", true),
            ("line 299;", true),
            ("line 50;", false),
        ] {
            assert_eq!(!painted(&harness, line).is_empty(), shown, "{line:?}");
        }
    }

    /// The cursor starts on the first word, and nobody put it there.
    #[test]
    fn a_file_opens_with_no_word_shaded() {
        let harness = reader(texts("", "use sea;\nuse gate;\n"), 1000.0);
        let shade = editor_theme(theme::DEFAULT_THEME).occurrence_background;
        let shaded =
            harness.output().shapes.iter().any(
                |clipped| matches!(&clipped.shape, egui::Shape::Rect(rect) if rect.fill == shade),
            );
        assert!(!shaded, "a word is marked before anyone chose it");
    }

    /// In Commit, closing the modal takes back what was staged.
    #[test]
    fn escape_closes_the_search_before_the_modal() {
        let command_g = (Modifiers::COMMAND, Key::G);
        let command_f = (Modifiers::COMMAND, Key::F);
        for (case, (modifiers, key)) in [
            ("find", command_f),
            ("go to line", command_g),
            ("the accessible viewer", (Modifiers::ALT, Key::F2)),
        ] {
            let mut harness = reader(texts("let a = 1;\n", "let a = 2;\n"), 1000.0);
            focus_new_side(&mut harness);
            press(&mut harness, modifiers, key);
            press(&mut harness, Modifiers::NONE, Key::Escape);
            assert!(!harness.state().closed, "{case:?}: closed with the search");
            press(&mut harness, Modifiers::NONE, Key::Escape);
            assert!(harness.state().closed, "{case:?}: did not close");
        }
    }

    #[test]
    fn the_keyboard_can_leave_the_viewer_and_cannot_edit_it() {
        let mut harness = reader(texts("let a = 1;\n", "let a = 2;\n"), 1000.0);
        focus_new_side(&mut harness);
        harness.event(egui::Event::Text("typed".to_owned()));
        harness.event(egui::Event::Paste("pasted".to_owned()));
        for (modifiers, key) in [
            (Modifiers::NONE, Key::Backspace),
            (Modifiers::NONE, Key::Enter),
            (Modifiers::COMMAND, Key::H),
        ] {
            press(&mut harness, modifiers, key);
        }
        let new = &compared(harness.state_mut()).document.new;
        assert_eq!(new.text().to_string(), "let a = 2;\n");
        focus_new_side(&mut harness);
        press(&mut harness, Modifiers::NONE, Key::Tab);
        assert!(
            !harness.get_by_label("Modified").is_focused(),
            "Tab stays in the viewer"
        );
    }

    /// Every sync and every checkbox reads the change on screen again. The
    /// same answer must not send the reader back to the top.
    #[test]
    fn reading_the_same_change_again_keeps_the_place() {
        let view = |new: &str| DiffView::new(texts("", new), "notes.rs", theme::DEFAULT_THEME);
        // (case, second answer, whether the first one stays)
        for (case, again, stays) in [("the same", "one\n", true), ("changed", "two\n", false)] {
            let mut reads: Reads<u8, DiffView, ()> = Reads::default();
            let read = |reads: &mut Reads<u8, DiffView, ()>, answer: DiffView| {
                let (sender, receiver) = mpsc::channel();
                assert!(sender.send(Ok(answer)).is_ok());
                reads.want(7, ());
                reads.advance("stopped", |_, ()| Task::from_receiver(receiver));
                reads.advance("stopped", |_, ()| unreachable!("nothing is wanted"));
            };
            read(&mut reads, view("one\n"));
            let Some(Cached::Ready(DiffView::Texts(shown))) = reads.cached_mut(&7) else {
                panic!("{case:?}: not read");
            };
            shown.document.new_view.scroll_offset.y = 90.0;
            reads.refresh();
            read(&mut reads, view(again));
            let Some(Cached::Ready(DiffView::Texts(shown))) = reads.cached(&7) else {
                panic!("{case:?}: not read again");
            };
            assert_eq!(
                shown.document.new.text().to_string(),
                if stays { "one\n" } else { again }
            );
            let kept = shown.document.new_view.scroll_offset.y > 0.0;
            assert_eq!(kept, stays, "{case:?}");
        }
    }

    /// What a change is counted for grows with what it holds.
    #[test]
    fn a_change_weighs_its_text_its_lines_and_its_colors() {
        let view = |old: &str, new: &str| {
            DiffView::new(texts(old, new), "notes.txt", theme::DEFAULT_THEME)
        };
        let base = view("a\n", "b\n").weight();
        let long = format!("{}\n", "x".repeat(10_001));
        let many = "\n".repeat(1_000);
        let mut colored = plain(texts("a\n", "b\n"));
        let before = DiffView::Texts(plain(texts("a\n", "b\n"))).weight();
        colored.new.land(red(1_000, true));
        // (case, weight, the least it can be)
        let cases = [
            ("more text", view(&long, "b\n").weight(), base + 10_000),
            ("more lines", view(&many, "b\n").weight(), base + 1_000 * 40),
            (
                "more colors",
                DiffView::Texts(colored).weight(),
                before + 1_000 * size_of::<StyledSpan>(),
            ),
        ];
        for case @ (_, weight, least) in cases {
            assert!(weight >= least, "{case:?}");
        }
    }

    /// Colors land after the change was kept, and count from then on.
    #[test]
    fn colors_that_land_later_push_older_changes_out() {
        let mut reads: Reads<u8, DiffView, ()> = Reads::default();
        let mut shown = plain(texts("a\n", "b\n"));
        let older = DiffView::Texts(plain(texts("a\n", "b\n")));
        shown.bytes = KEPT_BYTES - older.weight();
        reads.insert(1, State::Ready(Box::new(older)));
        reads.insert(2, State::Ready(Box::new(DiffView::Texts(shown))));
        // (case, colors that land, whether the older change stays)
        for (case, colors, stays) in [("no colors yet", 0, true), ("colors", 10, false)] {
            if colors > 0
                && let Some(Cached::Ready(DiffView::Texts(shown))) = reads.cached_mut(&2)
            {
                shown.new.land(red(colors, true));
            }
            reads.want(2, ());
            reads.advance("stopped", |_, ()| unreachable!("nothing is wanted"));
            assert_eq!(reads.cached(&1).is_some(), stays, "{case:?}");
            assert!(reads.cached(&2).is_some(), "{case:?}: the one shown");
        }
    }

    /// An address in a repository is text: no click hands it to the browser.
    #[test]
    fn a_link_in_a_file_does_not_open() {
        let line = "// https://host.invalid/page";
        let mut harness = reader(texts("", line), 500.0);
        let at = painted(&harness, "host.invalid")[0].center();
        let press = egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::COMMAND,
        };
        // One frame for each event: a frame's commands are gone in the next.
        for event in [
            egui::Event::ModifiersChanged(Modifiers::COMMAND),
            egui::Event::PointerMoved(at),
            press,
        ] {
            harness.event(event);
            harness.step();
            let commands = &harness.output().platform_output.commands;
            assert!(
                !commands
                    .iter()
                    .any(|command| matches!(command, egui::output::OutputCommand::OpenUrl(_))),
                "the viewer opened an address of the repository"
            );
        }
    }

    /// A file too long to compare whole uses the same viewer. Its rows are not
    /// numbered as the file is: each stretch says where it starts.
    #[test]
    fn an_excerpt_is_a_diff_with_its_notice_and_no_line_numbers() {
        const NOTICE: &str = "Only a part of it.";
        const HEADER: &str = "@@ -70,2 +70,2 @@";
        let excerpt = |old: &str, new: &str| FileView::Excerpt {
            old: old.to_owned(),
            new: new.to_owned(),
            notice: NOTICE,
        };
        let changed = excerpt(
            &format!("{HEADER}\nkept\nlet a = 1;\n"),
            &format!("{HEADER}\nkept\nlet a = 2;\n"),
        );
        // (case, view, lines on screen, sides)
        for (case, view, lines, sides) in [
            (
                "changed",
                changed,
                &[HEADER, "kept", "let a = 1;", "let a = 2;"][..],
                2,
            ),
            (
                "a new file",
                excerpt("", "let a = 2;\n"),
                &["let a = 2;"],
                1,
            ),
        ] {
            let harness = reader(view, 1000.0);
            harness.get_by_label(NOTICE);
            for line in lines {
                assert!(
                    !painted(&harness, line).is_empty(),
                    "{case:?}: {line:?} is not painted"
                );
            }
            assert_eq!(shown_sides(&harness), sides, "{case:?}");
            let numbered = harness.output().shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "1")
            });
            assert!(!numbered, "{case:?}: numbered from its first row");
        }
    }

    #[test]
    fn a_change_without_lines_says_why() {
        let harness = reader(FileView::Notice("Binary file."), 1000.0);
        harness.get_by_label("Binary file.");
        assert_eq!(shown_sides(&harness), 0);
    }
}
