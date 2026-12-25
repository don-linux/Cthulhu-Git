//! Paints one file's change: both versions side by side or in one column,
//! with the changed words marked, syntax colors and the unchanged stretches
//! folded. The viewer is `rustext-egui`'s diff editor, read-only here. A file
//! too long to compare whole is painted from its patch ([`patch_view`]).
//!
//! A [`DiffView`] is built on the worker that read the change: comparing the
//! texts and coloring them can take most of a second.

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use cthulhu_git::git::{DiffKind, DiffLine, FileDiff, FileView};
use eframe::egui::{
    self, Align, Color32, EventFilter, FontId, Id, Key, Label, Layout, Modifiers, RichText,
    ScrollArea, Sense, TextStyle, Ui, Vec2, WidgetInfo,
    text::{LayoutJob, TextFormat},
};
use rustext_core::style::{LineStyler, StyledSpan};
use rustext_core::{Command, Text};
use rustext_diff::{CollapseOptions, DiffOptions, diff_lines};
use rustext_egui::code_editor::CurrentLineHighlight;
use rustext_egui::{
    Action, DiffDocument, DiffEditor, DiffViewConfig, DiffViewMode, EditorTheme, Keymap, ViewConfig,
};
use rustext_syntax::{LanguageRegistry, SyntaxHighlighter, SyntaxTheme};

use super::hover::Cached;
use super::theme::{self, Palette, Theme, with_alpha};

/// Narrower than this, two columns of code are too thin to read.
const SIDE_BY_SIDE_WIDTH: f32 = 700.0;

/// How long coloring one side may take. The lines after it stay plain: a
/// change is worth more on time than in color.
const COLORING_TIME: Duration = Duration::from_millis(500);

/// The changes each list keeps. One can hold two whole files.
pub const KEPT: usize = 32;

/// Every grammar and what its files are called. Loading it takes longer than
/// a frame, so the first worker that needs it does.
static LANGUAGES: LazyLock<LanguageRegistry> = LazyLock::new(LanguageRegistry::new);

static KEYS: LazyLock<Keymap> = LazyLock::new(reading_keys);

/// One file's change, ready to paint. It keeps where the reader scrolled to
/// and what they unfolded.
pub enum DiffView {
    Texts(Box<Compared>),
    Patch(FileDiff),
}

pub struct Compared {
    document: DiffDocument,
    old: Colors,
    new: Colors,
}

/// Two answers with the same content are the same change, wherever the reader
/// is in each.
impl PartialEq for DiffView {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Texts(one), Self::Texts(two)) => {
                one.document.old.text() == two.document.old.text()
                    && one.document.new.text() == two.document.new.text()
            }
            (Self::Patch(one), Self::Patch(two)) => one == two,
            _ => false,
        }
    }
}

impl DiffView {
    /// Compares and colors the two texts of `view`. `path` names the language.
    pub fn new(view: FileView, path: &str, theme: &Theme) -> Self {
        let (old, new) = match view {
            FileView::Texts { old, new } => (old, new),
            FileView::Patch(patch) => return Self::Patch(patch),
        };
        let options = DiffOptions {
            // The viewer says once that the line endings changed, instead of
            // showing every line twice.
            ignore_line_endings: true,
            ..DiffOptions::default()
        };
        let (old_text, new_text) = (Text::new(&old), Text::new(&new));
        let diff = diff_lines(&old_text, &new_text, &options);
        let mut document = DiffDocument::with_diff(&old, &new, diff);
        document.new.config.read_only = true;
        Self::Texts(Box::new(Compared {
            document,
            old: Colors::new(&old_text, path, theme),
            new: Colors::new(&new_text, path, theme),
        }))
    }

    /// Whether there are two versions to put side by side.
    fn has_two_sides(&self) -> bool {
        match self {
            Self::Texts(compared) => {
                !compared.document.old.text().is_empty() && !compared.document.new.text().is_empty()
            }
            Self::Patch(_) => false,
        }
    }
}

/// The colors of each line of a text that does not change.
struct Colors(Vec<Vec<StyledSpan>>);

impl Colors {
    fn new(text: &Text, path: &str, theme: &Theme) -> Self {
        let language = LANGUAGES.detect(path, &text.line_content(0));
        if language.is_plain_text() {
            return Self(Vec::new());
        }
        let colors = if theme.dark {
            SyntaxTheme::dark_modern()
        } else {
            SyntaxTheme::light_modern()
        };
        let mut highlighter = SyntaxHighlighter::new(&LANGUAGES, language, colors);
        let started = Instant::now();
        Self(
            (0..=text.last_line())
                .take_while(|_| started.elapsed() < COLORING_TIME)
                .map(|line| highlighter.style_line(text, line))
                .collect(),
        )
    }
}

impl LineStyler for Colors {
    fn style_line(&mut self, _: &Text, line: usize) -> Vec<StyledSpan> {
        self.0.get(line).cloned().unwrap_or_default()
    }

    /// The text is read-only. The editor calls this for its first frame.
    fn invalidate_from(&mut self, _: usize) {}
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
    change: Option<Cached<'_, &mut DiffView>>,
    palette: &Palette,
) {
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
                    compared_view(ui, compared, layout);
                }
                DiffView::Patch(patch) => patch_view(ui, patch, palette),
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
    let Compared { document, old, new } = compared;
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
        folding: false,
        bracket_pair_colorization: false,
        lightbulb: false,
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

/// Paints the lines of a patch, only the ones in view.
fn patch_view(ui: &mut Ui, diff: &FileDiff, palette: &Palette) {
    // Only the line cap's notice comes with lines, which follow it.
    if let Some(notice) = &diff.notice {
        ui.label(RichText::new(notice).color(palette.text_muted));
        if diff.lines.is_empty() {
            return;
        }
    } else if diff.lines.is_empty() {
        ui.label(RichText::new("No line changes.").color(palette.text_muted));
        return;
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    let row_height = ui.text_style_height(&TextStyle::Monospace);
    let digits = gutter_digits(diff);
    let font = TextStyle::Monospace.resolve(ui.style());
    let advance = ui.fonts_mut(|fonts| fonts.glyph_width(&font, '0')).max(1.0);
    let columns = digits * 2 + 4 + diff.columns;
    let width = (columns as f32 * advance + 16.0).max(ui.available_width());
    ScrollArea::both()
        .id_salt("commit-diff-lines")
        .auto_shrink([false, false])
        .animated(false)
        .show_rows(ui, row_height, diff.lines.len(), |ui, range| {
            ui.set_min_width(width);
            for index in range {
                let line = &diff.lines[index];
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(width, row_height), Sense::hover());
                // Painted text is invisible to accesskit unless the widget
                // carries it.
                response.widget_info(|| {
                    WidgetInfo::labeled(egui::Role::Label, true, line.text.as_str())
                });
                let fill = match line.kind {
                    DiffKind::Added => palette.diff_added_fill,
                    DiffKind::Removed => palette.diff_removed_fill,
                    DiffKind::Context | DiffKind::Hunk | DiffKind::Meta => Color32::TRANSPARENT,
                };
                if fill != Color32::TRANSPARENT {
                    ui.painter().rect_filled(rect, 0.0, fill);
                }
                let job = line_job(line, palette, font.clone(), digits);
                let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                ui.painter().galley(rect.left_top(), galley, palette.text);
            }
        });
}

fn gutter_digits(diff: &FileDiff) -> usize {
    let mut max_no = 1u32;
    for line in &diff.lines {
        if let Some(number) = line.old {
            max_no = max_no.max(number);
        }
        if let Some(number) = line.new {
            max_no = max_no.max(number);
        }
    }
    max_no.to_string().len()
}

fn line_job(line: &DiffLine, palette: &Palette, font: FontId, digits: usize) -> LayoutJob {
    let mut job = LayoutJob::default();
    let muted = text_format(palette.text_muted, font.clone());
    let body = text_format(palette.text, font.clone());
    let sign_color = match line.kind {
        DiffKind::Added => palette.diff_added,
        DiffKind::Removed => palette.diff_removed,
        DiffKind::Context | DiffKind::Hunk | DiffKind::Meta => palette.text_muted,
    };
    let old = match line.old {
        Some(number) => format!("{number:>digits$}"),
        None => " ".repeat(digits),
    };
    let new = match line.new {
        Some(number) => format!("{number:>digits$}"),
        None => " ".repeat(digits),
    };
    job.append(&old, 8.0, muted.clone());
    job.append(" ", 0.0, muted.clone());
    job.append(&new, 0.0, muted.clone());
    job.append(" ", 0.0, muted);
    let sign = match line.kind {
        DiffKind::Added => "+",
        DiffKind::Removed => "-",
        DiffKind::Context | DiffKind::Hunk | DiffKind::Meta => " ",
    };
    job.append(sign, 0.0, text_format(sign_color, font.clone()));
    let text_format = match line.kind {
        DiffKind::Hunk | DiffKind::Meta => text_format(palette.text_muted, font),
        DiffKind::Context | DiffKind::Added | DiffKind::Removed => body,
    };
    job.append(&line.text, 0.0, text_format);
    job
}

fn text_format(color: Color32, font_id: FontId) -> TextFormat {
    TextFormat {
        font_id,
        color,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use super::*;
    use crate::ui::hover::Reads;
    use crate::ui::task::Task;
    use crate::ui::test_support::painted;

    /// A viewer in a modal, as both screens show it.
    struct Reader {
        view: DiffView,
        closed: bool,
    }

    fn reader(old: &str, new: &str, width: f32) -> Harness<'static, Reader> {
        let texts = FileView::Texts {
            old: old.to_owned(),
            new: new.to_owned(),
        };
        let theme = theme::DEFAULT_THEME;
        let reader = Reader {
            view: DiffView::new(texts, "notes.rs", theme),
            closed: false,
        };
        let mut harness = Harness::builder()
            .with_size(Vec2::new(width + 40.0, 500.0))
            .build_ui_state(
                move |ui, reader: &mut Reader| {
                    let modal = egui::Modal::new(Id::unique("modal")).show(ui.ctx(), |ui| {
                        ui.set_min_size(Vec2::new(width, 440.0));
                        ui.set_max_size(Vec2::new(width, 440.0));
                        let change = Some(Cached::Ready(&mut reader.view));
                        pane(ui, "notes.rs", "notes.rs", change, &theme.palette);
                    });
                    reader.closed |= modal.should_close();
                },
                reader,
            );
        harness.run_steps(4);
        harness
    }

    fn document<'a>(harness: &'a Harness<'_, Reader>) -> &'a DiffDocument {
        match &harness.state().view {
            DiffView::Texts(compared) => &compared.document,
            DiffView::Patch(patch) => panic!("not compared whole: {patch:?}"),
        }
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
            let mut harness = reader(old, new, width);
            let shown = |harness: &Harness<'_, Reader>| {
                ["Original", "Modified"]
                    .into_iter()
                    .filter(|side| harness.query_by_label(side).is_some())
                    .count()
            };
            assert_eq!(shown(&harness), sides, "{case:?}");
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
                assert_eq!(shown(&harness), 1, "{case:?}: still two columns");
            }
        }
    }

    /// A file of hundreds of lines opens on what changed.
    #[test]
    fn unchanged_lines_are_folded() {
        let mut old = String::new();
        for number in 1..=400 {
            let _ = writeln!(old, "line {number};");
        }
        let new = old.replace("line 300;", "line three hundred;");
        let harness = reader(&old, &new, 1000.0);
        for (line, shown) in [
            ("line three hundred;", true),
            ("line 299;", true),
            ("line 50;", false),
        ] {
            assert_eq!(!painted(&harness, line).is_empty(), shown, "{line:?}");
        }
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
            let mut harness = reader("let a = 1;\n", "let a = 2;\n", 1000.0);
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
        let mut harness = reader("let a = 1;\n", "let a = 2;\n", 1000.0);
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
        assert_eq!(document(&harness).new.text().to_string(), "let a = 2;\n");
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
        let view = |new: &str| {
            let old = String::new();
            let new = new.to_owned();
            DiffView::new(
                FileView::Texts { old, new },
                "notes.rs",
                theme::DEFAULT_THEME,
            )
        };
        // (case, second answer, whether the first one stays)
        for (case, again, stays) in [("the same", "one\n", true), ("changed", "two\n", false)] {
            let mut reads: Reads<u8, DiffView, ()> = Reads::default();
            let read = |reads: &mut Reads<u8, DiffView, ()>, answer: DiffView| {
                let (sender, receiver) = std::sync::mpsc::channel();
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

    /// An address in a repository is text: no click hands it to the browser.
    #[test]
    fn a_link_in_a_file_does_not_open() {
        let line = "// https://host.invalid/page";
        let mut harness = reader("", line, 500.0);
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

    #[test]
    fn a_cut_patch_shows_the_notice_and_its_lines() {
        let line = |text: &str| DiffLine {
            kind: DiffKind::Added,
            old: None,
            new: Some(1),
            text: text.to_owned(),
        };
        let diff = FileDiff {
            notice: Some("Showing the first 50,000 lines.".to_owned()),
            columns: 11,
            lines: vec![line("first line"), line("second line")],
        };
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        let harness =
            egui_kittest::Harness::builder().build_ui(|ui| patch_view(ui, &diff, &palette));
        for text in [
            "Showing the first 50,000 lines.",
            "first line",
            "second line",
        ] {
            assert!(
                harness.query_by_label(text).is_some(),
                "{text:?} is not on screen"
            );
        }
    }

    /// A row is as wide as the gutter and the longest line together, so the
    /// pane scrolls to the end of a long line instead of cutting it.
    #[test]
    fn a_long_line_scrolls_to_its_end() {
        let text = "W".repeat(300);
        let diff = FileDiff {
            notice: None,
            columns: text.chars().count(),
            lines: vec![DiffLine {
                kind: DiffKind::Added,
                old: None,
                new: Some(1000),
                text: text.clone(),
            }],
        };
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        let mut harness = egui_kittest::Harness::builder()
            .with_size(Vec2::new(520.0, 400.0))
            .build_ui(|ui| patch_view(ui, &diff, &palette));
        let shapes = &harness.output().shapes;
        let row = shapes.iter().find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) if rect.fill == palette.diff_added_fill => Some(rect.rect),
            _ => None,
        });
        let line = shapes.iter().find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text().ends_with(&text) => {
                Some(shape.galley.rect)
            }
            _ => None,
        });
        let (Some(row), Some(line)) = (row, line) else {
            panic!("the line or its row is not painted: {row:?} {line:?}");
        };
        assert!(
            line.width() <= row.width(),
            "the line is {} wide, its row {}",
            line.width(),
            row.width()
        );
        harness.hover_at(egui::pos2(260.0, 8.0));
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            source: egui::MouseWheelSource::Unknown,
            delta: Vec2::new(-10_000.0, 0.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::default(),
        });
        // The scroll is smoothed over a few frames.
        harness.run_steps(10);
        // The painted line is the text after its gutter.
        let end_shows = harness.output().shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(shape)
                if shape.galley.text().len() > text.len()
                    && shape.galley.text().ends_with(&text)
                    && shape.pos.x + shape.galley.rect.right() <= clipped.clip_rect.right())
        });
        assert!(end_shows, "the wheel does not reach the end of the line");
    }

    /// The gutter is as wide as the largest line number, old or new. A side
    /// without a number stays blank, so the signs line up.
    #[test]
    fn the_gutter_fits_the_largest_line_number() {
        let line = |kind, old, new| DiffLine {
            kind,
            old,
            new,
            text: "x".to_owned(),
        };
        // (case, line, digits)
        for (case, numbered, digits) in [
            ("added 99", line(DiffKind::Added, None, Some(99)), 2),
            ("added 100", line(DiffKind::Added, None, Some(100)), 3),
            ("removed 100", line(DiffKind::Removed, Some(100), None), 3),
            ("a hunk", line(DiffKind::Hunk, None, None), 1),
        ] {
            let diff = FileDiff {
                notice: None,
                columns: 1,
                lines: vec![numbered, line(DiffKind::Context, Some(1), Some(1))],
            };
            assert_eq!(gutter_digits(&diff), digits, "{case}");
        }
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        let added = line(DiffKind::Added, None, Some(7));
        let job = line_job(&added, &palette, FontId::monospace(12.0), 3);
        assert_eq!(job.text, "      7 +x");
    }
}
