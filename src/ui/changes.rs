//! The modal that lists a commit's files and shows how one changed.
//!
//! The file list comes from the hover read. The patch is a separate `git show
//! -p` of the file that was clicked, so a large commit does not pull every
//! diff up front.

use super::task::Task;
use std::path::{Path, PathBuf};

use cthulhu_git::git::{self, CommitFile, Git};
use eframe::egui::{
    self, Align, Color32, FontSelection, Label, Layout, Margin, Rect, RichText, ScrollArea,
    TextStyle, Ui, Vec2, text::LayoutJob,
};

use super::diff_view::{self, DiffView};
use super::hover::Reads;
use super::theme::{self, Palette};
use super::widgets;

const LIST_WIDTH: f32 = 280.0;

/// Changes already read, and the one `git show -p` in flight. A request
/// carries the pre-image path of a rename.
pub type DiffCache = Reads<(String, String), DiffView, Option<String>, { diff_view::KEPT }>;

impl DiffCache {
    pub fn poll(&mut self, ctx: &egui::Context, root: &Path) {
        self.advance("The diff stopped unexpectedly.", |(oid, path), previous| {
            let root: PathBuf = root.to_path_buf();
            let (oid, path) = (oid.clone(), path.clone());
            let theme = theme::current(ctx);
            Task::spawn(ctx, move || {
                let git = Git::discover()?;
                let change = git::file_diff(&git, &root, &oid, &path, previous.as_deref())?;
                Ok(DiffView::new(change, &path, theme))
            })
        });
    }

    pub fn request(&mut self, oid: &str, path: &str, previous: Option<&str>) {
        self.want(
            (oid.to_owned(), path.to_owned()),
            previous.map(str::to_owned),
        );
    }
}

/// The commit whose files the modal is showing.
pub struct Changes {
    pub oid: String,
    files: Vec<CommitFile>,
    selected: usize,
}

impl Changes {
    pub fn new(oid: String, files: Vec<CommitFile>) -> Self {
        Self {
            oid,
            files,
            selected: 0,
        }
    }

    fn selected_file(&self) -> Option<&CommitFile> {
        self.files.get(self.selected)
    }
}

/// Draws the modal. `true` when it should close.
pub fn show(
    ctx: &egui::Context,
    changes: &mut Changes,
    diffs: &mut DiffCache,
    root: &Path,
    palette: &Palette,
) -> bool {
    if let Some(file) = changes.selected_file() {
        diffs.request(&changes.oid, file.diff_path(), file.previous.as_deref());
    }
    diffs.poll(ctx, root);

    let id = ("commit-changes", changes.oid.clone());
    let response = widgets::file_modal(ctx, id, palette, |ui| {
        let title = format!("Changes · {}", git::short_oid(&changes.oid));
        ui.label(RichText::new(title).strong().size(18.0).color(palette.text));
        let body = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            file_list(ui, changes, palette, body);
            diff_pane(ui, changes, diffs, palette, body);
        });
    });
    response.should_close()
}

fn file_list(ui: &mut Ui, changes: &mut Changes, palette: &Palette, height: f32) {
    ui.vertical(|ui| {
        ui.set_width(LIST_WIDTH);
        ui.set_height(height);
        ScrollArea::vertical()
            .id_salt(("change-files", changes.oid.as_str()))
            .auto_shrink([false, false])
            .animated(false)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let mut clicked = None;
                for (index, file) in changes.files.iter().enumerate() {
                    let paths = (file.path.as_str(), file.previous.as_deref());
                    let row = path_row(ui, palette, paths, index == changes.selected, |ui| {
                        file_counts(ui, file, palette);
                    });
                    if row.clicked() {
                        clicked = Some(index);
                    }
                }
                if let Some(index) = clicked {
                    changes.selected = index;
                }
                widgets::reveal_focus(ui);
            });
    });
}

const ROW_MARGIN: Margin = Margin::symmetric(8, 6);

fn text_height(ui: &Ui) -> f32 {
    ui.text_style_height(&TextStyle::Body)
        .max(ui.spacing().interact_size.y)
}

/// The height of a [`path_row`], to center what sits beside it.
pub fn row_height(ui: &Ui) -> f32 {
    text_height(ui) + ROW_MARGIN.sum().y
}

/// The row of one file: its path, the one it had before a rename, and `badge`
/// at its right end.
pub fn path_row(
    ui: &mut Ui,
    palette: &Palette,
    (path, previous): (&str, Option<&str>),
    selected: bool,
    badge: impl FnOnce(&mut Ui),
) -> egui::Response {
    let text = row_text(ui, path, previous, palette);
    let name = text.text.clone();
    widgets::selectable_row(ui, palette, path, &name, selected, ROW_MARGIN, |ui| {
        // A change can touch thousands of files. Every row keeps its
        // place and its button, for Tab and a screen reader, but only the
        // ones in view lay out their text.
        let size = Vec2::new(ui.available_width(), text_height(ui));
        if !ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, size)) {
            ui.allocate_space(size);
            return;
        }
        ui.horizontal(|ui| {
            // The badge goes first, so the path takes the width it leaves.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                badge(ui);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(text).truncate().selectable(false));
                });
            });
        });
    })
}

/// The file name first, then its folder. The row is cut at its end, and with
/// the whole path first every row of a deep tree read the same `src/main/…`.
/// A rename names where the file was: its old name when only the name
/// changed, its old path when it moved.
fn row_text(ui: &Ui, path: &str, previous: Option<&str>, palette: &Palette) -> LayoutJob {
    let (folder, name) = split_path(path);
    let mut head = name.to_owned();
    if let Some(old) = previous {
        let (old_folder, old_name) = split_path(old);
        let was = if old_folder == folder { old_name } else { old };
        head = format!("{head} (was {was})");
    }
    let mut job = LayoutJob::default();
    let mut append = |text: String, color: Color32| {
        RichText::new(text).color(color).append_to(
            &mut job,
            ui.style(),
            FontSelection::Default,
            Align::Center,
        );
    };
    append(head, palette.text);
    if let Some(folder) = folder {
        append(format!("  {folder}/"), palette.text_muted);
    }
    job
}

/// `(folder, name)` of a path git printed. git separates with `/` on every system.
fn split_path(path: &str) -> (Option<&str>, &str) {
    match path.rsplit_once('/') {
        Some((folder, name)) => (Some(folder), name),
        None => (None, path),
    }
}

fn file_counts(ui: &mut Ui, file: &CommitFile, palette: &Palette) {
    if file.is_binary() {
        ui.label(RichText::new("binary").small().color(palette.text_muted));
        return;
    }
    if let Some(deletions) = file.deletions.filter(|count| *count > 0) {
        ui.label(
            RichText::new(format!("-{deletions}"))
                .small()
                .color(palette.diff_removed),
        );
    }
    if let Some(insertions) = file.insertions.filter(|count| *count > 0) {
        ui.label(
            RichText::new(format!("+{insertions}"))
                .small()
                .color(palette.diff_added),
        );
    }
}

fn diff_pane(
    ui: &mut Ui,
    changes: &Changes,
    diffs: &mut DiffCache,
    palette: &Palette,
    height: f32,
) {
    ui.vertical(|ui| {
        ui.set_height(height);
        ui.set_width(ui.available_width());
        let Some(file) = changes.selected_file() else {
            ui.label(RichText::new("No files.").color(palette.text_muted));
            return;
        };
        let heading = match &file.previous {
            // Same words as the file list. The bundled fonts have no arrow.
            Some(old) => format!("{} (was {old})", file.path),
            None => file.path.clone(),
        };
        let path = file.diff_path();
        let change = diffs.cached_mut(&(changes.oid.clone(), path.to_owned()));
        diff_view::pane(ui, &heading, path, change, palette);
    });
}

#[cfg(test)]
mod tests {
    use cthulhu_git::git::{DiffKind, DiffLine, FileDiff};
    use egui_kittest::kittest::Queryable;

    use super::*;
    use crate::ui::hover::State;

    /// 520×400 is the app's minimum window. The name comes before the folder,
    /// so a deep path cut at its end still says which file it is.
    #[test]
    fn the_modal_fits_the_window_and_lists_each_file_by_name() {
        let file = |path: &str, previous: Option<&str>| CommitFile {
            path: path.to_owned(),
            previous: previous.map(str::to_owned),
            insertions: Some(1),
            deletions: Some(1),
        };
        let counted = |path: &str, insertions, deletions| CommitFile {
            insertions: Some(insertions),
            deletions: Some(deletions),
            ..file(path, None)
        };
        // (file, its row)
        let rows = [
            (
                file("src/main/java/com/acme/billing/InvoiceService.java", None),
                "InvoiceService.java  src/main/java/com/acme/billing/",
            ),
            (
                file("guide/setup.md", Some("docs/install.md")),
                "setup.md (was docs/install.md)  guide/",
            ),
            (
                file("docs/new.md", Some("docs/old.md")),
                "new.md (was old.md)  docs/",
            ),
            (file("README.md", Some("README")), "README.md (was README)"),
            // A zero count is not shown.
            (counted("added.txt", 3, 0), "added.txt"),
            (counted("removed.txt", 0, 2), "removed.txt"),
        ];
        let oid = "c".repeat(40);
        let lines = (1..=200)
            .map(|number| DiffLine {
                kind: DiffKind::Added,
                old: None,
                new: Some(number),
                text: format!("line {number}"),
            })
            .collect();
        let diff = FileDiff {
            notice: None,
            columns: 8,
            lines,
        };
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        for size in [Vec2::new(520.0, 400.0), Vec2::new(1280.0, 800.0)] {
            let mut changes =
                Changes::new(oid.clone(), rows.iter().map(|row| row.0.clone()).collect());
            let mut diffs = DiffCache::default();
            let key = (oid.clone(), rows[0].0.path.clone());
            diffs.insert(key, State::Ready(Box::new(DiffView::Patch(diff.clone()))));
            let mut harness = egui_kittest::Harness::builder()
                .with_size(size)
                .build_ui(|ui| {
                    let _ = show(
                        ui.ctx(),
                        &mut changes,
                        &mut diffs,
                        Path::new("/no/such/cthulhu-repo"),
                        &palette,
                    );
                });
            let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let title = format!("Changes · {}", git::short_oid(&oid));
            for label in [title.as_str(), "line 1"]
                .into_iter()
                .chain(rows.iter().map(|row| row.1))
            {
                let rect = harness.get_by_label(label).rect();
                assert!(
                    window.contains_rect(rect),
                    "{size:?}: {label:?} at {rect:?} is outside the window"
                );
            }
            assert!(
                harness.query_by_label("line 200").is_none(),
                "{size:?}: the diff grew to its last line instead of scrolling"
            );
            for (count, shown) in [("+3", true), ("-2", true), ("+0", false), ("-0", false)] {
                assert_eq!(
                    harness.query_by_label(count).is_some(),
                    shown,
                    "{size:?}: {count}"
                );
            }
            harness.get_by_label(rows[1].1).click();
            harness.run();
            harness.get_by_label("guide/setup.md (was docs/install.md)");
        }
    }

    /// A commit can change thousands of files. Each one keeps its button and
    /// its place in the list, but only the rows in view lay out their text.
    #[test]
    fn a_long_file_list_lays_out_only_the_rows_in_view() {
        const FILES: u64 = 300;
        let files = (1..=FILES)
            .map(|number| CommitFile {
                path: format!("notes/{number}.txt"),
                previous: None,
                insertions: Some(number),
                deletions: Some(0),
            })
            .collect();
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        let mut changes = Changes::new("c".repeat(40), files);
        let harness = egui_kittest::Harness::builder()
            .with_size(Vec2::new(520.0, 400.0))
            .build_ui(|ui| file_list(ui, &mut changes, &palette, 300.0));
        let rows: Vec<_> = harness
            .query_all_by_role(egui::Role::Button)
            .map(|node| node.rect())
            .collect();
        assert_eq!(rows.len(), FILES as usize);
        assert!(
            rows.iter()
                .all(|row| (row.height() - rows[0].height()).abs() < 0.5),
            "a row changes height as it scrolls into view"
        );
        harness.get_by_label(&format!("{FILES}.txt  notes/"));
        let counts = harness.query_all_by_label_contains("+").count();
        assert!((1..40).contains(&counts), "{counts} rows laid out");
    }

    /// Choosing another file shows it from its first line, however far the
    /// one before it was scrolled.
    #[test]
    fn a_file_opens_at_its_first_line() {
        let oid = "c".repeat(40);
        let mut diffs = DiffCache::default();
        let mut files = Vec::new();
        for path in ["a.txt", "b.txt"] {
            let lines = (1..=200)
                .map(|number| DiffLine {
                    kind: DiffKind::Added,
                    old: None,
                    new: Some(number),
                    text: format!("{path} line {number}"),
                })
                .collect();
            let diff = FileDiff {
                notice: None,
                columns: 14,
                lines,
            };
            diffs.insert(
                (oid.clone(), path.to_owned()),
                State::Ready(Box::new(DiffView::Patch(diff))),
            );
            files.push(CommitFile {
                path: path.to_owned(),
                previous: None,
                insertions: Some(200),
                deletions: Some(0),
            });
        }
        let mut changes = Changes::new(oid, files);
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        let mut harness = egui_kittest::Harness::builder()
            .with_size(Vec2::new(900.0, 400.0))
            .build_ui(|ui| {
                let root = Path::new("/no/such/cthulhu-repo");
                let _ = show(ui.ctx(), &mut changes, &mut diffs, root, &palette);
            });
        let line = harness.get_by_label("a.txt line 1").rect().left_center();
        harness.hover_at(line);
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            source: egui::MouseWheelSource::Unknown,
            delta: Vec2::new(0.0, -1_000.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::default(),
        });
        // The scroll is smoothed over a few frames.
        harness.run_steps(20);
        assert!(
            harness.query_by_label("a.txt line 1").is_none(),
            "the wheel did not scroll the first file"
        );
        harness.get_by_label("b.txt").click();
        harness.run();
        assert!(
            harness.query_by_label("b.txt line 1").is_some(),
            "the second file opens where the first one was left"
        );
    }
}
