//! The modal that lists a commit's files and paints one unified diff.
//!
//! The file list comes from the hover read. The patch is a separate `git show
//! -p` of the file that was clicked, so a large commit does not pull every
//! diff up front. egui draws only the visible lines.

use super::task::{Stopped, Task};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use cthulhu_git::git::{self, CommitFile, DiffKind, DiffLine, FileDiff, Git};
use eframe::egui::{
    self, Align, Color32, CursorIcon, FontId, FontSelection, Frame, Label, Layout, Margin,
    RichText, ScrollArea, Sense, Stroke, TextStyle, Ui, Vec2,
    text::{LayoutJob, TextFormat},
};

use super::hover::RETRY_FAILED;
use super::theme::Palette;
use super::widgets;

const LIST_WIDTH: f32 = 280.0;
const MODAL_BACKDROP_ALPHA: u8 = 160;
/// Patches kept after the modal closes, so returning to a file does not ask git again.
const MAX_ENTRIES: usize = 256;

enum State {
    Loading,
    Ready(Box<FileDiff>),
    /// The message, and when the read failed: it is asked again after
    /// [`RETRY_FAILED`], or after a sync that worked.
    Failed(String, Instant),
}

enum CachedPatch<'a> {
    Pending,
    Ready(&'a FileDiff),
    Failed(&'a str),
}

struct Inflight {
    oid: String,
    path: String,
    task: Task<Result<FileDiff, String>>,
}

/// Patches already read, and the one `git show -p` in flight.
#[derive(Default)]
pub struct DiffCache {
    entries: HashMap<(String, String), State>,
    order: Vec<(String, String)>,
    inflight: Option<Inflight>,
    /// Asked for while another read was running. Only the newest is kept.
    /// The third field is the pre-image path of a rename.
    wanted: Option<(String, String, Option<String>)>,
}

impl DiffCache {
    pub fn poll(&mut self, ctx: &egui::Context, root: &Path) {
        if let Some(inflight) = &self.inflight {
            let result = match inflight.task.poll() {
                Some(Ok(result)) => Some(result),
                Some(Err(Stopped)) => Some(Err("The diff stopped unexpectedly.".to_owned())),
                None => None,
            };
            if let Some(result) = result {
                let state = match result {
                    Ok(diff) => State::Ready(Box::new(diff)),
                    Err(message) => State::Failed(message, Instant::now()),
                };
                let key = (inflight.oid.clone(), inflight.path.clone());
                self.inflight = None;
                self.insert(key, state);
            }
        }
        if self.inflight.is_none()
            && let Some((oid, path, previous)) = self.wanted.take()
        {
            self.start(ctx, root, oid, path, previous);
        }
    }

    fn insert(&mut self, key: (String, String), state: State) {
        if !self.entries.contains_key(&key) {
            self.order.push(key.clone());
        }
        self.entries.insert(key, state);
        while self.order.len() > MAX_ENTRIES {
            let old = self.order.remove(0);
            self.entries.remove(&old);
        }
    }

    /// Starts a read unless this file is already stored or in flight.
    ///
    /// Asking again moves the key to the recent end. The diff pane asks for
    /// the file on screen every frame, so that patch is not the one dropped.
    pub fn request(&mut self, oid: &str, path: &str, previous: Option<&str>) {
        let key = (oid.to_owned(), path.to_owned());
        if self.entries.get(&key).is_some_and(
            |state| !matches!(state, State::Failed(_, at) if at.elapsed() >= RETRY_FAILED),
        ) {
            self.touch(&key);
            return;
        }
        let busy = self
            .inflight
            .as_ref()
            .is_some_and(|inflight| inflight.oid == oid && inflight.path == path);
        if busy {
            return;
        }
        self.wanted = Some((oid.to_owned(), path.to_owned(), previous.map(str::to_owned)));
    }

    /// Drops every failed read, the same as the hover cache does.
    pub fn forget_failures(&mut self) {
        self.entries
            .retain(|_, state| !matches!(state, State::Failed(..)));
        self.order.retain(|key| self.entries.contains_key(key));
    }

    fn touch(&mut self, key: &(String, String)) {
        if let Some(index) = self.order.iter().position(|stored| stored == key) {
            let stored = self.order.remove(index);
            self.order.push(stored);
        }
    }

    fn start(
        &mut self,
        ctx: &egui::Context,
        root: &Path,
        oid: String,
        path: String,
        previous: Option<String>,
    ) {
        let root: PathBuf = root.to_path_buf();
        let worker_oid = oid.clone();
        let worker_path = path.clone();
        let task = Task::spawn(ctx, move || {
            Git::discover()
                .and_then(|git| {
                    git::file_diff(&git, &root, &worker_oid, &worker_path, previous.as_deref())
                })
                .map_err(|error| error.to_string())
        });
        // Same as the hover cache: the order is recorded when the entry is
        // created. A finished read finds the key present and would not queue it.
        self.insert((oid.clone(), path.clone()), State::Loading);
        self.inflight = Some(Inflight { oid, path, task });
    }

    fn cached(&self, oid: &str, path: &str) -> Option<CachedPatch<'_>> {
        self.entries
            .get(&(oid.to_owned(), path.to_owned()))
            .map(|state| match state {
                State::Loading => CachedPatch::Pending,
                State::Ready(diff) => CachedPatch::Ready(diff),
                State::Failed(message, _) => CachedPatch::Failed(message),
            })
    }

    /// Stores a finished patch so a test can draw the diff without `git show`.
    #[cfg(test)]
    pub(super) fn store_ready(&mut self, oid: &str, path: &str, diff: FileDiff) {
        self.insert(
            (oid.to_owned(), path.to_owned()),
            State::Ready(Box::new(diff)),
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

    fn select(&mut self, index: usize) {
        if index < self.files.len() {
            self.selected = index;
        }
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
    if let Some(path) = changes
        .selected_file()
        .map(|file| file.diff_path().to_owned())
    {
        let previous = changes
            .selected_file()
            .and_then(|file| file.previous.clone());
        diffs.request(&changes.oid, &path, previous.as_deref());
    }
    diffs.poll(ctx, root);

    // egui moves a modal that is larger than the window but never shrinks it,
    // so the floors stay below the app's 520×400 minimum window.
    let available = ctx.content_rect();
    let width = (available.width() - 80.0).clamp(280.0, 1200.0);
    let height = (available.height() - 80.0).clamp(200.0, 800.0);
    let response = egui::Modal::new(egui::Id::unique(("commit-changes", changes.oid.as_str())))
        .frame(Frame::NONE)
        .backdrop_color(Color32::from_black_alpha(MODAL_BACKDROP_ALPHA))
        .show(ctx, |ui| {
            Frame::popup(ui.style())
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(widgets::CORNER_RADIUS)
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.set_min_size(Vec2::new(width, height));
                    ui.set_max_size(Vec2::new(width, height));
                    ui.spacing_mut().item_spacing.y = 8.0;
                    let title = format!("Changes · {}", git::short_oid(&changes.oid));
                    ui.label(RichText::new(title).strong().size(18.0).color(palette.text));
                    let body = ui.available_height();
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        file_list(ui, changes, palette, body);
                        diff_pane(ui, changes, diffs, palette, body);
                    });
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
                    if file_row(ui, palette, file, index == changes.selected).clicked() {
                        clicked = Some(index);
                    }
                }
                if let Some(index) = clicked {
                    changes.select(index);
                }
                widgets::reveal_focus(ui);
            });
    });
}

fn file_row(ui: &mut Ui, palette: &Palette, file: &CommitFile, selected: bool) -> egui::Response {
    let response = ui
        .scope_builder(
            egui::UiBuilder::new()
                .id_salt(&file.path)
                .sense(Sense::click()),
            |ui| {
                let hovered = ui.response().hovered();
                let fill = if selected {
                    palette.surface_active
                } else if hovered {
                    palette.surface_hover
                } else {
                    Color32::TRANSPARENT
                };
                Frame::new()
                    .fill(fill)
                    .corner_radius(widgets::CORNER_RADIUS)
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let counts = 88.0;
                            let path_width = (ui.available_width() - counts).max(0.0);
                            ui.scope(|ui| {
                                ui.set_max_width(path_width);
                                ui.add(
                                    Label::new(row_text(ui, file, palette))
                                        .truncate()
                                        .selectable(false),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                file_counts(ui, file, palette);
                            });
                        });
                    });
            },
        )
        .response;
    if response.hovered() {
        response.clone().on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// The file name first, then its folder. The row is cut at its end, and with
/// the whole path first every row of a deep tree read the same `src/main/…`.
/// A rename names where the file was: its old name when only the name
/// changed, its old path when it moved.
fn row_text(ui: &Ui, file: &CommitFile, palette: &Palette) -> LayoutJob {
    let (folder, name) = split_path(&file.path);
    let mut head = name.to_owned();
    if let Some(old) = &file.previous {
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

fn diff_pane(ui: &mut Ui, changes: &Changes, diffs: &DiffCache, palette: &Palette, height: f32) {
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
        ui.add(
            Label::new(RichText::new(heading).strong().color(palette.text))
                .truncate()
                .selectable(false),
        );
        ui.add_space(6.0);
        match diffs.cached(&changes.oid, file.diff_path()) {
            Some(CachedPatch::Ready(diff)) => paint_diff(ui, diff, palette),
            Some(CachedPatch::Failed(message)) => {
                ui.label(RichText::new(message).color(palette.error));
            }
            Some(CachedPatch::Pending) | None => {
                ui.label(RichText::new("Loading…").color(palette.text_muted));
            }
        }
    });
}

fn paint_diff(ui: &mut Ui, diff: &FileDiff, palette: &Palette) {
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
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(width, row_height), Sense::hover());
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
                // The painted galley is not a widget, so the line text is also a
                // label. Tests, and a pointer, can find the words.
                let _ = ui.put(
                    rect,
                    Label::new(
                        RichText::new(&line.text)
                            .monospace()
                            .color(Color32::TRANSPARENT),
                    )
                    .selectable(false),
                );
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
    use std::thread;
    use std::time::{Duration, Instant};

    use egui_kittest::kittest::Queryable;

    use super::*;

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
            egui_kittest::Harness::builder().build_ui(|ui| paint_diff(ui, &diff, &palette));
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

    /// Same hole as the hover cache: a loading patch was stored without an
    /// order entry, so the cap never dropped a finished read.
    /// Same rows as the hover cache's.
    #[test]
    fn a_failed_patch_is_asked_again_after_a_good_sync_or_a_while() {
        let now = Instant::now();
        let long_ago = now
            .checked_sub(RETRY_FAILED + Duration::from_secs(1))
            .expect("the clock is past the retry delay");
        let failed = |at| State::Failed(String::new(), at);
        // (stored state, a good sync first, asked again)
        let cases = [
            (failed(now), false, false),
            (failed(long_ago), false, true),
            (failed(now), true, true),
            (State::Loading, true, false),
        ];
        for (index, (state, synced, asked)) in cases.into_iter().enumerate() {
            let mut cache = DiffCache::default();
            let key = ("a".repeat(40), "README.md".to_owned());
            cache.insert(key.clone(), state);
            if synced {
                cache.forget_failures();
            }
            cache.request(&key.0, &key.1, None);
            assert_eq!(cache.wanted.is_some(), asked, "case {index}");
            assert_eq!(cache.order.len(), cache.entries.len(), "case {index}");
        }
    }

    /// 520×400 is the app's minimum window. A 560-point floor on the modal
    /// spilled it past both sides there. A deep path cut at its end left only
    /// `src/main/java/…` on every row.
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
            diffs.store_ready(&oid, &rows[0].0.path, diff.clone());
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

    #[test]
    fn the_cache_forgets_the_patch_asked_for_longest_ago() {
        let ctx = egui::Context::default();
        let root = Path::new("/no/such/cthulhu-repo");
        let mut cache = DiffCache::default();
        let oid = |index: usize| format!("{index:040x}");
        let key = |index: usize| (oid(index), "README.md".to_owned());
        for index in 0..=MAX_ENTRIES {
            cache.request(&oid(index), "README.md", None);
            let deadline = Instant::now() + Duration::from_secs(5);
            while cache.inflight.is_some() || cache.wanted.is_some() {
                assert!(Instant::now() < deadline, "{} never finished", oid(index));
                cache.poll(&ctx, root);
                thread::sleep(Duration::from_millis(1));
            }
            cache.request(&oid(0), "README.md", None);
        }
        assert_eq!(cache.entries.len(), MAX_ENTRIES);
        assert!(
            cache.entries.contains_key(&key(0)),
            "the patch on screen was dropped"
        );
        assert!(
            !cache.entries.contains_key(&key(1)),
            "the oldest read is still kept"
        );
    }
}
