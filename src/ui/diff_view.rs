//! Paints one file's change: both versions side by side or in one column,
//! with the changed words marked, syntax colors and the unchanged stretches
//! folded. The viewer is `rustext-egui`'s diff editor, read-only here.
//!
//! A [`DiffView`] is built on the worker that read the change: comparing the
//! texts and coloring them can take most of a second.

use std::panic::resume_unwind;
use std::sync::LazyLock;
use std::thread;
use std::time::{Duration, Instant};

use cthulhu_git::git::FileView;
use eframe::egui::{
    self, Align, EventFilter, Id, Key, Label, Layout, Modifiers, RichText, TextStyle, Ui,
};
use rustext_core::style::{LineStyler, StyledSpan};
use rustext_core::{Command, Text};
use rustext_diff::{CollapseOptions, DiffOptions, diff_lines};
use rustext_egui::code_editor::{CurrentLineHighlight, LineNumbers};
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
    Notice(&'static str),
}

pub struct Compared {
    document: DiffDocument,
    old: Colors,
    new: Colors,
    /// What is missing, when the texts are an excerpt of the file.
    excerpt: Option<&'static str>,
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
    /// Compares and colors the two texts of `view`. `path` names the language.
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
        let diff = diff_lines(&old_text, &new_text, &options);
        let mut document = DiffDocument::with_diff(&old, &new, diff);
        document.new.config.read_only = true;
        // One side after the other could take twice COLORING_TIME.
        let (old, new) = thread::scope(|scope| {
            let old = scope.spawn(|| Colors::new(&old_text, path, theme));
            let new = Colors::new(&new_text, path, theme);
            (old.join().unwrap_or_else(|panic| resume_unwind(panic)), new)
        });
        Self::Texts(Box::new(Compared {
            document,
            old,
            new,
            excerpt,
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
                    if let Some(notice) = compared.excerpt {
                        ui.label(RichText::new(notice).color(palette.text_muted));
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
mod tests {
    use std::fmt::Write as _;

    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use eframe::egui::Vec2;

    use super::*;
    use crate::ui::hover::Reads;
    use crate::ui::task::Task;
    use crate::ui::test_support::painted;

    /// A viewer in a modal, as both screens show it.
    struct Reader {
        view: DiffView,
        closed: bool,
    }

    fn texts(old: &str, new: &str) -> FileView {
        FileView::Texts {
            old: old.to_owned(),
            new: new.to_owned(),
        }
    }

    fn reader(view: FileView, width: f32) -> Harness<'static, Reader> {
        let theme = theme::DEFAULT_THEME;
        let reader = Reader {
            view: DiffView::new(view, "notes.rs", theme),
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
            DiffView::Notice(notice) => panic!("no lines: {notice}"),
        }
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

    /// A file of hundreds of lines opens on what changed.
    #[test]
    fn unchanged_lines_are_folded() {
        let mut old = String::new();
        for number in 1..=400 {
            let _ = writeln!(old, "line {number};");
        }
        let new = old.replace("line 300;", "line three hundred;");
        let harness = reader(texts(&old, &new), 1000.0);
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
        let view = |new: &str| DiffView::new(texts("", new), "notes.rs", theme::DEFAULT_THEME);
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
