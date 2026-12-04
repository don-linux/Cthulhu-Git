//! The commit history table: Branch, Graph, Commit Hash, Commit Message and
//! Author, in that order.
//!
//! One [`ColumnLayout`] per frame places the header and every row, so each
//! title starts exactly where its column's content starts. The columns are
//! independent: each keeps its own share of the panel and its own minimum,
//! and resizing one never changes another. When they add up to more than the
//! panel, the table scrolls sideways.

mod glow;

use std::sync::Arc;
use std::time::Duration;

use cthulhu_git::git::{GraphBranch, GraphRow, MAX_TIPS, Person};
use cthulhu_git::github::RepoContext;
use cthulhu_git::settings::HistoryColumns;
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    self, Align, Color32, CursorIcon, FontId, Galley, Id, Label, Layout, Pos2, Rect, RichText,
    Role, ScrollArea, Sense, Stroke, TextStyle, Ui, UiBuilder, Vec2, WidgetInfo,
};

use super::avatars::{self, AvatarService};
use super::hover::{self, CardContext, HoverCache};
use super::icons::{self, Icon};
use super::theme::Palette;
use super::{ListedBranch, OpenedRepo};
use super::{text, widgets};
use glow::{LaneGlow, glow_color, glow_origin, paint_lanes};

/// Commit text and branch labels, relative to egui's body size.
const TEXT_SCALE: f32 = 1.3;
/// Space between a column's edge and its content. Titles use the same, so
/// each title starts where its content does.
pub(super) const CELL_PAD: f32 = 8.0;
const HEADER_HEIGHT: f32 = 30.0;
const ROW_PAD: f32 = 18.0;
const ROW_MIN: f32 = 40.0;
const LANE_MIN: f32 = 14.0;
const LANE_MAX: f32 = 28.0;
const CONNECTOR_STROKE: f32 = 1.5;
const CHIP_ICON: f32 = 16.0;
const CHIP_PAD: f32 = 5.0;
/// Extra fill on the branch tag while its line is lit. The tag stays a steady
/// fill; only the lane carries the traveling crest.
const CHIP_LIT_BOOST: u8 = 40;
const GLOW_FRAME: Duration = Duration::from_millis(16);
/// Seconds a lane and its tag take to light up or go out.
pub(super) const GLOW_FADE: f32 = 0.3;
const AVATAR: f32 = 26.0;
/// How far each stacked avatar sits from the previous one.
const AVATAR_STEP: f32 = AVATAR * 0.62;
const MAX_STACKED: usize = 3;
/// Space after the avatar stack and after the `+N` count.
const AUTHOR_GAP: f32 = 6.0;
const DIVIDER_GRAB: f32 = 8.0;
const BRANCH_MIN: f32 = 160.0;
const MESSAGE_MIN: f32 = 280.0;
const AUTHOR_MIN: f32 = 180.0;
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
    const ALL: [Self; 5] = [
        Self::Branch,
        Self::Graph,
        Self::Hash,
        Self::Message,
        Self::Author,
    ];

    fn title(self) -> &'static str {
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
struct ColumnLayout {
    left: [f32; 5],
    width: [f32; 5],
    /// The columns' sum, or the panel when that is wider, so a row's
    /// highlight still reaches the right edge.
    content_width: f32,
    lane_width: f32,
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
        lanes.max(1) as f32 * LANE_MIN + 2.0 * CELL_PAD,
        hash_text_width + 2.0 * CELL_PAD,
        MESSAGE_MIN,
        AUTHOR_MIN,
    ]
}

/// A column is its share of `panel`, or its minimum when that is larger.
/// Nothing is moved between columns.
fn layout_columns(
    panel: f32,
    columns: &HistoryColumns,
    mins: [f32; 5],
    lanes: usize,
) -> ColumnLayout {
    let panel = panel.max(0.0);
    let mut left = [0.0; 5];
    let mut width = [0.0; 5];
    let mut x = 0.0;
    for column in Column::ALL {
        let index = column.index();
        let share = panel * f32::from(column.per_mille(columns)) / f32::from(HistoryColumns::FULL);
        left[index] = x;
        width[index] = share.max(mins[index]);
        x += width[index];
    }
    let graph = width[Column::Graph.index()];
    let lane_width = ((graph - 2.0 * CELL_PAD) / lanes.max(1) as f32).clamp(LANE_MIN, LANE_MAX);
    ColumnLayout {
        left,
        width,
        content_width: x.max(panel),
        lane_width,
    }
}

/// The stored share for a column dragged to `width` points.
pub(super) fn per_mille_for(width: f32, panel: f32) -> u16 {
    if panel <= 0.0 || !width.is_finite() {
        return *HistoryColumns::RANGE.start();
    }
    let range = HistoryColumns::RANGE;
    (width / panel * f32::from(HistoryColumns::FULL))
        .round()
        .clamp(f32::from(*range.start()), f32::from(*range.end())) as u16
}

/// What [`show`] asks the repository screen to keep after this frame.
#[derive(Default)]
pub struct HistoryOutput {
    /// New column widths when a divider was released or double-clicked.
    pub columns: Option<HistoryColumns>,
    /// A different commit was chosen. A closed detail sidebar should open.
    /// Clicking the commit that is already chosen does not set this.
    pub reveal_detail: bool,
}

/// Draws the history.
///
/// When `loading` is set and there are no rows yet, the muted line says the
/// history is still opening. A finished load with no commits keeps
/// "No commits yet."
#[expect(
    clippy::too_many_lines,
    reason = "one frame of the table in order: the rows, the lane fades and the header share one layout and one row context"
)]
pub fn show(
    ui: &mut Ui,
    repo: &mut OpenedRepo,
    palette: &Palette,
    saved: HistoryColumns,
    avatars: &mut AvatarService,
    loading: bool,
) -> HistoryOutput {
    let empty = if loading {
        "Opening history…"
    } else {
        empty_history(&repo.branches, repo.info.head.detached_oid().is_some())
    };
    repo.hover.poll(ui.ctx(), &repo.git, &repo.info.root);
    let OpenedRepo {
        graph,
        hover,
        github,
        view_id,
        selected_commit,
        lit_branch: lit_name,
        ..
    } = repo;
    let rows = &graph.rows;
    let plus = if graph.truncated { "+" } else { "" };
    let title = format!("Commit history ({}{plus})", rows.len());
    ui.add(Label::new(RichText::new(title)).truncate());
    ui.add_space(6.0);
    retain_selected(ui.ctx(), selected_commit, rows, loading);
    let lit = lit_branch(lit_name, rows);
    if rows.is_empty() {
        // The column between the sidebars can be narrower than these sentences.
        // Wrap inside it; truncating would drop the line the loading state shows.
        text::add_wrapped(ui, RichText::new(empty).weak());
        return HistoryOutput::default();
    }
    if graph.truncated {
        ui.label(RichText::new(format!("Showing the latest {} commits.", rows.len())).weak());
        ui.add_space(4.0);
    }
    if graph.tips_left_out > 0 {
        let left_out = graph.tips_left_out;
        let notice = format!(
            "The history follows {MAX_TIPS} checked branches; uncheck some to follow the \
             other {left_out}."
        );
        text::add_wrapped(ui, RichText::new(notice).weak());
        ui.add_space(4.0);
    }

    let text_font = scaled(ui, &TextStyle::Body);
    let mono_font = scaled(ui, &TextStyle::Monospace);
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
    let (layout, columns) = resize_columns(ui.ctx(), *view_id, saved, panel, mins, graph.columns);
    let line_height = ui
        .text_style_height(&TextStyle::Monospace)
        .max(ui.text_style_height(&TextStyle::Body))
        * TEXT_SCALE;
    let row_height = (line_height + ROW_PAD).max(ROW_MIN);
    let context = github.as_ref().map(|repo| RepoContext {
        repo: repo.clone(),
        head: rows[0].oid.clone(),
    });
    let time = ui.input(|input| input.time);
    // One fade per lane color, asked every frame from the first: a lane lit
    // from dark fades in, and the lane it replaces fades out at the same time.
    let glows: Vec<(usize, f32)> = (0..cthulhu_git::git::LANE_COLORS)
        .filter_map(|color| {
            let on = lit.as_ref().is_some_and(|lit| lit.color == color);
            let id = view_id.with(("history-glow-fade", color));
            let fade = ui.ctx().animate_bool_with_time(id, on, GLOW_FADE);
            (fade > 0.0).then_some((color, fade))
        })
        .collect();

    let (click, glowed) = ui
        .scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (header_rect, _) =
                ui.allocate_exact_size(Vec2::new(panel, HEADER_HEIGHT), Sense::hover());
            let mut cells = RowContext {
                card: CardContext {
                    palette,
                    github: github.as_ref(),
                    repo: context.as_ref(),
                },
                avatars,
                hover,
                text_font,
                mono_font,
                lit,
                glows,
                time,
                selected: selected_commit.as_deref(),
                click: None,
                glowed: false,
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
                    for (offset, row) in rows[range].iter().enumerate() {
                        history_row(ui, row, &layout, row_height, start + offset, &mut cells);
                    }
                });
            ui.ctx()
                .data_mut(|data| data.insert_temp(origin_id(*view_id), origin_x));
            header(ui, header_rect, origin_x, &layout, *view_id, palette);
            (cells.click, cells.glowed)
        })
        .inner;
    // The crest moves only while it is on screen and someone can watch it:
    // a lit lane scrolled away, or a window in the background, costs no frames.
    if glowed && ui.input(|input| input.focused) {
        ui.ctx().request_repaint_after(GLOW_FRAME);
    }
    let reveal_detail = click.is_some_and(|click| {
        // The sidebar and the lanes are already drawn. One more frame shows the click.
        ui.ctx().request_repaint();
        apply_click(click, selected_commit, lit_name)
    });
    HistoryOutput {
        columns,
        reveal_detail,
    }
}

/// This frame's columns, and the widths to save when a divider was released
/// or double-clicked. The dividers are read before the layout is used, so a
/// drag follows the pointer this frame and the sample at release is kept.
/// While a drag runs, its widths live in temp data and every frame asks for
/// the next one.
fn resize_columns(
    ctx: &egui::Context,
    view_id: Id,
    saved: HistoryColumns,
    panel: f32,
    mins: [f32; 5],
    lanes: usize,
) -> (ColumnLayout, Option<HistoryColumns>) {
    let live_id = view_id.with("history-columns-live");
    let mut live: HistoryColumns = ctx.data(|data| data.get_temp(live_id)).unwrap_or(saved);
    let layout = layout_columns(panel, &live, mins, lanes);
    // The dividers sit where last frame's rows started.
    let Some(origin) = ctx.data(|data| data.get_temp::<f32>(origin_id(view_id))) else {
        return (layout, None);
    };
    let mut dragging = false;
    let mut done = None;
    for column in Column::ALL {
        let index = column.index();
        let Some(response) = ctx.read_response(divider_id(view_id, index)) else {
            continue;
        };
        if response.double_clicked() {
            live = reset_column(live, column);
            done = Some(live);
        } else if (response.dragged() || response.drag_stopped())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let width = pointer.x - (origin + layout.left[index]);
            live = drag_column(live, column, width, mins[index], panel);
            if response.drag_stopped() {
                done = Some(live);
            } else {
                dragging = true;
            }
        }
    }
    if done.is_some() {
        ctx.data_mut(|data| data.remove::<HistoryColumns>(live_id));
    } else if dragging {
        ctx.data_mut(|data| data.insert_temp(live_id, live));
        ctx.request_repaint();
    }
    (layout_columns(panel, &live, mins, lanes), done)
}

fn divider_id(view_id: Id, index: usize) -> Id {
    view_id.with(("history-divider", index))
}

/// Where the rows started on screen, kept for the next frame's dividers.
fn origin_id(view_id: Id) -> Id {
    view_id.with("history-origin-x")
}

/// `columns` with `column` dragged to `width` points. A column pushed
/// against its minimum stores that minimum's share, so the saved width
/// matches the one on screen; a minimum exactly as wide as the panel stores
/// the whole panel. When the panel is narrower than the minimum, that share
/// would be more than the whole panel; the smallest share is stored instead,
/// so a wider window later does not hand the column most of the panel. The
/// minimum holds it either way.
fn drag_column(
    mut columns: HistoryColumns,
    column: Column,
    width: f32,
    min: f32,
    panel: f32,
) -> HistoryColumns {
    let wanted = width.max(min);
    let share = if wanted <= min + 0.5 && min > panel {
        *HistoryColumns::RANGE.start()
    } else {
        per_mille_for(wanted, panel)
    };
    column.set(&mut columns, share);
    columns
}

/// `columns` with `column` back at its default share.
fn reset_column(mut columns: HistoryColumns, column: Column) -> HistoryColumns {
    column.set(&mut columns, column.per_mille(&HistoryColumns::default()));
    columns
}

fn scaled(ui: &Ui, style: &TextStyle) -> FontId {
    let mut font = style.resolve(ui.style());
    font.size *= TEXT_SCALE;
    font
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

/// Each title where its column's content starts, and a divider on each
/// column's right edge that resizes that column only. `origin_x` is where the
/// rows start on screen this frame, so titles move with their columns.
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
    let row = Rect::from_min_max(Pos2::new(origin_x, rect.top()), rect.max);
    for column in Column::ALL {
        let index = column.index();
        let cell = layout.cell(row, column);
        let title = content(cell);
        if title.right() > rect.left() && title.left() < rect.right() {
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(title)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.set_clip_rect(title.intersect(rect));
                    ui.add(
                        Label::new(RichText::new(column.title()).weak())
                            .selectable(false)
                            .truncate(),
                    );
                },
            );
        }

        let x = cell.right();
        // The last edge often sits on the panel's right side; keep its grab
        // area inside the clip so all of it can be grabbed.
        let grab_x = if (x - rect.right()).abs() <= DIVIDER_GRAB {
            x.min(rect.right() - DIVIDER_GRAB / 2.0)
        } else {
            x
        };
        // Registered even when scrolled out of view: a drag that leaves the
        // header must still see its release.
        let grab = Rect::from_center_size(
            Pos2::new(grab_x, rect.center().y),
            Vec2::new(DIVIDER_GRAB, rect.height()),
        );
        let response = ui
            .interact(grab, divider_id(view_id, index), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::ResizeColumn);
        response.widget_info(|| {
            WidgetInfo::labeled(Role::Unknown, true, format!("Resize {}", column.title()))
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
    /// The palette and repository, which the author card needs as well.
    card: CardContext<'a>,
    avatars: &'a mut AvatarService,
    hover: &'a mut HoverCache,
    text_font: FontId,
    mono_font: FontId,
    lit: Option<LitBranch<'a>>,
    /// Lane colors with light on them, and how far each has lit up.
    glows: Vec<(usize, f32)>,
    time: f64,
    /// Commit whose row stays filled. `None` is the latest commit in the sidebar.
    selected: Option<&'a str>,
    /// This frame's click, applied once every row is drawn, so the whole
    /// table paints the state the frame started with.
    click: Option<RowClick>,
    /// A painted row carried the lit lane's light this frame.
    glowed: bool,
}

enum RowClick {
    /// A hash or message cell: that commit goes to the sidebar.
    Commit(String),
    /// The author cell: the sidebar goes back to the latest commit.
    Author,
    /// A branch tag: its lane lights or goes out, and the sidebar goes back
    /// to the latest commit.
    Branch(String),
}

/// Branch whose lane is lit. The name is what the tag toggles; the color is
/// the lane strokes the crest travels along.
struct LitBranch<'a> {
    name: &'a str,
    color: usize,
}

/// `cell` without its padding: where the content and the title start.
fn content(cell: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(cell.left() + CELL_PAD, cell.top()),
        Pos2::new(
            (cell.right() - CELL_PAD).max(cell.left() + CELL_PAD),
            cell.bottom(),
        ),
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
    let row_id = ui.scope_id().with(("history-row", row.oid.as_str()));
    let palette = cx.card.palette;
    // The pointer, not a hover widget: the hash and message click sensors sit
    // on top of the row and must not take this highlight away.
    let selected = cx.selected == Some(row.oid.as_str());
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
        // continuous where it crosses. The tag ends inside the branch
        // column's padding and the dot sits past the graph column's, so the
        // connector always has length.
        if let Some(chip) = &chip {
            let dot_x = lane_center(graph, row.commit_lane, layout.lane_width);
            painter.line_segment(
                [
                    Pos2::new(chip.rect.right(), rect.center().y),
                    Pos2::new(dot_x, rect.center().y),
                ],
                Stroke::new(CONNECTOR_STROKE, palette.graph_connector(chip.branch.color)),
            );
        }
        let lanes = painter.with_clip_rect(graph.intersect(ui.clip_rect()));
        let glows: Vec<LaneGlow> = (cx.glows.iter())
            .map(|&(color, fade)| LaneGlow {
                time: cx.time,
                color,
                origin: glow_origin(row_index, row_height, rect.top()),
                fade,
            })
            .collect();
        cx.glowed |= paint_lanes(&lanes, graph, row, palette, layout.lane_width, fill, &glows);
    }
    if let Some(chip) = &chip {
        let lit = cx
            .lit
            .as_ref()
            .is_some_and(|lit| lit.name == chip.branch.name);
        let fade = (ui.ctx()).animate_bool_with_time(row_id.with("tag-lit"), lit, GLOW_FADE);
        if paint_branch_chip(ui, chip, palette, fade) {
            cx.click = Some(RowClick::Branch(chip.branch.name.clone()));
        }
    }

    let hash = commit_cell(
        ui,
        layout.cell(rect, Column::Hash),
        cthulhu_git::git::short_oid(&row.oid),
        cx.mono_font.clone(),
        palette.hash,
        row_id.with("hash"),
        Some(&row.oid),
    );
    let message = commit_cell(
        ui,
        layout.cell(rect, Column::Message),
        &row.summary,
        cx.text_font.clone(),
        palette.text,
        row_id.with("message"),
        None,
    );
    if hash || message {
        cx.click = Some(RowClick::Commit(row.oid.clone()));
    }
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
    let author = ui.interact(
        layout.cell(rect, Column::Author),
        row_id.with("card"),
        Sense::CLICK,
    );
    if author.clicked() {
        cx.click = Some(RowClick::Author);
    }
    hover::show_card(&author, row, cx.hover, cx.avatars, &cx.card);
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
    // Hashes and branch names are one token, so the ellipsis may land
    // inside a word.
    job.wrap = TextWrapping::truncate_at_width(max_width.max(0.0));
    ui.painter().layout_job(job)
}

/// One hash or message cell. Returns whether it was clicked.
///
/// The text is painted instead of a `Label`, so a cell does not open its own
/// card: the card belongs to the Author column. An accessibility node on the
/// painted glyphs carries the whole text. The click sensor covers the whole
/// column, padding included, and nothing outside it. A later click on the
/// same commit changes nothing else.
///
/// With `copy`, the second click of a double click copies that full hash.
/// That second click is also a normal click, and it finds the commit already
/// chosen.
fn commit_cell(
    ui: &mut Ui,
    cell: Rect,
    text: &str,
    font: FontId,
    color: Color32,
    id: Id,
    copy: Option<&str>,
) -> bool {
    let rect = content(cell);
    let galley = elided(ui, text, font, color, rect.width());
    let pos = Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0);
    let text_rect = Rect::from_min_size(pos, galley.size());
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .galley(pos, galley, color);
    ui.interact(text_rect, id, Sense::hover())
        .widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    let mut response = ui
        .interact(cell, id.with("pick"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if let Some(oid) = copy {
        response = response.on_hover_text("Double-click to copy the full hash");
        if response.double_clicked() {
            widgets::copy_commit_hash(ui.ctx(), oid);
        }
    }
    response.clicked()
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
            cx.avatars.texture(ui.ctx(), person, cx.card.repo, authored)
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
            cx.card.palette,
            (shown > 1).then_some(fill),
        );
    }
    let mut text_left = center_x(shown - 1) + AVATAR / 2.0 + AUTHOR_GAP;
    let hidden = people.len() - shown;
    if hidden > 0 {
        let more = elided(
            ui,
            &format!("+{hidden}"),
            cx.text_font.clone(),
            cx.card.palette.text_muted,
            f32::INFINITY,
        );
        let width = more.size().x;
        painter.galley(
            Pos2::new(text_left, center_y - more.size().y / 2.0),
            more,
            cx.card.palette.text_muted,
        );
        text_left += width + AUTHOR_GAP;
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
            cx.card.palette.text,
            text_rect.width(),
        );
        painter.galley(
            Pos2::new(text_left, center_y - galley.size().y / 2.0),
            galley,
            cx.card.palette.text,
        );
    }
    ui.interact(rect, id, Sense::hover())
        .widget_info(|| WidgetInfo::labeled(Role::Label, true, names.as_str()));
}

fn lane_center(graph: Rect, lane: usize, lane_width: f32) -> f32 {
    graph.left() + CELL_PAD + lane as f32 * lane_width + lane_width / 2.0
}

/// Returns whether a different commit was chosen. A second click on the
/// chosen commit changes nothing.
fn apply_click(click: RowClick, selected: &mut Option<String>, lit: &mut Option<String>) -> bool {
    match click {
        RowClick::Commit(oid) => {
            let chosen = selected.as_ref() != Some(&oid);
            *selected = Some(oid);
            chosen
        }
        RowClick::Author => {
            *selected = None;
            false
        }
        RowClick::Branch(name) => {
            toggle_lit(lit, name);
            *selected = None;
            false
        }
    }
}

/// Forgets a chosen commit that is no longer in `rows`. An empty table that
/// is still loading keeps it, so a reload does not snap back to the latest.
/// The sidebar is already drawn, so forgetting takes one more frame.
fn retain_selected(
    ctx: &egui::Context,
    selected: &mut Option<String>,
    rows: &[GraphRow],
    loading: bool,
) {
    let kept =
        |oid: &mut String| rows.iter().any(|row| row.oid == *oid) || (loading && rows.is_empty());
    if selected.take_if(|oid| !kept(oid)).is_some() {
        ctx.request_repaint();
    }
}

/// Lights `name`, or puts it out when it is the lit branch.
fn toggle_lit(lit: &mut Option<String>, name: String) {
    *lit = if lit.as_ref() == Some(&name) {
        None
    } else {
        Some(name)
    };
}

/// The lit branch and its lane color. A branch no row carries is forgotten.
fn lit_branch<'a>(name: &mut Option<String>, rows: &'a [GraphRow]) -> Option<LitBranch<'a>> {
    let found = name.as_ref().and_then(|name| {
        rows.iter()
            .flat_map(|row| &row.branches)
            .find(|branch| branch.name == *name)
    });
    let Some(branch) = found else {
        *name = None;
        return None;
    };
    Some(LitBranch {
        name: &branch.name,
        color: branch.color,
    })
}

/// Checked-out branch first, then the sidebar order the row already has.
fn ordered_branches(branches: &[GraphBranch]) -> Vec<&GraphBranch> {
    let mut order: Vec<_> = branches.iter().enumerate().collect();
    order.sort_by_key(|(index, branch)| (!branch.current, *index));
    order.into_iter().map(|(_, branch)| branch).collect()
}

struct BranchChip<'a> {
    rect: Rect,
    /// The branch drawn on the tag. A click lights this one, not the `+N` tips.
    branch: &'a GraphBranch,
    names: String,
    oid: &'a str,
    text: Arc<Galley>,
    plus: Option<Arc<Galley>>,
}

/// The label starts at the left of the branch column, under its title.
/// Several tips on one commit show the first name and a `+N`; the hover card
/// lists every name.
fn branch_chip<'a>(
    ui: &Ui,
    column: Rect,
    row: &'a GraphRow,
    palette: &Palette,
    font: &FontId,
) -> Option<BranchChip<'a>> {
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
        branch: primary,
        names,
        oid: &row.oid,
        text,
        plus,
    })
}

/// `true` when the tag was clicked.
/// `fade` is how far the tag's lane has lit up, from 0 to 1.
fn paint_branch_chip(ui: &mut Ui, chip: &BranchChip<'_>, palette: &Palette, fade: f32) -> bool {
    let color = palette.graph_color(chip.branch.color);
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
        painter.rect_filled(
            chip.rect,
            widgets::CHIP_RADIUS,
            chip_fill(palette, chip.branch.color, chip.branch.current, fade),
        );
        icons::paint_icon(&painter, icon_rect, Icon::GitBranch, color);
        let text_x = icon_rect.right() + CHIP_PAD;
        painter.galley(
            Pos2::new(text_x, chip.rect.center().y - chip.text.size().y / 2.0),
            chip.text.clone(),
            color,
        );
        if let Some(plus) = &chip.plus {
            painter.galley(
                Pos2::new(
                    chip.rect.right() - CHIP_PAD - plus.size().x,
                    chip.rect.center().y - plus.size().y / 2.0,
                ),
                plus.clone(),
                color,
            );
        }
    }
    // Painted text is invisible to accesskit unless the widget carries it.
    let response = ui
        .interact(
            chip.rect,
            ui.scope_id().with(("branch-label", chip.oid)),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, chip.names.as_str()));
    response.clicked()
}

fn chip_fill(palette: &Palette, color: usize, current: bool, fade: f32) -> Color32 {
    let boost = (f32::from(CHIP_LIT_BOOST) * fade).round() as u8;
    let alpha = palette.graph_chip(color, current).a().saturating_add(boost);
    glow_color(palette.graph_color(color), alpha)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// Width of the hash sample the rows below are computed with.
    const HASH_TEXT: f32 = 100.0;

    fn columns([branch, graph, hash, message, author]: [u16; 5]) -> HistoryColumns {
        HistoryColumns {
            branch,
            graph,
            hash,
            message,
            author,
        }
    }

    proptest! {
        #![proptest_config(crate::ui::test_support::proptest_config())]

        /// Each column is its share of the panel, or its minimum when that is
        /// larger, laid end to end. The lanes fit in the graph column, and
        /// changing one share never moves another column.
        #[test]
        #[expect(
            clippy::float_cmp,
            reason = "the layout returns one of these values, computed the same way, so they are equal to the bit"
        )]
        fn each_column_is_its_share_or_its_minimum(
            panel in -10.0_f32..4000.0,
            shares in proptest::array::uniform5(HistoryColumns::RANGE),
            lanes in 0_usize..64,
            hash in 0.0_f32..400.0,
            changed in 0_usize..5,
            value in HistoryColumns::RANGE,
        ) {
            let mins = column_mins(hash, lanes);
            let layout = layout_columns(panel, &columns(shares), mins, lanes);
            let mut x = 0.0;
            for column in Column::ALL {
                let index = column.index();
                let full = f32::from(HistoryColumns::FULL);
                let share = panel.max(0.0) * f32::from(shares[index]) / full;
                let (width, min) = (layout.width[index], mins[index]);
                let case = format!("{column:?} is {width}, share {share}, minimum {min}");
                prop_assert_eq!(layout.left[index], x, "{} starts off its neighbor", case);
                prop_assert!(width >= min && width >= share, "{case}");
                prop_assert!(width == share || width == min, "{case}");
                x += width;
            }
            prop_assert_eq!(layout.content_width, x.max(panel.max(0.0)));
            let room = layout.width[Column::Graph.index()] - 2.0 * CELL_PAD;
            let lane = layout.lane_width;
            prop_assert!((LANE_MIN..=LANE_MAX).contains(&lane), "lane width {lane}");
            let lanes_width = lanes.max(1) as f32 * lane;
            prop_assert!(lanes_width <= room + 0.01, "{lanes} lanes of {lane} in {room}");

            let mut moved = columns(shares);
            Column::ALL[changed].set(&mut moved, value);
            let after = layout_columns(panel, &moved, mins, lanes);
            for column in Column::ALL.into_iter().filter(|column| column.index() != changed) {
                let index = column.index();
                prop_assert_eq!(after.width[index], layout.width[index], "{:?} moved", column);
            }
        }
    }

    /// (panel, shares, lanes, the columns' sum, lane width). The defaults fill
    /// a wide panel exactly. Shares of 20 leave most of a wide panel free. A
    /// narrow panel keeps every minimum and scrolls. Forty lanes shrink to the
    /// narrowest lane, one grows to the widest. No panel at all still lays out
    /// every minimum.
    #[test]
    fn layouts_at_the_edges() {
        let defaults = HistoryColumns::default();
        for (panel, shares, lanes, sum, lane_width) in [
            (2000.0, defaults, 1, 2000.0, LANE_MAX),
            (4000.0, columns([20; 5]), 1, 816.0, LANE_MAX),
            (196.0, defaults, 2, 780.0, LANE_MIN),
            (600.0, defaults, 40, 1312.0, LANE_MIN),
            (0.0, defaults, 0, 766.0, LANE_MIN),
            (-5.0, defaults, 0, 766.0, LANE_MIN),
        ] {
            let case = format!("panel {panel}, {lanes} lanes, {shares:?}");
            let layout = layout_columns(panel, &shares, column_mins(HASH_TEXT, lanes), lanes);
            let total: f32 = layout.width.iter().sum();
            assert!(
                (total - sum).abs() < 0.01,
                "{case}: columns add up to {total}"
            );
            assert!(
                (layout.content_width - total.max(panel)).abs() < 0.01,
                "{case}: content is {}",
                layout.content_width
            );
            assert_eq!(layout.lane_width, lane_width, "{case}");
        }
    }

    /// (dragged width, minimum, panel, stored share). Only the dragged
    /// column's share changes.
    #[test]
    fn a_dragged_width_is_stored_as_a_share_of_the_panel() {
        let start = columns([100, 200, 300, 400, 500]);
        for (width, min, panel, stored) in [
            (500.0, 0.0, 1000.0, 500),
            (1.0, 0.0, 1000.0, 20),
            (5000.0, 0.0, 1000.0, 1000),
            (500.0, 0.0, 0.0, 20),
            (f32::NAN, 0.0, 1000.0, 20),
            (600.0, MESSAGE_MIN, 1000.0, 600),
            // On a panel that fits the minimum, the saved share is the one on
            // screen, also when the pointer went past the minimum.
            (MESSAGE_MIN, MESSAGE_MIN, 1660.0, 169),
            (100.0, MESSAGE_MIN, 1660.0, 169),
            // A 260-point panel cannot hold the 280-point message minimum.
            // Saving 280/260 as 1000 would make the column fill a wider
            // window later.
            (MESSAGE_MIN, MESSAGE_MIN, 260.0, 20),
            // A panel exactly as wide as the minimum still fits it.
            (MESSAGE_MIN, MESSAGE_MIN, MESSAGE_MIN, 1000),
        ] {
            assert_eq!(
                drag_column(start, Column::Message, width, min, panel),
                HistoryColumns {
                    message: stored,
                    ..start
                },
                "{width} of a {panel} panel, minimum {min}"
            );
        }
    }

    /// (branches: has a commit and is checked, detached HEAD, sentence).
    #[test]
    fn an_empty_history_says_why() {
        for (branches, detached, sentence) in [
            (&[][..], false, "No commits yet."),
            (&[(false, false)], false, "No commits yet."),
            (
                &[(true, false), (false, true)],
                false,
                "No branches selected.",
            ),
            (&[(true, false)], true, "No commits yet."),
            (&[(true, true)], false, "No commits yet."),
        ] {
            let listed: Vec<ListedBranch> = branches
                .iter()
                .map(|&(born, checked)| {
                    let mut listed = crate::ui::test_support::listed("b", checked);
                    listed.branch.oid = born.then(|| "a".repeat(40));
                    listed
                })
                .collect();
            assert_eq!(
                empty_history(&listed, detached),
                sentence,
                "{branches:?}, detached {detached}"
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
