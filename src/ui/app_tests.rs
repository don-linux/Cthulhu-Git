//! The app as a whole: launch, opening, Home and the settings file. Each
//! test gives the app a settings file in a folder of its own, so none reads
//! or writes the user's.
//!
//! Opening a repository shows a spinner, which repaints forever.
//! [`Harness::run`](egui_kittest::Harness::run) is not used; settle with
//! [`Harness::step`](egui_kittest::Harness::step) instead.
//!
//! `settle_open` waits until the repository chrome is installed. The history
//! graph is a second worker and is not part of that wait; a load still in
//! flight keeps repainting, so the graph cases wait on that separately.

#[path = "../../tests/common/mod.rs"]
mod harness;

use std::cmp::Ordering;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use cthulhu_git::git::Head;
use cthulhu_git::settings::Settings;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use tempfile::TempDir;

use super::test_support::{
    PIXELS_PER_POINT, WINDOW_SIZE, assert_text, button_dump, button_label, buttons_labeled,
    count_text, temp_dir, visible_text,
};
use super::{CthulhuApp, Screen};

/// 200 × 100ms. Opening a repository on a slow runner can take longer than 8s.
const OPEN_ATTEMPTS: usize = 200;

/// A settings file in a folder of the test's own, which does not exist yet,
/// as on a first launch. The app is given this path, so no test reads or
/// writes the user's settings.
struct AppSettings {
    _tmp: TempDir,
    path: PathBuf,
}

impl AppSettings {
    fn new() -> Self {
        let tmp = temp_dir("cthulhu-ui-config-");
        let path = tmp
            .path()
            .join("cthulhu-git")
            .join(cthulhu_git::settings::FILE_NAME);
        Self { _tmp: tmp, path }
    }

    fn harness(&self, command_line: Option<PathBuf>) -> Harness<'static, CthulhuApp> {
        let path = self.path.clone();
        Harness::builder()
            .with_size(WINDOW_SIZE)
            .with_pixels_per_point(PIXELS_PER_POINT)
            .build_eframe(|cc| CthulhuApp::new(&cc.egui_ctx, command_line, Some(path)))
    }

    fn bytes(&self) -> Vec<u8> {
        fs::read(&self.path).expect("read settings")
    }

    fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.bytes()).expect("settings json")
    }

    /// Only the settings file, holding `expected`: no temporary file is left.
    fn assert_only_file(&self, expected: &[u8]) {
        let dir = self.path.parent().expect("config directory");
        let mut names = fs::read_dir(dir)
            .expect("list config dir")
            .map(|entry| {
                entry
                    .expect("config entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect::<Vec<_>>();
        names.sort();
        assert_eq!(
            names,
            vec![cthulhu_git::settings::FILE_NAME.to_owned()],
            "unexpected files in {}",
            dir.display()
        );
        assert_eq!(self.bytes(), expected);
    }
}

fn git_program() -> PathBuf {
    static GIT: OnceLock<PathBuf> = OnceLock::new();
    GIT.get_or_init(|| cthulhu_git::git::Git::discover().expect("system git").path)
        .clone()
}

fn run_git(root: &Path, args: &[&str]) {
    let scratch = root.parent().unwrap_or(root);
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    let mut command = Command::new(git_program());
    command
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE");
    harness::isolate(&mut command, scratch);
    let output = command.args(args).output().expect("run git");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

struct GitRepo {
    _tmp: TempDir,
    root: PathBuf,
}

impl GitRepo {
    fn init(name: &str) -> Self {
        let tmp = temp_dir("cthulhu-ui-repo-");
        let root = tmp.path().join(name);
        fs::create_dir(&root).expect("repo dir");
        run_git(&root, &["init"]);
        run_git(&root, &["symbolic-ref", "HEAD", "refs/heads/main"]);
        // The window's own git reads the ~/.gitconfig of whoever runs the
        // tests. The repository's hooksPath wins over a global one, so that
        // person's hooks never run here and a test's own hook does.
        run_git(&root, &["config", "core.hooksPath", ".git/hooks"]);
        Self { _tmp: tmp, root }
    }

    fn empty_commit(&self, message: &str) {
        run_git(&self.root, &["commit", "--allow-empty", "-m", message]);
    }
}

fn plain_dir(name: &str) -> (TempDir, PathBuf) {
    let tmp = temp_dir("cthulhu-ui-plain-");
    let path = tmp.path().join(name);
    fs::create_dir(&path).expect("plain dir");
    (tmp, path)
}

/// Poll until the worker thread has delivered an open result.
///
/// Uses [`Harness::step`] only. [`Harness::run`] spins until
/// `ExceededMaxSteps` while the opening spinner is visible.
fn settle_open(harness: &mut Harness<'_, CthulhuApp>) {
    harness.step();
    for _ in 0..OPEN_ATTEMPTS {
        if harness.state().opening.is_none() {
            return;
        }
        thread::sleep(Duration::from_millis(100));
        harness.step();
    }
    panic!(
        "open did not settle after {OPEN_ATTEMPTS} steps; error={:?}\n{}",
        harness.state().error,
        visible_text(harness)
    );
}

/// Steps until every recent card has been read, so no git child is left.
fn settle_glances(harness: &mut Harness<'_, CthulhuApp>) {
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        if harness.state().glance_scan.is_none() {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
    panic!("the recent cards were still being read");
}

fn assert_home(harness: &Harness<'_, CthulhuApp>) {
    assert!(
        harness.state().opening.is_none(),
        "still opening: {:?}",
        harness.state().error
    );
    assert!(
        matches!(harness.state().screen, Screen::Home),
        "expected the home screen, error={:?}",
        harness.state().error
    );
    assert_text(harness, "Cthulhu Git");
}

fn assert_repo(harness: &Harness<'_, CthulhuApp>, name: &str) {
    assert!(harness.state().opening.is_none(), "still opening");
    assert!(
        matches!(harness.state().screen, Screen::Repo(_)),
        "expected the repository screen, error={:?}",
        harness.state().error
    );
    assert_text(harness, name);
    assert_eq!(
        count_text(harness, "Cthulhu Git"),
        0,
        "home title is showing on the repository screen"
    );
}

fn click_extreme_button<State>(harness: &Harness<'_, State>, top: bool) {
    let any_button = harness.query_all_by_role(Role::Button).next().is_some();
    assert!(
        any_button,
        "no buttons in the layout:\n{}",
        visible_text(harness)
    );
    let buttons: Vec<_> = harness.query_all_by_role(Role::Button).collect();
    let mut chosen = 0;
    for index in 1..buttons.len() {
        let y = buttons[index].rect().center().y;
        let best_y = buttons[chosen].rect().center().y;
        let pick = match y.total_cmp(&best_y) {
            Ordering::Less => top,
            Ordering::Greater => !top,
            Ordering::Equal => false,
        };
        if pick {
            chosen = index;
        }
    }
    buttons[chosen].click();
}

fn click_leftmost_top_button<State>(harness: &Harness<'_, State>) {
    let buttons: Vec<_> = harness.query_all_by_role(Role::Button).collect();
    assert!(
        !buttons.is_empty(),
        "no buttons in the layout:\n{}",
        visible_text(harness)
    );
    let top_y = buttons
        .iter()
        .map(|button| button.rect().center().y)
        .fold(f32::MAX, f32::min);
    let mut chosen = 0;
    let mut best_x = f32::MAX;
    for (index, button) in buttons.iter().enumerate() {
        let center = button.rect().center();
        if (center.y - top_y).abs() > 1.0 {
            continue;
        }
        if center.x < best_x {
            best_x = center.x;
            chosen = index;
        }
    }
    buttons[chosen].click();
}

#[test]
fn a_folder_outside_a_repository_shows_its_error_where_it_was_picked() {
    let config = AppSettings::new();
    let (_tmp, path) = plain_dir("not-a-repo");
    let mut harness = config.harness(Some(path));
    settle_open(&mut harness);
    assert_home(&harness);
    let message = harness.state().error.clone().unwrap_or_default();
    assert!(
        message.contains("not inside a Git repository"),
        "error={message}"
    );
    assert_text(&harness, "not inside a Git repository");

    // The same folder picked while a repository is open keeps that one on
    // screen, with the error over it.
    let repo = GitRepo::init("rlyeh-kept");
    repo.empty_commit("Awaken");
    let ctx = harness.ctx.clone();
    harness.state_mut().open(&ctx, repo.root.clone());
    settle_open(&mut harness);
    assert_repo(&harness, "rlyeh-kept");
    let (_tmp, path) = plain_dir("not-a-repo-either");
    harness.state_mut().open(&ctx, path.clone());
    settle_open(&mut harness);
    harness.step();
    assert_repo(&harness, "rlyeh-kept");
    assert_text(&harness, "not inside a Git repository");

    // Picked from Settings, the folder's error is shown, not Settings.
    harness.state_mut().settings_open = true;
    harness.state_mut().error = None;
    harness.step();
    harness.state_mut().open(&ctx, path);
    settle_open(&mut harness);
    harness.step();
    assert!(
        !harness.state().settings_open,
        "Settings still covers the repository"
    );
    assert_repo(&harness, "rlyeh-kept");
    assert_text(&harness, "not inside a Git repository");
}

#[test]
fn a_missing_folder_on_the_command_line_opens_home_with_the_error() {
    let config = AppSettings::new();
    let tmp = temp_dir("cthulhu-ui-missing-");
    let missing = tmp.path().join("does-not-exist");
    let mut harness = config.harness(Some(missing));
    settle_open(&mut harness);
    assert_home(&harness);
    assert_text(&harness, "is not a directory");
}

#[test]
fn a_file_on_the_command_line_opens_home_with_the_error() {
    let config = AppSettings::new();
    let tmp = temp_dir("cthulhu-ui-file-");
    let file = tmp.path().join("notes.txt");
    fs::write(&file, "not a repository\n").expect("write file");
    let mut harness = config.harness(Some(file));
    settle_open(&mut harness);
    assert_home(&harness);
    assert_text(&harness, "is not a directory");
}

#[test]
fn going_home_keeps_the_last_repository() {
    let config = AppSettings::new();
    let repo = GitRepo::init("rlyeh-valid");
    repo.empty_commit("Awaken");
    // The app stores the path without the `\\?\` prefix Windows adds.
    let canonical = dunce::canonicalize(&repo.root).expect("canonical repo");

    let mut harness = config.harness(Some(repo.root.clone()));
    settle_open(&mut harness);
    assert_repo(&harness, "rlyeh-valid");

    let saved = config.json();
    assert_eq!(
        saved["last_repository"].as_str().map(PathBuf::from),
        Some(canonical.clone())
    );
    let before_home = config.bytes();

    // Home is the first button on the bottom row; the terminal toggle is the
    // last. The click is applied after the repository view draws, so the
    // release frame still shows the repo. One more step paints Home.
    click_extreme_button(&harness, false);
    harness.step();
    harness.step();

    assert_home(&harness);
    assert_text(&harness, "rlyeh-valid");
    assert_eq!(config.bytes(), before_home, "Going Home rewrote settings");
    assert_eq!(
        config.json()["last_repository"].as_str().map(PathBuf::from),
        Some(canonical.clone())
    );
    drop(harness);

    // A launch that fails forgets it only once the folder, or the repository
    // in it, is gone: git failing on a repository that is still there,
    // broken or unreadable, is no reason to.
    let git_dir = repo.root.join(".git");
    let missing_commit = "1111111111111111111111111111111111111111\n";
    harness::strip_acls(&git_dir);
    let rows = [
        ("git fails", false),
        ("broken HEAD", false),
        ("unreadable .git", false),
        (".git gone", true),
        ("folder gone", true),
    ];
    // Mode bits are Unix only: Windows skips the unreadable row.
    for (case, forgotten) in rows
        .into_iter()
        .filter(|(case, _)| cfg!(unix) || *case != "unreadable .git")
    {
        match case {
            "git fails" => fs::write(git_dir.join("refs/heads/main"), missing_commit),
            "broken HEAD" => fs::write(git_dir.join("HEAD"), "this is not a ref\n"),
            #[cfg(unix)]
            "unreadable .git" => fs::set_permissions(&git_dir, fs::Permissions::from_mode(0o000)),
            #[cfg(unix)]
            ".git gone" => fs::set_permissions(&git_dir, fs::Permissions::from_mode(0o755))
                .and_then(|()| fs::remove_dir_all(&git_dir)),
            #[cfg(not(unix))]
            ".git gone" => fs::remove_dir_all(&git_dir),
            _ => fs::remove_dir_all(&repo.root),
        }
        .expect(case);
        let mut seeded = Settings::load_from(&config.path).expect("settings");
        seeded.last_repository = Some(canonical.clone());
        seeded.save_to(&config.path).expect("seed last repository");
        let mut harness = config.harness(None);
        settle_open(&mut harness);
        assert_home(&harness);
        assert!(harness.state().error.is_some(), "{case}: no error");
        let expected = (!forgotten).then(|| canonical.clone());
        assert_eq!(
            config.json()["last_repository"].as_str().map(PathBuf::from),
            expected,
            "{case}"
        );
        // Windows refuses to delete a file a card's git still has open.
        settle_glances(&mut harness);
    }

    // The folder is gone, and stays listed until the user takes it off.
    let mut harness = config.harness(None);
    settle_open(&mut harness);
    harness.step();
    assert_text(&harness, "rlyeh-valid");
    // The card sits below the fold at the minimum window, out of a pointer's reach.
    buttons_labeled(&harness, "Remove from recents")[0].click_accesskit();
    harness.step();
    harness.step();
    assert_eq!(config.json()["recent_repositories"], serde_json::json!([]));
    assert_eq!(
        count_text(&harness, "rlyeh-valid"),
        0,
        "{}",
        visible_text(&harness)
    );
}

#[test]
fn opening_a_deleted_recent_repository_shows_the_error() {
    let config = AppSettings::new();
    let tmp = temp_dir("cthulhu-ui-gone-");
    let gone = tmp.path().join("gone-recent-rlyeh");
    fs::create_dir(&gone).expect("recent dir");
    let mut settings = Settings::default();
    settings.recent_repositories.push(gone.clone());
    settings.save_to(&config.path).expect("seed settings");
    fs::remove_dir(&gone).expect("delete recent dir");

    // The card is the only button named after the folder; the error names it too.
    let cards = |harness: &Harness<'_, CthulhuApp>| {
        harness
            .query_all_by_role(Role::Button)
            .filter(|node| button_label(node).contains("gone-recent-rlyeh"))
            .count()
    };
    let mut harness = config.harness(None);
    settle_open(&mut harness);
    assert_home(&harness);
    // An unplugged disk is not a deleted repository: the card stays, quiet,
    // until it is opened, and stays after the error.
    assert_eq!(cards(&harness), 1, "{}", button_dump(&harness));
    assert_eq!(harness.state().error, None);
    {
        let row = harness
            .query_all_by_role(Role::Button)
            .find(|node| button_label(node).contains("gone-recent-rlyeh"))
            .expect("recent card");
        // At the minimum window the card sits below the fold, where a
        // pointer click lands outside the scroll area's visible rect.
        row.click_accesskit();
    }
    settle_open(&mut harness);
    assert_home(&harness);
    assert_text(&harness, "is not a directory");
    assert_eq!(cards(&harness), 1, "{}", button_dump(&harness));
}

#[test]
fn corrupt_settings_show_an_error_and_are_never_overwritten() {
    let config = AppSettings::new();
    let path = config.path.clone();
    fs::create_dir_all(path.parent().expect("config dir")).expect("create config dir");
    fs::write(&path, b"{").expect("write corrupt settings");

    let mut harness = config.harness(None);
    harness.run_steps(4);

    config.assert_only_file(b"{");
    assert_home(&harness);
    // Home, Settings, and Home again through the button that clears errors:
    // the line stays, since nothing is saved for as long as the window runs.
    for (screen, click) in [
        ("Home", "Settings"),
        ("Settings", "Open another repository"),
        ("Home again", ""),
    ] {
        assert_text(&harness, "is invalid");
        assert_text(&harness, "using the defaults");
        assert_eq!(
            count_text(&harness, "is invalid"),
            1,
            "{screen}\n{}",
            visible_text(&harness)
        );
        if !click.is_empty() {
            harness.get_by_label(click).click();
            harness.run_steps(3);
        }
    }
    assert_home(&harness);
}

#[test]
fn hiding_the_branches_sidebar_is_saved() {
    let config = AppSettings::new();
    let repo = GitRepo::init("sidebar-repo");
    repo.empty_commit("Awaken");
    let mut harness = config.harness(Some(repo.root.clone()));
    settle_open(&mut harness);
    assert_repo(&harness, "sidebar-repo");
    assert_text(&harness, "Branches");
    assert_text(&harness, "Commit history");
    assert_eq!(
        config.json()["history_sidebar_hidden"].as_bool(),
        Some(false)
    );
    let last_before = config.json()["last_repository"].clone();

    click_leftmost_top_button(&harness);
    harness.step();

    assert_eq!(
        config.json()["history_sidebar_hidden"].as_bool(),
        Some(true),
        "branches sidebar toggle was not saved"
    );
    assert_eq!(
        config.json()["last_repository"],
        last_before,
        "toggling the sidebar changed last_repository"
    );
    assert!(harness.state().settings.history_sidebar_hidden);
    assert_eq!(count_text(&harness, "Branches"), 0);
    assert_text(&harness, "Commit history");
}

#[test]
fn a_switch_shows_where_head_landed_and_what_git_said() {
    let config = AppSettings::new();
    // A post-checkout hook that fails, as git-lfs does when its binary is
    // missing: git exits 1 after HEAD has moved. A detached HEAD with a commit
    // of its own: git exits 0 and warns that the commit is left behind.
    for (case, target, banner) in [
        ("hook", "other", "lfs hook failed"),
        ("stray", "main", "you are leaving 1 commit behind"),
    ] {
        let repo = GitRepo::init(&format!("switch-{case}"));
        repo.empty_commit("Awaken");
        run_git(&repo.root, &["branch", "other"]);
        if case == "hook" {
            let hook = repo.root.join(".git/hooks/post-checkout");
            fs::write(&hook, "#!/bin/sh\necho 'lfs hook failed' >&2\nexit 1\n").expect("hook");
            // Git for Windows runs a hook that starts with `#!` whatever its mode.
            #[cfg(unix)]
            fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).expect("chmod hook");
        } else {
            run_git(&repo.root, &["checkout", "--detach", "HEAD"]);
            repo.empty_commit("stray");
        }

        let mut harness = config.harness(Some(repo.root.clone()));
        settle_open(&mut harness);
        let ctx = harness.ctx.clone();
        harness
            .state_mut()
            .start_sync(&ctx, super::SyncCommand::Checkout(target.to_owned()));
        settle_sync(&mut harness);

        let Screen::Repo(opened) = &harness.state().screen else {
            panic!("{case}: left the repository screen");
        };
        assert_eq!(
            opened.info.head,
            Head::Branch(target.to_owned()),
            "{case}: the bar does not show where HEAD is"
        );
        assert!(
            opened
                .branches
                .iter()
                .any(|listed| listed.branch.name == target && listed.checked),
            "{case}: the branch HEAD landed on is not in the graph"
        );
        let message = harness.state().error.clone().unwrap_or_default();
        assert!(message.contains(banner), "{case}: error={message}");
        assert_text(&harness, banner);
    }
}

/// Steps until the sync job has been applied.
fn settle_sync(harness: &mut Harness<'_, CthulhuApp>) {
    for _ in 0..OPEN_ATTEMPTS {
        if harness.state().sync_job.is_none() {
            harness.step();
            return;
        }
        thread::sleep(Duration::from_millis(100));
        harness.step();
    }
    panic!("the sync did not finish; error={:?}", harness.state().error);
}

#[cfg(unix)]
mod workers;
