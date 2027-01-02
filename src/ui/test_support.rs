//! Fixtures shared by the UI tests: a repository opened without git, the
//! screens driven in-process with [`HarnessBuilder::build_ui`](egui_kittest::HarnessBuilder::build_ui),
//! and queries over what they draw and name.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::rc::Rc;

use cthulhu_git::git::{
    Branch, CommitDetail, CommitFile, CommitHover, FileView, GraphCommit, GraphTip, Head, Person,
    RepoInfo, Upstream, layout_graph,
};
use cthulhu_git::github::{
    ApiStatus, GitHubRemote, GitHubRepo, HttpError, HttpResponse, Transport,
};
use cthulhu_git::settings::HistoryColumns;
use eframe::egui::{self, accesskit::Role, epaint::TextShape};
use egui_kittest::Harness;
use egui_kittest::kittest::{self, NodeT, Queryable};
use tempfile::TempDir;

use super::avatars::AvatarService;
use super::diff_view::DiffView;
use super::hover::{HoverCache, PushedCache, State};
use super::repo_view;
use super::settings::{self, AboutInfo, SettingsView};
use super::theme;
use super::{Action, ListedBranch, OpenedRepo, SyncKind};

// Shared with the integration tests and the library's unit tests, which a
// unit test of the binary cannot reach any other way.
#[path = "../../tests/common/mod.rs"]
pub(super) mod harness;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "../../tests/common/spawn.rs"]
pub(super) mod spawn;

pub(super) const WINDOW_SIZE: egui::Vec2 = egui::Vec2::new(520.0, 400.0);

pub(super) const PIXELS_PER_POINT: f32 = 2.0;

/// Refuses every request.
pub(super) struct Offline;

impl Transport for Offline {
    fn get_once(&self, _: &str, _: &[(&str, String)]) -> Result<HttpResponse, HttpError> {
        Err(HttpError::NotAllowed)
    }
}

pub(super) fn quota_temp_root() -> PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target"),
        PathBuf::from,
    );
    target.join("cthulhu-ui-tmp")
}

/// A temp directory. A `QuotaExceeded` from the default temp location retries
/// under `target/cthulhu-ui-tmp`, unique per call. This does not change
/// the process environment.
pub(super) fn temp_dir(prefix: &str) -> TempDir {
    match TempDir::with_prefix(prefix) {
        Ok(dir) => dir,
        Err(error) if error.kind() == ErrorKind::QuotaExceeded => {
            let root = quota_temp_root();
            fs::create_dir_all(&root).unwrap_or_else(|create| {
                panic!(
                    "quota fallback {}: {create} (original: {error})",
                    root.display()
                )
            });
            TempDir::with_prefix_in(prefix, &root).unwrap_or_else(|again| {
                panic!(
                    "temp dir under {}: {again} (original quota: {error})",
                    root.display()
                )
            })
        }
        Err(error) => panic!("temp dir: {error}"),
    }
}

pub(super) fn ui_harness<'a>(show: impl FnMut(&mut egui::Ui) + 'a) -> Harness<'a, ()> {
    Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_pixels_per_point(PIXELS_PER_POINT)
        .build_ui(show)
}

/// Presses or releases `button` at `pos`, then runs a frame.
pub(super) fn press<State>(
    harness: &mut Harness<'_, State>,
    pos: egui::Pos2,
    button: egui::PointerButton,
    pressed: bool,
) {
    harness.event(egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
}

pub(super) fn count_text<State>(harness: &Harness<'_, State>, needle: &str) -> usize {
    harness.query_all_by_label_contains(needle).count()
}

pub(super) fn assert_text<State>(harness: &Harness<'_, State>, needle: &str) {
    assert!(
        count_text(harness, needle) >= 1,
        "layout is missing {needle:?}\n{}",
        visible_text(harness)
    );
}

pub(super) fn visible_text<State>(harness: &Harness<'_, State>) -> String {
    harness
        .query_all_by_role(Role::Label)
        .filter_map(|node| node.value())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Buttons outside the window, and buttons inside a menu, are left out: a
/// scrolled menu keeps layout rects for rows the clip hides, and one of
/// those centers can still sit inside the window below the bottom bar.
pub(super) fn bar_buttons<State>(harness: &Harness<'_, State>, top: bool) -> Vec<egui::Rect> {
    let window = harness.ctx.content_rect();
    let buttons: Vec<_> = harness
        .query_all_by_role(Role::Button)
        .filter(|button| !in_menu(button))
        .map(|button| button.rect())
        .filter(|rect| window.contains(rect.center()))
        .collect();
    let edge = buttons.iter().map(|rect| rect.center().y).fold(
        if top { f32::MAX } else { f32::MIN },
        if top { f32::min } else { f32::max },
    );
    let mut row: Vec<_> = buttons
        .into_iter()
        .filter(|rect| (rect.center().y - edge).abs() < 8.0)
        .collect();
    row.sort_by(|left, right| left.left().total_cmp(&right.left()));
    row
}

pub(super) fn top_bar_buttons<State>(harness: &Harness<'_, State>) -> Vec<egui::Rect> {
    bar_buttons(harness, true)
}

pub(super) fn opened(name: &str, commits: &[FixtureCommit], truncated: bool) -> OpenedRepo {
    let latest = commits.first().map(|commit| CommitDetail {
        oid: commit.oid.clone(),
        author: Person::new("Ada Lovelace", "ada@example.invalid"),
        co_authors: Vec::new(),
        authored_at: "2026-01-01 00:00".to_owned(),
        message: commit.summary.clone(),
    });
    let mut graph = linear_graph(commits);
    graph.truncated = truncated;
    let tips = graph_tips(commits);
    OpenedRepo {
        info: RepoInfo {
            root: PathBuf::from("/repos").join(name),
            name: name.to_owned(),
            head: Head::Branch("main".to_owned()),
        },
        graph,
        graph_selection: tips.clone(),
        graph_requested: tips,
        history_failure: None,
        read_failure: None,
        detached_oid: None,
        last_branch: Some("main".to_owned()),
        branches: vec![ListedBranch {
            branch: Branch {
                name: "main".to_owned(),
                oid: commits.first().map(|commit| commit.oid.clone()),
                committer_time: Some(1_700_000_000),
                upstream: Upstream::None,
                current: true,
            },
            checked: true,
        }],
        counts: commits
            .first()
            .map(|commit| (commit.oid.clone(), Some(commits.len() as u64)))
            .into_iter()
            .collect(),
        counting: None,
        latest,
        view_id: egui::Id::unique(("fixture-repo", name, truncated)),
        terminal: None,
        focus_terminal: false,
        full_terminal: false,
        github: Vec::new(),
        hover: HoverCache::default(),
        pushed: PushedCache::default(),
        diffs: super::changes::DiffCache::default(),
        deletion: None,
        changes: None,
        work: super::commit::WorkTree::default(),
        watched: super::watch::Watched::default(),
    }
}

/// A repository whose history is `graph`, its newest row the latest commit.
pub(super) fn opened_graph(name: &str, graph: cthulhu_git::git::HistoryGraph) -> OpenedRepo {
    let mut repo = opened(
        name,
        &[FixtureCommit {
            oid: graph
                .rows
                .first()
                .map_or_else(|| "0".repeat(40), |row| row.oid.clone()),
            summary: "placeholder".to_owned(),
        }],
        false,
    );
    if let Some(row) = graph.rows.first() {
        repo.latest = Some(CommitDetail {
            oid: row.oid.clone(),
            author: row.author.clone(),
            co_authors: row.co_authors.clone(),
            authored_at: "2026-01-01 00:00".to_owned(),
            message: row.summary.clone(),
        });
    }
    repo.graph = graph;
    repo
}

/// The repository screen with avatars off, so nothing reaches the network.
pub(super) fn show_repo(
    ui: &mut egui::Ui,
    repo: &mut OpenedRepo,
    branches_open: bool,
    detail_open: bool,
    terminal_open: bool,
) -> Vec<super::Action> {
    repo_view::show(
        ui,
        repo,
        &repo_view::ViewState {
            error: None,
            branches_open,
            detail_open,
            terminal_open,
            syncing: None,
            columns: HistoryColumns::default(),
            history_loading: false,
            busy: false,
        },
        &mut AvatarService::disabled(),
    )
}

pub(super) fn listed_branch(name: &str, current: bool) -> ListedBranch {
    ListedBranch {
        branch: Branch {
            name: name.to_owned(),
            oid: Some("0123456789abcdef0123456789abcdef01234567".to_owned()),
            committer_time: Some(1_700_000_000),
            upstream: Upstream::None,
            current,
        },
        checked: current,
    }
}

pub(super) fn repo_at(name: &str, head: Head, branches: Vec<ListedBranch>) -> OpenedRepo {
    let mut repo = opened(name, &[commit("one")], false);
    repo.info.head = head;
    repo.branches = branches;
    repo
}

pub(super) type ActionLog = Rc<RefCell<Vec<Action>>>;

fn about_info() -> AboutInfo {
    AboutInfo {
        version: "0.0.0-test".to_owned(),
        version_date: "2026-01-01".to_owned(),
        commit: "test".to_owned(),
        license: "GPL-3.0-or-later".to_owned(),
        description: "Settings test harness".to_owned(),
        repository: "https://example.invalid/cthulhu-git".to_owned(),
        git_version: "git version 2.43.0".to_owned(),
    }
}

pub(super) fn drive_settings(
    busy: &Rc<RefCell<bool>>,
    syncing: &Rc<RefCell<Option<SyncKind>>>,
) -> (Harness<'static, ()>, ActionLog) {
    let actions = Rc::new(RefCell::new(Vec::new()));
    let actions_ui = Rc::clone(&actions);
    let busy_ui = Rc::clone(busy);
    let syncing_ui = Rc::clone(syncing);
    let mut page_state = settings::PageState::default();
    let mut github = super::github_auth::tests::offline();
    let harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_pixels_per_point(PIXELS_PER_POINT)
        .build_ui(move |ui| {
            theme::apply(ui.ctx(), theme::DEFAULT_THEME);
            let view = SettingsView {
                author_avatars: true,
                startup_animation: true,
                shortcuts: BTreeMap::new(),
                api_status: ApiStatus::default(),
                busy: *busy_ui.borrow(),
                syncing: *syncing_ui.borrow(),
                settings_unread: None,
                error: None,
                about: about_info(),
            };
            let produced =
                settings::show(ui, None, None, &mut page_state, None, &view, &mut github);
            *actions_ui.borrow_mut() = produced;
        });
    (harness, actions)
}

/// The Settings page with no job running.
pub(super) fn settings_at_rest() -> Harness<'static, ()> {
    let (harness, _) = drive_settings(&Rc::new(RefCell::new(false)), &Rc::new(RefCell::new(None)));
    harness
}

/// The changes of commit `ccc…`, whose diffs are never read: the repository
/// does not exist.
pub(super) fn changes_modal(files: Vec<CommitFile>) -> Harness<'static, ()> {
    let mut changes = super::changes::Changes::new("c".repeat(40), files);
    let mut diffs = super::changes::DiffCache::default();
    let palette = theme::DEFAULT_THEME.palette;
    ui_harness(move |ui| {
        let _ = super::changes::show(
            ui.ctx(),
            &mut changes,
            &mut diffs,
            std::path::Path::new("/no/such/cthulhu-repo"),
            &palette,
        );
    })
}

pub(super) fn button_label(node: &egui_kittest::Node<'_>) -> String {
    node.accesskit_node().label().unwrap_or_default()
}

pub(super) fn buttons_labeled<'a, State>(
    harness: &'a Harness<'_, State>,
    name: &str,
) -> Vec<egui_kittest::Node<'a>> {
    harness
        .query_all_by_role(Role::Button)
        .filter(|node| button_label(node) == name)
        .collect()
}

pub(super) fn button_covering<'a, State>(
    harness: &'a Harness<'_, State>,
    rect: egui::Rect,
) -> egui_kittest::Node<'a> {
    harness
        .query_all_by_role(Role::Button)
        .find(|node| node.rect().contains(rect.center()))
        .unwrap_or_else(|| panic!("no button contains {rect:?}\n{}", button_dump(harness)))
}

pub(super) fn button_dump<State>(harness: &Harness<'_, State>) -> String {
    harness
        .query_all_by_role(Role::Button)
        .map(|node| {
            format!(
                "{:?} disabled={} label={:?}",
                node.rect(),
                node.accesskit_node().is_disabled(),
                button_label(&node)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn label_values<State>(harness: &Harness<'_, State>) -> BTreeSet<String> {
    harness
        .query_all_by_role(Role::Label)
        .filter_map(|node| node.value())
        .collect()
}

/// How far a tip may sit from the control. The popup is the gap plus the
/// frame, not a label on the other side of the window.
const TOOLTIP_REACH: f32 = 32.0;

/// Hover `rect` and wait out egui's tooltip delay. Default `step_dt` is 0.25s.
///
/// The detail sidebar asks git for the latest commit and may paint that failure
/// while the pointer is still waiting on the button. Any new label counts only
/// when it sits against `rect`, so that sidebar text is not the tip.
pub(super) fn hover_tooltip<State>(harness: &mut Harness<'_, State>, rect: egui::Rect) -> String {
    let (button_id, button_rect) = {
        let button = button_covering(harness, rect);
        (button.accesskit_node().locate().0, button.rect())
    };
    let before = label_values(harness);
    harness.hover_at(button_rect.center());
    let mut tips = Vec::new();
    for _ in 0..12 {
        harness.step();
        tips = tooltip_for_button(harness, button_id, &before, button_rect);
        if !tips.is_empty() {
            break;
        }
    }
    assert_eq!(
        tips.len(),
        1,
        "tooltip for button {button_id:?} at {button_rect:?} was {tips:?}\n{}",
        visible_text(harness)
    );
    tips.remove(0)
}

/// Whether `node` sits inside a menu.
pub(super) fn in_menu(node: &egui_kittest::Node<'_>) -> bool {
    std::iter::successors(
        node.accesskit_node().parent(),
        kittest::AccessKitNode::parent,
    )
    .any(|parent| parent.role() == Role::Menu)
}

/// The popup label for `button_id`, not a label painted inside that button
/// and not the first new label anywhere in the window.
///
/// egui parents the popup under the button in the accesskit tree, so
/// ancestry alone cannot tell the tip from the button's own name. A label
/// whose center sits inside the button is the control; one outside is the tip.
fn tooltip_for_button<State>(
    harness: &Harness<'_, State>,
    button_id: egui::accesskit::NodeId,
    before: &BTreeSet<String>,
    rect: egui::Rect,
) -> Vec<String> {
    let reach = rect.expand(TOOLTIP_REACH);
    harness
        .query_all_by_role(Role::Label)
        .filter_map(|node| {
            let text = node.value()?;
            if before.contains(&text) || !reach.intersects(node.rect()) {
                return None;
            }
            if rect.contains(node.rect().center())
                || node_is_under(&node, button_id) && rect.intersects(node.rect())
            {
                return None;
            }
            Some(text)
        })
        .collect()
}

fn node_is_under(node: &egui_kittest::Node<'_>, ancestor: egui::accesskit::NodeId) -> bool {
    let mut current = Some(*node);
    while let Some(node) = current {
        if node.accesskit_node().locate().0 == ancestor {
            return true;
        }
        current = node.parent();
    }
    false
}

pub(super) fn describe_action(action: &Action) -> String {
    match action {
        Action::Browse => "Browse".to_owned(),
        Action::Open(path) => format!("Open({})", path.display()),
        Action::ForgetRecent(path) => format!("ForgetRecent({})", path.display()),
        Action::Home => "Home".to_owned(),
        Action::OpenSettings => "OpenSettings".to_owned(),
        Action::CloseSettings => "CloseSettings".to_owned(),
        Action::ToggleBranchesSidebar => "ToggleBranchesSidebar".to_owned(),
        Action::ToggleDetailSidebar => "ToggleDetailSidebar".to_owned(),
        Action::ToggleTerminal => "ToggleTerminal".to_owned(),
        Action::SetUiFont(name) => format!("SetUiFont({name:?})"),
        Action::SetTerminalFont(name) => format!("SetTerminalFont({name:?})"),
        Action::Fetch(branch) => format!("Fetch({branch})"),
        Action::Pull => "Pull".to_owned(),
        Action::Checkout(name) => format!("Checkout({name})"),
        Action::DeleteBranch { name, agreed } => format!("DeleteBranch({name}, {agreed:?})"),
        Action::Commit(message) => format!("Commit({message})"),
        Action::CancelSync => "CancelSync".to_owned(),
        Action::Reload => "Reload".to_owned(),
        Action::SetHistoryColumns(columns) => format!("SetHistoryColumns({columns:?})"),
        Action::SetShortcut(id, keys) => format!("SetShortcut({id}, {keys:?})"),
        Action::ResetShortcuts => "ResetShortcuts".to_owned(),
        Action::SetAuthorAvatars(on) => format!("SetAuthorAvatars({on})"),
        Action::SetStartupAnimation(on) => format!("SetStartupAnimation({on})"),
    }
}

pub(super) fn describe_actions(actions: &[Action]) -> String {
    if actions.is_empty() {
        return "[]".to_owned();
    }
    actions
        .iter()
        .map(describe_action)
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn assert_exact(actions: &[Action], expected: &[&str]) {
    let got: Vec<String> = actions.iter().map(describe_action).collect();
    let expected: Vec<String> = expected.iter().copied().map(str::to_owned).collect();
    assert_eq!(got, expected, "actions");
}

/// One lane, each commit the parent of the one above it, `main` on the newest.
fn linear_graph(commits: &[FixtureCommit]) -> cthulhu_git::git::HistoryGraph {
    let inputs: Vec<GraphCommit> = commits
        .iter()
        .enumerate()
        .map(|(index, commit)| GraphCommit {
            oid: commit.oid.clone(),
            summary: commit.summary.clone(),
            parents: commits
                .get(index + 1)
                .map_or_default(|parent| vec![parent.oid.clone()]),
            author: Person::new("Ada Lovelace", "ada@example.invalid"),
            co_authors: Vec::new(),
        })
        .collect();
    layout_graph(&inputs, &graph_tips(commits))
}

fn graph_tips(commits: &[FixtureCommit]) -> Vec<GraphTip> {
    commits
        .first()
        .map(|commit| GraphTip {
            name: "main".to_owned(),
            oid: commit.oid.clone(),
            color: 0,
            principal: true,
            current: true,
        })
        .into_iter()
        .collect()
}

/// A commit the history fixtures name. The window paints [`GraphCommit`].
pub(super) struct FixtureCommit {
    pub(super) oid: String,
    pub(super) summary: String,
}

pub(super) fn commit(summary: &str) -> FixtureCommit {
    FixtureCommit {
        oid: "0123456789abcdef0123456789abcdef01234567".to_owned(),
        summary: summary.to_owned(),
    }
}

pub(super) fn click_labeled<State>(harness: &Harness<'_, State>, label: &str) {
    let buttons = buttons_labeled(harness, label);
    assert_eq!(
        buttons.len(),
        1,
        "expected one {label:?} button\n{}",
        button_dump(harness)
    );
    buttons[0].click();
}

/// Opens the list of typefaces of the Settings page on screen, from the button
/// that names the one in use.
pub(super) fn open_typefaces<State>(harness: &mut Harness<'_, State>) {
    let button = harness
        .query_all_by_role(Role::Button)
        .find(|node| button_label(node).contains(" typeface: "))
        .unwrap_or_else(|| panic!("no typeface button\n{}", button_dump(harness)));
    button.click();
    // The click, the pass that measures the list, and the one that shows it.
    harness.run_steps(3);
}

/// Where text that contains `needle` was painted, labeled or not. The lines
/// of a file have no label of their own: the viewer is one text field.
pub(super) fn painted<State>(harness: &Harness<'_, State>, needle: &str) -> Vec<egui::Rect> {
    let texts = painted_texts(harness, needle).into_iter();
    texts.map(TextShape::visual_bounding_rect).collect()
}

/// Every text painted that contains `needle`.
pub(super) fn painted_texts<'a, State>(
    harness: &'a Harness<'_, State>,
    needle: &str,
) -> Vec<&'a TextShape> {
    fn collect<'a>(shape: &'a egui::Shape, needle: &str, found: &mut Vec<&'a TextShape>) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, needle, found);
                }
            }
            egui::Shape::Text(text) if text.galley.text().contains(needle) => {
                found.push(text);
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        collect(&clipped.shape, needle, &mut found);
    }
    found
}

pub(super) fn label_rect<State>(harness: &Harness<'_, State>, exact: &str) -> egui::Rect {
    harness
        .query_all_by_role(Role::Label)
        .find(|node| node.value().as_deref() == Some(exact))
        .unwrap_or_else(|| panic!("missing label {exact:?}\n{}", visible_text(harness)))
        .rect()
}

/// A finished read of one commit, so its card draws without `git show`.
pub(super) fn store_hover(repo: &mut OpenedRepo, hover: CommitHover) {
    let read = State::Ready(Box::new(hover.clone()));
    repo.hover.insert(hover.oid, read);
}

/// `repo` with `github` as its `origin`, and every commit it shows pushed
/// there.
pub(super) fn push_to_github(repo: &mut OpenedRepo, github: &GitHubRepo) {
    repo.github = vec![GitHubRemote {
        name: "origin".to_owned(),
        repo: github.clone(),
    }];
    let shown: Vec<String> = repo
        .graph
        .rows
        .iter()
        .map(|row| row.oid.clone())
        .chain(repo.latest.as_ref().map(|latest| latest.oid.clone()))
        .collect();
    for oid in shown {
        let read = State::Ready(Box::new(Some(github.clone())));
        repo.pushed.insert(oid, read);
    }
}

/// A finished read of one file's change, so it draws without running git.
pub(super) fn read_diff(path: &str, old: &str, new: &str) -> State<DiffView> {
    let texts = FileView::Texts {
        old: old.to_owned(),
        new: new.to_owned(),
    };
    let view = DiffView::new(texts, path, theme::DEFAULT_THEME);
    State::Ready(Box::new(view.settled()))
}

/// The detail sidebar asks `git show` for the latest commit. A seeded hover
/// answers that without spawning git against a missing directory.
pub(super) fn seed_latest_hover(repo: &mut OpenedRepo) {
    let Some(latest) = repo.latest.clone() else {
        return;
    };
    store_hover(
        repo,
        CommitHover {
            oid: latest.oid,
            author: latest.author,
            co_authors: latest.co_authors,
            authored_unix: 1_700_000_000,
            authored_at: latest.authored_at,
            message: latest.message,
            files: Vec::new(),
            stats: None,
            tags: Vec::new(),
        },
    );
}
