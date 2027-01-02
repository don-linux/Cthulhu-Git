//! The repository screen: its bars, the branch menu, fetch and pull, and
//! what stays reachable at the minimum window.

use std::cell::RefCell;
use std::rc::Rc;

use cthulhu_git::git::{Change, Head, Upstream};
use cthulhu_git::github::GitHubRepo;
use cthulhu_git::settings::HistoryColumns;
use eframe::egui::{self, CursorIcon, accesskit::Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{self, NodeT, Queryable};

use super::avatars::AvatarService;
use super::commit::WorkTree;
use super::repo_view;
use super::terminal::Terminal;
#[cfg(unix)]
use super::terminal::{begin_test_shell, end_test_shell, focus_id};
#[cfg(unix)]
use super::test_support::temp_dir;
use super::test_support::{
    ActionLog, FixtureCommit, PIXELS_PER_POINT, WINDOW_SIZE, assert_exact, assert_text,
    bar_buttons, button_covering, button_dump, button_label, buttons_labeled, changes_modal,
    click_labeled, commit, describe_action, describe_actions, hover_tooltip, in_menu, label_rect,
    listed_branch, open_typefaces, opened, push_to_github, repo_at, seed_latest_hover,
    settings_at_rest, show_repo, top_bar_buttons, ui_harness, visible_text,
};
use super::{Action, FOLDER_BUSY, ListedBranch, OpenedRepo, SyncKind, theme};

/// Something to commit, so the bar has its Commit button.
fn one_change() -> WorkTree {
    WorkTree::planted(vec![Change::new("new.txt", *b"??")])
}

fn bottom_bar_buttons<State>(harness: &Harness<'_, State>) -> Vec<egui::Rect> {
    bar_buttons(harness, false)
}

struct RepoDrive {
    repo: OpenedRepo,
    branches_open: bool,
    detail_open: bool,
    terminal_open: bool,
    syncing: Option<SyncKind>,
    busy: bool,
}

fn closed_repo(repo: OpenedRepo) -> RepoDrive {
    RepoDrive {
        repo,
        branches_open: false,
        detail_open: false,
        terminal_open: false,
        syncing: None,
        busy: false,
    }
}

/// `show_repo` drops its actions. This keeps the latest frame's list.
fn drive_repo(drive: RepoDrive) -> (Harness<'static, ()>, Rc<RefCell<RepoDrive>>, ActionLog) {
    let state = Rc::new(RefCell::new(drive));
    let state_ui = Rc::clone(&state);
    let actions = Rc::new(RefCell::new(Vec::new()));
    let actions_ui = Rc::clone(&actions);
    let mut avatars = AvatarService::disabled();
    let harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_pixels_per_point(PIXELS_PER_POINT)
        .build_ui(move |ui| {
            let mut drive = state_ui.borrow_mut();
            let branches_open = drive.branches_open;
            let detail_open = drive.detail_open;
            let terminal_open = drive.terminal_open;
            let syncing = drive.syncing;
            let busy = drive.busy;
            let produced = repo_view::show(
                ui,
                &mut drive.repo,
                &repo_view::ViewState {
                    error: None,
                    branches_open,
                    detail_open,
                    terminal_open,
                    syncing,
                    columns: HistoryColumns::default(),
                    history_loading: false,
                    busy,
                },
                &mut avatars,
            );
            *actions_ui.borrow_mut() = produced;
        });
    (harness, state, actions)
}

fn bottom_row_nodes<'a, State>(harness: &'a Harness<'_, State>) -> Vec<egui_kittest::Node<'a>> {
    let window = harness.ctx.content_rect();
    // A scrolled menu keeps layout rects for rows the clip hides. One of those
    // centers can still sit inside the window, below the bottom bar.
    let nodes: Vec<_> = harness
        .query_all_by_role(Role::Button)
        .filter(|node| !in_menu(node) && window.contains(node.rect().center()))
        .collect();
    let bottom_y = nodes
        .iter()
        .map(|node| node.rect().center().y)
        .fold(f32::MIN, f32::max);
    let mut row: Vec<_> = nodes
        .into_iter()
        .filter(|node| (node.rect().center().y - bottom_y).abs() < 8.0)
        .collect();
    row.sort_by(|left, right| left.rect().left().total_cmp(&right.rect().left()));
    row
}

fn click_bottom_index<State>(harness: &Harness<'_, State>, index: usize) {
    let nodes = bottom_row_nodes(harness);
    assert!(
        nodes.len() > index,
        "bottom row has {} buttons\n{}",
        nodes.len(),
        button_dump(harness)
    );
    nodes[index].click();
}

fn assert_in_window(rect: egui::Rect, what: &str) {
    assert!(rect.width() > 1.0, "{what} width {:.2}", rect.width());
    assert!(rect.height() > 1.0, "{what} height {:.2}", rect.height());
    assert!(rect.left() >= -1.0, "{what} left {:.2}", rect.left());
    assert!(
        rect.right() <= WINDOW_SIZE.x + 1.0,
        "{what} right {:.2} past {}",
        rect.right(),
        WINDOW_SIZE.x
    );
}

fn assert_no_checkout(actions: &[Action]) {
    assert!(
        actions
            .iter()
            .all(|action| !matches!(action, Action::Checkout(_))),
        "unexpected checkout: {}",
        describe_actions(actions)
    );
}

fn assert_only_checkout(actions: &[Action], name: &str) {
    assert_eq!(
        actions.len(),
        1,
        "expected one Checkout, got {}",
        describe_actions(actions)
    );
    let Action::Checkout(got) = &actions[0] else {
        panic!("expected Checkout, got {}", describe_actions(actions));
    };
    assert_eq!(got.as_bytes(), name.as_bytes(), "checkout payload bytes");
}

/// The menu marks the current branch as selected, and no other.
fn assert_marked_current(harness: &Harness<'_, ()>, current: &str, other: &str) {
    for (name, marked) in [(current, true), (other, false)] {
        let toggled = menu_row(harness, name).accesskit_node().toggled();
        assert_eq!(
            toggled == Some(egui::accesskit::Toggled::True),
            marked,
            "{name} row toggled={toggled:?}"
        );
    }
}

fn on_screen(rect: egui::Rect) -> bool {
    rect.width() > 1.0
        && rect.height() > 1.0
        && rect.center().x >= -1.0
        && rect.center().x <= WINDOW_SIZE.x + 1.0
        && rect.center().y >= -1.0
        && rect.center().y <= WINDOW_SIZE.y + 1.0
}

/// Buttons named `name` inside an open menu. The history's branch tags are
/// buttons named after the same branches.
fn menu_rows<'a, State>(
    harness: &'a Harness<'_, State>,
    name: &str,
) -> Vec<egui_kittest::Node<'a>> {
    buttons_labeled(harness, name)
        .into_iter()
        .filter(in_menu)
        .collect()
}

/// The opening frame is a sizing pass: rows sit at the origin and are disabled.
/// A row is ready once it is on screen and can take a click.
fn menu_row_ready<State>(harness: &Harness<'_, State>, name: &str) -> bool {
    menu_rows(harness, name)
        .iter()
        .any(|node| on_screen(node.rect()) && !node.accesskit_node().is_disabled())
}

/// The menu popup measures on the opening frame. One extra step places it.
fn open_branch_menu(harness: &mut Harness<'static, ()>, marker: &str) {
    if !menu_row_ready(harness, marker) {
        click_bottom_index(harness, 3);
        harness.step();
    }
    if !menu_row_ready(harness, marker) {
        harness.step();
    }
    assert!(
        menu_row_ready(harness, marker),
        "menu did not list {marker}\n{}",
        button_dump(harness)
    );
}

fn click_menu_row(harness: &mut Harness<'static, ()>, name: &str) {
    menu_row(harness, name).click();
    harness.step();
}

/// Picks the row of the branch already checked out, with the pointer or with
/// `key`: it asks for nothing, and the menu closes.
fn assert_current_row_only_closes(
    harness: &mut Harness<'static, ()>,
    actions: &ActionLog,
    current: &str,
    key: Option<egui::Key>,
) {
    open_branch_menu(harness, "feature");
    if let Some(key) = key {
        menu_row(harness, current).focus();
        harness.step();
        harness.key_press(key);
        // The key goes down on one frame and up on the next.
        harness.step();
    } else {
        click_menu_row(harness, current);
    }
    assert!(
        actions.borrow().is_empty(),
        "{key:?}: picking the current branch emitted {}",
        describe_actions(&actions.borrow())
    );
    harness.step();
    assert!(
        buttons_labeled(harness, "feature").is_empty(),
        "{key:?}: picking the current branch left the menu open\n{}",
        button_dump(harness)
    );
}

fn menu_row<'a>(harness: &'a Harness<'_, ()>, name: &str) -> egui_kittest::Node<'a> {
    let matches = menu_rows(harness, name);
    assert_eq!(
        matches.len(),
        1,
        "menu rows named {name:?}\n{}",
        button_dump(harness)
    );
    matches.into_iter().next().expect("menu row")
}

struct PaintedText {
    rect: egui::Rect,
    elided: bool,
    text: String,
}

fn painted_texts<State>(harness: &Harness<'_, State>) -> Vec<PaintedText> {
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        collect_text(clipped.clip_rect, &clipped.shape, &mut found);
    }
    found
}

fn collect_text(clip: egui::Rect, shape: &egui::Shape, found: &mut Vec<PaintedText>) {
    match shape {
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_text(clip, shape, found);
            }
        }
        egui::Shape::Text(text) => {
            let painted = text.visual_bounding_rect().intersect(clip);
            if painted.width() <= 0.0 || painted.height() <= 0.0 {
                return;
            }
            found.push(PaintedText {
                rect: painted,
                elided: text.galley.elided,
                text: text.galley.job.text.clone(),
            });
        }
        _ => {}
    }
}

#[test]
fn a_long_name_fills_the_bar_and_a_bidi_summary_stays_inside_the_minimum_window() {
    let name = "N".repeat(400);
    let summary = "port \u{202E}starboard\u{202C} side";
    let mut repo = opened(&name, &[commit(summary)], false);
    let harness = ui_harness(|ui| {
        let _ = show_repo(ui, &mut repo, true, true, false);
    });
    let top = top_bar_buttons(&harness);
    let (first, last) = (top[0], top[top.len() - 1]);
    let shown = label_rect(&harness, &name);
    assert!(
        shown.left() >= first.right()
            && shown.right() <= last.left()
            && shown.top() >= first.top() - 1.0
            && shown.bottom() <= first.bottom() + 1.0,
        "the name at {shown:?} leaves the bar between {first:?} and {last:?}"
    );
    // Cut short, it still takes the room between them.
    let gaps = (shown.left() - first.right(), last.left() - shown.right());
    assert!(
        gaps.0.max(gaps.1) < first.width(),
        "the name at {shown:?} leaves gaps {gaps:?} beside toggles {:.2} wide",
        first.width()
    );
    // The history scrolls sideways under its clip, and the sidebar scrolls
    // down, so the sidebar's summary must keep both sides in the window.
    let sidebar = harness.get_by_label("Latest commit").rect();
    let summaries: Vec<_> = harness
        .query_all_by_role(Role::Label)
        .filter(|node| node.value().as_deref() == Some(summary))
        .map(|node| node.rect())
        .filter(|rect| (rect.left() - sidebar.left()).abs() <= 1.0)
        .collect();
    assert!(
        !summaries.is_empty(),
        "no summary under the sidebar at {sidebar:?}\n{}",
        visible_text(&harness)
    );
    for rect in summaries {
        assert!(
            rect.left() >= 0.0 && rect.right() <= WINDOW_SIZE.x,
            "the summary at {rect:?} leaves the window"
        );
    }
}

/// `main` and `feature`, a commit on GitHub, and the terminal beneath it.
fn full_repository(size: egui::Vec2) -> Harness<'static, ()> {
    let mut repo = repo_at(
        "names",
        Head::Branch("main".to_owned()),
        vec![listed_branch("main", true), listed_branch("feature", false)],
    );
    let github = GitHubRepo {
        owner: "ada".to_owned(),
        name: "names".to_owned(),
    };
    push_to_github(&mut repo, &github);
    seed_latest_hover(&mut repo);
    // The repository's folder does not exist, so the terminal shows its
    // exit notice without starting a shell. Its divider is drawn all the same.
    Harness::builder()
        .with_size(size)
        .with_pixels_per_point(PIXELS_PER_POINT)
        .build_ui(move |ui| {
            let _ = show_repo(ui, &mut repo, true, true, true);
        })
}

/// A branch's name does what its checkbox does, the GitHub mark what the link
/// beside it does, and the terminal's divider only follows the pointer. Tab
/// stopping on them would double the way through a long list.
#[test]
fn tab_passes_by_what_repeats_another_control() {
    let harness = full_repository(egui::Vec2::new(1600.0, 600.0));
    let focusable = |node: &egui_kittest::Node<'_>| {
        node.accesskit_node()
            .data()
            .supports_action(egui::accesskit::Action::Focus)
    };
    let mut cases = vec![
        (
            "the GitHub mark",
            harness.get_by_role_and_label(Role::Link, "GitHub"),
            false,
        ),
        (
            "the link beside it",
            harness.get_by_role_and_label(Role::Link, "Open on GitHub"),
            true,
        ),
        (
            "the divider",
            harness.get_by_role_and_label(Role::Splitter, "Resize the terminal"),
            false,
        ),
        (
            "a branch's checkbox",
            harness.get_by_role_and_label(Role::CheckBox, "feature"),
            true,
        ),
    ];
    cases.push(("a branch's name", branch_row(&harness, "feature").1, false));
    for (case, node, stops) in cases {
        assert_eq!(focusable(&node), stops, "{case:?}");
    }
}

/// Screen readers need a name on every control: anything that takes a
/// click or the keyboard focus, including the icon-only buttons, the branch
/// checkboxes, the history cells and the token field.
#[test]
fn every_control_has_an_accessible_name() {
    const HOME_ROW: &str = if cfg!(target_os = "macos") {
        "Go to the home screen: Shift + Cmd + H"
    } else {
        "Go to the home screen: Ctrl + Space"
    };
    /// Each name to find, and whether it reads as selected: `None` for a
    /// control that is not one of several choices.
    type Names = &'static [(&'static str, Option<bool>)];
    let settings = |page: &str| {
        let mut harness = settings_at_rest();
        click_labeled(&harness, page);
        harness.step();
        harness
    };
    let typefaces = |page: &str| {
        let mut harness = settings(page);
        open_typefaces(&mut harness);
        harness
    };
    let modal = changes_modal(vec![
        cthulhu_git::git::CommitFile {
            path: "guide/setup.md".to_owned(),
            previous: Some("docs/install.md".to_owned()),
            insertions: Some(1),
            deletions: Some(1),
        },
        cthulhu_git::git::CommitFile {
            path: "README.md".to_owned(),
            previous: None,
            insertions: Some(2),
            deletions: None,
        },
    ]);
    let mut repo = opened("commit", &[commit("one")], false);
    repo.work = WorkTree::planted(vec![
        Change::new("guide/setup.md", *b"M "),
        Change::new("README.md", *b"??"),
    ]);
    repo.work.open();
    let commit_window = ui_harness(move |ui| {
        let palette = theme::DEFAULT_THEME.palette;
        let _ = super::commit::show(ui.ctx(), &mut repo, None, &palette);
    });
    let mut shortcut = settings("Shortcuts");
    let row = buttons_labeled(&shortcut, HOME_ROW);
    // Out of view at this size, where a pointer would not reach it.
    row[0].click_accesskit();
    shortcut.run_steps(3);
    let new_keys: Names = &[(HOME_ROW, None), ("Save", None), ("Cancel", None)];
    let shortcut = ("the new keys of a shortcut", shortcut, new_keys);
    // The smallest window has room for one sidebar at a time.
    let mut branches = full_repository(WINDOW_SIZE);
    click_labeled(&branches, "Show branches");
    branches.run_steps(4);
    let branches = (
        "the branches at the smallest window",
        branches,
        &[("feature", None), ("Show commit details", None)][..],
    );
    let cases: [(&str, Harness<'_, ()>, Names); 11] = [
        (
            "the repository at the smallest window",
            full_repository(WINDOW_SIZE),
            &[
                ("Settings", None),
                ("Open another repository", None),
                ("main", None),
                ("Show branches", None),
            ],
        ),
        (
            "the repository wide enough for every history column",
            full_repository(egui::Vec2::new(1600.0, 600.0)),
            &[("Settings", None), ("main", None), ("feature", None)],
        ),
        (
            "Settings, Appearance",
            settings("Appearance"),
            &[
                ("Appearance", Some(true)),
                ("Terminal", Some(false)),
                ("Interface typeface: Ubuntu Sans", None),
            ],
        ),
        (
            "the interface typefaces",
            typefaces("Appearance"),
            &[
                ("Close", None),
                ("Ubuntu Sans", Some(true)),
                ("Inter", Some(false)),
            ],
        ),
        (
            "Settings, Terminal",
            settings("Terminal"),
            &[
                ("Terminal", Some(true)),
                ("Terminal typeface: OpenMono Nerd", None),
            ],
        ),
        (
            "the terminal typefaces",
            typefaces("Terminal"),
            &[("Hack", Some(false)), ("OpenMono Nerd", Some(true))],
        ),
        (
            "Settings, History",
            settings("History"),
            &[("Reset all column widths", None)],
        ),
        (
            "Settings, GitHub Auth",
            settings("GitHub Auth"),
            &[("GitHub token", None), ("Verify", None)],
        ),
        (
            "Settings, About",
            settings("About"),
            &[("Copy version info", None)],
        ),
        (
            "a commit's changes",
            modal,
            &[
                ("setup.md (was docs/install.md)  guide/", Some(true)),
                ("README.md", Some(false)),
            ],
        ),
        (
            "the commit window",
            commit_window,
            &[
                ("Commit", None),
                ("Commit message", None),
                ("Stage guide/setup.md", Some(true)),
                ("Stage README.md", Some(false)),
                ("setup.md  guide/", Some(true)),
                ("README.md", Some(false)),
            ],
        ),
    ];
    for (case, mut harness, expected) in cases.into_iter().chain([shortcut, branches]) {
        harness.step();
        // egui's own scroll bars carry no name, and the app cannot give them one.
        let controls = harness.query_all(kittest::by().predicate(|node| {
            let data = node.data();
            (data.supports_action(egui::accesskit::Action::Click)
                || data.supports_action(egui::accesskit::Action::Focus))
                && data.role() != Role::ScrollBar
        }));
        let mut named = Vec::new();
        let mut unnamed = Vec::new();
        for node in controls {
            let access = node.accesskit_node();
            match access.label().or_else(|| access.value()) {
                Some(name) if !name.is_empty() => {
                    let selected = access
                        .toggled()
                        .map(|toggled| toggled == egui::accesskit::Toggled::True);
                    named.push((name, selected));
                }
                _ => unnamed.push(format!("{:?} at {:?}", access.role(), node.rect())),
            }
        }
        assert!(
            unnamed.is_empty(),
            "{case:?}: controls without a name: {unnamed:#?}"
        );
        for &(name, selected) in expected {
            assert!(
                named
                    .iter()
                    .any(|(found, state)| found == name
                        && (selected.is_none() || *state == selected)),
                "{case:?}: {name:?} selected {selected:?} in {named:?}"
            );
        }
    }
}

#[test]
fn fetch_and_pull_sit_beside_the_branch_name() {
    let mut repo = opened("beside", &[commit("one")], false);
    seed_latest_hover(&mut repo);
    repo.branches[0].branch.upstream = Upstream::Tracking {
        name: "origin/main".to_owned(),
        remote: true,
        ahead: 1,
        behind: 0,
    };
    let mut harness = ui_harness(|ui| {
        let _ = show_repo(ui, &mut repo, true, true, false);
    });
    assert_text(&harness, "Fetch");
    assert_text(&harness, "Pull");
    let row = bottom_bar_buttons(&harness);
    assert_eq!(
        row.len(),
        7,
        "expected home, folder, settings, branch, fetch, pull and terminal\n{}",
        button_dump(&harness)
    );
    assert_eq!(
        hover_tooltip(&mut harness, row[0]),
        "Open another repository"
    );
    assert_eq!(hover_tooltip(&mut harness, row[1]), "Open a folder");
    assert_eq!(hover_tooltip(&mut harness, row[2]), "Settings");
    let row = bottom_bar_buttons(&harness);
    assert!(
        row[0].right() <= row[1].left() + 1.0,
        "folder overlaps home ({:?} then {:?})",
        row[0],
        row[1]
    );
    assert!(
        row[1].right() <= row[2].left() + 1.0,
        "settings overlaps folder ({:?} then {:?})",
        row[1],
        row[2]
    );
    assert!(
        row[3].right() <= row[4].left() + 1.0,
        "fetch overlaps the branch button ({:?} then {:?})",
        row[3],
        row[4]
    );
    assert!(
        row[4].right() <= row[5].left() + 1.0,
        "pull overlaps fetch ({:?} then {:?})",
        row[4],
        row[5]
    );
    let branch_to_fetch = row[4].left() - row[3].right();
    let pull_to_terminal = row[6].left() - row[5].right();
    assert!(
        pull_to_terminal + 1.0 >= branch_to_fetch,
        "spare width should sit before the terminal, not between the branch and fetch \
         (branch gap {branch_to_fetch}, pull-to-terminal {pull_to_terminal})"
    );

    let long = "b".repeat(240);
    let mut repo = opened("beside-long", &[commit("one")], false);
    repo.work = one_change();
    seed_latest_hover(&mut repo);
    repo.info.head = Head::Branch(long.clone());
    repo.branches[0].branch.name = long.clone();
    repo.branches[0].branch.upstream = Upstream::Tracking {
        name: "origin/main".to_owned(),
        remote: true,
        ahead: 0,
        behind: 0,
    };
    let harness = ui_harness(|ui| {
        let _ = show_repo(ui, &mut repo, true, true, false);
    });
    let row = bottom_bar_buttons(&harness);
    assert_eq!(
        row.len(),
        8,
        "long branch bottom row\n{}",
        button_dump(&harness)
    );
    assert!(
        row[6].right() <= row[7].left() + 1.0,
        "commit is pushed past the terminal ({:?} then {:?})",
        row[6],
        row[7]
    );
    assert!(
        row[7].right() <= WINDOW_SIZE.x + 1.0,
        "terminal right {:.2} leaves the window",
        row[7].right()
    );
    // The long name takes the spare width: what is left before the terminal
    // would not hold one more control.
    let spare = row[7].left() - row[6].right();
    assert!(
        spare < row[5].width(),
        "the long name leaves {spare:.2} before the terminal, more than Pull's {:.2}",
        row[5].width()
    );
    let branch = row[3];
    let fetch_left = row[4].left();
    let on_bar: Vec<_> = painted_texts(&harness)
        .into_iter()
        .filter(|painted| {
            painted.text == long
                && painted.rect.center().y >= branch.top() - 2.0
                && painted.rect.center().y <= branch.bottom() + 2.0
                && painted.rect.left() >= branch.left() - 4.0
                && painted.rect.left() <= branch.right() + 4.0
        })
        .collect();
    assert!(
        !on_bar.is_empty(),
        "no galley of the 240-character branch name on the branch button\n{}",
        painted_texts(&harness)
            .iter()
            .filter(|painted| painted.text.chars().filter(|ch| *ch == 'b').count() > 40)
            .map(|painted| {
                format!(
                    "elided={} rect={:?} len={}",
                    painted.elided,
                    painted.rect,
                    painted.text.chars().count()
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    );
    for painted in &on_bar {
        assert!(
            painted.rect.right() <= fetch_left + 1.0,
            "branch galley right {:.2} crosses Fetch at {fetch_left:.2}",
            painted.rect.right()
        );
    }
}

/// git lists every file a pull or a switch would overwrite, so the error
/// above the history can run to hundreds of lines.
#[test]
fn the_minimum_window_keeps_the_bottom_bar_reachable() {
    let long_error = (1..=300)
        .map(|line| format!("\tsrc/module_{line}/lib.rs"))
        .collect::<Vec<_>>()
        .join("\n");
    for (case, error) in [("no error", None), ("a 300-line error", Some(&*long_error))] {
        let mut repo = opened("minimum", &[commit("one")], false);
        repo.work = one_change();
        let harness = ui_harness(|ui| {
            let _ = repo_view::show(
                ui,
                &mut repo,
                &repo_view::ViewState {
                    error,
                    branches_open: true,
                    detail_open: true,
                    terminal_open: false,
                    syncing: None,
                    columns: HistoryColumns::default(),
                    history_loading: false,
                    busy: false,
                },
                &mut AvatarService::disabled(),
            );
        });
        let row = bottom_bar_buttons(&harness);
        assert_eq!(
            row.len(),
            8,
            "{case}: bottom row\n{}",
            button_dump(&harness)
        );
        assert_eq!(
            button_label(&bottom_row_nodes(&harness)[3]),
            "main",
            "{case}"
        );
        assert_eq!(
            button_label(&bottom_row_nodes(&harness)[4]),
            "Fetch",
            "{case}"
        );
        assert_eq!(
            button_label(&bottom_row_nodes(&harness)[5]),
            "Pull",
            "{case}"
        );
        assert_in_window(row[1], &format!("{case}: folder"));
        assert_in_window(row[3], &format!("{case}: branch"));
        assert_in_window(row[4], &format!("{case}: fetch"));
        assert_in_window(row[5], &format!("{case}: pull"));
        assert_eq!(
            button_label(&bottom_row_nodes(&harness)[6]),
            "Commit",
            "{case}"
        );
        assert_in_window(row[6], &format!("{case}: commit"));
        let title = label_rect(&harness, "Commit history (1)");
        assert!(
            on_screen(title),
            "{case}: the history title at {title:?} is out of the window"
        );
    }
}

#[test]
fn the_folder_button_browses_once_and_ignores_a_second_click_while_busy() {
    let (mut harness, drive, actions) =
        drive_repo(closed_repo(opened("browse", &[commit("one")], false)));
    let row = bottom_bar_buttons(&harness);
    assert!(row.len() >= 2, "bottom row\n{}", button_dump(&harness));
    let home_index = (0..row.len())
        .find(|&index| hover_tooltip(&mut harness, row[index]) == "Open another repository")
        .expect("home tooltip");
    let row = bottom_bar_buttons(&harness);
    assert!(
        home_index + 1 < row.len(),
        "nothing sits right of home\n{}",
        button_dump(&harness)
    );
    assert_eq!(
        hover_tooltip(&mut harness, row[home_index + 1]),
        "Open a folder"
    );
    {
        let row = bottom_bar_buttons(&harness);
        button_covering(&harness, row[home_index + 1]).click();
    }
    harness.step();
    assert_exact(&actions.borrow(), &["Browse"]);

    drive.borrow_mut().busy = true;
    harness.step();
    let row = bottom_bar_buttons(&harness);
    assert_eq!(
        hover_tooltip(&mut harness, row[home_index + 1]),
        "A folder is already being opened."
    );
    {
        let row = bottom_bar_buttons(&harness);
        let folder = button_covering(&harness, row[home_index + 1]);
        assert!(folder.accesskit_node().is_disabled());
        assert_eq!(button_label(&folder), "Open a folder");
        folder.click();
    }
    harness.step();
    assert!(
        actions.borrow().is_empty(),
        "busy folder click emitted {}",
        describe_actions(&actions.borrow())
    );
    let row = bottom_bar_buttons(&harness);
    assert!(
        button_covering(&harness, row[home_index + 1])
            .accesskit_node()
            .is_disabled()
    );
}

/// The strip lives in the detail sidebar. With that hidden, the terminal
/// button offers to show it, and one click does.
#[test]
fn the_terminal_button_shows_the_terminal_in_one_click() {
    // (detail open, terminal open, hover, actions from one click)
    let cases = [
        (false, true, "Show terminal", &["ToggleDetailSidebar"][..]),
        (false, false, "Show terminal", &["ToggleTerminal"][..]),
        (true, false, "Show terminal", &["ToggleTerminal"][..]),
    ];
    for case @ (detail_open, terminal_open, hover, expected) in cases {
        let mut drive = closed_repo(opened("terminal-toggle", &[commit("one")], false));
        drive.detail_open = detail_open;
        drive.terminal_open = terminal_open;
        let (mut harness, _drive, actions) = drive_repo(drive);
        let row = bottom_bar_buttons(&harness);
        assert_eq!(row.len(), 7, "{case:?}\n{}", button_dump(&harness));
        assert_eq!(hover_tooltip(&mut harness, row[6]), hover, "{case:?}");
        button_covering(&harness, row[6]).click();
        harness.step();
        let got: Vec<String> = actions.borrow().iter().map(describe_action).collect();
        assert_eq!(got, expected, "{case:?}");
    }
}

/// The repository screen as the app drives it: the sidebars saved open follow
/// its actions, and `saved` lists them.
struct Driven {
    repo: OpenedRepo,
    open: [bool; 3],
    saved: Vec<String>,
}

fn saved_window(width: f32, open: [bool; 3]) -> Harness<'static, Driven> {
    let commits = [("a", "newer"), ("b", "older")].map(|(digit, summary)| FixtureCommit {
        oid: digit.repeat(40),
        summary: summary.to_owned(),
    });
    let mut repo = opened("sidebars", &commits, false);
    seed_latest_hover(&mut repo);
    repo.terminal = Some(Terminal::Exited {
        message: "exit 0".to_owned(),
    });
    let mut harness = Harness::builder()
        .with_size(egui::vec2(width, 600.0))
        .build_ui_state(
            |ui, window: &mut Driven| {
                let [branches, detail, terminal] = window.open;
                for action in show_repo(ui, &mut window.repo, branches, detail, terminal) {
                    match action {
                        Action::ToggleBranchesSidebar => window.open[0] = !branches,
                        Action::ToggleDetailSidebar => window.open[1] = !detail,
                        Action::ToggleTerminal => {
                            window.open[2] = !terminal;
                            window.open[1] |= !terminal;
                        }
                        _ => continue,
                    }
                    window.saved.push(describe_action(&action));
                }
            },
            Driven {
                repo,
                open,
                saved: Vec::new(),
            },
        );
    harness.run_steps(3);
    harness
}

/// Whether the branches, the details and the terminal are on screen, by what
/// their buttons offer.
fn sidebars_shown(harness: &Harness<'_, Driven>) -> [bool; 3] {
    ["Hide branches", "Hide commit details", "Hide terminal"]
        .map(|label| !buttons_labeled(harness, label).is_empty())
}

/// Both sidebars at their narrowest would leave the history a few points.
#[test]
fn a_narrow_window_shows_one_sidebar_at_a_time_and_saves_nothing() {
    const WIDE: f32 = 1280.0;
    const NARROW: f32 = WINDOW_SIZE.x;
    // (case, terminal open, buttons clicked, what shows after: branches,
    // details, terminal)
    type Case = (&'static str, bool, &'static [&'static str], [bool; 3]);
    const CASES: [Case; 7] = [
        ("as it opens", false, &[], [false, true, false]),
        ("with the terminal", true, &[], [false, true, true]),
        (
            "the branches asked for",
            true,
            &["Show branches"],
            [true, false, false],
        ),
        (
            "the details asked for again",
            false,
            &["Show branches", "Show commit details"],
            [false, true, false],
        ),
        (
            "the terminal asked for again",
            true,
            &["Show branches", "Show terminal"],
            [false, true, true],
        ),
        (
            "the one on screen hidden",
            false,
            &["Hide commit details"],
            [false, false, false],
        ),
        (
            "a commit chosen beside the branches",
            false,
            &["Show branches", "bbbbbbbbbbbb"],
            [false, true, false],
        ),
    ];
    for case @ (_, terminal, clicks, shown) in CASES {
        let mut harness = saved_window(WIDE, [true, true, terminal]);
        assert_eq!(
            sidebars_shown(&harness),
            [true, true, terminal],
            "{case:?}: wide"
        );
        harness.set_size(egui::vec2(NARROW, 600.0));
        harness.run_steps(4);
        for click in clicks {
            harness.get_by_label(click).click();
            harness.run_steps(4);
        }
        assert_eq!(sidebars_shown(&harness), shown, "{case:?}");
        let title = painted_texts(&harness)
            .into_iter()
            .find(|painted| painted.text == "Commit history (2)");
        assert!(
            title.is_some_and(|title| !title.elided),
            "{case:?}: the history's title is cut"
        );
        assert_eq!(
            harness
                .query_by_role_and_label(Role::Splitter, "Resize the terminal")
                .is_some(),
            shown[2],
            "{case:?}: the terminal's strip"
        );

        harness.set_size(egui::vec2(WIDE, 600.0));
        harness.run_steps(4);
        assert_eq!(
            sidebars_shown(&harness),
            [true, true, terminal],
            "{case:?}: wide again"
        );
        assert!(
            harness.state().saved.is_empty(),
            "{case:?}: saved {:?}",
            harness.state().saved
        );
    }
}

/// A sidebar the user had closed opens for good, also where it takes the
/// other's place.
#[test]
fn a_closed_sidebar_opened_in_a_narrow_window_is_the_one_shown() {
    // (saved open, button, what shows after, what is saved)
    let cases = [
        (
            [false, true, false],
            "Show branches",
            [true, false, false],
            "ToggleBranchesSidebar",
        ),
        (
            [true, false, false],
            "Show commit details",
            [false, true, false],
            "ToggleDetailSidebar",
        ),
        (
            [true, false, false],
            "Show terminal",
            [false, true, true],
            "ToggleTerminal",
        ),
        (
            [true, false, true],
            "Show terminal",
            [false, true, true],
            "ToggleDetailSidebar",
        ),
    ];
    for case @ (open, button, shown, saved) in cases {
        let mut harness = saved_window(WINDOW_SIZE.x, open);
        click_labeled(&harness, button);
        harness.run_steps(4);
        assert_eq!(sidebars_shown(&harness), shown, "{case:?}");
        assert_eq!(harness.state().saved, [saved], "{case:?}");
    }
}

/// How wide the branches and the details are, from their edges.
fn sidebar_widths(harness: &Harness<'_, Driven>) -> [f32; 2] {
    let mut edges: Vec<f32> = harness
        .query_all_by_role_and_label(Role::Splitter, "Resize panel")
        .map(|node| node.rect().center().x)
        .collect();
    edges.sort_by(f32::total_cmp);
    let window = harness.ctx.content_rect();
    [edges[0] - window.left(), window.right() - edges[1]]
}

/// Sidebars as wide as a large screen makes them leave the history its room
/// in a smaller window, and have their width back in a large one.
#[test]
fn wide_sidebars_give_way_to_the_history_and_come_back() {
    // (case, saved open, width of the smaller window)
    const CASES: [(&str, [bool; 3], f32); 3] = [
        ("both", [true, true, false], 1000.0),
        ("the branches", [true, false, false], 600.0),
        ("the details", [false, true, false], 600.0),
    ];
    for case @ (_, open, smaller) in CASES {
        let mut harness = saved_window(2400.0, open);
        let before = sidebar_widths(&harness);
        harness.set_size(egui::vec2(smaller, 600.0));
        harness.run_steps(3);
        let [left, right] = sidebar_widths(&harness);
        let history = smaller - left - right;
        assert!(
            history > 250.0,
            "{case:?}: the history has {history} points"
        );
        harness.set_size(egui::vec2(2400.0, 600.0));
        harness.run_steps(3);
        let after = sidebar_widths(&harness);
        for (before, after) in before.into_iter().zip(after) {
            assert!(
                (before - after).abs() < 1.0,
                "{case:?}: a sidebar of {before} came back {after} wide"
            );
        }
    }
}

/// A command typed in the shell may have switched branch or committed, so
/// the view reads the repository again however the user leaves the terminal.
/// A mouse click on a bar button lands before the strip is drawn.
#[cfg(unix)]
#[test]
fn leaving_the_terminal_any_way_reads_the_repository_again() {
    struct Shown {
        repo: OpenedRepo,
        detail_open: bool,
        terminal_open: bool,
        reloads: usize,
    }
    type Window<'a> = Harness<'a, Shown>;
    type Leave = fn(&mut Window<'_>);
    fn click(harness: &mut Window<'_>, label: &str) {
        harness.get_by_label(label).click();
        harness.run_steps(4);
    }
    fn window_focus(harness: &mut Window<'_>, focused: bool) {
        harness.input_mut().focused = focused;
        harness.run_steps(4);
    }
    // (how the user leaves, the steps, times the repository is read)
    let cases: [(&str, Leave, usize); 8] = [
        (
            "Ctrl+Tab",
            |harness| {
                harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::Tab);
                harness.run_steps(4);
            },
            1,
        ),
        (
            "clicking the commit details",
            |harness| click(harness, "Latest commit"),
            1,
        ),
        (
            "hiding the terminal",
            |harness| click(harness, "Hide terminal"),
            1,
        ),
        (
            "hiding the terminal and showing it again",
            |harness| {
                click(harness, "Hide terminal");
                click(harness, "Show terminal");
            },
            1,
        ),
        (
            "hiding the commit details",
            |harness| click(harness, "Hide commit details"),
            1,
        ),
        ("another window", |harness| window_focus(harness, false), 1),
        (
            "another window, and back by a click elsewhere",
            |harness| {
                window_focus(harness, false);
                // In one frame: the terminal is never seen focused again.
                let at = harness.get_by_label("Latest commit").rect().center();
                let button = |pressed| egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                let input = harness.input_mut();
                input.focused = true;
                input.events.push(egui::Event::PointerMoved(at));
                input.events.extend([true, false].map(button));
                harness.run_steps(4);
            },
            2,
        ),
        (
            "ending the shell",
            |harness| {
                end_test_shell(harness.state().repo.terminal.as_ref());
                for _ in 0..500 {
                    if matches!(harness.state().repo.terminal, Some(Terminal::Exited { .. })) {
                        break;
                    }
                    harness.step();
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                harness.run_steps(4);
            },
            1,
        ),
    ];
    for (case, leave, reads) in cases {
        let dir = temp_dir("leave-terminal");
        let cwd = dir.path().to_owned();
        let shown = Shown {
            repo: opened("leave-terminal", &[commit("one")], false),
            detail_open: true,
            terminal_open: true,
            reloads: 0,
        };
        let mut harness = Harness::builder()
            .with_size(WINDOW_SIZE)
            .with_pixels_per_point(PIXELS_PER_POINT)
            .with_step_dt(1.0 / 60.0)
            .build_ui_state(
                move |ui, shown: &mut Shown| {
                    if shown.repo.terminal.is_none() {
                        shown.repo.terminal = Some(begin_test_shell(ui, &cwd, "$ "));
                    }
                    let actions = show_repo(
                        ui,
                        &mut shown.repo,
                        false,
                        shown.detail_open,
                        shown.terminal_open,
                    );
                    // What the window does with them.
                    for action in actions {
                        match action {
                            Action::ToggleTerminal => shown.terminal_open = !shown.terminal_open,
                            Action::ToggleDetailSidebar => shown.detail_open = !shown.detail_open,
                            Action::Reload => shown.reloads += 1,
                            _ => {}
                        }
                    }
                },
                shown,
            );
        let live = |harness: &Harness<'_, Shown>| {
            matches!(harness.state().repo.terminal, Some(Terminal::Live(_)))
        };
        for _ in 0..500 {
            if live(&harness) {
                break;
            }
            harness.step();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(live(&harness), "{case:?}: the shell did not start");
        let focus = focus_id(harness.state().repo.view_id);
        let focused =
            |harness: &Harness<'_, Shown>| harness.ctx.memory(|memory| memory.has_focus(focus));
        harness.get_by_label("Terminal").click();
        harness.step();
        harness.step();
        assert!(
            focused(&harness),
            "{case:?}: a click did not focus the terminal"
        );
        assert_eq!(
            harness.state().reloads,
            0,
            "{case:?}: entering the terminal read the repository"
        );

        leave(&mut harness);
        assert_eq!(
            harness.state().reloads,
            reads,
            "{case:?}: times the repository was read again"
        );
    }
}

#[test]
fn the_branch_menu_checks_out_another_branch_and_not_the_current_one() {
    // A name that reads like an option reaches the action as it is.
    for other in ["feature", "-switch"] {
        let (mut harness, _drive, actions) = drive_repo(closed_repo(repo_at(
            "checkout-other",
            Head::Branch("main".to_owned()),
            vec![listed_branch("main", true), listed_branch(other, false)],
        )));
        assert_eq!(
            button_label(&bottom_row_nodes(&harness)[3]),
            "main",
            "bottom row\n{}",
            button_dump(&harness)
        );
        open_branch_menu(&mut harness, other);
        assert_no_checkout(&actions.borrow());
        assert_marked_current(&harness, "main", other);
        click_menu_row(&mut harness, other);
        assert_only_checkout(&actions.borrow(), other);
    }

    for key in [None, Some(egui::Key::Enter)] {
        let (mut harness, _drive, actions) = drive_repo(closed_repo(repo_at(
            "checkout-current",
            Head::Branch("main".to_owned()),
            vec![listed_branch("main", true), listed_branch("feature", false)],
        )));
        assert_current_row_only_closes(&mut harness, &actions, "main", key);
    }

    // Sixty branches are taller than the smallest window. The menu scrolls,
    // so the last one can still be checked out.
    let mut many = vec![listed_branch("main", true)];
    many.extend((1..60).map(|index| listed_branch(&format!("branch-{index:02}"), false)));
    let (mut harness, _drive, actions) = drive_repo(closed_repo(repo_at(
        "checkout-last",
        Head::Branch("main".to_owned()),
        many,
    )));
    open_branch_menu(&mut harness, "branch-01");
    // The menu's scroll bar spans the part of the list on screen.
    let bars: Vec<egui::Rect> = harness
        .query_all_by_role(Role::ScrollBar)
        .filter(in_menu)
        .map(|node| node.rect())
        .collect();
    let button = bottom_row_nodes(&harness)[3].rect();
    assert!(
        bars.len() == 1 && bars[0].top() >= 0.0 && bars[0].bottom() <= button.top() + 1.0,
        "the menu's scroll bars {bars:?} run past the window or over its button {button:?}"
    );
    for _ in 0..3 {
        if menu_row_ready(&harness, "branch-59") {
            break;
        }
        menu_row(&harness, "branch-59").scroll_to_me();
        harness.step();
    }
    assert!(
        menu_row_ready(&harness, "branch-59"),
        "the last of sixty branches cannot be reached\n{}",
        button_dump(&harness)
    );
    click_menu_row(&mut harness, "branch-59");
    assert_only_checkout(&actions.borrow(), "branch-59");
}

#[test]
fn detached_and_unborn_heads_still_list_other_branches() {
    let detached = repo_at(
        "detached",
        Head::Detached {
            short_oid: "abc1234def56".to_owned(),
        },
        vec![listed_branch("feature", false)],
    );
    let (mut harness, _drive, actions) = drive_repo(closed_repo(detached));
    let label = button_label(&bottom_row_nodes(&harness)[3]);
    assert!(
        label.contains("Detached HEAD at abc1234def56"),
        "branch button is {label:?}"
    );
    click_bottom_index(&harness, 3);
    harness.step();
    assert_no_checkout(&actions.borrow());
    if !menu_row_ready(&harness, "feature") {
        harness.step();
    }
    assert!(
        menu_row_ready(&harness, "feature"),
        "detached menu did not list feature\n{}",
        button_dump(&harness)
    );
    click_menu_row(&mut harness, "feature");
    assert_only_checkout(&actions.borrow(), "feature");

    let unborn = repo_at(
        "unborn",
        Head::Unborn("new".to_owned()),
        vec![listed_branch("new", true), listed_branch("feature", false)],
    );
    let (mut harness, _drive, actions) = drive_repo(closed_repo(unborn));
    let label = button_label(&bottom_row_nodes(&harness)[3]);
    assert!(
        label.contains("new (no commits yet)"),
        "unborn button is {label:?}"
    );
    open_branch_menu(&mut harness, "feature");
    assert_no_checkout(&actions.borrow());
    assert_marked_current(&harness, "new", "feature");
    click_menu_row(&mut harness, "feature");
    assert_only_checkout(&actions.borrow(), "feature");

    let (mut harness, _drive, actions) = drive_repo(closed_repo(repo_at(
        "unborn-current",
        Head::Unborn("new".to_owned()),
        vec![listed_branch("new", true), listed_branch("feature", false)],
    )));
    assert_current_row_only_closes(&mut harness, &actions, "new", None);
}

#[test]
fn the_bar_waits_while_a_command_runs_or_a_folder_opens() {
    const FETCH_WAIT: &str = "Wait for the fetch to finish.";
    const PULL_WAIT: &str = "Wait for the pull to finish.";
    const SWITCH_WAIT: &str = "Wait for the branch switch to finish.";
    const DELETE_WAIT: &str = "Wait for the branch to be deleted.";
    const DELETING: &str = "Deleting the branch…";
    const COMMIT_WAIT: &str = "Wait for the commit to finish.";
    const RESTORE_WAIT: &str = "Wait for the staged files to be put back.";
    const RESTORING: &str = "Putting back the staged files…";
    // Controls: 0 Home, 1 folder, 3 branch menu, 4 Fetch, 5 Pull, 6 Commit.
    // Cancel takes the place of the Fetch or Pull that runs.
    // Home and the folder would leave the repository; the others say what
    // runs. Home stays while a folder opens: that open lands on Home as well.
    /// The controls that wait, each with its tip.
    type Blocked = &'static [(usize, &'static str)];
    let cases: [(&str, Option<SyncKind>, bool, Blocked); 7] = [
        (
            "fetch",
            Some(SyncKind::Fetch),
            false,
            &[
                (0, FETCH_WAIT),
                (1, FETCH_WAIT),
                (3, "Fetching…"),
                (5, "Fetching…"),
                (6, "Fetching…"),
            ],
        ),
        (
            "pull",
            Some(SyncKind::Pull),
            false,
            &[
                (0, PULL_WAIT),
                (1, PULL_WAIT),
                (3, "Pulling…"),
                (4, "Pulling…"),
                (6, "Pulling…"),
            ],
        ),
        (
            "checkout",
            Some(SyncKind::Checkout),
            false,
            &[
                (0, SWITCH_WAIT),
                (1, SWITCH_WAIT),
                (3, "Switching…"),
                (4, "Switching…"),
                (5, "Switching…"),
                (6, "Switching…"),
            ],
        ),
        (
            "deleting a branch",
            Some(SyncKind::DeleteBranch),
            false,
            &[
                (0, DELETE_WAIT),
                (1, DELETE_WAIT),
                (3, DELETING),
                (4, DELETING),
                (5, DELETING),
                (6, DELETING),
            ],
        ),
        (
            "commit",
            Some(SyncKind::Commit),
            false,
            &[
                (0, COMMIT_WAIT),
                (1, COMMIT_WAIT),
                (3, "Committing…"),
                (4, "Committing…"),
                (5, "Committing…"),
                (6, "Committing…"),
            ],
        ),
        (
            "leaving without a commit",
            Some(SyncKind::Restore),
            false,
            &[
                (0, RESTORE_WAIT),
                (1, RESTORE_WAIT),
                (3, RESTORING),
                (4, RESTORING),
                (5, RESTORING),
                (6, RESTORING),
            ],
        ),
        (
            "a folder opening",
            None,
            true,
            &[
                (1, FOLDER_BUSY),
                (3, FOLDER_BUSY),
                (4, FOLDER_BUSY),
                (5, FOLDER_BUSY),
                (6, FOLDER_BUSY),
            ],
        ),
    ];
    for (case, syncing, busy, blocked) in cases {
        let repo = repo_at(
            "syncing",
            Head::Branch("main".to_owned()),
            vec![listed_branch("main", true), listed_branch("feature", false)],
        );
        let mut drive = closed_repo(repo);
        drive.repo.work = one_change();
        drive.syncing = syncing;
        drive.busy = busy;
        let (mut harness, _drive, actions) = drive_repo(drive);
        assert!(
            buttons_labeled(&harness, "feature").is_empty(),
            "{case:?}: feature listed before a click\n{}",
            button_dump(&harness)
        );
        // The pointer rests on the empty bar between controls, so the tip of
        // one does not count as already on screen for the next.
        let row = bottom_bar_buttons(&harness);
        let empty = egui::pos2(row[6].right().midpoint(row[7].left()), row[6].center().y);
        for &(index, tip) in blocked {
            harness.hover_at(empty);
            harness.step();
            harness.step();
            assert_eq!(
                hover_tooltip(&mut harness, row[index]),
                tip,
                "{case:?}: control {index}"
            );
            button_covering(&harness, row[index]).click();
            harness.step();
            assert!(
                actions.borrow().is_empty(),
                "{case:?}: control {index} emitted {}",
                describe_actions(&actions.borrow())
            );
        }
        // Home waits for a command, not for a folder that opens.
        if busy {
            button_covering(&harness, row[0]).click();
            harness.step();
            assert_exact(&actions.borrow(), &["Home"]);
        }
        {
            let nodes = bottom_row_nodes(&harness);
            assert!(
                nodes[3].accesskit_node().is_disabled(),
                "{case:?}: the branch button is enabled"
            );
            nodes[3].click();
        }
        harness.step();
        assert_no_checkout(&actions.borrow());
        assert!(
            buttons_labeled(&harness, "feature").is_empty(),
            "{case:?}: the menu opened\n{}",
            button_dump(&harness)
        );
    }
}

/// The checkbox and the name of a branch in the branches sidebar.
fn branch_row<'a>(
    harness: &'a Harness<'_, ()>,
    name: &str,
) -> (egui::Rect, egui_kittest::Node<'a>) {
    let checkbox = harness
        .query_all_by_role(Role::CheckBox)
        .find(|node| node.accesskit_node().label().as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no checkbox for {name:?}\n{}", visible_text(harness)))
        .rect();
    let label = harness
        .query_all_by_role(Role::Label)
        .filter(|node| node.value().as_deref() == Some(name))
        .find(|node| {
            let rect = node.rect();
            rect.left() >= checkbox.right() && checkbox.y_range().contains(rect.center().y)
        })
        .unwrap_or_else(|| panic!("no name beside the {name:?} checkbox"));
    (checkbox, label)
}

/// The name beside a branch's checkbox checks it and unchecks it, and
/// leaves the other branches alone.
#[test]
fn clicking_a_branch_name_checks_and_unchecks_it() {
    let repo = repo_at(
        "branch-names",
        Head::Branch("main".to_owned()),
        vec![listed_branch("main", true), listed_branch("dev", false)],
    );
    let mut drive = closed_repo(repo);
    drive.branches_open = true;
    let (mut harness, drive, _actions) = drive_repo(drive);
    // (name clicked, then main checked, then dev checked)
    let cases = [
        ("dev", true, true),
        ("dev", true, false),
        ("main", false, false),
    ];
    for case @ (name, main, dev) in cases {
        branch_row(&harness, name).1.click_accesskit();
        harness.run();
        let checked: Vec<bool> = drive
            .borrow()
            .repo
            .branches
            .iter()
            .map(|listed| listed.checked)
            .collect();
        assert_eq!(checked, [main, dev], "{case:?}");
    }
}

/// A right click anywhere on a branch's row opens the menu of that branch, and
/// checks nothing.
#[test]
fn a_right_click_on_a_branch_opens_its_menu() {
    const SWITCH: &str = "Switch to this branch";
    const DELETE: &str = "Delete branch…";
    type Place = fn(egui::Rect, egui::Rect) -> egui::Pos2;
    // Where, from the checkbox and the name.
    let places: [(&str, Place); 4] = [
        ("the name", |_, name| name.center()),
        ("the checkbox", |checkbox, _| checkbox.center()),
        ("the counts under the name", |_, name| {
            name.left_bottom() + egui::vec2(8.0, 10.0)
        }),
        // The sidebar is never narrower than 220 points.
        ("the empty end of the row", |_, name| {
            egui::pos2(200.0, name.center().y)
        }),
    ];
    // (the branch, what is running, the item clicked, what it asks for, or why
    // it cannot be clicked)
    let choices = [
        ("dev", None, SWITCH, Ok("Checkout(dev)")),
        ("dev", None, DELETE, Ok("DeleteBranch(dev, None)")),
        ("main", None, SWITCH, Err("This is the current branch.")),
        (
            "main",
            None,
            DELETE,
            Err("The current branch cannot be deleted. Switch to another one first."),
        ),
        ("dev", Some(SyncKind::Fetch), SWITCH, Err("Fetching…")),
        ("dev", Some(SyncKind::Fetch), DELETE, Err("Fetching…")),
    ];
    for (place, at) in places {
        for (name, syncing, item, expected) in choices {
            let case = format!("{item:?} from {place} of {name:?}");
            let mut drive = closed_repo(repo_at(
                "branch-actions",
                Head::Branch("main".to_owned()),
                vec![listed_branch("main", true), listed_branch("dev", false)],
            ));
            drive.branches_open = true;
            drive.syncing = syncing;
            let (mut harness, drive, actions) = drive_repo(drive);
            let (checkbox, label) = branch_row(&harness, name);
            let at = at(checkbox, label.rect());
            for pressed in [true, false] {
                harness.event(egui::Event::PointerMoved(at));
                harness.event(egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            harness.step();
            harness.step();
            assert_eq!(menu_rows(&harness, item).len(), 1, "{case}: no menu");
            match expected {
                Ok(action) => {
                    click_menu_row(&mut harness, item);
                    assert_exact(&actions.borrow(), &[action]);
                    harness.step();
                    assert!(menu_rows(&harness, item).is_empty(), "{case}: still open");
                }
                Err(why) => {
                    let row = menu_row(&harness, item).rect();
                    assert_eq!(hover_tooltip(&mut harness, row), why, "{case}");
                    click_menu_row(&mut harness, item);
                    assert_exact(&actions.borrow(), &[]);
                }
            }
            let checked = |listed: &ListedBranch| listed.checked == listed.branch.current;
            assert!(
                drive.borrow().repo.branches.iter().all(checked),
                "{case}: a branch was checked or unchecked"
            );
        }
    }

    // The current branch has a name to copy, even while a command runs.
    let mut drive = closed_repo(repo_at(
        "branch-name",
        Head::Branch("main".to_owned()),
        vec![listed_branch("main", true)],
    ));
    drive.branches_open = true;
    drive.syncing = Some(SyncKind::Fetch);
    let (mut harness, _drive, actions) = drive_repo(drive);
    harness
        .get_by_role_and_label(Role::CheckBox, "main")
        .click_secondary();
    harness.run_steps(2);
    click_menu_row(&mut harness, "Copy name");
    let copied = &harness.output().platform_output.commands;
    assert!(
        matches!(&copied[..], [egui::OutputCommand::CopyText(name)] if name == "main"),
        "{copied:?}"
    );
    assert_exact(&actions.borrow(), &[]);
    harness.step();
    assert_text(&harness, "Copied main");
    assert!(menu_rows(&harness, "Copy name").is_empty(), "still open");
}

/// The box above the list checks every branch, and unchecks all but `main`,
/// or the branch that stands in for it.
#[test]
fn the_box_above_the_branches_checks_all_and_unchecks_all_but_main() {
    use egui::accesskit::Toggled;
    // (branches, the current one, those checked before,
    //  how the box shows, those checked after a click)
    type Case = (
        &'static [&'static str],
        Option<&'static str>,
        &'static [&'static str],
        Toggled,
        &'static [&'static str],
    );
    const THREE: &[&str] = &["dev", "main", "old"];
    const OLDER: &[&str] = &["dev", "master", "trunk"];
    const UNNAMED: &[&str] = &["dev", "old"];
    const CASES: [Case; 9] = [
        (THREE, Some("main"), &["main"], Toggled::False, THREE),
        (THREE, Some("main"), &[], Toggled::False, THREE),
        (THREE, Some("main"), &["dev", "main"], Toggled::Mixed, THREE),
        (THREE, Some("main"), &["dev", "old"], Toggled::Mixed, THREE),
        (THREE, Some("main"), THREE, Toggled::True, &["main"]),
        (THREE, Some("dev"), THREE, Toggled::True, &["main"]),
        (OLDER, Some("dev"), OLDER, Toggled::True, &["master"]),
        (UNNAMED, Some("old"), UNNAMED, Toggled::True, &["old"]),
        (UNNAMED, None, UNNAMED, Toggled::True, &[]),
    ];
    for case @ (names, current, before, shows, after) in CASES {
        let head = current.map_or_else(
            || Head::Detached {
                short_oid: "0123456789ab".to_owned(),
            },
            |name| Head::Branch(name.to_owned()),
        );
        let branches = names
            .iter()
            .map(|name| ListedBranch {
                checked: before.contains(name),
                ..listed_branch(name, current == Some(*name))
            })
            .collect();
        let mut drive = closed_repo(repo_at("every-branch", head, branches));
        drive.branches_open = true;
        let (mut harness, drive, _actions) = drive_repo(drive);
        let every = harness.get_by_role_and_label(Role::CheckBox, "Every branch");
        assert_eq!(every.accesskit_node().toggled(), Some(shows), "{case:?}");
        every.click_accesskit();
        harness.run();
        let drive = drive.borrow();
        let checked: Vec<&str> = drive
            .repo
            .branches
            .iter()
            .filter(|listed| listed.checked)
            .map(|listed| listed.branch.name.as_str())
            .collect();
        assert_eq!(checked, after, "{case:?}");
    }
}

/// A branch drawn in the graph shows a dot of its lane's color, with a size,
/// between its checkbox and its name, and one left out shows none. The counts under the
/// name start where the name does.
#[test]
fn a_listed_branch_shows_its_lane_color_and_its_counts_under_its_name() {
    let palette = theme::DEFAULT_THEME.palette;
    let branches = vec![
        listed_branch("main", true),
        ListedBranch {
            checked: true,
            ..listed_branch("dev", false)
        },
        listed_branch("old", false),
    ];
    let tips = super::selected_tips(&branches, None);
    let mut repo = repo_at("branch-dots", Head::Branch("main".to_owned()), branches);
    let harness = ui_harness(|ui| {
        let _ = show_repo(ui, &mut repo, true, false, false);
    });
    let circles: Vec<(egui::Pos2, egui::Color32, f32)> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Circle(circle) => Some((circle.center, circle.fill, circle.radius)),
            _ => None,
        })
        .collect();
    let counts: Vec<egui::Rect> = harness
        .query_all_by_role(Role::Label)
        .filter(|node| node.value().as_deref() == Some("1 commit · no upstream"))
        .map(|node| node.rect())
        .collect();
    for name in ["main", "dev", "old"] {
        let (checkbox, label) = branch_row(&harness, name);
        let label = label.rect();
        // A dot without a radius paints nothing.
        let dots: Vec<egui::Color32> = circles
            .iter()
            .filter(|(center, _, radius)| {
                *radius > 0.0
                    && checkbox.y_range().contains(center.y)
                    && center.x > checkbox.right()
                    && center.x < label.left()
            })
            .map(|(_, fill, _)| *fill)
            .collect();
        let lanes: Vec<egui::Color32> = tips
            .iter()
            .filter(|tip| tip.name == name)
            .map(|tip| palette.graph_color(tip.color))
            .collect();
        assert_eq!(dots, lanes, "{name}: the dots beside the name");
        let under = counts
            .iter()
            .filter(|rect| rect.top() >= label.bottom() - 1.0)
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .unwrap_or_else(|| panic!("{name}: no counts under the name"));
        assert!(
            (under.left() - label.left()).abs() <= 1.0,
            "{name}: the counts start at {:.2}, the name at {:.2}",
            under.left(),
            label.left()
        );
    }
}

/// The commit chosen after scrolling down another one's details shows from
/// its top.
#[test]
fn another_commit_starts_at_the_top_of_the_sidebar() {
    let commits = [("a", "newer"), ("b", "older")].map(|(digit, summary)| FixtureCommit {
        oid: digit.repeat(40),
        summary: summary.to_owned(),
    });
    let mut repo = opened("sidebar-scroll", &commits, false);
    // Both are long enough to scroll. The last one seeded stays the latest.
    let long = "a line of the message\n".repeat(80);
    for commit in commits.iter().rev() {
        let latest = repo.latest.as_mut().expect("latest commit");
        latest.oid.clone_from(&commit.oid);
        latest.message.clone_from(&long);
        seed_latest_hover(&mut repo);
    }
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::new(1200.0, 400.0))
        .build_ui(move |ui| {
            let _ = show_repo(ui, &mut repo, false, true, false);
        });
    harness.run();
    let top = label_rect(&harness, "Hash");
    harness.hover_at(
        harness.get_by_label("Latest commit").rect().center_bottom() + egui::vec2(0.0, 40.0),
    );
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Unknown,
        delta: egui::vec2(0.0, -300.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    let scrolled = label_rect(&harness, "Hash");
    assert!(
        scrolled.top() < top.top(),
        "the sidebar did not scroll: {scrolled:?}"
    );

    harness.get_by_label("older").click();
    harness.run();
    harness.get_by_label("Selected commit");
    assert_eq!(label_rect(&harness, "Hash"), top);
}

/// The divider over the terminal shows the resize cursor as soon as the
/// pointer rests on it, before any drag.
#[test]
fn the_terminal_divider_shows_the_resize_cursor_under_the_pointer() {
    let mut repo = opened("divider", &[commit("one")], false);
    seed_latest_hover(&mut repo);
    // A shell that has exited keeps the strip up without starting another.
    repo.terminal = Some(Terminal::Exited {
        message: "exit 0".to_owned(),
    });
    let mut harness = ui_harness(|ui| {
        let _ = show_repo(ui, &mut repo, false, true, true);
    });
    let divider = harness
        .get_by_role_and_label(Role::Splitter, "Resize the terminal")
        .rect();
    // (where the pointer rests, whether it shows the resize cursor)
    let cases = [
        ("on the divider", divider.center(), true),
        (
            "on the sidebar above it",
            divider.center() - egui::vec2(0.0, 40.0),
            false,
        ),
    ];
    for case @ (_, at, resize) in cases {
        harness.hover_at(at);
        harness.step();
        let cursor = harness.output().platform_output.cursor_icon;
        assert_eq!(
            cursor == CursorIcon::ResizeVertical,
            resize,
            "{case:?}: {cursor:?}"
        );
    }
}
