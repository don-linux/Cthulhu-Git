//! Kittest coverage for the commit-history table: titles and their columns,
//! horizontal scroll, divider drag and reset, virtualization, long cells,
//! the empty and loading lines, choosing a commit (click, Up and Down,
//! reloads), branch tags and the lit branch, the author card, View changes,
//! copying the hash, and every interface face.

use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cthulhu_git::git::{
    CommitFile, CommitHover, CommitStats, GraphBranch, GraphCommit, GraphRow, GraphTip,
    HistoryGraph, Person, SHORT_OID_LEN, layout_graph,
};
use cthulhu_git::github::{GitHubRemote, GitHubRepo, HttpError, HttpResponse, Transport};
use cthulhu_git::settings::HistoryColumns;
use eframe::egui::accesskit::{Role, Toggled};
use eframe::egui::output::OutputCommand;
use eframe::egui::{self, Modifiers, MouseWheelUnit, PointerButton, Pos2, TouchPhase};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};

use super::avatars::AvatarService;
use super::fonts::{FontService, UI_FACES};
use super::history::GLOW_FRAME;
use super::hover::State;
use super::repo_view::{self, ViewState};
use super::test_support::{
    FixtureCommit, bar_buttons, describe_action, describe_actions, opened, opened_graph, painted,
    push_to_github, read_diff, store_hover,
};
use super::theme;
use super::{Action, OpenedRepo, changes};

const PIXELS_PER_POINT: f32 = 1.0;
const HEIGHT: f32 = 640.0;
/// The app's minimum inner size (`main.rs`), the smallest window of the width table.
const MIN_WINDOW: egui::Vec2 = egui::Vec2::new(520.0, 400.0);
/// Titles and cells are aligned when their left edges differ by at most a point.
const TOL: f32 = 1.0;
const TITLES: [&str; 5] = ["Branch", "Graph", "Commit Hash", "Commit Message", "Author"];

struct Screen {
    repo: OpenedRepo,
    columns: HistoryColumns,
    branches_open: bool,
    detail_open: bool,
    /// This repository's history graph is still being read.
    history_loading: bool,
    actions: Vec<Action>,
    avatars: AvatarService,
    /// The bundled interface face to install, as the app does each frame.
    /// `None` keeps egui's own fonts.
    face: Option<&'static str>,
    fonts: FontService,
}

struct RowText {
    summary: String,
    short_oid: String,
    author: String,
    branch: String,
}

struct Edge {
    title: &'static str,
    title_left: f32,
    content_left: f32,
}

fn screen(
    repo: OpenedRepo,
    columns: HistoryColumns,
    branches_open: bool,
    detail_open: bool,
) -> Screen {
    Screen {
        repo,
        columns,
        branches_open,
        detail_open,
        history_loading: false,
        actions: Vec::new(),
        avatars: AvatarService::disabled(),
        face: None,
        fonts: FontService::default(),
    }
}

fn harness(size: egui::Vec2, screen: Screen) -> Harness<'static, Screen> {
    harness_from(Harness::builder(), size, screen)
}

fn harness_from(
    builder: HarnessBuilder<Screen>,
    size: egui::Vec2,
    screen: Screen,
) -> Harness<'static, Screen> {
    builder
        .with_size(size)
        .with_pixels_per_point(PIXELS_PER_POINT)
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, screen| {
                if let Some(face) = screen.face {
                    screen.fonts.sync(ui.ctx(), Some(face), None);
                }
                theme::apply(ui.ctx(), theme::DEFAULT_THEME);
                let produced = repo_view::show(
                    ui,
                    &mut screen.repo,
                    &ViewState {
                        error: None,
                        branches_open: screen.branches_open,
                        detail_open: screen.detail_open,
                        terminal_open: false,
                        syncing: None,
                        columns: screen.columns,
                        history_loading: screen.history_loading,
                        busy: false,
                    },
                    &mut screen.avatars,
                );
                for action in &produced {
                    match action {
                        Action::SetHistoryColumns(columns) => screen.columns = *columns,
                        Action::ToggleDetailSidebar => {
                            screen.detail_open = !screen.detail_open;
                        }
                        _ => {}
                    }
                }
                screen.actions.extend(produced);
            },
            screen,
        )
}

fn person(name: &str, email: &str) -> Person {
    Person::new(name, email)
}

fn short_oid(oid: &str) -> &str {
    &oid[..oid.len().min(SHORT_OID_LEN)]
}

/// Branch list and latest commit are already known; the graph has no rows.
///
/// Opening a repository installs the current branch, which already has
/// commits, before the history worker fills the table. With
/// `history_loading` the empty table is still opening. Without it, the same
/// empty table is "No commits yet."
fn opened_while_history_loads(name: &str) -> OpenedRepo {
    let mut repo = opened(
        name,
        &[FixtureCommit {
            oid: "0123456789abcdef0123456789abcdef01234567".to_owned(),
            summary: "field notes from the estuary".to_owned(),
        }],
        false,
    );
    repo.graph = HistoryGraph::default();
    repo
}

fn one_commit(summary: &str) -> OpenedRepo {
    opened(
        summary,
        &[FixtureCommit {
            oid: "0123456789abcdef0123456789abcdef01234567".to_owned(),
            summary: summary.to_owned(),
        }],
        false,
    )
}

fn row_text(repo: &OpenedRepo) -> RowText {
    let row = &repo.graph.rows[0];
    RowText {
        summary: row.summary.clone(),
        short_oid: short_oid(&row.oid).to_owned(),
        author: std::iter::once(row.author.name.as_str())
            .chain(row.co_authors.iter().map(|person| person.name.as_str()))
            .collect::<Vec<_>>()
            .join(", "),
        branch: row
            .branches
            .iter()
            .map(|branch| branch.name.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn message_min() -> f32 {
    super::history::column_mins(0.0, 1)[super::history::Column::Message as usize]
}

fn label_rects(harness: &Harness<'_, Screen>, exact: &str) -> Vec<egui::Rect> {
    harness
        .query_all_by_role(Role::Label)
        .filter(|node| node.value().as_deref() == Some(exact))
        .map(|node| node.rect())
        .collect()
}

fn brief(value: &str) -> String {
    let mut chars = value.chars();
    let short: String = chars.by_ref().take(48).collect();
    if chars.next().is_some() {
        format!("{short}…")
    } else {
        short
    }
}

fn labels(harness: &Harness<'_, Screen>) -> String {
    let mut lines: Vec<_> = harness
        .query_all_by_role(Role::Label)
        .map(|node| {
            let rect = node.rect();
            format!(
                "{:?} @ ({:.1}, {:.1})",
                brief(&node.value().unwrap_or_default()),
                rect.left(),
                rect.center().y
            )
        })
        .collect();
    let total = lines.len();
    lines.truncate(30);
    if total > lines.len() {
        lines.push(format!("… {total} labels"));
    }
    lines.join("\n")
}

fn header_row(harness: &Harness<'_, Screen>) -> Vec<(&'static str, egui::Rect)> {
    // "Author" is also the detail sidebar's caption. Every other title is
    // unique, so its row identifies the history header.
    let anchor_y = TITLES.iter().find_map(|title| {
        if *title == "Author" {
            return None;
        }
        label_rects(harness, title)
            .into_iter()
            .next()
            .map(|rect| rect.center().y)
    });
    let Some(anchor_y) = anchor_y else {
        return Vec::new();
    };
    TITLES
        .into_iter()
        .filter_map(|title| {
            label_rects(harness, title)
                .into_iter()
                .find(|rect| (rect.center().y - anchor_y).abs() <= 6.0)
                .map(|rect| (title, rect))
        })
        .collect()
}

fn header_names(headers: &[(&'static str, egui::Rect)]) -> String {
    headers
        .iter()
        .map(|(name, rect)| format!("{name}@{:.1}", rect.left()))
        .collect::<Vec<_>>()
        .join(" ")
}

fn column_text<'a>(title: &str, row: &'a RowText) -> Option<&'a str> {
    match title {
        "Branch" => Some(&row.branch),
        "Commit Hash" => Some(&row.short_oid),
        "Commit Message" => Some(&row.summary),
        "Author" => Some(&row.author),
        _ => None,
    }
}

fn closest_x(rects: &[egui::Rect], title_left: f32) -> Option<egui::Rect> {
    rects.iter().copied().min_by(|left, right| {
        (left.left() - title_left)
            .abs()
            .total_cmp(&(right.left() - title_left).abs())
    })
}

/// The history's branch tags: toggle buttons named after their branches.
fn chip_rects(harness: &Harness<'_, Screen>, names: &str) -> Vec<egui::Rect> {
    harness
        .query_all_by_role_and_label(Role::Button, names)
        .filter(|node| node.accesskit_node().toggled().is_some())
        .map(|node| node.rect())
        .collect()
}

/// Names of the branch tags that are lit.
fn lit_tags(harness: &Harness<'_, Screen>) -> Vec<String> {
    harness
        .query_all_by_role(Role::Button)
        .filter(|node| node.accesskit_node().toggled() == Some(Toggled::True))
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

fn content_rect(
    harness: &Harness<'_, Screen>,
    text: &str,
    title: egui::Rect,
    row_y: Option<f32>,
) -> egui::Rect {
    nearest_cell(harness, label_rects(harness, text), text, title, row_y)
}

fn chip_rect(
    harness: &Harness<'_, Screen>,
    names: &str,
    title: egui::Rect,
    row_y: Option<f32>,
) -> egui::Rect {
    nearest_cell(harness, chip_rects(harness, names), names, title, row_y)
}

fn nearest_cell(
    harness: &Harness<'_, Screen>,
    rects: Vec<egui::Rect>,
    text: &str,
    title: egui::Rect,
    row_y: Option<f32>,
) -> egui::Rect {
    let filtered: Vec<_> = match row_y {
        Some(row_y) => rects
            .into_iter()
            .filter(|rect| (rect.center().y - row_y).abs() <= 22.0)
            .collect(),
        None => rects
            .into_iter()
            .filter(|rect| rect.center().y >= title.bottom() - 2.0)
            .collect(),
    };
    closest_x(&filtered, title.left()).unwrap_or_else(|| {
        panic!(
            "no cell {text:?} for a title at ({:.1}, {:.1})\n{}",
            title.left(),
            title.center().y,
            labels(harness)
        )
    })
}

/// Visible titles, in canonical order, and the left edge of each text cell.
/// Graph has no text label; it is ordered between the branch chip and the hash.
fn aligned_edges(
    harness: &Harness<'_, Screen>,
    case: &str,
    row: &RowText,
    prefix: bool,
    author_off_screen: bool,
) -> Vec<Edge> {
    let headers = header_row(harness);
    assert!(
        !headers.is_empty(),
        "{case}: no history titles\n{}",
        labels(harness)
    );
    let names: Vec<_> = headers.iter().map(|(name, _)| *name).collect();
    let mut previous = -1isize;
    for name in &names {
        let index = TITLES
            .iter()
            .position(|title| title == name)
            .unwrap()
            .cast_signed();
        assert!(
            index > previous,
            "{case}: titles out of order: {}",
            header_names(&headers)
        );
        previous = index;
    }
    if prefix {
        let end = TITLES
            .iter()
            .position(|title| *title == names[names.len() - 1])
            .unwrap();
        assert_eq!(
            names.as_slice(),
            &TITLES[..=end],
            "{case}: visible titles should be a left-to-right prefix ({})",
            header_names(&headers)
        );
    }
    if author_off_screen {
        assert!(
            !names.contains(&"Author"),
            "{case}: Author should sit past the right edge, visible {}",
            header_names(&headers)
        );
    }
    for pair in headers.windows(2) {
        assert!(
            pair[0].1.left() < pair[1].1.left(),
            "{case}: {} is not left of {} ({})",
            pair[0].0,
            pair[1].0,
            header_names(&headers)
        );
    }

    let mut row_y = None;
    let mut edges = Vec::new();
    for (name, title) in &headers {
        let Some(text) = column_text(name, row) else {
            continue;
        };
        let content = if *name == "Branch" {
            chip_rect(harness, text, *title, row_y)
        } else {
            content_rect(harness, text, *title, row_y)
        };
        row_y.get_or_insert(content.center().y);
        assert!(
            (title.left() - content.left()).abs() <= TOL,
            "{case}: {name} title starts at {:.2} but its cell at {:.2}",
            title.left(),
            content.left()
        );
        assert!(
            title.bottom() <= content.top() + TOL,
            "{case}: {name} title bottom {:.2} should sit above its cell {:.2}",
            title.bottom(),
            content.top()
        );
        edges.push(Edge {
            title: name,
            title_left: title.left(),
            content_left: content.left(),
        });
    }

    if let (Some(branch), Some(graph), Some(hash)) = (
        headers.iter().find(|(name, _)| *name == "Branch"),
        headers.iter().find(|(name, _)| *name == "Graph"),
        headers.iter().find(|(name, _)| *name == "Commit Hash"),
    ) {
        let chip = chip_rect(harness, &row.branch, branch.1, row_y);
        let hash_cell = content_rect(harness, &row.short_oid, hash.1, row_y);
        let graph_column_left = graph.1.left() - super::history::CELL_PAD;
        assert!(
            chip.right() <= graph_column_left + TOL,
            "{case}: branch chip right {:.2} crosses the graph column at {graph_column_left:.2}",
            chip.right()
        );
        assert!(
            graph.1.left() < hash_cell.left(),
            "{case}: graph title {:.2} is not left of the hash {:.2}",
            graph.1.left(),
            hash_cell.left()
        );
    }
    edges
}

fn pointer_over_history(harness: &Harness<'_, Screen>, height: f32) -> Pos2 {
    let headers = header_row(harness);
    let title = headers
        .iter()
        .find(|(name, _)| *name == "Commit Hash" || *name == "Branch" || *name == "Graph")
        .map_or_else(
            || panic!("no visible column\n{}", labels(harness)),
            |(_, rect)| *rect,
        );
    // A few points into the title keeps the pointer over the history body
    // and off the sidebars, below the single commit row.
    Pos2::new(title.left() + 8.0, height - 120.0)
}

/// Wheel by `delta` points. `Start` then `Move` makes egui apply it on this
/// frame instead of smoothing a notch over later frames. Negative x scrolls
/// the table to the right, negative y scrolls it down.
fn wheel(harness: &mut Harness<'_, Screen>, at: Pos2, delta: egui::Vec2) {
    move_pointer(harness, at);
    harness.input_mut().events.push(egui::Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Unknown,
        delta: egui::Vec2::ZERO,
        phase: TouchPhase::Start,
        modifiers: Modifiers::default(),
    });
    harness.input_mut().events.push(egui::Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Unknown,
        delta,
        phase: TouchPhase::Move,
        modifiers: Modifiers::default(),
    });
    harness.step();
}

fn move_pointer(harness: &mut Harness<'_, Screen>, at: Pos2) {
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(at));
}

fn set_button(harness: &mut Harness<'_, Screen>, at: Pos2, pressed: bool) {
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    });
}

fn drag(harness: &mut Harness<'_, Screen>, from: Pos2, to: Pos2) {
    move_pointer(harness, from);
    harness.step();
    set_button(harness, from, true);
    harness.step();
    for step in 1..=4 {
        let t = step as f32 / 4.0;
        move_pointer(harness, from + (to - from) * t);
        harness.step();
    }
    set_button(harness, to, false);
    harness.step();
    // `history::show` reads the divider's response from the previous frame,
    // so the release is turned into `SetHistoryColumns` one frame later.
    harness.step();
}

fn click_at(harness: &mut Harness<'_, Screen>, at: Pos2) {
    move_pointer(harness, at);
    set_button(harness, at, true);
    set_button(harness, at, false);
    harness.step();
}

fn double_click_at(harness: &mut Harness<'_, Screen>, at: Pos2) {
    click_at(harness, at);
    click_at(harness, at);
}

fn take_column_change(harness: &mut Harness<'_, Screen>) -> HistoryColumns {
    let actions = std::mem::take(&mut harness.state_mut().actions);
    let changes: Vec<_> = actions
        .iter()
        .filter_map(|action| match action {
            Action::SetHistoryColumns(columns) => Some(*columns),
            _ => None,
        })
        .collect();
    assert_eq!(
        changes.len(),
        1,
        "expected one SetHistoryColumns, actions: {}",
        describe_actions(&actions)
    );
    let others: Vec<_> = actions
        .iter()
        .filter(|action| !matches!(action, Action::SetHistoryColumns(_)))
        .map(describe_action)
        .collect();
    assert!(
        others.is_empty(),
        "unexpected actions beside SetHistoryColumns: {}",
        others.join(", ")
    );
    changes[0]
}

fn title_left(headers: &[(&'static str, egui::Rect)], name: &str) -> f32 {
    headers
        .iter()
        .find(|(title, _)| *title == name)
        .unwrap_or_else(|| panic!("missing title {name}: {}", header_names(headers)))
        .1
        .left()
}

/// Panel width implied by the default message share. Title gaps are the
/// column widths; the author divider's grab shifts inward on the panel edge.
fn panel_width(headers: &[(&'static str, egui::Rect)]) -> f32 {
    let defaults = HistoryColumns::default();
    let message = title_left(headers, "Author") - title_left(headers, "Commit Message");
    let panel = message * 1000.0 / f32::from(defaults.message);
    let branch = title_left(headers, "Graph") - title_left(headers, "Branch");
    let expected_branch = panel * f32::from(defaults.branch) / 1000.0;
    assert!(
        (branch - expected_branch).abs() <= TOL,
        "branch width {branch:.2} does not match its default share of panel {panel:.2}"
    );
    panel
}

fn assert_left_titles_stayed(
    before: &[(&'static str, egui::Rect)],
    after: &[(&'static str, egui::Rect)],
) {
    for name in ["Branch", "Graph", "Commit Hash", "Commit Message"] {
        let earlier = title_left(before, name);
        let later = title_left(after, name);
        assert!(
            (earlier - later).abs() <= TOL,
            "{name} title moved from {earlier:.2} to {later:.2}"
        );
    }
}

fn assert_scrolled_together(before: &[Edge], after: &[Edge], expect_movement: bool) {
    let mut compared = 0usize;
    for earlier in before {
        let Some(later) = after.iter().find(|edge| edge.title == earlier.title) else {
            continue;
        };
        assert!(
            (later.title_left - later.content_left).abs() <= TOL,
            "{} drifted: title {:.2}, cell {:.2}",
            later.title,
            later.title_left,
            later.content_left
        );
        let title_delta = later.title_left - earlier.title_left;
        let content_delta = later.content_left - earlier.content_left;
        assert!(
            (title_delta - content_delta).abs() <= TOL,
            "{} title moved {:.2} but its cell moved {:.2}",
            earlier.title,
            title_delta,
            content_delta
        );
        if expect_movement {
            assert!(
                title_delta < -TOL,
                "{} should have moved left when the table scrolled right (delta {title_delta:.2})",
                earlier.title
            );
        }
        compared += 1;
    }
    assert!(
        compared >= 1,
        "no column was visible both before and after the scroll"
    );
}

#[test]
fn titles_line_up_with_their_cells_at_several_widths() {
    let summary = "field notes from the estuary";
    for size in [
        egui::vec2(2600.0, HEIGHT),
        egui::vec2(1400.0, HEIGHT),
        egui::vec2(900.0, HEIGHT),
        MIN_WINDOW,
    ] {
        let width = size.x;
        for branches_open in [false, true] {
            for detail_open in [false, true] {
                let repo = one_commit(summary);
                let row = row_text(&repo);
                let harness = harness(
                    size,
                    screen(repo, HistoryColumns::default(), branches_open, detail_open),
                );
                let case = format!("size {size:?}, branches {branches_open}, detail {detail_open}");
                let _ = aligned_edges(
                    &harness,
                    &case,
                    &row,
                    true,
                    (width - 900.0).abs() < 0.5 && branches_open && detail_open,
                );
                // aligned_edges checks only the titles it finds. At these
                // widths three fit, so one lost from the header shows.
                if width >= 1400.0 {
                    let titles = header_row(&harness);
                    assert!(titles.len() >= 3, "{case}: only {}", header_names(&titles));
                }
                assert!(
                    painted_counts(&harness).is_empty(),
                    "{case}: one author on one branch hides nobody"
                );
            }
        }
    }
}

/// With both sidebars open and the default widths, every column is in view
/// from a 1280-point window up. A divider out of view is not there to grab.
#[test]
fn every_default_column_is_in_view_between_both_sidebars() {
    for case @ (width, lanes) in [(1280.0, 1), (1280.0, 4), (1440.0, 1), (1920.0, 1)] {
        let mut repo = one_commit("field notes from the estuary");
        repo.graph.columns = lanes;
        let harness = harness(
            egui::vec2(width, HEIGHT),
            screen(repo, HistoryColumns::default(), true, true),
        );
        for title in TITLES {
            assert!(
                harness.query_by_label(&format!("Resize {title}")).is_some(),
                "{case:?}: {title} runs past the panel ({})",
                header_names(&header_row(&harness))
            );
        }
    }
}

/// Both sidebars on a 900px window force the minimums past the panel, so the
/// table can actually scroll sideways.
#[test]
fn titles_stay_aligned_while_the_history_scrolls_right() {
    let repo = one_commit("field notes from the estuary");
    let row = row_text(&repo);
    let mut harness = harness(
        egui::vec2(900.0, HEIGHT),
        screen(repo, HistoryColumns::default(), true, true),
    );
    let before = aligned_edges(&harness, "before scroll", &row, true, true);
    let at = pointer_over_history(&harness, HEIGHT);
    wheel(&mut harness, at, egui::vec2(-80.0, 0.0));
    // The wheel changes the scroll offset after the rows are placed, and the
    // header uses that same placement. Titles and cells must still agree on
    // this frame; the movement shows up on the next one.
    let during = aligned_edges(&harness, "wheel frame", &row, false, false);
    assert_scrolled_together(&before, &during, false);
    // One more frame paints the rows at the offset the header just adopted.
    move_pointer(&mut harness, Pos2::new(2.0, 2.0));
    harness.step();
    let after = aligned_edges(&harness, "after scroll", &row, false, false);
    assert_scrolled_together(&before, &after, true);
}

/// One commit on a 1700 px window, wide enough that no column is at its
/// minimum.
fn wide_history(columns: HistoryColumns) -> Harness<'static, Screen> {
    harness(
        egui::vec2(1700.0, HEIGHT),
        screen(
            one_commit("field notes from the estuary"),
            columns,
            false,
            false,
        ),
    )
}

#[test]
fn dragging_the_message_divider_widens_only_that_column() {
    let mut harness = wide_history(HistoryColumns::default());
    let before = header_row(&harness);
    let panel = panel_width(&before);
    for (title, text) in [
        ("Commit Hash", "0123456789ab"),
        ("Commit Message", "field notes from the estuary"),
    ] {
        let left = title_left(&before, title);
        let painted = painted_text(&harness, text);
        let cell = painted
            .iter()
            .find(|painted| (painted.bounds.left() - left).abs() <= TOL)
            .unwrap_or_else(|| panic!("{text:?} is not painted under {title}"));
        assert!(
            !cell.elided && cell.clip.contains_rect(cell.bounds),
            "{text:?} is cut on a 1700 px window"
        );
    }
    let from = harness
        .get_by_label("Resize Commit Message")
        .rect()
        .center();
    harness.state_mut().actions.clear();
    drag(&mut harness, from, from + egui::vec2(120.0, 0.0));

    let changed = take_column_change(&mut harness);
    let defaults = HistoryColumns::default();
    assert_eq!(changed.branch, defaults.branch);
    assert_eq!(changed.graph, defaults.graph);
    assert_eq!(changed.hash, defaults.hash);
    assert_eq!(changed.author, defaults.author);
    assert!(
        changed.message > defaults.message,
        "message per-mille {} should grow past {}",
        changed.message,
        defaults.message
    );

    let after = header_row(&harness);
    assert_left_titles_stayed(&before, &after);
    let moved = title_left(&after, "Author") - title_left(&before, "Author");
    let slop = panel / 1000.0 + TOL;
    assert!(
        (moved - 120.0).abs() <= slop,
        "Author moved {moved:.2}px when the divider moved 120px (panel {panel:.1}, slop {slop:.2})"
    );
}

/// The last divider usually sits on the panel's right edge, and all of its
/// grab zone stays inside the panel. A divider scrolled past that edge has
/// none there, but one dragged past it still ends in a resize.
#[test]
fn the_last_divider_is_grabbed_inside_the_panel_edge() {
    // (case, window width, both sidebars, press this far left of the panel's
    // right, drag, resizes). The scrolled table sits at its minimums, so only
    // a wider column would show a grabbed divider.
    for (case, width, sidebars, inset, drag_x, resizes) in [
        ("right - 7", 1700.0, false, 7.0, -40.0, true),
        ("right - 1", 1700.0, false, 1.0, -40.0, true),
        (
            "right - 7, released past the edge",
            1700.0,
            false,
            7.0,
            120.0,
            true,
        ),
        ("scrolled table, right - 4", 800.0, true, 4.0, 120.0, false),
    ] {
        let mut harness = harness(
            egui::vec2(width, HEIGHT),
            screen(
                one_commit("field notes from the estuary"),
                HistoryColumns::default(),
                sidebars,
                sidebars,
            ),
        );
        let headers = header_row(&harness);
        let right = if sidebars {
            // The table is wider than the panel: the message title is cut
            // where the panel ends.
            painted_text(&harness, "Commit Message")
                .into_iter()
                .find(|title| title.clip.right() < title.bounds.right())
                .unwrap_or_else(|| panic!("{case:?}: the table fits the panel"))
                .clip
                .right()
        } else {
            title_left(&headers, "Branch") - super::history::CELL_PAD + panel_width(&headers)
        };
        let at = Pos2::new(right - inset, headers[0].1.center().y);
        // egui also takes a press up to a few points off a widget, which
        // would blur where the zone ends.
        harness
            .ctx
            .all_styles_mut(|style| style.interaction.interact_radius = 0.0);
        harness.state_mut().actions.clear();
        drag(&mut harness, at, at + egui::vec2(drag_x, 0.0));
        if resizes {
            let changed = take_column_change(&mut harness);
            assert_ne!(
                changed.author,
                HistoryColumns::default().author,
                "{case:?}: the press did not take the Author divider"
            );
        } else {
            let actions = &harness.state().actions;
            assert!(
                actions.is_empty(),
                "{case:?}: {}",
                describe_actions(actions)
            );
        }
    }
}

/// A column pushed against its minimum stays there, however far the pointer
/// goes, and stores the smallest share.
#[test]
fn dragging_below_the_minimum_stops_at_it() {
    let mut harness = wide_history(HistoryColumns::default());
    let before = header_row(&harness);
    let minimum = message_min();
    let from = harness
        .get_by_label("Resize Commit Message")
        .rect()
        .center();
    let column_left = title_left(&before, "Commit Message") - super::history::CELL_PAD;
    let to = Pos2::new(column_left - 80.0, from.y);
    harness.state_mut().actions.clear();
    drag(&mut harness, from, to);

    let changed = take_column_change(&mut harness);
    assert_eq!(
        changed,
        HistoryColumns {
            message: *HistoryColumns::RANGE.start(),
            ..HistoryColumns::default()
        }
    );
    let after = header_row(&harness);
    assert_left_titles_stayed(&before, &after);
    let width = title_left(&after, "Author") - title_left(&after, "Commit Message");
    assert!(
        (width - minimum).abs() <= TOL,
        "the message column is {width:.2}px, its minimum {minimum:.1}px"
    );
}

#[test]
fn double_clicking_a_divider_resets_only_that_column() {
    let columns = HistoryColumns {
        branch: 160,
        graph: 100,
        hash: 120,
        message: 520,
        author: 160,
    };
    let mut harness = wide_history(columns);
    let before = header_row(&harness);
    let at = harness
        .get_by_label("Resize Commit Message")
        .rect()
        .center();
    harness.state_mut().actions.clear();
    move_pointer(&mut harness, at);
    harness.step();
    click_at(&mut harness, at);
    click_at(&mut harness, at);
    // The double-click is on the second click's response, which `show` reads
    // on the following frame and paints in the same pass.
    harness.step();

    let changed = take_column_change(&mut harness);
    assert_eq!(
        changed,
        HistoryColumns {
            message: HistoryColumns::default().message,
            ..columns
        }
    );

    let after = header_row(&harness);
    assert_left_titles_stayed(&before, &after);
    let before_width = title_left(&before, "Author") - title_left(&before, "Commit Message");
    let after_width = title_left(&after, "Author") - title_left(&after, "Commit Message");
    let expected = before_width * f32::from(HistoryColumns::default().message) / 520.0;
    assert!(
        (after_width - expected).abs() <= before_width * 0.02 + 2.0,
        "reset message width {after_width:.1}px, expected about {expected:.1}px from {before_width:.1}px"
    );
    let author_delta = title_left(&after, "Author") - title_left(&before, "Author");
    assert!(
        author_delta < -20.0,
        "Author should move left when the message column resets, moved {author_delta:.1}"
    );
}

/// A thousand commits named `row-0000` on.
fn a_thousand_commits() -> OpenedRepo {
    let commits: Vec<FixtureCommit> = (0..1000)
        .map(|index| FixtureCommit {
            oid: format!("{index:040x}"),
            summary: format!("row-{index:04}"),
        })
        .collect();
    opened("bulk-history", &commits, true)
}

/// The numbers of the [`a_thousand_commits`] rows that are drawn.
fn shown_rows(harness: &Harness<'_, Screen>) -> Vec<usize> {
    harness
        .query_all_by_role(Role::Label)
        .filter_map(|node| node.value()?.strip_prefix("row-")?.parse().ok())
        .collect()
}

/// Only the rows in view exist as widgets, before and after the table
/// scrolls.
#[test]
fn a_thousand_commits_show_the_cap_and_only_the_rows_in_view() {
    let repo = a_thousand_commits();
    let row = row_text(&repo);
    let mut harness = history_window(repo, false);
    assert!(
        harness
            .query_by_label_contains("Commit history (1000+)")
            .is_some()
    );
    assert!(
        harness
            .query_by_label_contains("Showing the latest 1000 commits.")
            .is_some()
    );
    let _ = aligned_edges(&harness, "virtualized history", &row, true, false);
    let rendered = harness.query_all_by_label_contains("row-").count();
    assert!(
        (1..40).contains(&rendered),
        "expected a few dozen message labels, found {rendered}"
    );
    assert!(harness.query_by_label("row-0000").is_some());
    assert!(harness.query_by_label("row-0400").is_none());
    assert!(harness.query_by_label("row-0999").is_none());

    harness.run_steps(2);
    let at = Pos2::new(505.0, HEIGHT / 2.0);
    move_pointer(&mut harness, at);
    harness.step();
    for _ in 0..20 {
        wheel(&mut harness, at, egui::vec2(0.0, -400.0));
    }
    for _ in 0..40 {
        harness.step();
    }
    let shown = shown_rows(&harness);
    assert!(
        (1..40).contains(&shown.len()),
        "expected a few dozen message labels, found {}\n{}",
        shown.len(),
        labels(&harness)
    );
    let first = *shown.iter().min().unwrap();
    assert!(
        first >= 100,
        "scrolled down, the table still shows row-{first:04}\n{}",
        labels(&harness)
    );
    let span = shown.iter().max().unwrap() - first;
    assert!(
        span < 40,
        "the shown rows are not one window: row-{first:04} .. +{span}\n{}",
        labels(&harness)
    );
}

/// The author card scrolls too. While the pointer rests on the Author column
/// the wheel moves the table, and once it stops the card is the one of the
/// commit under the pointer.
#[test]
fn the_wheel_scrolls_the_history_with_the_pointer_on_an_author() {
    // (points past the end of the row the pointer comes from, points per
    // turn, frames until the next turn). The first points past a row lead to
    // its card.
    const CASES: [(f32, f32, usize); 4] = [
        (-10.0, 7.0, 0),
        (-10.0, 30.0, 1),
        (-10.0, 45.0, 12),
        (2.0, 30.0, 1),
    ];
    for case in CASES {
        let (past, delta, rest) = case;
        let mut harness = history_window(a_thousand_commits(), false);
        let author = header_title(&harness, "Author").center().x;
        let message = header_title(&harness, "Commit Message").left();
        // The card repeats the message, outside the message column.
        let row_y = |harness: &Harness<'_, Screen>, row: usize| {
            label_rects(harness, &format!("row-{row:04}"))
                .into_iter()
                .find(|rect| (rect.left() - message).abs() <= TOL)
                .map(|rect| rect.center().y)
        };
        let start = 4;
        let [from, next] = [start, start + 1].map(|row| row_y(&harness, row).expect("a row"));
        move_pointer(&mut harness, Pos2::new(author, from));
        harness.run_steps(12);
        harness.get_by_label(&format!("{start:040x}"));
        let at = Pos2::new(author, f32::midpoint(from, next) + past);
        move_pointer(&mut harness, at);
        harness.run_steps(12);
        for _ in 0..(1000.0 / delta) as usize {
            wheel(&mut harness, at, egui::vec2(0.0, -delta));
            harness.run_steps(rest);
        }
        harness.run_steps(12);
        let (_, end) = shown_rows(&harness)
            .into_iter()
            .filter_map(|row| Some(((row_y(&harness, row)? - at.y).abs() as i32, row)))
            .min()
            .expect("a row");
        // A row is well under 100 points tall.
        assert!(
            end >= start + 10,
            "{case:?}: the wheel left the table at row {end}, from {start}"
        );
        assert!(
            harness.query_by_label(&format!("{end:040x}")).is_some(),
            "{case:?}: no card for row {end}"
        );
    }
}

#[test]
fn long_cells_stay_inside_their_columns() {
    let oid = "abcdef0123456789abcdef0123456789abcdef01";
    let summary = format!("{}{}", "字".repeat(80), "W".repeat(400));
    let branch_names = [
        format!("feature/{}", "m".repeat(400)),
        format!("topic/{}", "n".repeat(300)),
        format!("wip/{}", "p".repeat(300)),
        format!("experiment/{}", "q".repeat(300)),
    ];
    let author = person(
        "Ada Lovelace of the Analytical Engine",
        "ada@example.invalid",
    );
    let co_authors: Vec<Person> = (0..8)
        .map(|index| {
            person(
                &format!("Co-author {index} with an unnecessarily long display name"),
                &format!("co{index}@example.invalid"),
            )
        })
        .collect();
    let branches = branch_names
        .iter()
        .enumerate()
        .map(|(index, name)| GraphBranch {
            name: name.clone(),
            color: index,
            current: index == 0,
        })
        .collect::<Vec<_>>();
    let graph = HistoryGraph {
        rows: vec![GraphRow {
            oid: oid.to_owned(),
            summary: summary.clone(),
            author: author.clone(),
            co_authors: co_authors.clone(),
            branches,
            made_on: None,
            merged: Vec::new(),
            commit_lane: 0,
            commit_color: 0,
            commit_line: 0,
            traces: Vec::new(),
        }],
        truncated: false,
        columns: 1,
        tips_left_out: 0,
    };
    let repo = opened_graph("long-cells", graph);
    let row = row_text(&repo);
    // Shares of 20 sit under the minimum of every text column, so each one is
    // as narrow as it is allowed to be and the long text has to be elided.
    let columns = HistoryColumns {
        branch: 20,
        graph: 20,
        hash: 20,
        message: 20,
        author: 20,
    };
    // No bundled face has 字. The app draws it from the system fonts, which
    // this harness does not load, so the missing glyph is tofu as wide as
    // a character to elide.
    let harness = harness_from(
        Harness::builder().allow_missing_glyphs(),
        egui::vec2(1600.0, HEIGHT),
        screen(repo, columns, false, false),
    );
    let headers = header_row(&harness);
    assert_eq!(
        headers.len(),
        TITLES.len(),
        "narrow shares on a wide window should still show every title: {}",
        header_names(&headers)
    );
    let _ = aligned_edges(&harness, "long cells", &row, true, false);

    let branch = title_left(&headers, "Branch");
    let graph = title_left(&headers, "Graph");
    let message = title_left(&headers, "Commit Message");
    let author_title = title_left(&headers, "Author");
    let author_edge = harness.get_by_label("Resize Author").rect().center().x;
    let row_y = content_rect(
        &harness,
        &row.summary,
        headers
            .iter()
            .find(|(name, _)| *name == "Commit Message")
            .unwrap()
            .1,
        None,
    )
    .center()
    .y;

    let chip = chip_rect(
        &harness,
        &row.branch,
        headers
            .iter()
            .find(|(name, _)| *name == "Branch")
            .unwrap()
            .1,
        Some(row_y),
    );
    let hash_cell = content_rect(
        &harness,
        &row.short_oid,
        headers
            .iter()
            .find(|(name, _)| *name == "Commit Hash")
            .unwrap()
            .1,
        Some(row_y),
    );
    let message_cell = content_rect(
        &harness,
        &row.summary,
        headers
            .iter()
            .find(|(name, _)| *name == "Commit Message")
            .unwrap()
            .1,
        Some(row_y),
    );
    let author_cell = content_rect(
        &harness,
        &row.author,
        headers
            .iter()
            .find(|(name, _)| *name == "Author")
            .unwrap()
            .1,
        Some(row_y),
    );

    let graph_left = graph - super::history::CELL_PAD;
    let message_left = message - super::history::CELL_PAD;
    let author_left = author_title - super::history::CELL_PAD;
    assert!(
        chip.right() <= graph_left + TOL,
        "branch chip right {:.2} crosses the graph column at {graph_left:.2}",
        chip.right()
    );
    assert!(
        hash_cell.right() <= message_left + TOL,
        "hash cell right {:.2} crosses the message column at {message_left:.2}",
        hash_cell.right()
    );
    assert!(
        message_cell.right() <= author_left + TOL,
        "message cell right {:.2} crosses the author column at {author_left:.2}",
        message_cell.right()
    );
    assert!(
        author_cell.right() <= author_edge + TOL,
        "author cell right {:.2} crosses the author column edge at {author_edge:.2}",
        author_cell.right()
    );
    assert!(
        chip.left() + TOL >= branch - super::history::CELL_PAD,
        "branch chip starts in the previous column"
    );
    assert!(
        message_cell.width() < 400.0,
        "the long summary was not elided (accessibility width {:.1})",
        message_cell.width()
    );
    // The hash column's minimum is its twelve digits and their padding, so
    // even at that minimum none of them is cut.
    let hash = painted_text(&harness, &row.short_oid);
    assert!(
        hash.len() == 1 && !hash[0].elided,
        "the hash is cut at its minimum column (elided: {:?})",
        hash.iter()
            .map(|painted| painted.elided)
            .collect::<Vec<_>>()
    );
    // A title wider than its column is cut at the column's edge.
    for title in TITLES {
        let clip = sole_clip(&harness, title);
        let edge = harness
            .get_by_label(&format!("Resize {title}"))
            .rect()
            .center()
            .x;
        assert!(
            clip.right() <= edge + TOL,
            "{title:?} is drawn up to {:.2}, past its column edge at {edge:.2}",
            clip.right()
        );
    }
    // One tag for four branches, three avatars for nine people.
    assert_eq!(painted_counts(&harness), ["+3", "+6"]);
    // The tag's name is cut before its +3, and both sit inside the tag.
    let tag_name = painted_text(&harness, &branch_names[0]);
    let tag_more = painted_text(&harness, "+3");
    assert!(
        tag_name.len() == 1 && tag_more.len() == 1,
        "expected one tag name and one +3, found {} and {}",
        tag_name.len(),
        tag_more.len()
    );
    for (what, bounds) in [("name", tag_name[0].bounds), ("+3", tag_more[0].bounds)] {
        assert!(
            chip.expand(TOL).contains_rect(bounds),
            "the tag's {what} at {bounds:?} is outside the tag at {chip:?}"
        );
    }
    assert!(
        tag_name[0].bounds.right() <= tag_more[0].bounds.left(),
        "the tag's name at {:?} covers its +3 at {:?}",
        tag_name[0].bounds,
        tag_more[0].bounds
    );
    // No picture loads in a test: the three avatars are initials.
    let initials = painted_where(&harness, &|text| text == "AE" || text == "CN");
    assert_eq!(initials.len(), 3, "the avatars are not drawn");
    let more = &painted_text(&harness, "+6")[0];
    let names = painted_text(&harness, &row.author);
    assert_eq!(names.len(), 1, "the names are not painted once");
    assert!(
        names[0].bounds.left() >= more.bounds.right(),
        "the names at {:?} cover the +6 at {:?}",
        names[0].bounds,
        more.bounds
    );
}

/// A tag name with room beside its icon and its `+1` is painted whole, in the
/// narrowest branch column as in the default one.
#[test]
fn a_tag_name_that_fits_is_painted_whole() {
    const NAMES: [&str; 2] = ["hotfix", "main"];
    let narrowest = HistoryColumns {
        branch: 20,
        graph: 20,
        hash: 20,
        message: 20,
        author: 20,
    };
    for (case, columns) in [
        ("the narrowest column", narrowest),
        ("the default column", HistoryColumns::default()),
    ] {
        let branches = NAMES
            .iter()
            .enumerate()
            .map(|(index, name)| GraphBranch {
                name: (*name).to_owned(),
                color: index,
                current: index == 0,
            })
            .collect();
        let graph = HistoryGraph {
            rows: vec![GraphRow {
                oid: "c".repeat(40),
                summary: "cut the release".to_owned(),
                author: person("Ada Lovelace", "ada@example.invalid"),
                co_authors: Vec::new(),
                branches,
                made_on: None,
                merged: Vec::new(),
                commit_lane: 0,
                commit_color: 0,
                commit_line: 0,
                traces: Vec::new(),
            }],
            truncated: false,
            columns: 1,
            tips_left_out: 0,
        };
        let harness = harness(
            egui::vec2(1600.0, HEIGHT),
            screen(opened_graph("short-tag", graph), columns, false, false),
        );
        let painted = painted_text(&harness, NAMES[0]);
        assert!(
            painted.len() == 1 && !painted[0].elided,
            "{case:?}: the tag's name is cut or missing (elided: {:?})",
            painted
                .iter()
                .map(|painted| painted.elided)
                .collect::<Vec<_>>()
        );
        assert_eq!(painted_counts(&harness), ["+1"], "{case:?}");
    }
}

struct PaintedText {
    text: String,
    clip: egui::Rect,
    bounds: egui::Rect,
    elided: bool,
}

/// Every painted text whose whole string (before eliding) passes `keep`.
fn painted_where(harness: &Harness<'_, Screen>, keep: &dyn Fn(&str) -> bool) -> Vec<PaintedText> {
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        collect_painted_text(&clipped.shape, clipped.clip_rect, keep, &mut found);
    }
    found
}

fn painted_text(harness: &Harness<'_, Screen>, exact: &str) -> Vec<PaintedText> {
    painted_where(harness, &|text| text == exact)
}

/// The `+N` counts painted for hidden branches and people.
fn painted_counts(harness: &Harness<'_, Screen>) -> Vec<String> {
    let mut counts: Vec<_> = painted_where(harness, &|text| {
        text.strip_prefix('+')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|byte| byte.is_ascii_digit()))
    })
    .into_iter()
    .map(|painted| painted.text)
    .collect();
    counts.sort();
    counts
}

fn collect_painted_text(
    shape: &egui::Shape,
    clip: egui::Rect,
    keep: &dyn Fn(&str) -> bool,
    found: &mut Vec<PaintedText>,
) {
    match shape {
        egui::Shape::Text(text) if keep(text.galley.text()) => {
            found.push(PaintedText {
                text: text.galley.text().to_owned(),
                clip,
                bounds: text.galley.rect.translate(text.pos.to_vec2()),
                elided: text.galley.elided,
            });
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_painted_text(shape, clip, keep, found);
            }
        }
        _ => {}
    }
}

fn assert_inside_panel(what: &str, rect: egui::Rect, panel: egui::Rect, window: egui::Vec2) {
    assert!(
        rect.width() > 1.0 && rect.height() > 1.0,
        "{what} has no extent ({rect:?})"
    );
    assert!(
        rect.left() >= panel.left() - TOL
            && rect.right() <= panel.right() + TOL
            && rect.top() >= panel.top() - TOL
            && rect.bottom() <= panel.bottom() + TOL,
        "{what} is clipped or drawn past the panel (rect {rect:?}, panel {panel:?})"
    );
    assert!(
        rect.left() >= -TOL && rect.right() <= window.x + TOL,
        "{what} overflows the minimum window width {:.0} (rect {rect:?})",
        window.x
    );
}

fn sole_clip(harness: &Harness<'_, Screen>, exact: &str) -> egui::Rect {
    let painted = painted_text(harness, exact);
    assert_eq!(
        painted.len(),
        1,
        "expected one painted {exact:?}, found {}\n{}",
        painted.len(),
        labels(harness)
    );
    painted[0].clip
}

/// The history panel is what is left of the detail sidebar, the only one the
/// minimum window has room for. An empty graph returns before any column is
/// drawn, so that clip bounds the panel.
fn history_panel(harness: &Harness<'_, Screen>) -> egui::Rect {
    let detail = sole_clip(harness, "Latest commit");
    egui::Rect::from_min_max(
        egui::pos2(0.0, detail.top()),
        egui::pos2(detail.left(), detail.bottom()),
    )
}

/// The opening line has to be fully inside the history panel at the minimum
/// window, and actually painted there.
fn assert_opening_line_inside_panel(harness: &Harness<'_, Screen>, window: egui::Vec2) {
    let exact = "Opening history…";
    let line = harness.get_by_label(exact).rect();
    let panel = history_panel(harness);
    assert_inside_panel(exact, line, panel, window);

    let painted = painted_text(harness, exact);
    match painted.as_slice() {
        [painted] => {
            assert!(
                !painted.elided,
                "{exact} is truncated (line {line:?}, clip {:?})",
                painted.clip
            );
            assert_inside_panel(exact, painted.bounds, panel, window);
        }
        [] => panic!(
            "{exact} is clipped away: laid out at {line:?}, history panel is {panel:?}\n{}",
            labels(harness)
        ),
        _ => panic!(
            "expected one painted {exact:?}, found {}\n{}",
            painted.len(),
            labels(harness)
        ),
    }
}

#[test]
fn opening_history_stays_inside_the_minimum_window() {
    // The app's minimum window, with both sidebars open. An empty graph
    // draws no columns, so the opening line itself has to stay inside the
    // history panel.
    let mut loading_screen = screen(
        opened_while_history_loads("opening"),
        HistoryColumns::default(),
        true,
        true,
    );
    loading_screen.history_loading = true;
    let loading = harness(MIN_WINDOW, loading_screen);
    let idle = harness(
        MIN_WINDOW,
        screen(
            opened_while_history_loads("settled"),
            HistoryColumns::default(),
            true,
            true,
        ),
    );

    assert!(
        loading.query_by_label("Commit history (0)").is_some(),
        "header should stay Commit history (0) while the graph is empty\n{}",
        labels(&loading)
    );
    assert!(
        loading.query_by_label("Opening history…").is_some(),
        "missing opening line\n{}",
        labels(&loading)
    );
    assert!(
        loading.query_by_label("No commits yet.").is_none(),
        "a loading history is not an empty repository\n{}",
        labels(&loading)
    );
    assert!(
        idle.query_by_label("No commits yet.").is_some(),
        "the same empty repo should say there are no commits once loading is finished\n{}",
        labels(&idle)
    );
    assert!(
        idle.query_by_label("Opening history…").is_none(),
        "a finished history should not stay on the opening line\n{}",
        labels(&idle)
    );

    assert_opening_line_inside_panel(&loading, MIN_WINDOW);
}

/// A table with fewer commits than the repository has says which branches
/// it leaves out.
#[test]
fn the_history_says_which_branches_it_does_not_follow() {
    type Setup = fn(&mut OpenedRepo);
    const CASES: [(&str, Setup, &str); 4] = [
        (
            "every branch unchecked",
            |repo| {
                repo.graph = HistoryGraph::default();
                repo.branches[0].checked = false;
            },
            "No branches selected.",
        ),
        (
            "a detached HEAD with every branch unchecked",
            |repo| {
                repo.graph = HistoryGraph::default();
                repo.branches[0].checked = false;
                repo.detached_oid = repo.branches[0].branch.oid.clone();
            },
            "No commits yet.",
        ),
        (
            "more checked branches than the history follows",
            |repo| repo.graph.tips_left_out = 3,
            "uncheck some to follow the other 3 checked branches.",
        ),
        (
            "one checked branch more than the history follows",
            |repo| repo.graph.tips_left_out = 1,
            "uncheck some to follow the other checked branch.",
        ),
    ];
    for (case, setup, says) in CASES {
        let mut repo = one_commit(case);
        setup(&mut repo);
        let harness = harness(
            egui::vec2(1280.0, HEIGHT),
            screen(repo, HistoryColumns::default(), true, false),
        );
        assert!(
            harness.query_by_label_contains(says).is_some(),
            "{case:?}: the history does not say {says:?}\n{}",
            labels(&harness)
        );
    }
}

#[test]
fn hovering_a_panel_toggle_does_not_grow_the_top_bar() {
    // Branches open, detail closed: the two top-bar icons say different things,
    // so each hover has to surface its own label.
    let mut harness = harness(
        egui::Vec2::new(1100.0, HEIGHT),
        screen(
            one_commit("still bar"),
            HistoryColumns::default(),
            true,
            false,
        ),
    );
    let header = "Commit history (1)";
    let header_y = label_rects(&harness, header)
        .first()
        .unwrap_or_else(|| panic!("missing {header}\n{}", labels(&harness)))
        .top();
    let mut toggles = panel_toggle_rects(&harness);
    toggles.sort_by(|left, right| left.center().x.total_cmp(&right.center().x));
    assert_eq!(
        toggles.len(),
        2,
        "expected the two panel icons\n{}",
        labels(&harness)
    );

    // Longer than egui's 0.5s tooltip delay at the harness step of 1/60s.
    let steps_until_tip = 45;
    let tips = ["Hide branches", "Show commit details"];
    for (before, tip) in toggles.iter().zip(tips) {
        let height = before.height();
        harness.hover_at(before.center());
        harness.run_steps(steps_until_tip);

        let header_after = label_rects(&harness, header);
        assert!(
            (header_after[0].top() - header_y).abs() <= TOL,
            "{tip} moved the history header from {header_y:.2} to {:.2}",
            header_after[0].top()
        );
        let after = panel_toggle_rects(&harness)
            .into_iter()
            .find(|rect| (rect.center().x - before.center().x).abs() < 8.0)
            .unwrap_or_else(|| panic!("lost the {tip} toggle\n{}", labels(&harness)));
        assert!(
            (after.height() - height).abs() <= TOL,
            "{tip} changed the button height from {height:.2} to {:.2}",
            after.height()
        );
        assert!(
            harness.query_by_role_and_label(Role::Label, tip).is_some(),
            "missing hover label {tip:?}\n{}",
            labels(&harness)
        );
    }
}

/// `main` on the spine and `feature` on its own color, joined at the root.
fn fork_graph() -> HistoryGraph {
    let author = person("Ada Lovelace", "ada@example.invalid");
    let commit = |oid: u8, summary: &str, parents: &[u8]| GraphCommit {
        oid: format!("{oid:040x}"),
        summary: summary.to_owned(),
        parents: parents
            .iter()
            .map(|parent| format!("{parent:040x}"))
            .collect(),
        author: author.clone(),
        co_authors: Vec::new(),
    };
    layout_graph(
        &[
            commit(1, "on main", &[2]),
            commit(3, "on feature", &[4]),
            commit(2, "mid main", &[4]),
            commit(4, "base", &[]),
        ],
        &main_and_feature(3),
    )
}

/// `main` on commit 1, current, and `feature` on its own color at `feature`.
fn main_and_feature(feature: u32) -> [GraphTip; 2] {
    [
        GraphTip {
            name: "main".to_owned(),
            oid: format!("{:040x}", 1),
            color: 0,
            principal: true,
            current: true,
        },
        GraphTip {
            name: "feature".to_owned(),
            oid: format!("{feature:040x}"),
            color: 3,
            principal: false,
            current: false,
        },
    ]
}

fn history_chip_center(harness: &Harness<'_, Screen>, name: &str) -> Pos2 {
    history_chip(harness, name).center()
}

/// The one tag named `name` in the history's branch column.
fn history_chip(harness: &Harness<'_, Screen>, name: &str) -> egui::Rect {
    let headers = header_row(harness);
    let branch_left = title_left(&headers, "Branch");
    let graph_left = title_left(&headers, "Graph");
    let header_bottom = headers
        .iter()
        .map(|(_, rect)| rect.bottom())
        .fold(0.0_f32, f32::max);
    let chips: Vec<_> = chip_rects(harness, name)
        .into_iter()
        .filter(|rect| {
            rect.center().x >= branch_left
                && rect.center().x < graph_left
                && rect.top() >= header_bottom - 1.0
        })
        .collect();
    assert_eq!(
        chips.len(),
        1,
        "expected one {name} tag in the history, labels:\n{}",
        labels(harness)
    );
    chips[0]
}

/// The fill a history tag shows: the last one painted over its whole rect.
fn tag_fill(harness: &Harness<'_, Screen>, name: &str) -> egui::Color32 {
    fn walk(shape: &egui::Shape, tag: egui::Rect, fills: &mut Vec<egui::Color32>) {
        match shape {
            egui::Shape::Rect(rect)
                if (rect.rect.min - tag.min).length() <= TOL
                    && (rect.rect.max - tag.max).length() <= TOL =>
            {
                fills.push(rect.fill);
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, tag, fills);
                }
            }
            _ => {}
        }
    }
    let tag = history_chip(harness, name);
    let mut fills = Vec::new();
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, tag, &mut fills);
    }
    *fills
        .last()
        .unwrap_or_else(|| panic!("nothing fills the {name} tag at {tag:?}"))
}

fn click_branch(harness: &mut Harness<'_, Screen>, name: &str) {
    let at = history_chip_center(harness, name);
    click_at(harness, at);
    fade(harness);
}

/// A click lands after the lanes are painted, and the branches that are not
/// lit take a third of a second to fade.
fn fade(harness: &mut Harness<'_, Screen>) {
    harness.run_steps(25);
}

/// The light of a branch is over the graph.
fn glowing(harness: &Harness<'_, Screen>) -> bool {
    harness
        .output()
        .shapes
        .iter()
        .any(|clipped| matches!(clipped.shape, egui::Shape::Callback(_)))
}

/// What the graph column paints on one row.
struct LaneRow {
    clip: egui::Rect,
    /// Center and fill of each circle.
    circles: Vec<(Pos2, egui::Color32)>,
    lines: Vec<egui::Color32>,
}

impl LaneRow {
    fn dot(&self) -> Option<egui::Color32> {
        self.circles.last().map(|(_, fill)| *fill)
    }
}

/// The graph column's shapes, top row first. Each row's lanes are clipped
/// to that row's graph cell, which runs between the Branch and Graph
/// dividers.
fn lane_rows(harness: &Harness<'_, Screen>) -> Vec<LaneRow> {
    let left = harness.get_by_label("Resize Branch").rect().center().x;
    let right = harness.get_by_label("Resize Graph").rect().center().x;
    let mut rows: Vec<LaneRow> = Vec::new();
    for clipped in &harness.output().shapes {
        let clip = clipped.clip_rect;
        if (clip.left() - left).abs() > TOL || (clip.right() - right).abs() > TOL {
            continue;
        }
        let at = rows
            .iter()
            .position(|row| row.clip == clip)
            .unwrap_or_else(|| {
                rows.push(LaneRow {
                    clip,
                    circles: Vec::new(),
                    lines: Vec::new(),
                });
                rows.len() - 1
            });
        let row = &mut rows[at];
        match &clipped.shape {
            egui::Shape::Circle(circle) => row.circles.push((circle.center, circle.fill)),
            egui::Shape::LineSegment { stroke, .. } => row.lines.push(stroke.color),
            egui::Shape::Path(path) => {
                let egui::epaint::ColorMode::Solid(color) = path.stroke.color else {
                    panic!("a line of the graph has more than one color");
                };
                row.lines.push(color);
            }
            _ => {}
        }
    }
    rows.sort_by(|a, b| a.clip.top().total_cmp(&b.clip.top()));
    rows
}

/// Each commit's dot sits in the graph column in its branch's color, and each
/// line has the color of the branch it carries.
#[test]
fn the_graph_draws_each_commit_and_line_in_its_branch_color() {
    let palette = theme::DEFAULT_THEME.palette;
    let rows = fork_graph().rows;
    let harness = history_window(opened_graph("lane-colors", fork_graph()), false);
    assert!(!glowing(&harness), "a branch is lit before any click");
    let painted = lane_rows(&harness);
    assert_eq!(painted.len(), rows.len(), "rows with lanes");
    for (row, lanes) in rows.iter().zip(&painted) {
        let case = &row.summary;
        let [(center, color)] = lanes.circles[..] else {
            panic!(
                "{case:?}: a commit is one dot, with nothing around it: {:?}",
                lanes.circles
            );
        };
        assert_eq!(
            color,
            palette.graph_color(row.commit_color),
            "{case:?}: the dot's color"
        );
        assert!(
            lanes.clip.x_range().contains(center.x),
            "{case:?}: a dot at {center:?} is outside the graph column {:?}",
            lanes.clip
        );
        // A line that starts and ends on the dot has no length to draw.
        let mut lines: Vec<_> = row
            .traces
            .iter()
            .filter(|trace| trace.from_lane.is_some() || trace.to_lane.is_some())
            .map(|trace| palette.graph_color(trace.color).to_array())
            .collect();
        let mut drawn: Vec<_> = lanes.lines.iter().map(egui::Color32::to_array).collect();
        lines.sort_unstable();
        drawn.sort_unstable();
        assert_eq!(drawn, lines, "{case:?}: the lines' colors");
    }
}

/// A tag lights its branch, another click puts it out, and only one branch
/// is lit at a time.
#[test]
fn clicking_a_branch_tag_lights_only_that_branch() {
    let palette = theme::DEFAULT_THEME.palette;
    let repo = opened_graph("lane-glow", fork_graph());
    let mut harness = history_window(repo, false);
    assert!(lit_tags(&harness).is_empty(), "lit before any click");
    let tags = ["main", "feature"];
    let out = tags.map(|name| tag_fill(&harness, name));
    // The rows, top first, are on main, on feature, mid main and base. The
    // feature line crosses mid main and ends on base. The last two are where
    // the lines of main and of feature keep their color.
    for (click, lit, on_main, on_feature) in [
        ("main", Some("main"), [true; 4], [false; 4]),
        ("main", None, [true; 4], [false, true, true, true]),
        (
            "feature",
            Some("feature"),
            [false; 4],
            [false, true, true, true],
        ),
        ("main", Some("main"), [true; 4], [false; 4]),
    ] {
        click_branch(&mut harness, click);
        assert_eq!(
            lit_tags(&harness),
            Vec::from_iter(lit.map(str::to_owned)),
            "after a click on {click}"
        );
        assert_eq!(
            glowing(&harness),
            lit.is_some(),
            "after a click on {click}: the light"
        );
        let rows = lane_rows(&harness);
        for (branch, color, bright) in [("main", 0, on_main), ("feature", 3, on_feature)] {
            let color = palette.graph_color(color);
            assert_eq!(
                Vec::from_iter(rows.iter().map(|row| row.lines.contains(&color))),
                bright,
                "after a click on {click}: the rows where {branch} keeps its color"
            );
        }
        for (name, unlit) in tags.into_iter().zip(out) {
            let fill = tag_fill(&harness, name);
            if lit == Some(name) {
                assert!(
                    fill.a() > unlit.a(),
                    "after a click on {click}: the lit {name} tag is filled {fill:?}, \
                     no stronger than {unlit:?} while out"
                );
            } else {
                assert_eq!(
                    fill, unlit,
                    "after a click on {click}: the {name} tag that is out"
                );
            }
        }
    }
}

fn repaint_delay(harness: &Harness<'_, Screen>) -> Duration {
    harness
        .output()
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map_or(Duration::MAX, |viewport| viewport.repaint_delay)
}

/// `feature` is one commit on top of a long `main`, so scrolling the table
/// can move that lane off the window.
fn feature_above_a_long_main() -> HistoryGraph {
    let author = person("Ada Lovelace", "ada@example.invalid");
    let commit = |oid: u32, summary: &str, parent: Option<u32>| GraphCommit {
        oid: format!("{oid:040x}"),
        summary: summary.to_owned(),
        parents: parent.into_iter().map(|id| format!("{id:040x}")).collect(),
        author: author.clone(),
        co_authors: Vec::new(),
    };
    // Newest first: the feature tip, then main's first-parent chain.
    let mut commits = vec![commit(100, "on feature", Some(1))];
    for id in 1..30 {
        commits.push(commit(id, "on main", Some(id + 1)));
    }
    commits.push(commit(30, "root", None));
    layout_graph(&commits, &main_and_feature(100))
}

#[test]
fn a_lit_lane_asks_for_frames_only_while_it_is_visible_and_focused() {
    let repo = opened_graph("glow-frames", feature_above_a_long_main());
    let mut harness = harness(
        egui::vec2(1100.0, 220.0),
        screen(repo, HistoryColumns::default(), false, false),
    );
    harness.run_steps(2);
    assert!(repaint_delay(&harness) > GLOW_FRAME, "nothing is lit");

    click_branch(&mut harness, "feature");
    // A hover read finishing in the same frame asks for a frame immediately,
    // which is sooner than the light does.
    assert!(
        repaint_delay(&harness) < GLOW_FRAME,
        "the light should keep moving, and its wait count what the frame took, delay {:?}",
        repaint_delay(&harness)
    );

    harness.input_mut().focused = false;
    harness.step();
    assert!(
        repaint_delay(&harness) > GLOW_FRAME,
        "the window is in the background"
    );

    harness.input_mut().focused = true;
    let at = Pos2::new(505.0, 150.0);
    move_pointer(&mut harness, at);
    harness.step();
    for _ in 0..40 {
        wheel(&mut harness, at, egui::vec2(0.0, -200.0));
    }
    // The scrollbar's fade asks for frames on its own. Let that finish.
    for _ in 0..40 {
        harness.step();
    }
    assert!(
        repaint_delay(&harness) > GLOW_FRAME,
        "the lit lane is scrolled out of the window\n{}\ndelay {:?}",
        labels(&harness),
        repaint_delay(&harness)
    );
}

const NEWER: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OLDER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// [`NEWER`] on top of [`OLDER`].
fn two_commits() -> OpenedRepo {
    opened(
        "pick-commit",
        &[
            FixtureCommit {
                oid: NEWER.to_owned(),
                summary: "newer estuary note".to_owned(),
            },
            FixtureCommit {
                oid: OLDER.to_owned(),
                summary: "older estuary note".to_owned(),
            },
        ],
        false,
    )
}

/// The window most history tests open.
const HISTORY_WINDOW: egui::Vec2 = egui::Vec2::new(1400.0, HEIGHT);

/// `repo` on [`HISTORY_WINDOW`] with the branch sidebar closed.
fn history_window(repo: OpenedRepo, detail_open: bool) -> Harness<'static, Screen> {
    harness(
        HISTORY_WINDOW,
        screen(repo, HistoryColumns::default(), false, detail_open),
    )
}

/// The GitHub repository the history links to.
fn ada_notes() -> GitHubRepo {
    GitHubRepo {
        owner: "ada".to_owned(),
        name: "notes".to_owned(),
    }
}

/// `main` is the only branch left. The merges say which ones the other
/// commits came from, or do not.
#[test]
fn pointing_at_the_graph_names_the_branch_a_commit_came_from() {
    let commit = |oid: u8, summary: &str, parents: &[u8]| GraphCommit {
        oid: format!("{oid:040x}"),
        summary: summary.to_owned(),
        parents: parents
            .iter()
            .map(|parent| format!("{parent:040x}"))
            .collect(),
        author: person("Ada Lovelace", "ada@example.invalid"),
        co_authors: Vec::new(),
    };
    let named = "Merge pull request #86 from ada/tide-tables";
    let unnamed = "Bring the soundings in";
    let commits = [
        commit(1, named, &[2, 3]),
        commit(3, "field notes", &[2]),
        commit(2, unnamed, &[5, 4]),
        commit(4, "soundings", &[5]),
        commit(5, "base", &[]),
    ];
    let [main, _] = main_and_feature(1);
    // (summary of the commit pointed at, what shows)
    let cases = [
        (named, Some("Merged tide-tables into main")),
        ("field notes", Some("tide-tables")),
        (unnamed, Some("main")),
        ("soundings", None),
    ];
    for case @ (summary, branch) in cases {
        let graph = layout_graph(&commits, std::slice::from_ref(&main));
        let mut harness = history_window(opened_graph("came-from", graph), false);
        let message = header_title(&harness, "Commit Message");
        let row = content_rect(&harness, summary, message, None);
        let labels_shown = |harness: &Harness<'_, Screen>| -> Vec<String> {
            harness
                .query_all_by_role(Role::Label)
                .filter_map(|node| node.value())
                .collect()
        };
        let before = labels_shown(&harness);
        let at = graph_point(&harness, row.center().y);
        move_pointer(&mut harness, at);
        // Longer than egui's 0.5s tooltip delay at the harness step of 1/60s.
        harness.run_steps(45);
        let mut tips = labels_shown(&harness);
        for label in &before {
            if let Some(index) = tips.iter().position(|tip| tip == label) {
                tips.remove(index);
            }
        }
        assert_eq!(tips, Vec::from_iter(branch), "{case:?}");
    }
}

/// One frame later the sidebar and the row fill show the click.
fn settle(harness: &mut Harness<'_, Screen>) {
    harness.step();
}

fn header_title(harness: &Harness<'_, Screen>, name: &str) -> egui::Rect {
    header_row(harness)
        .into_iter()
        .find(|(title, _)| *title == name)
        .map_or_else(
            || panic!("missing {name} title\n{}", labels(harness)),
            |(_, rect)| rect,
        )
}

/// Right-hand padding of `oid`'s hash cell, past the glyphs.
fn hash_padding(harness: &Harness<'_, Screen>, oid: &str) -> Pos2 {
    let hash = header_title(harness, "Commit Hash");
    let message = header_title(harness, "Commit Message");
    let text = content_rect(harness, short_oid(oid), hash, None);
    let column_right = message.left() - super::history::CELL_PAD;
    let x = column_right - 2.0;
    assert!(
        x > text.right() + 1.0,
        "hash padding click at {x:.1} lands on the glyphs ending at {:.1}",
        text.right()
    );
    Pos2::new(x, text.center().y)
}

fn graph_point(harness: &Harness<'_, Screen>, row_y: f32) -> Pos2 {
    let graph = header_title(harness, "Graph");
    let hash = header_title(harness, "Commit Hash");
    let left = graph.left() - super::history::CELL_PAD;
    let right = hash.left() - super::history::CELL_PAD;
    Pos2::new(f32::midpoint(left, right), row_y)
}

/// Row-sized fills of the selection color.
fn selection_rows(harness: &Harness<'_, Screen>) -> Vec<egui::Rect> {
    rects_filled(harness, theme::DEFAULT_THEME.palette.selection)
        .into_iter()
        .filter(|rect| rect.height() >= 30.0 && rect.width() >= 80.0)
        .collect()
}

fn assert_selected(harness: &Harness<'_, Screen>, oid: &str) {
    harness.get_by_label("Selected commit");
    harness.get_by_label(oid);
    assert!(
        !selection_rows(harness).is_empty(),
        "the chosen row has no selection fill"
    );
}

fn assert_latest(harness: &Harness<'_, Screen>) {
    harness.get_by_label("Latest commit");
    assert!(
        harness.query_by_label("Selected commit").is_none(),
        "the sidebar stayed on the chosen commit"
    );
    assert!(
        selection_rows(harness).is_empty(),
        "a row stayed filled after the commit was released"
    );
}

fn detail_toggles(actions: &[Action]) -> usize {
    actions
        .iter()
        .filter(|action| matches!(action, Action::ToggleDetailSidebar))
        .count()
}

/// Pages the frame that just ran asked to open, and whether in a new tab. A
/// later `step` replaces them.
fn opened_pages(harness: &Harness<'_, Screen>) -> Vec<(String, bool)> {
    harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            OutputCommand::OpenUrl(open) => Some((open.url.clone(), open.new_tab)),
            _ => None,
        })
        .collect()
}

/// Clipboard writes from the frame that just ran. A later `step` replaces them.
fn copied_texts(harness: &Harness<'_, Screen>) -> Vec<String> {
    harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn copied_notice(oid: &str) -> String {
    format!("Copied {}", short_oid(oid))
}

/// Picks [`NEWER`] by the padding of its hash cell. A single click copies
/// nothing, and one frame later the sidebar shows the commit.
fn select_newer(harness: &mut Harness<'_, Screen>) -> Pos2 {
    let at = hash_padding(harness, NEWER);
    click_at(harness, at);
    assert!(
        copied_texts(harness).is_empty(),
        "a single hash click copied {:?}",
        copied_texts(harness)
    );
    settle(harness);
    assert_selected(harness, NEWER);
    at
}

/// Picks [`OLDER`] by its message.
fn select_older(harness: &mut Harness<'_, Screen>) -> Pos2 {
    let message = harness.get_by_label("older estuary note").rect().center();
    click_at(harness, message);
    settle(harness);
    assert_selected(harness, OLDER);
    message
}

#[test]
fn clicking_another_message_switches_the_selected_commit() {
    let mut harness = history_window(two_commits(), true);
    select_newer(&mut harness);
    let message = select_older(&mut harness);
    assert!(
        harness.query_by_label(NEWER).is_none(),
        "the sidebar kept the previous commit"
    );
    assert!(
        selection_rows(&harness)
            .iter()
            .any(|rect| (rect.center().y - message.y).abs() <= 22.0),
        "the selection fill is not on the older commit"
    );
}

/// Only the rows in view exist as widgets, so Tab cannot reach the rest.
/// Up and Down on a focused hash or message cell choose the next commit,
/// keep the focus in that column and bring the row into view.
#[test]
fn arrow_keys_walk_the_selection_past_the_visible_rows() {
    let oid = |index: usize| format!("{index:02x}{}", "e".repeat(38));
    for case in ["message", "hash"] {
        let label = |index: usize| match case {
            "hash" => short_oid(&oid(index)).to_owned(),
            _ => format!("row-{index:02}"),
        };
        let commits: Vec<FixtureCommit> = (0..60)
            .map(|index| FixtureCommit {
                oid: oid(index),
                summary: format!("row-{index:02}"),
            })
            .collect();
        let mut harness = history_window(opened("arrow-history", &commits, false), true);
        harness.run_steps(2);
        harness.get_by_role_and_label(Role::Cell, &label(0)).focus();
        settle(&mut harness);
        // Rows scroll under the column titles.
        let visible = egui::Rect::from_x_y_ranges(
            harness.ctx.content_rect().x_range(),
            header_title(&harness, "Commit Message").bottom()..=HEIGHT,
        );
        for (key, presses, row) in [
            (egui::Key::ArrowDown, 70, 59),
            (egui::Key::ArrowUp, 20, 39),
            (egui::Key::ArrowUp, 70, 0),
        ] {
            // One frame per press. A screen reader follows the focus, so it
            // must not visit another widget on the way.
            for _ in 0..presses {
                harness.key_press(key);
                settle(&mut harness);
                assert!(
                    harness
                        .query_all_by_role(Role::Cell)
                        .any(|node| node.is_focused()),
                    "{case}: {key:?} moved the focus out of the history"
                );
            }
            settle(&mut harness);
            assert_selected(&harness, &oid(row));
            let text = label(row);
            let cell = harness.get_by_role_and_label(Role::Cell, &text);
            assert!(
                cell.is_focused(),
                "{case}: after {presses} × {key:?} row {row} lost the focus"
            );
            assert!(
                visible.contains_rect(cell.rect()),
                "{case}: row {row} is at {:?}, outside {visible:?}",
                cell.rect()
            );
        }
    }
}

/// `topic` was merged and is not checked, so it has the color of main, and
/// still only its own part of the graph shines.
#[test]
fn clicking_a_commit_in_the_graph_chooses_it_and_lights_its_branch() {
    let commit = |oid: u8, summary: &str, parents: &[u8]| GraphCommit {
        oid: format!("{oid:040x}"),
        summary: summary.to_owned(),
        parents: parents
            .iter()
            .map(|parent| format!("{parent:040x}"))
            .collect(),
        author: person("Ada Lovelace", "ada@example.invalid"),
        co_authors: Vec::new(),
    };
    let summaries = ["Merge branch 'topic'", "on topic", "mid main", "base"];
    let commits = [
        commit(1, summaries[0], &[2, 3]),
        commit(3, summaries[1], &[4]),
        commit(2, summaries[2], &[4]),
        commit(4, summaries[3], &[]),
    ];
    let [main, _] = main_and_feature(1);
    let repo = opened_graph("graph-click", layout_graph(&commits, &[main]));
    let mut harness = history_window(repo, true);
    let blue = theme::DEFAULT_THEME.palette.graph_color(0);
    // A lit branch also shines on the commit it left and the one that merged
    // it. The rest of the dots fade.
    let topic = Some([true, true, false, true]);
    let main = Some([true, false, true, true]);
    for (step, (row, lit)) in [
        (1, topic),
        (1, None),
        (1, topic),
        (2, main),
        // Another commit of the branch that is lit: it stays lit.
        (0, main),
        (0, None),
    ]
    .into_iter()
    .enumerate()
    {
        let case = format!("step {step}, a click on {:?}", summaries[row]);
        let message = header_title(&harness, "Commit Message");
        let y = content_rect(&harness, summaries[row], message, None)
            .center()
            .y;
        let at = graph_point(&harness, y);
        click_at(&mut harness, at);
        fade(&mut harness);
        assert_selected(&harness, &commits[row].oid);
        assert_eq!(glowing(&harness), lit.is_some(), "{case}: the light");
        let bright: Vec<bool> = lane_rows(&harness)
            .iter()
            .map(|row| row.dot() == Some(blue))
            .collect();
        assert_eq!(
            bright,
            lit.unwrap_or([true; 4]),
            "{case}: the dots that keep their color"
        );
    }
}

#[test]
fn clicking_the_author_returns_to_the_latest_commit() {
    let mut harness = history_window(two_commits(), true);
    select_newer(&mut harness);
    let author = header_title(&harness, "Author");
    let at = content_rect(&harness, "Ada Lovelace", author, None).center();
    click_at(&mut harness, at);
    settle(&mut harness);
    assert_latest(&harness);
    // The author card stays open under the pointer and repeats this hash.
    let shown = harness.query_all_by_label(NEWER).count();
    assert!(
        (1..=2).contains(&shown),
        "the latest hash should be on the sidebar, found {shown}"
    );
}

#[test]
fn clicking_the_branch_tag_returns_to_the_latest_commit() {
    let mut harness = history_window(two_commits(), true);
    select_older(&mut harness);
    // Beside the short tag, still in the branch column, nothing is clicked.
    let headers = header_row(&harness);
    let tag = chip_rect(&harness, "main", header_title(&harness, "Branch"), None);
    let beside = Pos2::new(tag.right() + 60.0, tag.center().y);
    let graph_column = title_left(&headers, "Graph") - super::history::CELL_PAD;
    assert!(
        beside.x < graph_column,
        "{beside:?} is past the branch column"
    );
    click_at(&mut harness, beside);
    settle(&mut harness);
    assert_selected(&harness, OLDER);
    assert!(
        lit_tags(&harness).is_empty(),
        "a click beside the tag lit it"
    );
    click_branch(&mut harness, "main");
    assert_latest(&harness);
    harness.get_by_label(NEWER);
    assert_eq!(
        lit_tags(&harness),
        ["main"],
        "the tag did not light its branch"
    );
}

/// A reload keeps the chosen commit while it still lists it, or while its
/// table is empty because it has not landed yet. Any other reload sends the
/// sidebar back to the latest commit, even once the commit is listed again,
/// closes the changes open for the chosen one and puts its branch out.
#[test]
fn a_reload_keeps_the_chosen_commit_and_its_changes_only_while_it_can_still_come_back() {
    type Reload = fn(&mut Vec<GraphRow>);
    let without_it: Reload = |rows| rows.retain(|row| row.oid != OLDER);
    // (case, the reload's rows, still loading, the commit stays chosen)
    let cases: [(&str, Reload, bool, bool); 5] = [
        (
            "a reload that lists only it",
            |rows| rows.retain(|row| row.oid == OLDER),
            false,
            true,
        ),
        ("a reload without it", without_it, false, false),
        ("an empty table still loading", Vec::clear, true, true),
        ("an empty table done loading", Vec::clear, false, false),
        ("a table still loading without it", without_it, true, false),
    ];
    for (case, reload, loading, kept) in cases {
        let mut harness = history_window(two_commits(), true);
        let older = select_older(&mut harness);
        let on_graph = graph_point(&harness, older.y);
        click_at(&mut harness, on_graph);
        open_planted_changes(&mut harness.state_mut().repo, OLDER);
        let listed = harness.state().repo.graph.rows.clone();
        reload(&mut harness.state_mut().repo.graph.rows);
        harness.state_mut().history_loading = loading;
        harness.step();
        harness.state_mut().repo.graph.rows = listed;
        harness.state_mut().history_loading = false;
        harness.step();
        settle(&mut harness);
        let title = if kept {
            "Selected commit"
        } else {
            "Latest commit"
        };
        assert!(
            harness.query_by_label(title).is_some(),
            "{case:?}: the sidebar should say {title:?}\n{}",
            labels(&harness)
        );
        assert_eq!(
            selection_rows(&harness).len(),
            usize::from(kept),
            "{case:?}: rows filled as chosen"
        );
        assert_eq!(
            harness.state().repo.changes.is_some(),
            kept,
            "{case:?}: the changes of the chosen commit stay open"
        );
        assert_eq!(glowing(&harness), kept, "{case:?}: its branch stays lit");
    }
}

/// Opens the changes of `oid`, with one file whose change is already read, so
/// no git runs for it.
fn open_planted_changes(repo: &mut OpenedRepo, oid: &str) {
    let file = CommitFile {
        path: "notes/tide.txt".to_owned(),
        previous: None,
        insertions: Some(1),
        deletions: Some(0),
    };
    let read = read_diff(&file.path, "", "high tide\n");
    repo.diffs.insert((oid.to_owned(), file.path.clone()), read);
    repo.changes = Some(changes::Changes::new(oid.to_owned(), vec![file]));
}

/// Only a newly chosen commit opens it: one already chosen leaves a sidebar
/// closed by hand closed, and stays chosen.
#[test]
fn selecting_a_commit_opens_a_closed_detail_sidebar() {
    type Cell = fn(&Harness<'_, Screen>) -> Pos2;
    let cells: [(&str, Cell); 2] = [
        ("its hash", |harness| hash_padding(harness, NEWER)),
        ("the graph", |harness| {
            graph_point(harness, hash_padding(harness, NEWER).y)
        }),
    ];
    for (case, cell) in cells {
        let mut harness = history_window(two_commits(), false);
        assert!(
            harness.query_by_label("Latest commit").is_none(),
            "{case:?}: the sidebar starts closed"
        );
        let at = cell(&harness);
        let before = harness.state().actions.len();
        click_at(&mut harness, at);
        assert_eq!(
            detail_toggles(&harness.state().actions[before..]),
            1,
            "{case:?}: the first click"
        );
        settle(&mut harness);
        assert_selected(&harness, NEWER);

        harness.state_mut().detail_open = false;
        let before = harness.state().actions.len();
        click_at(&mut harness, at);
        settle(&mut harness);
        assert_eq!(
            detail_toggles(&harness.state().actions[before..]),
            0,
            "{case:?}: a click on the commit already chosen"
        );
        assert!(
            !selection_rows(&harness).is_empty(),
            "{case:?}: the commit was released"
        );
    }
}

/// GitHub's API with one commit, by Ada, and her picture. Gravatar has
/// nobody. Reports each URL asked for.
struct AdasCommit {
    oid: String,
    asked: Mutex<mpsc::Sender<String>>,
}

impl Transport for AdasCommit {
    fn get_once(&self, url: &str, _: &[(&str, String)]) -> Result<HttpResponse, HttpError> {
        let _ = self.asked.lock().unwrap().send(url.to_owned());
        let (status, body) = if url.starts_with("https://api.github.com/") {
            let commit = format!(
                r#"[{{"sha": "{}", "commit": {{"author": {{"email": "ada@example.invalid"}}, "committer": null}},
                    "author": {{"avatar_url": "https://avatars.githubusercontent.com/u/1?v=4"}}, "committer": null}}]"#,
                self.oid
            );
            (200, commit.into_bytes())
        } else if url.starts_with("https://avatars.githubusercontent.com/") {
            let mut picture = Vec::new();
            image::RgbaImage::from_pixel(8, 8, image::Rgba([10, 20, 30, 255]))
                .write_to(
                    &mut std::io::Cursor::new(&mut picture),
                    image::ImageFormat::Png,
                )
                .expect("encode");
            (200, picture)
        } else {
            (404, Vec::new())
        };
        Ok(HttpResponse {
            status,
            headers: Vec::new(),
            body,
        })
    }
}

/// The row's commit is the author's, so GitHub's account for it says nothing
/// about a co-author: theirs is looked up by address alone.
#[test]
fn a_co_author_is_not_given_the_authors_picture() {
    let mut repo = one_commit("field notes from the estuary");
    push_to_github(&mut repo, &ada_notes());
    repo.graph.rows[0].co_authors = vec![person("Grace Hopper", "grace@example.invalid")];
    let (sender, asked) = mpsc::channel();
    let transport = AdasCommit {
        oid: repo.graph.rows[0].oid.clone(),
        asked: Mutex::new(sender),
    };
    let mut screen = screen(repo, HistoryColumns::default(), false, false);
    screen.avatars = AvatarService::with_transport(Arc::new(transport), None, true);
    let mut harness = harness(HISTORY_WINDOW, screen);
    harness.step();
    // One listing, Ada's picture, and Gravatar for Grace.
    let mut hosts: Vec<String> = (0..3)
        .map(|_| {
            let url = asked
                .recv_timeout(Duration::from_secs(5))
                .expect("a lookup stalled");
            url.split('/').nth(2).unwrap_or_default().to_owned()
        })
        .collect();
    hosts.sort();
    assert_eq!(
        hosts,
        [
            "api.github.com",
            "avatars.githubusercontent.com",
            "gravatar.com"
        ]
    );
}

/// The sidebar shows `count` in the row that `name` starts.
fn assert_change_count(harness: &Harness<'_, Screen>, name: &str, count: &str) {
    let row = harness.get_by_label(name).rect();
    assert!(
        label_rects(harness, count)
            .iter()
            .any(|rect| rect.left() > row.right() && row.y_range().contains(rect.center().y)),
        "{name} should be {count}\n{}",
        labels(harness)
    );
}

#[test]
fn selected_commit_shows_the_hover_details() {
    let mut repo = two_commits();
    push_to_github(&mut repo, &ada_notes());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .cast_signed();
    store_hover(
        &mut repo,
        CommitHover {
            oid: NEWER.to_owned(),
            author: person("Ada Lovelace", "ada@example.invalid"),
            co_authors: vec![person("Grace Hopper", "grace@example.invalid")],
            authored_unix: now,
            authored_at: "2024-05-01 09:30".to_owned(),
            message: "newer estuary note\n\nFixes #12".to_owned(),
            files: Vec::new(),
            stats: Some(CommitStats {
                files: 2,
                insertions: 4,
                deletions: 0,
            }),
            tags: Vec::new(),
        },
    );
    let mut harness = history_window(repo, true);
    select_newer(&mut harness);
    harness.get_by_label("just now · 2024-05-01 09:30");
    for (name, count) in [
        ("Files changed", "2"),
        ("Insertions", "+4"),
        ("Deletions", "0"),
    ] {
        assert_change_count(&harness, name, count);
    }
    harness.get_by_label("Grace Hopper");
    harness.get_by_label("#12");
    harness.get_by_label("Open on GitHub");
    assert!(
        harness.query_by_label("Copy").is_none(),
        "the hash still has a copy button\n{}",
        labels(&harness)
    );
    let title = harness.get_by_label("Selected commit").rect();
    let chips: Vec<_> = label_rects(&harness, "main")
        .into_iter()
        .filter(|rect| rect.left() >= title.left() - 8.0 && rect.top() >= title.bottom() - 2.0)
        .collect();
    assert_eq!(
        chips.len(),
        1,
        "the sidebar should show the branch on this commit\n{}",
        labels(&harness)
    );
}

#[test]
fn double_clicking_the_hash_copies_it_and_keeps_the_commit() {
    let mut harness = history_window(two_commits(), true);
    let at = hash_padding(&harness, NEWER);
    let before = harness.state().actions.len();
    double_click_at(&mut harness, at);
    assert_eq!(copied_texts(&harness), [NEWER]);
    settle(&mut harness);
    assert_selected(&harness, NEWER);
    // The notice sits above the bottom bar, not over it.
    let notice = harness.get_by_label(&copied_notice(NEWER)).rect();
    let bar = bar_buttons(&harness, false);
    let bar_top = bar.iter().map(egui::Rect::top).fold(f32::MAX, f32::min);
    assert!(
        !bar.is_empty() && notice.bottom() <= bar_top,
        "the notice at {notice:?} covers the bottom bar {bar:?}"
    );
    assert_eq!(detail_toggles(&harness.state().actions[before..]), 0);
    assert!(
        !harness.state().actions[before..]
            .iter()
            .any(|action| matches!(action, Action::SetHistoryColumns(_))),
        "double-clicking the hash resized a column"
    );

    click_at(&mut harness, at);
    assert!(
        copied_texts(&harness).is_empty(),
        "another click copied the hash again: {:?}",
        copied_texts(&harness)
    );
    settle(&mut harness);
    assert_selected(&harness, NEWER);
    assert_eq!(detail_toggles(&harness.state().actions[before..]), 0);
    harness.get_by_label(&copied_notice(NEWER));
}

#[test]
fn double_clicking_the_message_does_not_copy_the_hash() {
    let mut harness = history_window(two_commits(), true);
    let message = harness.get_by_label("older estuary note").rect().center();
    double_click_at(&mut harness, message);
    assert!(
        copied_texts(&harness).is_empty(),
        "the message column copied {:?}",
        copied_texts(&harness)
    );
    settle(&mut harness);
    assert_selected(&harness, OLDER);
    assert!(harness.query_by_label_contains("Copied ").is_none());
}

#[test]
fn the_sidebar_hash_copies_and_its_github_mark_opens_the_commit() {
    let mut repo = two_commits();
    push_to_github(&mut repo, &ada_notes());
    let mut harness = history_window(repo, true);
    select_newer(&mut harness);
    assert!(
        harness.query_by_label("Copy").is_none(),
        "the sidebar hash still has a copy button\n{}",
        labels(&harness)
    );
    harness.get_by_label("Open on GitHub");
    let hash = harness.get_by_label(NEWER).rect().center();
    click_at(&mut harness, hash);
    assert_eq!(copied_texts(&harness), [NEWER]);
    settle(&mut harness);
    harness.get_by_label(&copied_notice(NEWER));
    assert_selected(&harness, NEWER);

    // A plain click on the mark opens the commit where a link click would.
    let mark = harness
        .get_by_role_and_label(Role::Link, "GitHub")
        .rect()
        .center();
    click_at(&mut harness, mark);
    assert_eq!(
        opened_pages(&harness),
        [(
            format!("https://github.com/ada/notes/commit/{NEWER}"),
            false
        )]
    );
}

/// A commit that was not pushed has no page on GitHub, so nothing offers to
/// open one, and the sidebar says that it is in local Git. That is not said
/// while git has not told. A pushed one opens in the repository it went to,
/// which with a fork is not always the preferred remote.
#[test]
fn a_commit_links_to_the_github_repository_it_was_pushed_to() {
    let team = GitHubRepo {
        owner: "team".to_owned(),
        name: "notes".to_owned(),
    };
    for (place, detail_open, oid) in [("the sidebar", true, NEWER), ("the card", false, OLDER)] {
        let cases = [
            (
                "pushed to upstream",
                State::Ready(Box::new(Some(team.clone()))),
                Some("team"),
            ),
            (
                "pushed only to the fork",
                State::Ready(Box::new(Some(ada_notes()))),
                Some("ada"),
            ),
            ("not pushed", State::Ready(Box::new(None)), None),
            (
                "git could not tell",
                State::Failed("git failed".to_owned(), Instant::now()),
                None,
            ),
        ];
        for (case, answer, owner) in cases {
            let mut repo = two_commits();
            repo.github = [("upstream", team.clone()), ("origin", ada_notes())]
                .map(|(name, repo)| GitHubRemote {
                    name: name.to_owned(),
                    repo,
                })
                .into();
            repo.pushed.insert(oid.to_owned(), answer);
            let mut harness = history_window(repo, detail_open);
            if !detail_open {
                let row = harness.get_by_label("older estuary note").rect();
                let author = header_title(&harness, "Author");
                let at = content_rect(&harness, "Ada Lovelace", author, Some(row.center().y));
                hover_until(&mut harness, at.center(), oid);
            }
            harness.get_by_label(oid);
            let links = ["GitHub", "Open on GitHub"].map(|label| {
                harness
                    .query_by_role_and_label(Role::Link, label)
                    .map(|link| link.rect().center())
            });
            assert_eq!(
                harness.query_by_label("In local Git").is_some(),
                detail_open && case == "not pushed",
                "{place}, {case:?}"
            );
            let Some(owner) = owner else {
                assert_eq!(links, [None, None], "{place}, {case:?}");
                continue;
            };
            let link = links[1].unwrap_or_else(|| panic!("{place}, {case:?}: no link"));
            click_at(&mut harness, link);
            assert_eq!(
                opened_pages(&harness),
                [(
                    format!("https://github.com/{owner}/notes/commit/{oid}"),
                    false
                )],
                "{place}, {case:?}"
            );
        }
    }
}

/// Rest on `at` until `label` is shown, then one more frame so a card with a
/// clickable hash can take the pointer.
fn hover_until(harness: &mut Harness<'_, Screen>, at: Pos2, label: &str) {
    move_pointer(harness, at);
    for _ in 0..45 {
        if harness.query_by_label(label).is_some() {
            harness.step();
            return;
        }
        harness.step();
    }
    panic!("never showed {label}\n{}", labels(harness));
}

/// A squash merge's message, a mob's co-authors or a release's tags make the
/// card taller than the window. Its top part scrolls, so the hash and the
/// GitHub link below it stay where the pointer can reach them.
#[test]
fn clicking_the_author_card_hash_copies_it() {
    let long_message = (1..=60)
        .map(|line| format!("squashed change {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mob: Vec<_> = (1..=8)
        .map(|index| person(&format!("Mob Member {index}"), "mob@example.invalid"))
        .collect();
    let tags: Vec<_> = (1..=50).map(|index| format!("pkg-{index}@1.0.0")).collect();
    // (case, the read's message, co-authors, tags, a line the wheel reaches);
    // `None` keeps the graph's summary on a card whose read never finishes.
    let cases = [
        ("the graph's summary", None, Vec::new(), Vec::new(), None),
        (
            "a 60-line message",
            Some(long_message),
            Vec::new(),
            Vec::new(),
            Some("squashed change 60"),
        ),
        (
            "8 co-authors and 50 tags",
            Some("release".to_owned()),
            mob,
            tags,
            None,
        ),
    ];
    for (case, message, co_authors, tags, last_line) in cases {
        let mut repo = two_commits();
        push_to_github(&mut repo, &ada_notes());
        if let Some(message) = message {
            store_hover(
                &mut repo,
                CommitHover {
                    oid: OLDER.to_owned(),
                    author: person("Ada Lovelace", "ada@example.invalid"),
                    co_authors,
                    authored_unix: 1_700_000_000,
                    authored_at: "2024-05-01 09:30".to_owned(),
                    message,
                    files: Vec::new(),
                    stats: None,
                    tags,
                },
            );
        }
        let mut harness = history_window(repo, false);
        let message = harness.get_by_label("older estuary note").rect();
        let author = header_title(&harness, "Author");
        let at = content_rect(&harness, "Ada Lovelace", author, Some(message.center().y)).center();
        hover_until(&mut harness, at, OLDER);
        let window = egui::Rect::from_min_size(Pos2::ZERO, HISTORY_WINDOW);
        if let Some(last_line) = last_line {
            let first = harness.get_by_label("squashed change 1").rect();
            wheel(&mut harness, first.center(), egui::vec2(0.0, -4000.0));
            for _ in 0..40 {
                harness.step();
            }
            let last = harness.get_by_label(last_line).rect();
            assert!(
                window.contains_rect(last),
                "{case}: the wheel over the card did not reach {last_line:?} at {last:?}"
            );
        }
        let link = harness.get_by_label("Open on GitHub").rect();
        assert!(
            window.contains_rect(link),
            "{case}: the GitHub link at {link:?} is out of the window"
        );
        assert!(
            harness.query_by_label("Copy").is_none(),
            "{case}: the author card still has a copy button\n{}",
            labels(&harness)
        );
        let hashes = label_rects(&harness, OLDER);
        assert_eq!(
            hashes.len(),
            1,
            "{case}: expected the card hash once\n{}",
            labels(&harness)
        );
        click_at(&mut harness, hashes[0].center());
        assert_eq!(
            copied_texts(&harness),
            [OLDER],
            "{case}: clicked {:?}\nlabels:\n{}",
            hashes[0],
            labels(&harness)
        );
        settle(&mut harness);
        harness.get_by_label(&copied_notice(OLDER));
    }
}

/// One commit with a co-author, a tag, an issue reference and one renamed
/// file whose diff is ready.
fn estuary_commit() -> OpenedRepo {
    let mut repo = one_commit("field notes from the estuary");
    let oid = repo.latest.as_ref().expect("commit").oid.clone();
    store_hover(
        &mut repo,
        CommitHover {
            oid: oid.clone(),
            author: person("Ada Lovelace", "ada@example.invalid"),
            co_authors: vec![person("Grace Hopper", "grace@example.invalid")],
            authored_unix: 1_700_000_000,
            authored_at: "2024-05-01 09:30".to_owned(),
            message: "field notes from the estuary\n\nFixes #12".to_owned(),
            files: vec![CommitFile {
                path: "notes/seal.txt".to_owned(),
                previous: Some("notes/old-seal.txt".to_owned()),
                insertions: Some(1),
                deletions: Some(1),
            }],
            stats: Some(CommitStats {
                files: 1,
                insertions: 1,
                deletions: 1,
            }),
            tags: vec!["v1,0".to_owned()],
        },
    );
    let path = "notes/seal.txt".to_owned();
    let read = read_diff(&path, "vault door shuts\n", "vault door opens\n");
    repo.diffs.insert((oid, path), read);
    repo
}

const RENAMED_HEADING: &str = "notes/seal.txt (was notes/old-seal.txt)";

/// Rests on the history row's author until the card names the co-author.
fn hover_row_author(harness: &mut Harness<'_, Screen>, case: &str) {
    let author_title = header_title(harness, "Author");
    let row_author = label_rects(harness, "Ada Lovelace")
        .into_iter()
        .find(|rect| (rect.left() - author_title.left()).abs() < 80.0)
        .unwrap_or_else(|| panic!("{case}: no history author"));
    hover_until(harness, row_author.center(), "Co-author");
}

/// The author card can cover the sidebar. Leave it, then click View changes.
fn open_changes(harness: &mut Harness<'_, Screen>) {
    move_pointer(harness, egui::pos2(8.0, 8.0));
    harness.step();
    let button = harness.get_by_label("View changes").rect().center();
    click_at(harness, button);
    settle(harness);
}

#[test]
fn view_changes_shows_tags_and_a_colored_diff() {
    const ADDRESS: &str = "<ada@example.invalid>";
    const DATE: &str = " · 2024-05-01 09:30";
    let mut harness = history_window(estuary_commit(), true);
    harness.get_by_label("v1,0");
    for (name, count) in [
        ("Files changed", "1"),
        ("Insertions", "+1"),
        ("Deletions", "-1"),
    ] {
        assert_change_count(&harness, name, count);
    }
    let sidebar_branches = label_rects(&harness, "main").len();
    let addresses = harness.query_all_by_label(ADDRESS).count();
    let dates = harness.query_all_by_label_contains(DATE).count();
    let people = ["AL", "GH"].map(|initials| (initials, painted_text(&harness, initials).len()));
    hover_row_author(&mut harness, "egui's fonts");
    // The card repeats the sidebar's address and date, and draws an avatar
    // for the author and one for the co-author.
    assert_eq!(
        harness.query_all_by_label(ADDRESS).count(),
        addresses + 1,
        "the card should give the author's address\n{}",
        labels(&harness)
    );
    assert_eq!(
        harness.query_all_by_label_contains(DATE).count(),
        dates + 1,
        "the card should give the read commit's date\n{}",
        labels(&harness)
    );
    // The commit is from 2023: both count the years since then, which takes
    // the clock, where a missing one reads "just now".
    for node in harness.query_all_by_label_contains(DATE) {
        let access = node.accesskit_node();
        let text = access
            .label()
            .or_else(|| access.value())
            .unwrap_or_default();
        assert!(
            text.strip_suffix(DATE)
                .is_some_and(|age| age.ends_with(" years ago")),
            "{text:?} should say how many years ago"
        );
    }
    for (initials, before) in people {
        assert_eq!(
            painted_text(&harness, initials).len(),
            before + 1,
            "the card should draw {initials}'s avatar"
        );
    }
    assert!(
        label_rects(&harness, "v1,0").len() >= 2,
        "the tag should be on the sidebar and the card\n{}",
        labels(&harness)
    );
    assert_eq!(
        label_rects(&harness, "main").len(),
        sidebar_branches + 1,
        "the card should name the commit's branch\n{}",
        labels(&harness)
    );
    open_changes(&mut harness);
    assert!(
        !label_rects(&harness, RENAMED_HEADING).is_empty(),
        "the file list did not open\n{}",
        labels(&harness)
    );
    let added = painted(&harness, "vault door opens")[0];
    let removed = painted(&harness, "vault door shuts")[0];
    let palette = theme::DEFAULT_THEME.palette;
    assert!(
        rects_filled(&harness, palette.diff_added_fill)
            .iter()
            .any(|rect| rect.contains(added.center())),
        "the added line has no green background"
    );
    assert!(
        rects_filled(&harness, palette.diff_removed_fill)
            .iter()
            .any(|rect| rect.contains(removed.center())),
        "the removed line has no red background"
    );
}

/// kittest panics on a glyph no loaded face has. Each interface face draws
/// the history, the branches, the commit sidebar, the author card, a renamed
/// file's change, and the question before a branch is deleted, which has room
/// above its buttons.
#[test]
fn every_interface_face_draws_the_repository() {
    for face in UI_FACES {
        let mut repo = estuary_commit();
        push_to_github(&mut repo, &ada_notes());
        let mut screen = screen(repo, HistoryColumns::default(), true, true);
        screen.face = Some(face.id);
        let mut harness = harness(egui::vec2(1800.0, HEIGHT), screen);
        hover_row_author(&mut harness, face.id);
        assert!(
            harness.query_by_label_contains("#12").is_some(),
            "{}: the card has no issue link\n{}",
            face.id,
            labels(&harness)
        );
        open_changes(&mut harness);
        harness.get_by_label(RENAMED_HEADING);

        let repo = &mut harness.state_mut().repo;
        repo.changes = None;
        repo.deletion = Some(cthulhu_git::git::Deletion {
            name: "feature/necronomicon".to_owned(),
            tip: "0123456789abcdef0123456789abcdef01234567".to_owned(),
            lost: 100_000,
        });
        harness.run_steps(3);
        let question = harness.get_by_label_contains("on no other branch").rect();
        let answer = harness.get_by_role_and_label(Role::Button, "Cancel").rect();
        assert!(
            question.bottom() <= answer.top(),
            "{}: the question at {question:?} runs into {answer:?}",
            face.id
        );
    }
}

fn rects_filled(harness: &Harness<'_, Screen>, color: egui::Color32) -> Vec<egui::Rect> {
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        collect_filled(&clipped.shape, color, &mut found);
    }
    found
}

fn collect_filled(shape: &egui::Shape, color: egui::Color32, found: &mut Vec<egui::Rect>) {
    match shape {
        egui::Shape::Rect(rect) if rect.fill == color => found.push(rect.rect),
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_filled(shape, color, found);
            }
        }
        _ => {}
    }
}

/// The two icon buttons in the top bar, not the ones in the bottom bar.
fn panel_toggle_rects(harness: &Harness<'_, Screen>) -> Vec<egui::Rect> {
    let buttons: Vec<_> = harness
        .query_all_by_role(Role::Button)
        .map(|node| node.rect())
        .collect();
    let top = buttons
        .iter()
        .map(eframe::egui::Rect::top)
        .fold(f32::MAX, f32::min);
    buttons
        .into_iter()
        .filter(|rect| rect.top() < top + 4.0)
        .collect()
}
