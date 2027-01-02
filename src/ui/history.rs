//! The commit history table: Branch, Graph, Commit Hash, Commit Message and
//! Author, in that order.
//!
//! One [`ColumnLayout`] per frame places the header and every row, so each
//! title starts exactly where its column's content starts. The columns are
//! independent: each keeps its own share of the panel and its own minimum,
//! and resizing one never changes another. A column left at its default share
//! gives up some of it so that the defaults fit the panel. When they add up to
//! more than the panel, the table scrolls sideways.

use std::sync::Arc;
use std::time::{Duration, Instant};

use cthulhu_git::git::{GraphBranch, GraphRow, MAX_TIPS, PathCommit, PathRow, Person, branch_path};
use cthulhu_git::github::{GitHubRemote, RepoContext};
use cthulhu_git::settings::HistoryColumns;
use eframe::egui::emath::easing;
use eframe::egui::epaint::CubicBezierShape;
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    self, Align, Color32, CursorIcon, FontId, Galley, Id, Label, Layout, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo,
};

use super::avatars::{self, AvatarService};
use super::branch_glow::{self, Glow, GlowRow};
use super::hover::{self, CardContext, HoverCache, PushedCache};
use super::icons::{self, Icon};
use super::theme::{Palette, with_alpha};
use super::widgets;
use super::{ListedBranch, OpenedRepo};

/// Commit text, hashes and branch labels: the table is read more than the rest
/// of the window, so it is larger.
const TEXT_SIZE: f32 = 17.0;
/// Space between a column's edge and its content. Titles use the same, so
/// each title starts where its content does.
pub(super) const CELL_PAD: f32 = 8.0;
const HEADER_HEIGHT: f32 = 30.0;
const ROW_PAD: f32 = 18.0;
const ROW_MIN: f32 = 40.0;
pub(super) const LANE_MIN: f32 = 14.0;
pub(super) const LANE_MAX: f32 = 28.0;
const LANE_STROKE: f32 = 3.0;
const DOT_RADIUS: f32 = 6.5;
const CONNECTOR_STROKE: f32 = 1.5;
/// Side of the icon in a branch or tag chip, here and in the commit's details.
pub(super) const CHIP_ICON: f32 = 16.0;
const CHIP_PAD: f32 = 5.0;
/// Extra fill on the branch tag while its line is lit.
const CHIP_LIT_BOOST: u8 = 40;
/// How far the other branches fade into the row while one is lit, and the
/// seconds they take.
const DIM: f32 = 0.35;
const DIM_SECONDS: f64 = 0.3;
/// From the start of a frame of the light to the start of the next. The window
/// draws in step with the monitor, so this is every refresh at 60 Hz, with
/// some to spare for the work of the frame, and about every other at 144 Hz.
pub(super) const GLOW_FRAME: Duration = Duration::from_millis(12);
const AVATAR: f32 = 26.0;
/// How far each stacked avatar sits from the previous one.
const AVATAR_STEP: f32 = AVATAR * 0.62;
const MAX_STACKED: usize = 3;
const DIVIDER_GRAB: f32 = 8.0;
const BRANCH_MIN: f32 = 160.0;
const MESSAGE_MIN: f32 = 280.0;
const AUTHOR_MIN: f32 = 180.0;
/// How far those three give way in a panel too narrow for them, before the
/// table scrolls: a short branch name, the title of the message column, and an
/// avatar with a few letters still fit.
const BRANCH_TIGHT: f32 = 110.0;
const MESSAGE_TIGHT: f32 = 180.0;
const AUTHOR_TIGHT: f32 = 130.0;
/// The graph keeps room for its title while the other columns can give way.
const GRAPH_TITLE: f32 = 60.0;
/// Twelve hex digits ([`cthulhu_git::git::SHORT_OID_LEN`]) set the hash column's minimum.
const HASH_SAMPLE: &str = "0123456789ab";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Column {
    Branch,
    Graph,
    Hash,
    Message,
    Author,
}

impl Column {
    pub(super) const ALL: [Self; 5] = [
        Self::Branch,
        Self::Graph,
        Self::Hash,
        Self::Message,
        Self::Author,
    ];

    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Branch => "Branch",
            Self::Graph => "Graph",
            Self::Hash => "Commit Hash",
            Self::Message => "Commit Message",
            Self::Author => "Author",
        }
    }

    fn index(self) -> usize {
        self as usize
    }

    fn per_mille(self, columns: &HistoryColumns) -> u16 {
        match self {
            Self::Branch => columns.branch,
            Self::Graph => columns.graph,
            Self::Hash => columns.hash,
            Self::Message => columns.message,
            Self::Author => columns.author,
        }
    }

    fn set(self, columns: &mut HistoryColumns, value: u16) {
        let field = match self {
            Self::Branch => &mut columns.branch,
            Self::Graph => &mut columns.graph,
            Self::Hash => &mut columns.hash,
            Self::Message => &mut columns.message,
            Self::Author => &mut columns.author,
        };
        *field = value;
    }
}

/// Where each column sits, from the left edge of the table's content.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ColumnLayout {
    pub left: [f32; 5],
    pub width: [f32; 5],
    /// The columns' sum, or the panel when that is wider, so a row's
    /// highlight still reaches the right edge.
    pub content_width: f32,
    pub lane_width: f32,
}

impl ColumnLayout {
    fn cell(&self, row: Rect, column: Column) -> Rect {
        let index = column.index();
        Rect::from_min_size(
            Pos2::new(row.left() + self.left[index], row.top()),
            Vec2::new(self.width[index], row.height()),
        )
    }
}

/// Each column's minimum, from its own content only.
pub(super) fn column_mins(hash_text_width: f32, lanes: usize) -> [f32; 5] {
    [
        BRANCH_MIN,
        lanes as f32 * LANE_MIN + 2.0 * CELL_PAD,
        hash_text_width + 2.0 * CELL_PAD,
        MESSAGE_MIN,
        AUTHOR_MIN,
    ]
}

fn share_of(panel: f32, per_mille: u16) -> f32 {
    panel * f32::from(per_mille) / 1000.0
}

/// Takes from each width a part of what it has above its floor, the same part
/// for all, until they add up to `panel` or none has any left.
fn squeeze(width: &mut [f32; 5], floor: [f32; 5], panel: f32) {
    let excess = width.iter().sum::<f32>() - panel;
    let spare: [f32; 5] = std::array::from_fn(|index| (width[index] - floor[index]).max(0.0));
    let all_spare: f32 = spare.iter().sum();
    if excess <= 0.0 || all_spare <= 0.0 {
        return;
    }
    let part = (excess / all_spare).min(1.0);
    for (width, spare) in width.iter_mut().zip(spare) {
        *width -= spare * part;
    }
}

/// The widths of the default columns in `panel`, and each column's minimum
/// there.
///
/// A column held at its minimum takes more than its share, which would push
/// the last one out of the panel. So the defaults give way: first down to
/// `mins`, then further. Both depend on `panel` and `mins` alone, so that
/// resizing one column still moves no other.
fn fitted(panel: f32, mins: [f32; 5]) -> ([f32; 5], [f32; 5]) {
    let mut width = Column::ALL
        .map(|column| share_of(panel, default_per_mille(column)).max(mins[column.index()]));
    let mut tight = mins;
    tight[Column::Branch.index()] = BRANCH_TIGHT;
    tight[Column::Message.index()] = MESSAGE_TIGHT;
    tight[Column::Author.index()] = AUTHOR_TIGHT;
    let titled = |mut floor: [f32; 5]| {
        let graph = &mut floor[Column::Graph.index()];
        *graph = graph.max(GRAPH_TITLE);
        floor
    };
    squeeze(&mut width, titled(mins), panel);
    squeeze(&mut width, titled(tight), panel);
    squeeze(&mut width, tight, panel);
    let floor = std::array::from_fn(|index| mins[index].min(width[index]));
    (width, floor)
}

/// A column is its share of `panel`, or its minimum when that is larger. One
/// at its default share has the width that lets the defaults fit. Nothing is
/// moved between columns.
pub(super) fn layout_columns(
    panel: f32,
    columns: &HistoryColumns,
    mins: [f32; 5],
    lanes: usize,
) -> ColumnLayout {
    let (defaults, floor) = fitted(panel, mins);
    let mut left = [0.0; 5];
    let mut width = [0.0; 5];
    let mut x = 0.0;
    for column in Column::ALL {
        let index = column.index();
        let stored = column.per_mille(columns);
        left[index] = x;
        width[index] = if stored == default_per_mille(column) {
            defaults[index]
        } else {
            share_of(panel, stored).max(floor[index])
        };
        x += width[index];
    }
    let graph = width[Column::Graph.index()];
    let lane_width = ((graph - 2.0 * CELL_PAD) / lanes as f32).clamp(LANE_MIN, LANE_MAX);
    ColumnLayout {
        left,
        width,
        // Rounding alone does not make the table scroll.
        content_width: if x > panel + 0.5 { x } else { panel },
        lane_width,
    }
}

/// The stored share for a column dragged to `width` points.
pub(super) fn per_mille_for(width: f32, panel: f32) -> u16 {
    if panel <= 0.0 || !width.is_finite() {
        return *HistoryColumns::RANGE.start();
    }
    let range = HistoryColumns::RANGE;
    (width / panel * 1000.0)
        .round()
        .clamp(f32::from(*range.start()), f32::from(*range.end())) as u16
}

fn default_per_mille(column: Column) -> u16 {
    column.per_mille(&HistoryColumns::default())
}

/// What [`show`] asks the repository screen to keep after this frame.
pub struct HistoryOutput {
    /// New column widths when a divider was released or double-clicked.
    pub columns: Option<HistoryColumns>,
    /// A different commit was chosen. A closed detail sidebar should open.
    /// Clicking the commit that is already chosen does not set this.
    pub reveal_detail: bool,
}

/// Draws the history.
///
/// With no rows, a muted line says why: "Opening history…" while `loading`,
/// "The history could not be read." after its log failed, "No branches
/// selected." when no branch with commits is checked and HEAD is not
/// detached, and "No commits yet." otherwise.
pub fn show(
    ui: &mut Ui,
    repo: &mut OpenedRepo,
    palette: &Palette,
    saved: HistoryColumns,
    avatars: &mut AvatarService,
    loading: bool,
) -> HistoryOutput {
    let started = Instant::now();
    // While this view's log is still running, or after it failed, an empty
    // table is not "no commits". The banner says why; a later sync may clear
    // it, and this line stays until a load succeeds.
    let empty = if loading {
        "Opening history…"
    } else if repo.history_failure.is_some() {
        "The history could not be read."
    } else {
        empty_history(&repo.branches, repo.detached_oid.is_some())
    };
    repo.hover.poll(ui.ctx(), &repo.info.root);
    repo.pushed.poll(ui.ctx(), &repo.info.root, &repo.github);
    let OpenedRepo {
        graph,
        hover,
        pushed,
        github,
        view_id,
        ..
    } = repo;
    let rows = &graph.rows;
    let count = if graph.truncated {
        format!("{}+", rows.len())
    } else {
        rows.len().to_string()
    };
    ui.add(
        Label::new(
            RichText::new(format!("Commit history ({count})"))
                .strong()
                .color(palette.text),
        )
        .truncate(),
    );
    ui.add_space(6.0);
    retain_choice(ui, selected_commit_id(*view_id), rows, loading);
    retain_choice(ui, lit_commit_id(*view_id), rows, loading);
    if rows.is_empty() {
        // The column between the sidebars can be narrower than these sentences.
        // Wrap inside it; truncating would drop the line the loading state shows.
        hover::fitting_label(ui, RichText::new(empty).color(palette.text_muted));
        return HistoryOutput {
            columns: None,
            reveal_detail: false,
        };
    }
    let selected = selected_commit(ui.ctx(), *view_id);
    if graph.truncated {
        ui.label(
            RichText::new(format!("Showing the latest {} commits.", rows.len()))
                .color(palette.text_muted),
        );
        ui.add_space(4.0);
    }
    if graph.tips_left_out > 0 {
        let left_out = match graph.tips_left_out {
            1 => "checked branch".to_owned(),
            count => format!("{count} checked branches"),
        };
        ui.label(
            RichText::new(format!(
                "The history follows {MAX_TIPS} branch tips; uncheck some to follow the other {left_out}."
            ))
            .color(palette.text_muted),
        );
        ui.add_space(4.0);
    }

    let live_id = view_id.with("history-columns-live");
    let origin_id = view_id.with("history-origin-x");
    let mut live: HistoryColumns = ui
        .ctx()
        .data(|data| data.get_temp(live_id))
        .unwrap_or(saved);
    let text_font = FontId::proportional(TEXT_SIZE);
    let mono_font = FontId::monospace(TEXT_SIZE);
    let hash_width = ui
        .painter()
        .layout_no_wrap(
            HASH_SAMPLE.to_owned(),
            mono_font.clone(),
            Color32::PLACEHOLDER,
        )
        .size()
        .x;
    let panel = ui.available_width();
    let mins = column_mins(hash_width, graph.columns);
    let mut layout = layout_columns(panel, &live, mins, graph.columns);
    let (_, floor) = fitted(panel, mins);
    // The dividers are read before the layout is used, so a drag follows the
    // pointer this frame and the sample at release is kept.
    let previous_origin: Option<f32> = ui.ctx().data(|data| data.get_temp(origin_id));
    let mut dragging = false;
    let mut done = None;
    if let Some(origin) = previous_origin {
        for column in Column::ALL {
            let index = column.index();
            let Some(response) = ui.ctx().read_response(divider_id(*view_id, index)) else {
                continue;
            };
            if response.double_clicked() {
                column.set(&mut live, default_per_mille(column));
                done = Some(live);
            } else if (response.dragged() || response.drag_stopped())
                && let Some(pointer) = response.interact_pointer_pos()
            {
                let wanted = (pointer.x - (origin + layout.left[index])).max(floor[index]);
                let share = share_for(wanted, floor[index], panel);
                column.set(&mut live, off_default(column, share, panel, mins));
                if response.drag_stopped() {
                    done = Some(live);
                } else {
                    dragging = true;
                }
            }
        }
        layout = layout_columns(panel, &live, mins, graph.columns);
    }
    let line = ui.fonts_mut(|fonts| {
        fonts
            .row_height(&mono_font)
            .max(fonts.row_height(&text_font))
    });
    let row_height = (line + ROW_PAD).max(ROW_MIN);
    let context = github.first().map(|remote| RepoContext {
        repo: remote.repo.clone(),
        head: rows[0].oid.clone(),
    });
    let lit = lit_branch(ui, *view_id, rows);
    // Set while the visible rows are drawn. A lit branch that is scrolled
    // out of the window does not keep the light moving.
    let mut lane_seen = false;

    let reveal_detail = ui
        .scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (header_rect, _) =
                ui.allocate_exact_size(Vec2::new(panel, HEADER_HEIGHT), Sense::hover());
            let mut cells = RowContext {
                palette,
                avatars,
                hover,
                pushed,
                remotes: github,
                repo: context.as_ref(),
                text_font,
                mono_font,
                view_id: *view_id,
                lit: lit.as_ref(),
                selected,
                reveal_detail: false,
                focused: None,
            };
            // Where the rows were placed this frame. The scroll area's returned
            // offset already includes this frame's wheel and scrollbar input,
            // which the rows only follow next frame.
            let mut origin_x = header_rect.left();
            ScrollArea::both()
                .id_salt(view_id.with("history"))
                .auto_shrink([false, false])
                .show_rows(ui, row_height, rows.len(), |ui, range| {
                    origin_x = ui.max_rect().left();
                    ui.set_min_width(layout.content_width);
                    let start = range.start;
                    let top = ui.max_rect().top();
                    for (offset, row) in rows[range.clone()].iter().enumerate() {
                        history_row(ui, row, &layout, row_height, start + offset, &mut cells);
                    }
                    if let Some(lit) = &lit {
                        lane_seen = lit.path[range.clone()].iter().any(PathRow::is_lit);
                        let first = Rect::from_min_size(
                            Pos2::new(origin_x, top),
                            Vec2::new(layout.content_width, row_height),
                        );
                        if lane_seen {
                            paint_glow(ui, rows, range, lit, &layout, first, palette);
                        }
                    }
                    if let Some(cell) = cells.focused.take() {
                        walk_rows(ui, rows, start, row_height, &cell, &mut cells);
                    }
                });
            ui.ctx()
                .data_mut(|data| data.insert_temp(origin_id, origin_x));
            header(ui, header_rect, origin_x, &layout, *view_id, palette);
            cells.reveal_detail
        })
        .inner;

    // Ask only while one of its lanes was drawn and the window has the
    // keyboard, so a lit branch scrolled away, or the app in the background,
    // does not repaint the whole UI forever. The wait counts what this frame
    // has taken: added on top, it would miss the monitor's next refresh.
    if lane_seen && ui.input(|input| input.focused) {
        ui.ctx()
            .request_repaint_after(GLOW_FRAME.saturating_sub(started.elapsed()));
    }

    let columns = if let Some(columns) = done {
        ui.ctx()
            .data_mut(|data| data.remove::<HistoryColumns>(live_id));
        Some(columns)
    } else if dragging {
        ui.ctx().data_mut(|data| data.insert_temp(live_id, live));
        ui.ctx().request_repaint();
        None
    } else {
        None
    };
    HistoryOutput {
        columns,
        reveal_detail,
    }
}

fn divider_id(view_id: Id, index: usize) -> Id {
    view_id.with(("history-divider", index))
}

/// The share to store for a column dragged to `wanted` points. A column
/// pushed against its minimum stores the smallest share: its minimum holds
/// it on screen, and it stays there when the window grows. Storing the
/// minimum's share of a narrow panel would make it grow with the window,
/// up to most of a wide one.
fn share_for(wanted: f32, min: f32, panel: f32) -> u16 {
    if wanted <= min + 0.5 {
        return *HistoryColumns::RANGE.start();
    }
    per_mille_for(wanted, panel)
}

/// `share`, or the one next to it when it is the default share of a column
/// that gave way: stored as it is, the column would jump back.
fn off_default(column: Column, share: u16, panel: f32, mins: [f32; 5]) -> u16 {
    let index = column.index();
    let whole = share_of(panel, share).max(mins[index]);
    if share == default_per_mille(column) && fitted(panel, mins).0[index] < whole {
        share + 1
    } else {
        share
    }
}

fn empty_history(branches: &[ListedBranch], detached: bool) -> &'static str {
    let selectable = branches.iter().any(|listed| listed.branch.oid.is_some());
    let selected = branches
        .iter()
        .any(|listed| listed.checked && listed.branch.oid.is_some())
        || detached;
    if selectable && !selected {
        "No branches selected."
    } else {
        "No commits yet."
    }
}

/// Titles at `column.left + CELL_PAD`, and a divider on each column's right
/// edge that resizes that column only. `origin_x` is where the rows start on
/// screen this frame, so titles move with their columns.
fn header(
    ui: &mut Ui,
    rect: Rect,
    origin_x: f32,
    layout: &ColumnLayout,
    view_id: Id,
    palette: &Palette,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, palette.surface);
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, palette.border),
    );
    for column in Column::ALL {
        let index = column.index();
        let left = origin_x + layout.left[index];
        let width = layout.width[index];
        let title = Rect::from_min_max(
            Pos2::new(left + CELL_PAD, rect.top()),
            Pos2::new(left + width - CELL_PAD, rect.bottom()),
        );
        if title.right() > rect.left() && title.left() < rect.right() {
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(title)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.set_clip_rect(title.intersect(rect));
                    ui.add(
                        Label::new(
                            RichText::new(column.title())
                                .strong()
                                .color(palette.text_muted),
                        )
                        .selectable(false)
                        .truncate(),
                    );
                },
            );
        }

        let x = left + width;
        // The last edge often sits on the panel's right side; keep its grab
        // area inside the clip so all of it can be grabbed.
        let grab_x = if (x - rect.right()).abs() <= DIVIDER_GRAB {
            x.min(rect.right() - DIVIDER_GRAB / 2.0)
        } else {
            x
        };
        let grab = Rect::from_center_size(
            Pos2::new(grab_x, rect.center().y),
            Vec2::new(DIVIDER_GRAB, rect.height()),
        );
        let id = divider_id(view_id, index);
        // Out of view, a handle is registered only while it is dragged: the
        // drag must still see its release, and Tab must not land on a handle
        // nobody can see.
        if !grab.intersects(rect) && !ui.ctx().is_being_dragged(id) {
            continue;
        }
        let response = ui
            .interact(grab, id, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::ResizeColumn);
        response.widget_info(|| {
            WidgetInfo::labeled(
                egui::Role::Unknown,
                true,
                format!("Resize {}", column.title()),
            )
        });
        let active = response.hovered() || response.dragged();
        painter.vline(
            x,
            rect.y_range().shrink(6.0),
            Stroke::new(
                if active { 2.0 } else { 1.0 },
                if active {
                    palette.accent
                } else {
                    palette.border
                },
            ),
        );
    }
}

struct RowContext<'a> {
    palette: &'a Palette,
    avatars: &'a mut AvatarService,
    hover: &'a mut HoverCache,
    pushed: &'a mut PushedCache,
    remotes: &'a [GitHubRemote],
    repo: Option<&'a RepoContext>,
    text_font: FontId,
    mono_font: FontId,
    view_id: Id,
    lit: Option<&'a LitBranch>,
    /// Commit whose row stays filled. `None` is the latest commit in the sidebar.
    selected: Option<String>,
    /// Set when this frame chooses a commit that was not already chosen.
    reveal_detail: bool,
    /// The hash or message cell that has the keyboard focus, once drawn.
    focused: Option<FocusedCell>,
}

struct FocusedCell {
    index: usize,
    sensor: &'static str,
    row: Rect,
}

const ROW_SENSORS: [&str; 2] = ["pick-hash", "pick-message"];

/// The branch that shines, from the commit it left to the one that merged it.
struct LitBranch {
    /// [`GraphRow::commit_line`] and color of the commit that was clicked.
    line: usize,
    color: usize,
    /// Row of that commit, where the light starts.
    source: usize,
    /// Seconds since the click.
    age: f64,
    /// What shines on each row of the history.
    path: Vec<PathRow>,
}

/// `cell` without its padding: where the content and the title start. No
/// column is narrower than both paddings.
fn content(cell: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(cell.left() + CELL_PAD, cell.top()),
        Pos2::new(cell.right() - CELL_PAD, cell.bottom()),
    )
}

fn history_row(
    ui: &mut Ui,
    row: &GraphRow,
    layout: &ColumnLayout,
    row_height: f32,
    row_index: usize,
    cx: &mut RowContext<'_>,
) {
    let (_, rect) = ui.allocate_space(Vec2::new(layout.content_width, row_height));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let row_id = row_id(ui, &row.oid);
    let palette = cx.palette;
    // The pointer, not a hover widget: the hash and message click sensors sit
    // on top of the row and must not take this highlight away.
    let selected = cx.selected.as_deref() == Some(row.oid.as_str());
    let hovered = ui.rect_contains_pointer(rect);
    let fill = if selected {
        palette.selection
    } else if hovered {
        palette.surface_hover
    } else {
        palette.background
    };
    if selected || hovered {
        ui.painter().rect_filled(rect, 0.0, fill);
    }

    let branch = content(layout.cell(rect, Column::Branch));
    let graph = layout.cell(rect, Column::Graph);
    let chip = branch_chip(ui, branch, row, palette, &cx.text_font);
    {
        let painter = ui.painter();
        // The connector goes under the lanes, so a vertical stroke stays
        // continuous where it crosses.
        if let Some(chip) = &chip {
            let dot_x = lane_center(
                graph,
                row.commit_lane,
                layout.lane_width,
                ui.pixels_per_point(),
            );
            if dot_x - chip.rect.right() > 0.5 {
                painter.line_segment(
                    [
                        Pos2::new(chip.rect.right(), rect.center().y),
                        Pos2::new(dot_x, rect.center().y),
                    ],
                    Stroke::new(CONNECTOR_STROKE, palette.graph_connector(chip.color)),
                );
            }
        }
        let lanes = painter.with_clip_rect(graph.intersect(ui.clip_rect()));
        paint_lanes(
            &lanes,
            graph,
            row,
            palette,
            layout.lane_width,
            fill,
            cx.lit.map(|lit| (lit, &lit.path[row_index])),
        );
    }
    if let Some(chip) = &chip {
        let lit = cx.lit.is_some_and(|lit| lit.line == row.commit_line);
        paint_branch_chip(ui, chip, palette, lit, cx.view_id);
    }
    // It takes no focus, as the author's does not: the tag of a branch lights
    // it from the keyboard, and the hash chooses the commit.
    let mut dot = ui
        .interact(graph, row_id.with("graph"), Sense::CLICK)
        .on_hover_cursor(CursorIcon::PointingHand);
    if let Some(branch) = branch_hover(row) {
        dot = dot.on_hover_text(branch);
    }
    if dot.clicked() {
        let line = cx.lit.map(|lit| lit.line);
        if line == Some(row.commit_line) && selected {
            put_out(ui, cx.view_id);
        } else if line != Some(row.commit_line) {
            light(ui, cx.view_id, &row.oid);
        }
        if remember_choice(ui, selected_commit_id(cx.view_id), &row.oid) {
            cx.reveal_detail = true;
        }
    }

    text_cell(
        ui,
        content(layout.cell(rect, Column::Hash)),
        cthulhu_git::git::short_oid(&row.oid),
        cx.mono_font.clone(),
        palette.hash,
        row_id.with("hash"),
    );
    text_cell(
        ui,
        content(layout.cell(rect, Column::Message)),
        &row.summary,
        cx.text_font.clone(),
        palette.text,
        row_id.with("message"),
    );
    author_cell(
        ui,
        content(layout.cell(rect, Column::Author)),
        row,
        fill,
        cx,
        row_id.with("author"),
    );

    // The card opens from Author only. A row is wide, and a card on every
    // column would follow the pointer across the whole commit. A click here
    // leaves the chosen commit and returns the sidebar to the latest one.
    // It takes no focus: that would be one more Tab stop on every row.
    let author = ui.interact(
        layout.cell(rect, Column::Author),
        row_id.with("card"),
        Sense::CLICK,
    );
    if author.clicked() {
        clear_selected_commit(ui, cx.view_id);
    }
    hover::show_card(
        &author,
        row,
        cx.hover,
        cx.pushed,
        cx.avatars,
        &CardContext {
            palette: cx.palette,
            remotes: cx.remotes,
            repo: cx.repo,
        },
    );

    // These sensors cover the whole column, padding included, and nothing
    // outside it, and take their name from the painted text. A later click
    // on the same commit changes nothing else. Only the hash column copies,
    // and only on a double click.
    if click_commit(
        ui,
        layout.cell(rect, Column::Hash),
        row_id.with("pick-hash"),
        row_id.with("hash"),
        &row.oid,
        cx.view_id,
        true,
    ) || click_commit(
        ui,
        layout.cell(rect, Column::Message),
        row_id.with("pick-message"),
        row_id.with("message"),
        &row.oid,
        cx.view_id,
        false,
    ) {
        cx.reveal_detail = true;
    }

    let target_id = focus_target_id(cx.view_id);
    if let Some((oid, sensor)) = ui
        .ctx()
        .data(|data| data.get_temp::<FocusTarget>(target_id))
        && oid == row.oid
    {
        ui.memory_mut(|memory| memory.request_focus(row_id.with(sensor)));
        ui.ctx()
            .data_mut(|data| data.remove::<FocusTarget>(target_id));
    }
    let focused = ui.memory(egui::Memory::focused);
    if let Some(sensor) = ROW_SENSORS
        .into_iter()
        .find(|sensor| focused == Some(row_id.with(*sensor)))
    {
        cx.focused = Some(FocusedCell {
            index: row_index,
            sensor,
            row: rect,
        });
    }
}

/// A cell that Up or Down moved to: the commit and its sensor. It takes the
/// focus when its row is drawn, on the next frame: egui drops the focus of a
/// widget missing from a frame.
type FocusTarget = (String, &'static str);

fn focus_target_id(view_id: Id) -> Id {
    view_id.with("history-focus-target")
}

/// Rings the focused row, and moves the selection and the focus with Up and
/// Down. `start` is the index of the first row drawn in `ui`.
fn walk_rows(
    ui: &mut Ui,
    rows: &[GraphRow],
    start: usize,
    row_height: f32,
    cell: &FocusedCell,
    cx: &mut RowContext<'_>,
) {
    // egui paints a focused widget with this stroke; a row sensor is not an
    // egui widget and would otherwise show nothing.
    ui.painter().rect_stroke(
        cell.row.intersect(ui.clip_rect()),
        0.0,
        ui.visuals().widgets.active.bg_stroke,
        egui::StrokeKind::Inside,
    );
    let by = ui.input_mut(|input| {
        let down = input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
        let up = input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
        down.cast_signed() - up.cast_signed()
    });
    if by == 0 {
        return;
    }
    // egui would also move the focus to whatever widget sits above or below.
    ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
    let target = cell.index.saturating_add_signed(by).min(rows.len() - 1);
    let oid = rows[target].oid.as_str();
    // The list jumps to the row: an animation would trail behind a held key.
    let top = ui.max_rect().top() + (target as f32 - start as f32) * row_height;
    ui.scroll_to_rect_animation(
        Rect::from_x_y_ranges(ui.clip_rect().x_range(), top..=top + row_height),
        None,
        egui::style::ScrollAnimation::none(),
    );
    ui.ctx().data_mut(|data| {
        data.insert_temp::<FocusTarget>(focus_target_id(cx.view_id), (oid.to_owned(), cell.sensor));
    });
    ui.ctx().request_repaint();
    if remember_choice(ui, selected_commit_id(cx.view_id), oid) {
        cx.reveal_detail = true;
    }
}

fn row_id(ui: &Ui, oid: &str) -> Id {
    ui.scope_id().with(("history-row", oid))
}

/// One line, ellipsized to `max_width`.
fn elided(ui: &Ui, text: &str, font: FontId, color: Color32, max_width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: font,
            color,
            valign: Align::Center,
            ..TextFormat::default()
        },
    );
    job.wrap = TextWrapping {
        max_width: max_width.max(0.0),
        max_rows: 1,
        // Hashes and branch names are one token, so the ellipsis may land
        // inside a word.
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}

/// Painted text with an accessibility node carrying the full text. Painted
/// instead of a `Label` so a cell does not open its own card. The card
/// belongs to the Author column.
fn text_cell(ui: &mut Ui, rect: Rect, text: &str, font: FontId, color: Color32, id: Id) {
    let galley = elided(ui, text, font, color, rect.width());
    let pos = Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0);
    let text_rect = Rect::from_min_size(pos, galley.size());
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .galley(pos, galley, color);
    ui.interact(text_rect, id, Sense::hover())
        .widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, text));
}

fn display_name(person: &Person) -> &str {
    if person.name.trim().is_empty() {
        &person.email
    } else {
        &person.name
    }
}

/// The author and co-authors: up to [`MAX_STACKED`] overlapping avatars, a
/// `+N` for the rest, then every name the column has room for.
fn author_cell(
    ui: &mut Ui,
    rect: Rect,
    row: &GraphRow,
    fill: Color32,
    cx: &mut RowContext<'_>,
    id: Id,
) {
    let people: Vec<&Person> = std::iter::once(&row.author)
        .chain(&row.co_authors)
        .collect();
    let shown = people.len().min(MAX_STACKED);
    let center_y = rect.center().y;
    let center_x = |index: usize| rect.left() + AVATAR / 2.0 + index as f32 * AVATAR_STEP;
    let textures: Vec<_> = people[..shown]
        .iter()
        .enumerate()
        .map(|(index, person)| {
            let authored = (index == 0).then_some(row.oid.as_str());
            cx.avatars.texture(ui.ctx(), person, cx.repo, authored)
        })
        .collect();
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    // The author is drawn last, on top of the co-authors.
    for index in (0..shown).rev() {
        avatars::paint_avatar(
            &painter,
            Pos2::new(center_x(index), center_y),
            AVATAR,
            people[index],
            textures[index].as_ref(),
            cx.palette,
            (shown > 1).then_some(fill),
        );
    }
    let mut text_left = center_x(shown - 1) + AVATAR / 2.0 + 6.0;
    let hidden = people.len() - shown;
    if hidden > 0 {
        // The muted color is too faint on the selection fill.
        let color = if cx.selected.as_deref() == Some(row.oid.as_str()) {
            cx.palette.text
        } else {
            cx.palette.text_muted
        };
        let more = elided(
            ui,
            &format!("+{hidden}"),
            cx.text_font.clone(),
            color,
            f32::INFINITY,
        );
        let width = more.size().x;
        painter.galley(
            Pos2::new(text_left, center_y - more.size().y / 2.0),
            more,
            color,
        );
        text_left += width + 6.0;
    }
    let names = people
        .iter()
        .map(|person| display_name(person))
        .collect::<Vec<_>>()
        .join(", ");
    let text_rect = Rect::from_min_max(Pos2::new(text_left, rect.top()), rect.max);
    if text_rect.width() > 0.0 {
        let galley = elided(
            ui,
            &names,
            cx.text_font.clone(),
            cx.palette.text,
            text_rect.width(),
        );
        painter.galley(
            Pos2::new(text_left, center_y - galley.size().y / 2.0),
            galley,
            cx.palette.text,
        );
    }
    ui.interact(rect, id, Sense::hover())
        .widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, names.as_str()));
}

/// What pointing at a commit in the graph says: its branch and, on a merge,
/// the ones it brought in. They need not exist any more, so this is the only
/// place that names them. `None` when neither is known.
fn branch_hover(row: &GraphRow) -> Option<String> {
    let merged = row.merged.join(", ");
    match &row.made_on {
        Some(branch) if merged.is_empty() => Some(branch.clone()),
        Some(branch) => Some(format!("Merged {merged} into {branch}")),
        None if merged.is_empty() => None,
        None => Some(format!("Merged {merged}")),
    }
}

/// The middle of a lane, where a stroke of it fills whole pixels. egui does
/// this only for straight lines, and the curves and the light have to meet them.
fn lane_center(graph: Rect, lane: usize, lane_width: f32, pixels_per_point: f32) -> f32 {
    let mut center = graph.left() + CELL_PAD + lane as f32 * lane_width + lane_width / 2.0;
    Stroke::new(LANE_STROKE, Color32::TRANSPARENT)
        .round_center_to_pixel(pixels_per_point, &mut center);
    center
}

/// Radius of a commit's dot. At the narrowest lanes it shrinks so neighbors do
/// not touch.
fn dot_radius(lane_width: f32) -> f32 {
    DOT_RADIUS.min(lane_width / 2.0 - 2.0)
}

/// The lines and the dot of one row. With a branch lit, `lit` has it and what
/// it has on this row, and everything else fades into `fill`.
fn paint_lanes(
    painter: &egui::Painter,
    graph: Rect,
    row: &GraphRow,
    palette: &Palette,
    lane_width: f32,
    fill: Color32,
    lit: Option<(&LitBranch, &PathRow)>,
) {
    let dim = lit.map_or(0.0, |(lit, _)| {
        DIM * easing::cubic_out((lit.age / DIM_SECONDS).clamp(0.0, 1.0) as f32)
    });
    let faded = |color: usize| palette.graph_color(color).lerp_to_gamma(fill, dim);
    let scale = painter.pixels_per_point();
    let line = |from: Option<usize>, to: Option<usize>, color: Color32| {
        let points = stroke_points(graph, from, to, row.commit_lane, lane_width, scale);
        let stroke = Stroke::new(LANE_STROKE, color);
        match points[..] {
            [start, end] => painter.line_segment([start, end], stroke),
            _ => painter.line(points, stroke),
        };
    };
    for trace in &row.traces {
        line(trace.from_lane, trace.to_lane, faded(trace.color));
    }
    let mut dot_color = faded(row.commit_color);
    if let Some((lit, path)) = lit {
        for &(from, to) in &path.strokes {
            line(from, to, palette.graph_color(lit.color));
        }
        if path.commit != PathCommit::Elsewhere {
            dot_color = palette.graph_color(row.commit_color);
        }
    }
    let dot = Pos2::new(
        lane_center(graph, row.commit_lane, lane_width, scale),
        graph.center().y,
    );
    painter.circle_filled(dot, dot_radius(lane_width), dot_color);
}

/// The points of a stroke, which `None` starts or ends at the dot of
/// `commit_lane`. It crosses the edges of the row straight down, so it meets
/// the next row's without a corner, and reaches the dot from the side.
fn stroke_points(
    graph: Rect,
    from: Option<usize>,
    to: Option<usize>,
    commit_lane: usize,
    lane_width: f32,
    pixels_per_point: f32,
) -> Vec<Pos2> {
    let x = |lane: Option<usize>| {
        let lane = lane.unwrap_or(commit_lane);
        lane_center(graph, lane, lane_width, pixels_per_point)
    };
    let middle = graph.center().y;
    let start = Pos2::new(x(from), from.map_or(middle, |_| graph.top()));
    let end = Pos2::new(x(to), to.map_or(middle, |_| graph.bottom()));
    if (start.x - end.x).abs() < 0.5 {
        return vec![start, end];
    }
    let curve = |points: [Pos2; 4]| {
        CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, Stroke::NONE)
            .flatten(Some(0.1))
    };
    // From a lane to the dot: down the lane, a quarter of a circle, and
    // straight to the dot.
    let corner = |lane: Pos2, dot: Pos2| {
        let across = dot.x - lane.x;
        let radius = across.abs().min((dot.y - lane.y).abs()) * across.signum();
        let turned = Pos2::new(lane.x + radius, dot.y);
        // Where the handles of a cubic make it a quarter of a circle.
        let handle = 0.5523;
        let mut points = curve([
            lane,
            lane.lerp(Pos2::new(lane.x, dot.y), handle),
            turned.lerp(Pos2::new(lane.x, dot.y), handle),
            turned,
        ]);
        if (turned.x - dot.x).abs() > 0.5 {
            points.push(dot);
        }
        points
    };
    match (from, to) {
        (Some(_), None) => corner(start, end),
        (None, Some(_)) => {
            let mut points = corner(end, start);
            points.reverse();
            points
        }
        _ => curve([
            start,
            Pos2::new(start.x, middle),
            Pos2::new(end.x, middle),
            end,
        ]),
    }
}

/// The light of the lit branch, over the rows `range` that are in view.
/// `first` is where the first of them is.
fn paint_glow(
    ui: &Ui,
    rows: &[GraphRow],
    range: std::ops::Range<usize>,
    lit: &LitBranch,
    layout: &ColumnLayout,
    first: Rect,
    palette: &Palette,
) {
    let height = first.height();
    let scale = ui.pixels_per_point();
    // How far a row is from the first one in view.
    let below = |index: usize| (index as f32 - range.start as f32) * height;
    // Light spills over the edge of a row, so the ones next to the view count.
    let near = range.start.saturating_sub(1)..(range.end + 1).min(rows.len());
    let top = first.top() + below(near.start);
    let glowing = near
        .clone()
        .map(|index| {
            let row = &rows[index];
            let path = &lit.path[index];
            let graph = layout.cell(first.translate(Vec2::new(0.0, below(index))), Column::Graph);
            GlowRow {
                strokes: path
                    .strokes
                    .iter()
                    .map(|&(from, to)| {
                        stroke_points(graph, from, to, row.commit_lane, layout.lane_width, scale)
                    })
                    .collect(),
                commit: path.commit,
                commit_x: lane_center(graph, row.commit_lane, layout.lane_width, scale),
            }
        })
        .collect();
    // The first lane is close to the edge of the column, which would cut its
    // light in a straight line.
    let area = layout
        .cell(first, Column::Graph)
        .expand2(Vec2::new(branch_glow::REACH, 0.0));
    branch_glow::paint(
        ui.painter(),
        Glow {
            area: Rect::from_x_y_ranges(area.x_range(), ui.clip_rect().y_range())
                .intersect(ui.clip_rect()),
            color: palette.graph_color(lit.color),
            top,
            row_height: height,
            dot_radius: dot_radius(layout.lane_width),
            rows: glowing,
            source: first.top() + below(lit.source) + height / 2.0,
            age: lit.age,
        },
    );
}

/// The commit whose branch is lit, and with it the time it was.
fn lit_commit_id(view_id: Id) -> Id {
    view_id.with("history-lit-commit")
}

fn lit_since_id(view_id: Id) -> Id {
    view_id.with("history-lit-since")
}

fn selected_commit_id(view_id: Id) -> Id {
    view_id.with("history-selected-commit")
}

/// The commit the sidebar is showing instead of the latest one.
pub(super) fn selected_commit(ctx: &egui::Context, view_id: Id) -> Option<String> {
    ctx.data(|data| data.get_temp(selected_commit_id(view_id)))
}

/// Stores `choice` under `id` when it is not already the one stored.
///
/// Returns whether the choice changed. A second click on the same commit
/// or chip does not. This frame is already drawn, so a change asks for one
/// more frame to show it.
fn remember_choice(ui: &Ui, id: Id, choice: &str) -> bool {
    let current: Option<String> = ui.ctx().data(|data| data.get_temp(id));
    if current.as_deref() == Some(choice) {
        return false;
    }
    ui.ctx()
        .data_mut(|data| data.insert_temp(id, choice.to_owned()));
    ui.ctx().request_repaint();
    true
}

fn clear_selected_commit(ui: &Ui, view_id: Id) {
    clear_choice(ui, selected_commit_id(view_id));
}

fn clear_choice(ui: &Ui, id: Id) {
    let present = ui.ctx().data(|data| data.get_temp::<String>(id).is_some());
    if !present {
        return;
    }
    ui.ctx().data_mut(|data| data.remove::<String>(id));
    ui.ctx().request_repaint();
}

/// Forgets a commit chosen under `id` that is no longer in `rows`. An empty
/// table that is still loading keeps it, so a reload does not snap back to the
/// latest commit or put the lit branch out.
fn retain_choice(ui: &Ui, id: Id, rows: &[GraphRow], loading: bool) {
    let Some(oid) = ui.ctx().data(|data| data.get_temp::<String>(id)) else {
        return;
    };
    if rows.iter().any(|row| row.oid == oid) || (loading && rows.is_empty()) {
        return;
    }
    clear_choice(ui, id);
}

/// Click target for one hash or message cell. `text_id` is the cell's painted text.
///
/// Returns whether this click chose a different commit. A repeat click on the
/// chosen commit returns false, so the sidebar and the accent stay put.
/// `copy_on_double_click` copies the full hash on the second click of a double
/// click. That second click is also a normal click, and it finds the commit
/// already chosen.
fn click_commit(
    ui: &mut Ui,
    cell: Rect,
    id: Id,
    text_id: Id,
    oid: &str,
    view_id: Id,
    copy_on_double_click: bool,
) -> bool {
    let response = ui.interact(cell, id, Sense::click());
    // Tab reaches this sensor, so a screen reader needs a name: the cell's text.
    response.widget_info(|| WidgetInfo::new(egui::Role::Cell));
    let response = response
        .labelled_by(text_id)
        .on_hover_cursor(CursorIcon::PointingHand);
    let response = if copy_on_double_click {
        response.on_hover_text("Double-click to copy the full hash")
    } else {
        response
    };
    if copy_on_double_click && response.double_clicked() {
        widgets::copy_commit_hash(ui.ctx(), oid);
    }
    response.clicked() && remember_choice(ui, selected_commit_id(view_id), oid)
}

/// Lights the branch of the commit `oid`.
fn light(ui: &Ui, view_id: Id, oid: &str) {
    if remember_choice(ui, lit_commit_id(view_id), oid) {
        let now = ui.input(|input| input.time);
        ui.ctx()
            .data_mut(|data| data.insert_temp(lit_since_id(view_id), now));
    }
}

fn put_out(ui: &Ui, view_id: Id) {
    clear_choice(ui, lit_commit_id(view_id));
}

fn lit_branch(ui: &Ui, view_id: Id, rows: &[GraphRow]) -> Option<LitBranch> {
    let oid: String = ui
        .ctx()
        .data(|data| data.get_temp(lit_commit_id(view_id)))?;
    let since: f64 = ui
        .ctx()
        .data(|data| data.get_temp(lit_since_id(view_id)))
        .unwrap_or_default();
    let source = rows.iter().position(|row| row.oid == oid)?;
    let line = rows[source].commit_line;
    Some(LitBranch {
        line,
        color: rows[source].commit_color,
        source,
        age: ui.input(|input| input.time) - since,
        path: branch_path(rows, line),
    })
}

/// Checked-out branch first, then the sidebar order the row already has.
pub(super) fn ordered_branches(branches: &[GraphBranch]) -> Vec<&GraphBranch> {
    let mut order: Vec<_> = branches.iter().enumerate().collect();
    order.sort_by_key(|(index, branch)| (!branch.current, *index));
    order.into_iter().map(|(_, branch)| branch).collect()
}

struct BranchChip {
    rect: Rect,
    color: usize,
    current: bool,
    names: String,
    oid: String,
    text: Arc<Galley>,
    plus: Option<Arc<Galley>>,
}

/// The label starts at the left of the branch column, under its title.
/// Several tips on one commit show the first name and a `+N`; the author
/// card and the tag's accessible name list every name.
fn branch_chip(
    ui: &Ui,
    column: Rect,
    row: &GraphRow,
    palette: &Palette,
    font: &FontId,
) -> Option<BranchChip> {
    let ordered = ordered_branches(&row.branches);
    let primary = *ordered.first()?;
    let color = palette.graph_color(primary.color);
    let extra = ordered.len().saturating_sub(1);
    let plus = (extra > 0).then(|| {
        ui.painter()
            .layout_no_wrap(format!("+{extra}"), font.clone(), color)
    });
    let plus_width = plus.as_ref().map_or(0.0, |galley| galley.size().x);
    let plus_gap = if plus.is_some() { CHIP_PAD } else { 0.0 };
    let chrome = CHIP_PAD + CHIP_ICON + CHIP_PAD + plus_gap + plus_width + CHIP_PAD;
    let text = elided(
        ui,
        &primary.name,
        font.clone(),
        color,
        column.width() - chrome,
    );
    let chip_width = (chrome + text.size().x).min(column.width());
    let chip_height = (text.size().y.max(CHIP_ICON) + CHIP_PAD).min(column.height());
    let rect = Rect::from_min_size(
        Pos2::new(column.left(), column.center().y - chip_height / 2.0),
        Vec2::new(chip_width, chip_height),
    );
    let names = ordered
        .iter()
        .map(|branch| branch.name.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    Some(BranchChip {
        rect,
        color: primary.color,
        current: primary.current,
        names,
        oid: row.oid.clone(),
        text,
        plus,
    })
}

fn paint_branch_chip(ui: &mut Ui, chip: &BranchChip, palette: &Palette, lit: bool, view_id: Id) {
    let color = palette.graph_color(chip.color);
    let icon_rect = Rect::from_center_size(
        Pos2::new(
            chip.rect.left() + CHIP_PAD + CHIP_ICON / 2.0,
            chip.rect.center().y,
        ),
        Vec2::splat(CHIP_ICON),
    );
    {
        let painter = ui
            .painter()
            .with_clip_rect(chip.rect.intersect(ui.clip_rect()));
        // Over the window background, not the row's fill: the name keeps its
        // contrast on a selected or hovered row.
        painter.rect_filled(chip.rect, 4.0, palette.background);
        painter.rect_filled(
            chip.rect,
            4.0,
            chip_fill(palette, chip.color, chip.current, lit),
        );
        icons::paint_icon(&painter, ui.ctx(), icon_rect, Icon::GitBranch, color);
        let text_x = icon_rect.right() + CHIP_PAD;
        painter.galley(
            Pos2::new(text_x, chip.rect.center().y - chip.text.size().y / 2.0),
            Arc::clone(&chip.text),
            color,
        );
        if let Some(plus) = &chip.plus {
            painter.galley(
                Pos2::new(
                    chip.rect.right() - CHIP_PAD - plus.size().x,
                    chip.rect.center().y - plus.size().y / 2.0,
                ),
                Arc::clone(plus),
                color,
            );
        }
    }
    // Painted text is invisible to accesskit unless the widget carries it.
    // A click lights the branch of its commit and another puts it out, so a screen
    // reader hears a toggle button and whether it is pressed.
    let response = ui
        .interact(
            chip.rect,
            ui.scope_id().with(("branch-label", chip.oid.as_str())),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    if response.clicked() {
        if lit {
            put_out(ui, view_id);
        } else {
            light(ui, view_id, &chip.oid);
        }
        clear_selected_commit(ui, view_id);
    }
    response
        .widget_info(|| WidgetInfo::selected(egui::Role::Button, true, lit, chip.names.as_str()));
}

fn chip_fill(palette: &Palette, color: usize, current: bool, lit: bool) -> Color32 {
    let fill = palette.graph_chip(color, current);
    if !lit {
        return fill;
    }
    with_alpha(
        palette.graph_color(color),
        fill.a().saturating_add(CHIP_LIT_BOOST),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH_TEXT: f32 = 100.0;

    fn mins(lanes: usize) -> [f32; 5] {
        column_mins(HASH_TEXT, lanes)
    }

    #[test]
    fn the_defaults_fill_a_wide_panel_exactly() {
        let layout = layout_columns(2000.0, &HistoryColumns::default(), mins(1), 1);
        let sum: f32 = layout.width.iter().sum();
        assert!((sum - 2000.0).abs() < 0.01, "sum {sum}");
        assert!((layout.content_width - 2000.0).abs() < 0.01);
        for index in 1..5 {
            assert!(
                (layout.left[index] - (layout.left[index - 1] + layout.width[index - 1])).abs()
                    < 0.01
            );
        }
    }

    #[test]
    fn changing_one_column_never_changes_another() {
        let base = HistoryColumns::default();
        for panel in [300.0, 900.0, 1600.0, 3000.0] {
            let before = layout_columns(panel, &base, mins(3), 3);
            for column in Column::ALL {
                for value in [20, 50, 400, 1000] {
                    let mut changed = base;
                    column.set(&mut changed, value);
                    let after = layout_columns(panel, &changed, mins(3), 3);
                    for other in Column::ALL.into_iter().filter(|other| *other != column) {
                        assert_eq!(
                            before.width[other.index()],
                            after.width[other.index()],
                            "{column:?}={value} moved {other:?} at {panel}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_narrow_panel_scrolls_instead_of_squeezing() {
        let layout = layout_columns(196.0, &HistoryColumns::default(), mins(2), 2);
        let [_, graph, hash, ..] = mins(2);
        let tight = [BRANCH_TIGHT, graph, hash, MESSAGE_TIGHT, AUTHOR_TIGHT];
        for (index, (width, floor)) in layout.width.iter().zip(tight).enumerate() {
            assert!(width + 0.01 >= floor, "column {index}");
        }
        let sum: f32 = layout.width.iter().sum();
        assert!(layout.content_width > 196.0);
        assert!((layout.content_width - sum).abs() < 0.01);
    }

    /// A column held at its minimum takes more than its share. The others give
    /// that back, so the Author column stays in the panel.
    #[test]
    fn the_defaults_fit_a_panel_narrower_than_their_shares_ask() {
        // (case, panel, lanes)
        const CASES: [(&str, f32, usize); 5] = [
            ("a 1280 window with both sidebars", 690.0, 1),
            ("the same with a few branches", 690.0, 5),
            ("just wider than the minimums", 800.0, 1),
            ("a 1600 window with both sidebars", 870.0, 3),
            ("only the hash at its minimum", 1000.0, 1),
        ];
        for case @ (_, panel, lanes) in CASES {
            let layout = layout_columns(panel, &HistoryColumns::default(), mins(lanes), lanes);
            let sum: f32 = layout.width.iter().sum();
            assert!((sum - panel).abs() < 0.5, "{case:?}: {sum}");
            let [_, graph, hash, ..] = mins(lanes);
            assert!(layout.width[1] >= graph - 0.01, "{case:?}: the graph");
            assert!(layout.width[2] >= hash - 0.01, "{case:?}: the hash");
        }
    }

    /// Dragging a column that gave way to the width of its default share keeps
    /// it where it was dropped.
    #[test]
    fn a_column_dragged_onto_its_default_share_stays_there() {
        // (case, panel)
        for case @ (_, panel) in [
            ("gave way", 690.0),
            ("gave a little", 900.0),
            ("whole", 2000.0),
        ] {
            let column = Column::Message;
            let wanted = share_of(panel, default_per_mille(column));
            let mut columns = HistoryColumns::default();
            let share = share_for(wanted, fitted(panel, mins(1)).1[column.index()], panel);
            column.set(&mut columns, off_default(column, share, panel, mins(1)));
            let width = layout_columns(panel, &columns, mins(1), 1).width[column.index()];
            assert!((width - wanted).abs() <= panel / 500.0, "{case:?}: {width}");
        }
    }

    #[test]
    fn narrow_columns_leave_free_space_on_the_right() {
        let small = HistoryColumns {
            branch: 20,
            graph: 20,
            hash: 20,
            message: 20,
            author: 20,
        };
        let layout = layout_columns(4000.0, &small, mins(1), 1);
        let sum: f32 = layout.width.iter().sum();
        assert!(sum < 4000.0);
        assert!((layout.content_width - 4000.0).abs() < 0.01);
    }

    #[test]
    fn the_graph_minimum_comes_from_its_own_lanes() {
        let many = layout_columns(600.0, &HistoryColumns::default(), mins(40), 40);
        let graph = many.width[Column::Graph.index()];
        assert!(graph + 0.01 >= 40.0 * LANE_MIN + 2.0 * CELL_PAD);
        assert!((many.lane_width - LANE_MIN).abs() < 0.01);
        let one = layout_columns(2000.0, &HistoryColumns::default(), mins(1), 1);
        assert!((one.lane_width - LANE_MAX).abs() < 0.01);
        assert!(one.width[Column::Graph.index()] > LANE_MAX + 2.0 * CELL_PAD);
    }

    #[test]
    fn dragged_widths_become_shares_of_the_panel() {
        assert_eq!(per_mille_for(500.0, 1000.0), 500);
        assert_eq!(per_mille_for(1.0, 1000.0), 20);
        assert_eq!(per_mille_for(5000.0, 1000.0), 1000);
        assert_eq!(per_mille_for(500.0, 0.0), 20);
        assert_eq!(per_mille_for(f32::NAN, 1000.0), 20);
    }

    /// Where a message column dragged to `wanted` points on a `panel` ends
    /// up, stored and then laid out on a 2000-point panel.
    #[test]
    fn a_column_dragged_to_its_minimum_stores_the_smallest_share() {
        // (case, wanted, panel, stored per-mille, width on a 2000 panel)
        const CASES: [(&str, f32, f32, u16, f32); 6] = [
            (
                "pushed on a panel narrower than the minimum",
                MESSAGE_MIN,
                260.0,
                20,
                MESSAGE_MIN,
            ),
            (
                "pushed on a panel just wider than the minimum",
                MESSAGE_MIN,
                281.0,
                20,
                MESSAGE_MIN,
            ),
            (
                "pushed on a wide panel",
                MESSAGE_MIN,
                1660.0,
                20,
                MESSAGE_MIN,
            ),
            (
                "within half a point of the minimum",
                MESSAGE_MIN + 0.5,
                1000.0,
                20,
                MESSAGE_MIN,
            ),
            (
                "a point past the minimum",
                MESSAGE_MIN + 1.0,
                1000.0,
                281,
                562.0,
            ),
            ("well past the minimum", 600.0, 1000.0, 600, 1200.0),
        ];
        for (case, wanted, panel, stored, later) in CASES {
            let share = share_for(wanted, MESSAGE_MIN, panel);
            assert_eq!(share, stored, "{case:?}");
            let columns = HistoryColumns {
                message: share,
                ..HistoryColumns::default()
            };
            let width = layout_columns(2000.0, &columns, mins(1), 1).width[Column::Message.index()];
            assert!(
                (width - later).abs() < 0.01,
                "{case:?}: {width} on a 2000 panel"
            );
        }
    }

    #[test]
    fn the_checked_out_branch_is_labeled_before_the_others() {
        let branches = [
            GraphBranch {
                name: "feature".to_owned(),
                color: 1,
                current: false,
            },
            GraphBranch {
                name: "main".to_owned(),
                color: 0,
                current: true,
            },
            GraphBranch {
                name: "topic".to_owned(),
                color: 2,
                current: false,
            },
        ];
        let ordered = ordered_branches(&branches);
        assert_eq!(
            ordered
                .iter()
                .map(|branch| branch.name.as_str())
                .collect::<Vec<_>>(),
            ["main", "feature", "topic"]
        );
    }
}
