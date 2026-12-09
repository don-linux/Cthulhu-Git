//! The app as a whole: launch, opening, Home, the settings file and the
//! history worker.
//!
//! Anything that constructs [`CthulhuApp`] runs in a child process whose
//! `XDG_CONFIG_HOME` and `HOME` are fresh temporary directories. The parent
//! process never reads or writes the real settings file. Unix only: those
//! variables do not move the settings folder on Windows.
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
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::process::Output;
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use cthulhu_git::git::Head;
use cthulhu_git::settings::Settings;
use eframe::egui::{self, accesskit::Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use tempfile::TempDir;

use super::terminal::Terminal;
use super::test_support::{
    PIXELS_PER_POINT, WINDOW_SIZE, assert_text, button_dump, button_label, buttons_labeled,
    click_labeled, count_text, quota_temp_root, temp_dir, visible_text,
};
use super::{CthulhuApp, Screen, SyncKind};

const CHILD_ENV: &str = "CTHULHU_UI_APP_CHILD";

/// 200 × 100ms. Opening a repository on a slow runner can take longer than 8s.
const OPEN_ATTEMPTS: usize = 200;

fn spawned() -> bool {
    std::env::var_os(CHILD_ENV).is_some()
}

fn reexec(test_name: &str) -> Output {
    reexec_env(test_name, &[], false)
}

/// `clear_git_override` drops `CTHULHU_GIT` so a fake on `PATH` is the one
/// that gets probed. Existing cases leave the override alone.
fn reexec_env(test_name: &str, extra: &[(&str, &OsStr)], clear_git_override: bool) -> Output {
    let config = temp_dir("cthulhu-ui-config-");
    let home = temp_dir("cthulhu-ui-home-");
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    let mut command = Command::new(std::env::current_exe().expect("test executable"));
    command
        .args([
            "--exact",
            test_name,
            "--include-ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_ENV, "1")
        .env("XDG_CONFIG_HOME", config.path())
        .env("HOME", home.path())
        .env("XDG_DATA_HOME", home.path().join("data"))
        .env("XDG_CACHE_HOME", home.path().join("cache"))
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE");
    if clear_git_override {
        command.env_remove("CTHULHU_GIT");
    }
    for (key, value) in extra {
        command.env(key, value);
    }
    command.output().expect("spawn child test")
}

fn assert_child_ok(output: &Output, marker: &str) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    for line in stdout.lines().filter(|line| line.starts_with("FINDING ")) {
        println!("{line}");
    }
    assert!(
        output.status.success(),
        "{marker} child failed:\n{stdout}\n{stderr}"
    );
    assert!(
        stdout.contains("1 passed"),
        "{marker} child did not run:\n{stdout}\n{stderr}"
    );
    assert!(
        stdout.contains(marker),
        "{marker} missing from child stdout:\n{stdout}\n{stderr}"
    );
}

fn child_name(name: &str) -> String {
    format!("ui::app_tests::{name}")
}

/// The settings file the child is allowed to touch. Refuses the real user config.
///
/// Linux honors `XDG_CONFIG_HOME`. macOS ignores it and uses
/// `$HOME/Library/Application Support`, so a path under the temporary home is
/// the sandbox there.
fn settings_path() -> PathBuf {
    let config = PathBuf::from(std::env::var_os("XDG_CONFIG_HOME").expect("XDG_CONFIG_HOME"));
    let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
    let path = Settings::default_path().expect("settings path");
    let under_config = path.starts_with(&config);
    let under_home = path.starts_with(&home);
    assert!(
        path.is_absolute() && (under_config || under_home),
        "settings path {} is outside the temp config {} and home {}",
        path.display(),
        config.display(),
        home.display()
    );
    // `$HOME/.config` is the Linux fallback used when XDG_CONFIG_HOME is unset.
    // A path there is only acceptable when that directory is the temp config.
    if path.starts_with(home.join(".config")) {
        assert!(under_config, "refusing to touch {}", path.display());
    }
    assert_eq!(
        path.file_name().and_then(|name| name.to_str()),
        Some(cthulhu_git::settings::FILE_NAME)
    );
    path
}

fn settings_bytes() -> Vec<u8> {
    fs::read(settings_path()).expect("read settings")
}

fn settings_json() -> serde_json::Value {
    serde_json::from_slice(&settings_bytes()).expect("settings json")
}

fn assert_only_settings_file(expected: &[u8]) {
    let path = settings_path();
    let dir = path.parent().expect("config directory");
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
        vec!["settings.json".to_owned()],
        "unexpected files in {}",
        dir.display()
    );
    assert_eq!(fs::read(&path).expect("read settings"), expected);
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

fn app_harness(command_line: Option<PathBuf>) -> Harness<'static, CthulhuApp> {
    Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_pixels_per_point(PIXELS_PER_POINT)
        .build_eframe(|cc| CthulhuApp::new(&cc.egui_ctx, command_line))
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

// Windows resolves the config directory with SHGetKnownFolderPath, which
// ignores HOME and XDG_CONFIG_HOME, so these tests cannot be sandboxed there.
#[test]
fn a_folder_outside_a_repository_shows_its_error_where_it_was_picked() {
    let output = reexec(&child_name(
        "child_a_folder_outside_a_repository_shows_its_error_where_it_was_picked",
    ));
    assert_child_ok(&output, "CHILD_OK not_a_repo");
}

#[test]
#[ignore = "helper run by a_folder_outside_a_repository_shows_its_error_where_it_was_picked; isolated settings folder"]
fn child_a_folder_outside_a_repository_shows_its_error_where_it_was_picked() {
    if !spawned() {
        return;
    }
    let (_tmp, path) = plain_dir("not-a-repo");
    let mut harness = app_harness(Some(path));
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
    println!("CHILD_OK not_a_repo");
}

/// A git that cannot run is named once on Home, not on every card, and
/// About says why, asking again on the next visit.
#[test]
fn a_broken_git_is_named_once_on_home_and_in_about() {
    let tmp = temp_dir("cthulhu-ui-bad-git-");
    let not_git = tmp.path().join("git");
    fs::write(&not_git, "not a program\n").expect("write");
    let output = reexec_env(
        &child_name("child_a_broken_git_is_named_once_on_home_and_in_about"),
        &[("CTHULHU_GIT", not_git.as_os_str())],
        false,
    );
    assert_child_ok(&output, "CHILD_OK about_git_failure");
}

#[test]
#[ignore = "helper run by a_broken_git_is_named_once_on_home_and_in_about; isolated settings folder"]
fn child_a_broken_git_is_named_once_on_home_and_in_about() {
    if !spawned() {
        return;
    }
    let (_tmp, recent) = plain_dir("recent-rlyeh");
    let seeded = Settings {
        recent_repositories: vec![recent.clone(), recent.join("second")],
        ..Settings::default()
    };
    seeded.save_to(&settings_path()).expect("seed settings");
    let mut harness = app_harness(None);
    settle_open(&mut harness);
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        if harness.state().glance_scan.is_none() {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    harness.step();
    assert_eq!(
        count_text(&harness, "which is not an executable file"),
        1,
        "{}",
        visible_text(&harness)
    );
    assert_eq!(
        count_text(&harness, "Can't read this repository"),
        0,
        "{}",
        visible_text(&harness)
    );
    for visit in 0..2 {
        click_labeled(&harness, "Settings");
        harness.step();
        // The next frame asks git again.
        assert!(
            harness.state().git_version.is_none(),
            "visit {visit}: the failure was kept"
        );
        for _ in 0..OPEN_ATTEMPTS {
            harness.step();
            if harness.state().git_version.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        harness.get_by_label("About").click();
        harness.step();
        harness.step();
        assert_text(&harness, "which is not an executable file");
        click_labeled(&harness, "Back");
        harness.step();
        harness.step();
    }
    println!("CHILD_OK about_git_failure");
}

#[test]
fn a_missing_folder_on_the_command_line_opens_home_with_the_error() {
    let output = reexec(&child_name(
        "child_a_missing_folder_on_the_command_line_opens_home_with_the_error",
    ));
    assert_child_ok(&output, "CHILD_OK missing_cli_path");
}

#[test]
#[ignore = "helper run by a_missing_folder_on_the_command_line_opens_home_with_the_error; isolated settings folder"]
fn child_a_missing_folder_on_the_command_line_opens_home_with_the_error() {
    if !spawned() {
        return;
    }
    let tmp = temp_dir("cthulhu-ui-missing-");
    let missing = tmp.path().join("does-not-exist");
    let mut harness = app_harness(Some(missing));
    settle_open(&mut harness);
    assert_home(&harness);
    assert_text(&harness, "is not a directory");
    println!("CHILD_OK missing_cli_path");
}

#[test]
fn a_file_on_the_command_line_opens_home_with_the_error() {
    let output = reexec(&child_name(
        "child_a_file_on_the_command_line_opens_home_with_the_error",
    ));
    assert_child_ok(&output, "CHILD_OK file_cli_path");
}

#[test]
#[ignore = "helper run by a_file_on_the_command_line_opens_home_with_the_error; isolated settings folder"]
fn child_a_file_on_the_command_line_opens_home_with_the_error() {
    if !spawned() {
        return;
    }
    let tmp = temp_dir("cthulhu-ui-file-");
    let file = tmp.path().join("notes.txt");
    fs::write(&file, "not a repository\n").expect("write file");
    let mut harness = app_harness(Some(file));
    settle_open(&mut harness);
    assert_home(&harness);
    assert_text(&harness, "is not a directory");
    println!("CHILD_OK file_cli_path");
}

#[test]
fn going_home_keeps_the_last_repository() {
    let output = reexec(&child_name("child_going_home_keeps_the_last_repository"));
    assert_child_ok(&output, "CHILD_OK home_keeps_last_repository");
}

#[test]
#[ignore = "helper run by going_home_keeps_the_last_repository; isolated settings folder"]
fn child_going_home_keeps_the_last_repository() {
    if !spawned() {
        return;
    }
    let repo = GitRepo::init("rlyeh-valid");
    repo.empty_commit("Awaken");
    let canonical = fs::canonicalize(&repo.root).expect("canonical repo");

    let mut harness = app_harness(Some(repo.root.clone()));
    settle_open(&mut harness);
    assert_repo(&harness, "rlyeh-valid");

    let saved = settings_json();
    assert_eq!(
        saved["last_repository"].as_str().map(PathBuf::from),
        Some(canonical.clone())
    );
    let before_home = settings_bytes();

    // Home is the first button on the bottom row; the terminal toggle is the
    // last. The click is applied after the repository view draws, so the
    // release frame still shows the repo. One more step paints Home.
    click_extreme_button(&harness, false);
    harness.step();
    harness.step();

    assert_home(&harness);
    assert_text(&harness, "rlyeh-valid");
    assert_eq!(settings_bytes(), before_home, "Going Home rewrote settings");
    assert_eq!(
        settings_json()["last_repository"]
            .as_str()
            .map(PathBuf::from),
        Some(canonical.clone())
    );
    drop(harness);

    // A launch that fails forgets it only once the folder, or the repository
    // in it, is gone: git failing on a repository that is still there,
    // broken or unreadable, is no reason to.
    let git_dir = repo.root.join(".git");
    let missing_commit = "1111111111111111111111111111111111111111\n";
    harness::strip_acls(&git_dir);
    for (case, forgotten) in [
        ("git fails", false),
        ("broken HEAD", false),
        ("unreadable .git", false),
        (".git gone", true),
        ("folder gone", true),
    ] {
        match case {
            "git fails" => fs::write(git_dir.join("refs/heads/main"), missing_commit),
            "broken HEAD" => fs::write(git_dir.join("HEAD"), "this is not a ref\n"),
            "unreadable .git" => fs::set_permissions(&git_dir, fs::Permissions::from_mode(0o000)),
            ".git gone" => fs::set_permissions(&git_dir, fs::Permissions::from_mode(0o755))
                .and_then(|()| fs::remove_dir_all(&git_dir)),
            _ => fs::remove_dir_all(&repo.root),
        }
        .expect(case);
        let mut seeded = Settings::load_from(&settings_path()).expect("settings");
        seeded.last_repository = Some(canonical.clone());
        seeded
            .save_to(&settings_path())
            .expect("seed last repository");
        let mut harness = app_harness(None);
        settle_open(&mut harness);
        assert_home(&harness);
        assert!(harness.state().error.is_some(), "{case}: no error");
        let expected = (!forgotten).then(|| canonical.clone());
        assert_eq!(
            settings_json()["last_repository"]
                .as_str()
                .map(PathBuf::from),
            expected,
            "{case}"
        );
    }

    // The folder is gone, and stays listed until the user takes it off.
    let mut harness = app_harness(None);
    settle_open(&mut harness);
    harness.step();
    assert_text(&harness, "rlyeh-valid");
    // The card sits below the fold at the minimum window, out of a pointer's reach.
    buttons_labeled(&harness, "Remove from recents")[0].click_accesskit();
    harness.step();
    harness.step();
    assert_eq!(
        settings_json()["recent_repositories"],
        serde_json::json!([])
    );
    assert_eq!(
        count_text(&harness, "rlyeh-valid"),
        0,
        "{}",
        visible_text(&harness)
    );
    println!("CHILD_OK home_keeps_last_repository");
}

#[test]
fn opening_a_deleted_recent_repository_shows_the_error() {
    let output = reexec(&child_name(
        "child_opening_a_deleted_recent_repository_shows_the_error",
    ));
    assert_child_ok(&output, "CHILD_OK missing_recent");
}

#[test]
#[ignore = "helper run by opening_a_deleted_recent_repository_shows_the_error; isolated settings folder"]
fn child_opening_a_deleted_recent_repository_shows_the_error() {
    if !spawned() {
        return;
    }
    let tmp = temp_dir("cthulhu-ui-gone-");
    let gone = tmp.path().join("gone-recent-rlyeh");
    fs::create_dir(&gone).expect("recent dir");
    let mut settings = Settings::default();
    settings.recent_repositories.push(gone.clone());
    settings.save_to(&settings_path()).expect("seed settings");
    fs::remove_dir(&gone).expect("delete recent dir");

    // The card is the only button named after the folder; the error names it too.
    let cards = |harness: &Harness<'_, CthulhuApp>| {
        harness
            .query_all_by_role(Role::Button)
            .filter(|node| button_label(node).contains("gone-recent-rlyeh"))
            .count()
    };
    let mut harness = app_harness(None);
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
    println!("CHILD_OK missing_recent");
}

#[test]
fn corrupt_settings_show_an_error_and_are_never_overwritten() {
    let output = reexec(&child_name(
        "child_corrupt_settings_show_an_error_and_are_never_overwritten",
    ));
    assert_child_ok(&output, "CHILD_OK corrupt_settings");
}

#[test]
#[ignore = "helper run by corrupt_settings_show_an_error_and_are_never_overwritten; isolated settings folder"]
fn child_corrupt_settings_show_an_error_and_are_never_overwritten() {
    if !spawned() {
        return;
    }
    let path = settings_path();
    fs::create_dir_all(path.parent().expect("config dir")).expect("create config dir");
    fs::write(&path, b"{").expect("write corrupt settings");

    let mut harness = app_harness(None);
    harness.run_steps(4);

    assert_only_settings_file(b"{");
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
    println!("CHILD_OK corrupt_settings");
}

#[test]
fn hiding_the_branches_sidebar_is_saved() {
    let output = reexec(&child_name("child_hiding_the_branches_sidebar_is_saved"));
    assert_child_ok(&output, "CHILD_OK history_sidebar_toggle");
}

#[test]
#[ignore = "helper run by hiding_the_branches_sidebar_is_saved; isolated settings folder"]
fn child_hiding_the_branches_sidebar_is_saved() {
    if !spawned() {
        return;
    }
    let repo = GitRepo::init("sidebar-repo");
    repo.empty_commit("Awaken");
    let mut harness = app_harness(Some(repo.root.clone()));
    settle_open(&mut harness);
    assert_repo(&harness, "sidebar-repo");
    assert_text(&harness, "Branches");
    assert_text(&harness, "Commit history");
    assert_eq!(
        settings_json()["history_sidebar_hidden"].as_bool(),
        Some(false)
    );
    let last_before = settings_json()["last_repository"].clone();

    click_leftmost_top_button(&harness);
    harness.step();

    assert_eq!(
        settings_json()["history_sidebar_hidden"].as_bool(),
        Some(true),
        "branches sidebar toggle was not saved"
    );
    assert_eq!(
        settings_json()["last_repository"],
        last_before,
        "toggling the sidebar changed last_repository"
    );
    assert!(harness.state().settings.history_sidebar_hidden);
    assert_eq!(count_text(&harness, "Branches"), 0);
    assert_text(&harness, "Commit history");
    println!("CHILD_OK history_sidebar_toggle");
}

#[test]
fn a_switch_shows_where_head_landed_and_what_git_said() {
    let output = reexec(&child_name(
        "child_a_switch_shows_where_head_landed_and_what_git_said",
    ));
    assert_child_ok(&output, "CHILD_OK switch_outcome");
}

#[test]
#[ignore = "helper run by a_switch_shows_where_head_landed_and_what_git_said; isolated settings folder"]
fn child_a_switch_shows_where_head_landed_and_what_git_said() {
    if !spawned() {
        return;
    }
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
            fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).expect("chmod hook");
        } else {
            run_git(&repo.root, &["checkout", "--detach", "HEAD"]);
            repo.empty_commit("stray");
        }

        let mut harness = app_harness(Some(repo.root.clone()));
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
    println!("CHILD_OK switch_outcome");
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

#[test]
fn leaving_the_terminal_reads_what_it_changed() {
    let output = reexec(&child_name(
        "child_leaving_the_terminal_reads_what_it_changed",
    ));
    assert_child_ok(&output, "CHILD_OK reload");
}

#[test]
#[ignore = "helper run by leaving_the_terminal_reads_what_it_changed; isolated settings folder"]
fn child_leaving_the_terminal_reads_what_it_changed() {
    if !spawned() {
        return;
    }
    let repo = GitRepo::init("reload-repo");
    repo.empty_commit("Awaken");
    run_git(&repo.root, &["branch", "other"]);
    let shown = Settings {
        terminal_hidden: false,
        ..Settings::default()
    };
    shown.save_to(&settings_path()).expect("seed settings");
    let mut harness = app_harness(Some(repo.root.clone()));
    settle_open(&mut harness);
    let ctx = harness.ctx.clone();
    let kind =
        |harness: &Harness<'_, CthulhuApp>| harness.state().sync_job.as_ref().map(|job| job.kind);
    let terminal = |harness: &Harness<'_, CthulhuApp>| match &harness.state().screen {
        Screen::Repo(opened) => (
            matches!(opened.terminal, Some(Terminal::Live(_))),
            super::terminal::focus_id(opened.view_id),
        ),
        Screen::Home => panic!("the repository did not open"),
    };
    for _ in 0..OPEN_ATTEMPTS {
        if terminal(&harness).0 {
            break;
        }
        thread::sleep(Duration::from_millis(50));
        harness.step();
    }
    assert!(terminal(&harness).0, "the shell did not start");
    let focus = terminal(&harness).1;
    harness.ctx.memory_mut(|memory| memory.request_focus(focus));
    harness.step();
    assert!(harness.ctx.memory(|memory| memory.has_focus(focus)));
    harness.state_mut().error = Some("an earlier failure".to_owned());
    // A hover read that failed, such as one for an object not fetched yet.
    let unknown = "f".repeat(40);
    let hover_failed = |harness: &Harness<'_, CthulhuApp>| match &harness.state().screen {
        Screen::Repo(opened) => matches!(
            opened.hover.cached(&unknown),
            Some(super::hover::CachedCommit::Failed(_))
        ),
        Screen::Home => false,
    };
    if let Screen::Repo(opened) = &mut harness.state_mut().screen {
        opened.hover.request(&unknown);
    }
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        if hover_failed(&harness) {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert!(hover_failed(&harness), "the unknown commit did not fail");

    // What `git switch other`, typed in the terminal, leaves behind. Leaving
    // the terminal reads the repository again, without disabling the bar.
    run_git(&repo.root, &["checkout", "other"]);
    harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::Tab);
    for _ in 0..3 {
        harness.step();
        if kind(&harness).is_some() {
            break;
        }
    }
    assert!(
        kind(&harness) == Some(None),
        "leaving the terminal did not start a reload, or it showed in the bar"
    );
    settle_sync(&mut harness);
    let Screen::Repo(opened) = &harness.state().screen else {
        panic!("the reload left the repository screen");
    };
    assert_eq!(opened.info.head, Head::Branch("other".to_owned()));
    assert!(
        opened
            .branches
            .iter()
            .any(|listed| listed.branch.name == "other" && listed.checked),
        "the branch the terminal switched to is not in the graph"
    );
    assert_eq!(
        harness.state().error.as_deref(),
        Some("an earlier failure"),
        "a reload the user did not ask for changed the banner"
    );
    assert!(
        matches!(&harness.state().screen, Screen::Repo(opened) if opened.hover.cached(&unknown).is_none()),
        "the failed hover read is still kept after a reload that worked"
    );

    // A command takes the place of a running reload, and not the other way.
    let app = harness.state_mut();
    app.start_sync(&ctx, super::SyncCommand::Reload);
    app.start_sync(&ctx, super::SyncCommand::Checkout("main".to_owned()));
    app.start_sync(&ctx, super::SyncCommand::Reload);
    assert!(
        kind(&harness) == Some(Some(SyncKind::Checkout)),
        "the switch did not replace the reload, or a reload replaced it"
    );
    settle_sync(&mut harness);
    let Screen::Repo(opened) = &harness.state().screen else {
        panic!("the switch left the repository screen");
    };
    assert_eq!(opened.info.head, Head::Branch("main".to_owned()));
    println!("CHILD_OK reload");
}

/// Stderr the fake git writes when the history log is told to fail.
/// Not a "not a git repository" line, so the open is not reclassified.
const GRAPH_FAIL_TEXT: &str = "fatal: graph log failed on purpose";

/// Seconds the fake sleeps inside the history log. Long enough that the first
/// settled paint still shows the in-flight line, short enough for [`OPEN_ATTEMPTS`].
const GRAPH_LOG_SLEEP_SECS: &str = "2";

/// One shared script. Each case symlinks `git` at it and writes its own sidecars,
/// so parallel tests do not rewrite an executable that another child is running.
const FAKE_GIT_SCRIPT: &str = r#"#!/bin/sh
# Metadata commands return immediately. Only `log` with `--max-count` sleeps or fails.
# `log -1` is the latest-commit read and must not take either path.
# Sidecars, next to the invoked symlink: .mode .subject .message .sleep .failtext .paths .hits
# .feature (a second branch, `feature`, on the same commit)
# .openwait (seconds `for-each-ref` sleeps, so the open is slow)

if [ "${1-}" = "--version" ]; then
  echo "git version 2.43.0"
  exit 0
fi

saw() {
  needle=$1
  shift
  for arg in "$@"; do
    if [ "$arg" = "$needle" ]; then
      return 0
    fi
  done
  return 1
}

emit_graph() {
  subject=$1
  printf '%s\037%s\037%s<%s>%s<%s>\037%s\036' \
    "$OID" "" "cthulhu" "cthulhu@example.invalid" "cthulhu" "cthulhu@example.invalid" "$subject"
}

emit_detail() {
  message=$1
  printf '%s\037%s<%s>%s<%s>\037%s\037\036%s\n' \
    "$OID" "cthulhu" "cthulhu@example.invalid" "cthulhu" "cthulhu@example.invalid" \
    "2026-01-01 00:00" "$message"
}

record_start() {
  hit_root=$0.hits
  mkdir -p "$hit_root" || exit 1
  n=0
  while ! mkdir "$hit_root/$n" 2>/dev/null; do
    n=$((n + 1))
    if [ "$n" -gt 200 ]; then
      echo "fake git: too many history logs" >&2
      exit 1
    fi
  done
  HIT=$hit_root/$n
  printf '%s\n' "$1" > "$HIT/path"
}

record_done() {
  printf 'done\n' > "$HIT/done"
}

resolve_rule() {
  here=$1
  RULE_ACTION=
  RULE_SUBJECT=
  RULE_MESSAGE=
  if [ -f "$0.paths" ]; then
    while IFS=$(printf '\t') read -r rule_action rule_subject rule_message rule_path; do
      if [ -z "$rule_path" ]; then
        continue
      fi
      if [ "$rule_path" = "$here" ]; then
        RULE_ACTION=$rule_action
        RULE_SUBJECT=$rule_subject
        RULE_MESSAGE=$rule_message
        return 0
      fi
    done < "$0.paths"
    echo "fake git: no history rule for $here" >&2
    exit 1
  fi
  RULE_ACTION=$(cat "$0.mode" 2>/dev/null || echo ok)
  RULE_SUBJECT=$(cat "$0.subject" 2>/dev/null || echo row-subject)
  if [ -f "$0.message" ]; then
    RULE_MESSAGE=$(cat "$0.message")
  else
    RULE_MESSAGE=$RULE_SUBJECT
  fi
}

history_log() {
  here=$(pwd -P) || exit 1
  record_start "$here"
  resolve_rule "$here"
  case "$RULE_ACTION" in
    slow)
      sleep "$SLEEP_SECS"
      emit_graph "$RULE_SUBJECT"
      record_done
      ;;
    fail)
      printf '%s\n' "$FAIL_TEXT" >&2
      record_done
      exit 128
      ;;
    ok)
      emit_graph "$RULE_SUBJECT"
      record_done
      ;;
    *)
      echo "fake git: unknown history action $RULE_ACTION" >&2
      exit 1
      ;;
  esac
}

detail_log() {
  here=$(pwd -P) || exit 1
  resolve_rule "$here"
  emit_detail "$RULE_MESSAGE"
}

OID=$(cat "$0.oid" 2>/dev/null || echo aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
SLEEP_SECS=$(cat "$0.sleep" 2>/dev/null || echo 2)
FAIL_TEXT=$(cat "$0.failtext" 2>/dev/null || echo "fatal: graph log failed on purpose")

has_max_count=0
subcommand=
prev=
for arg in "$@"; do
  if [ "$prev" = "-c" ]; then
    prev=
    continue
  fi
  case "$arg" in
    -c)
      prev=-c
      ;;
    --max-count|--max-count=*)
      has_max_count=1
      ;;
    -*)
      ;;
    *)
      if [ -z "$subcommand" ]; then
        subcommand=$arg
      fi
      ;;
  esac
done

case "$subcommand" in
  rev-parse)
    if saw --is-bare-repository "$@"; then
      echo false
      exit 0
    fi
    if saw --show-toplevel "$@"; then
      pwd -P
      exit 0
    fi
    if saw --verify "$@"; then
      printf '%s\n' "$OID"
      exit 0
    fi
    ;;
  symbolic-ref)
    printf '%s\n' refs/heads/main
    exit 0
    ;;
  for-each-ref)
    if [ -f "$0.openwait" ]; then
      sleep "$(cat "$0.openwait")"
    fi
    printf '%s\037%s\037%s\037%s\037%s\037%s\n' main "$OID" "" "" "" 1700000000
    if [ -f "$0.feature" ]; then
      printf '%s\037%s\037%s\037%s\037%s\037%s\n' feature "$OID" "" "" "" 1700000000
    fi
    exit 0
    ;;
  rev-list)
    echo 1
    exit 0
    ;;
  config)
    exit 1
    ;;
  log)
    if [ "$has_max_count" -eq 1 ]; then
      history_log
      exit 0
    fi
    detail_log
    exit 0
    ;;
esac
echo "unexpected fake git ($subcommand): $*" >&2
exit 1
"#;

fn shared_fake_script() -> &'static Path {
    static SCRIPT: OnceLock<PathBuf> = OnceLock::new();
    SCRIPT.get_or_init(|| {
        let path = quota_temp_root().join("cthulhu-ui-fake-git.sh");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("fake git script directory");
        }
        fs::write(&path, FAKE_GIT_SCRIPT).expect("write shared fake git");
        let mut permissions = fs::metadata(&path)
            .expect("fake git metadata")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).expect("chmod fake git");
        path
    })
}

fn sidecar(link: &Path, suffix: &str) -> PathBuf {
    let mut name = link.file_name().expect("fake git name").to_os_string();
    name.push(suffix);
    link.with_file_name(name)
}

/// Symlink plus sidecars. The directory stays alive until the child exits.
struct FakeGit {
    _dir: TempDir,
    link: PathBuf,
}

impl FakeGit {
    fn install() -> Self {
        let dir = temp_dir("cthulhu-ui-git-");
        let link = dir.path().join("git");
        symlink(shared_fake_script(), &link).expect("symlink fake git");
        Self { _dir: dir, link }
    }

    fn dir(&self) -> &Path {
        self.link.parent().expect("fake git directory")
    }
}

fn reexec_with_fake(test_name: &str, fake: &FakeGit) -> Output {
    let path = std::env::join_paths(std::iter::once(fake.dir().to_path_buf()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .expect("join PATH");
    reexec_env(
        test_name,
        &[
            ("PATH", path.as_os_str()),
            ("CTHULHU_ADV_UI_GIT", fake.link.as_os_str()),
        ],
        true,
    )
}

fn fake_from_env() -> PathBuf {
    PathBuf::from(std::env::var_os("CTHULHU_ADV_UI_GIT").expect("CTHULHU_ADV_UI_GIT"))
}

fn repo_dir(name: &str) -> (TempDir, PathBuf) {
    let tmp = temp_dir("cthulhu-ui-fake-repo-");
    let root = tmp.path().join(name);
    fs::create_dir(&root).expect("repo dir");
    (tmp, root)
}

fn canonical_repo(root: &Path) -> PathBuf {
    fs::canonicalize(root).expect("canonical repo")
}

struct GraphCase<'a> {
    action: &'a str,
    subject: &'a str,
    message: &'a str,
    root: &'a Path,
}

fn write_sleep_and_failure(link: &Path) {
    fs::write(sidecar(link, ".sleep"), GRAPH_LOG_SLEEP_SECS).expect("sleep sidecar");
    fs::write(sidecar(link, ".failtext"), GRAPH_FAIL_TEXT).expect("failure sidecar");
}

fn write_single_case(link: &Path, action: &str, subject: &str, message: &str) {
    fs::write(sidecar(link, ".mode"), action).expect("mode sidecar");
    fs::write(sidecar(link, ".subject"), subject).expect("subject sidecar");
    fs::write(sidecar(link, ".message"), message).expect("message sidecar");
    write_sleep_and_failure(link);
}

fn write_graph_cases(link: &Path, cases: &[GraphCase<'_>]) {
    let mut body = String::new();
    for case in cases {
        let path = canonical_repo(case.root);
        let path = path.to_str().expect("utf-8 repo path");
        assert!(
            !case.action.contains('\t')
                && !case.subject.contains('\t')
                && !case.message.contains('\t')
                && !path.contains('\t'),
            "a graph case field contains a tab"
        );
        body.push_str(case.action);
        body.push('\t');
        body.push_str(case.subject);
        body.push('\t');
        body.push_str(case.message);
        body.push('\t');
        body.push_str(path);
        body.push('\n');
    }
    fs::write(sidecar(link, ".paths"), body).expect("path rules");
    write_sleep_and_failure(link);
}

#[derive(Debug)]
struct HistoryHit {
    path: String,
    finished: bool,
}

fn history_hits(link: &Path) -> Vec<HistoryHit> {
    let root = sidecar(link, ".hits");
    let mut hits = Vec::new();
    let entries = match fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return hits,
        Err(error) => panic!("read {}: {error}", root.display()),
    };
    for entry in entries {
        let entry = entry.expect("history hit");
        let path_file = entry.path().join("path");
        if !path_file.is_file() {
            continue;
        }
        let path = fs::read_to_string(&path_file)
            .expect("history hit path")
            .trim_end()
            .to_owned();
        hits.push(HistoryHit {
            path,
            finished: entry.path().join("done").is_file(),
        });
    }
    hits
}

fn assert_one_history_log(link: &Path, root: &Path) {
    let hits = history_hits(link);
    assert_eq!(
        hits.len(),
        1,
        "expected exactly one history log (--max-count), saw {} hits: {hits:?}",
        hits.len()
    );
    assert!(
        hits[0].finished,
        "the history log was started but has not finished: {hits:?}"
    );
    let ran = fs::canonicalize(&hits[0].path)
        .unwrap_or_else(|error| panic!("history log directory {}: {error}", hits[0].path));
    assert_eq!(
        ran,
        canonical_repo(root),
        "history log ran in the wrong repository"
    );
}

/// Steps until the app holds no history load and every `--max-count` log the
/// fake saw has exited. Only a held load starts a log, so the hits are final.
fn settle_history(harness: &mut Harness<'_, CthulhuApp>, link: &Path) {
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        let hits = history_hits(link);
        if harness.state().graph_load.is_none()
            && !hits.is_empty()
            && hits.iter().all(|hit| hit.finished)
        {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
    panic!("history loads did not settle: {:?}", history_hits(link));
}

fn has_exact_label<State>(harness: &Harness<'_, State>, text: &str) -> bool {
    harness
        .query_all_by_role(Role::Label)
        .any(|node| node.value().as_deref() == Some(text))
}

fn assert_exact_label<State>(harness: &Harness<'_, State>, text: &str) {
    assert!(
        has_exact_label(harness, text),
        "layout is missing exact label {text:?}\n{}",
        visible_text(harness)
    );
}

/// The center line while this view's graph worker is running and the table is empty.
fn assert_opening_history(harness: &Harness<'_, CthulhuApp>, name: &str, row_subject: &str) {
    assert_repo(harness, name);
    assert!(
        !matches!(harness.state().screen, Screen::Home),
        "the in-flight history painted Home, error={:?}\n{}",
        harness.state().error,
        visible_text(harness)
    );
    assert_exact_label(harness, "Opening history…");
    assert_exact_label(harness, "Commit history (0)");
    assert_eq!(
        count_text(harness, "No commits yet."),
        0,
        "an in-flight history said there were no commits\n{}",
        visible_text(harness)
    );
    assert_eq!(
        count_text(harness, row_subject),
        0,
        "commit subject is visible while the history log is still running\n{}",
        visible_text(harness)
    );
    let Screen::Repo(repo) = &harness.state().screen else {
        panic!("expected the repository screen");
    };
    assert!(
        repo.graph.rows.is_empty(),
        "rows arrived before the history log finished"
    );
    assert!(
        repo.graph_selection.is_empty(),
        "graph_selection filled before the worker reported"
    );
    assert!(
        repo.graph_requested.is_empty(),
        "graph_requested filled before the worker reported"
    );
}

/// Poll until the graph worker has painted `subject`. Does not use [`Harness::run`].
fn settle_graph(harness: &mut Harness<'_, CthulhuApp>, subject: &str) {
    for _ in 0..OPEN_ATTEMPTS {
        if harness.state().opening.is_none()
            && count_text(harness, "Opening history…") == 0
            && count_text(harness, subject) >= 1
            && has_exact_label(harness, "Commit history (1)")
        {
            return;
        }
        thread::sleep(Duration::from_millis(100));
        harness.step();
    }
    panic!(
        "graph did not show {subject:?}; error={:?}\n{}",
        harness.state().error,
        visible_text(harness)
    );
}

fn settle_graph_failure(harness: &mut Harness<'_, CthulhuApp>, needle: &str) {
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        if harness.state().opening.is_none()
            && count_text(harness, needle) >= 1
            && count_text(harness, "Opening history…") == 0
        {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
    panic!(
        "graph failure did not settle; error={:?}\n{}",
        harness.state().error,
        visible_text(harness)
    );
}

fn assert_last_repository(root: &Path) {
    assert_eq!(
        settings_json()["last_repository"]
            .as_str()
            .map(PathBuf::from),
        Some(canonical_repo(root)),
        "last_repository is not the canonical root"
    );
}

/// The frame that handles Open also runs `sync_graph` while the previous
/// repository is still on screen. Calling both matches that order. The late
/// worker is not joined.
fn supersede_open(harness: &mut Harness<'_, CthulhuApp>, path: PathBuf) {
    let ctx = harness.ctx.clone();
    let app = harness.state_mut();
    app.open(&ctx, path);
    app.sync_graph(&ctx);
}

fn settle_named_graph(harness: &mut Harness<'_, CthulhuApp>, name: &str, subject: &str) {
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        if harness.state().opening.is_none()
            && matches!(harness.state().screen, Screen::Repo(_))
            && count_text(harness, name) >= 1
            && count_text(harness, subject) >= 1
            && count_text(harness, "Opening history…") == 0
            && has_exact_label(harness, "Commit history (1)")
        {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
    panic!(
        "second repository did not show {subject:?}; error={:?}\n{}",
        harness.state().error,
        visible_text(harness)
    );
}

fn assert_history_contains(link: &Path, root: &Path) {
    let expected = canonical_repo(root);
    let hits = history_hits(link);
    assert!(
        hits.iter()
            .any(|hit| { fs::canonicalize(&hit.path).is_ok_and(|path| path == expected) }),
        "no history log for {}\n{hits:?}",
        expected.display()
    );
}

#[test]
fn a_loading_history_shows_opening_history_then_the_rows() {
    let fake = FakeGit::install();
    let output = reexec_with_fake(
        &child_name("child_a_loading_history_shows_opening_history_then_the_rows"),
        &fake,
    );
    assert_child_ok(&output, "CHILD_OK inflight_graph");
}

#[test]
#[ignore = "helper run by a_loading_history_shows_opening_history_then_the_rows; isolated settings folder"]
fn child_a_loading_history_shows_opening_history_then_the_rows() {
    if !spawned() {
        return;
    }
    let link = fake_from_env();
    let (_tmp, root) = repo_dir("lantern-repo");
    write_single_case(&link, "slow", "row-lantern", "detail-lantern");

    let mut harness = app_harness(Some(root.clone()));
    settle_open(&mut harness);
    assert_opening_history(&harness, "lantern-repo", "row-lantern");

    settle_graph(&mut harness, "row-lantern");
    assert_repo(&harness, "lantern-repo");
    assert_eq!(
        count_text(&harness, "Opening history…"),
        0,
        "opening line stayed after the history log finished\n{}",
        visible_text(&harness)
    );
    assert_text(&harness, "row-lantern");
    assert_exact_label(&harness, "Commit history (1)");
    settle_history(&mut harness, &link);
    assert_one_history_log(&link, &root);
    println!("CHILD_OK inflight_graph");
}

#[test]
fn a_failed_history_keeps_the_repository_open() {
    let fake = FakeGit::install();
    let output = reexec_with_fake(
        &child_name("child_a_failed_history_keeps_the_repository_open"),
        &fake,
    );
    assert_child_ok(&output, "CHILD_OK graph_failure");
}

#[test]
#[ignore = "helper run by a_failed_history_keeps_the_repository_open; isolated settings folder"]
fn child_a_failed_history_keeps_the_repository_open() {
    if !spawned() {
        return;
    }
    let link = fake_from_env();
    let (_tmp, root) = repo_dir("failure-repo");
    write_single_case(&link, "fail", "row-failure", "detail-failure");

    let mut harness = app_harness(Some(root.clone()));
    settle_graph_failure(&mut harness, GRAPH_FAIL_TEXT);

    assert!(
        !matches!(harness.state().screen, Screen::Home),
        "graph failure returned to Home, error={:?}\n{}",
        harness.state().error,
        visible_text(&harness)
    );
    assert_repo(&harness, "failure-repo");
    assert_eq!(
        count_text(&harness, "Opening history…"),
        0,
        "opening line stayed after the history log failed\n{}",
        visible_text(&harness)
    );
    assert_text(&harness, GRAPH_FAIL_TEXT);
    let message = harness.state().error.clone().unwrap_or_default();
    assert!(
        message.contains(GRAPH_FAIL_TEXT),
        "error banner text is missing from the app error: {message}"
    );
    assert_last_repository(&root);
    assert_one_history_log(&link, &root);

    // The table says the history failed, also once the banner is gone.
    harness.state_mut().error = None;
    harness.step();
    assert_exact_label(&harness, "The history could not be read.");
    assert_eq!(
        count_text(&harness, "No commits yet."),
        0,
        "{}",
        visible_text(&harness)
    );

    // A load that succeeds clears the banner of the failure before it.
    harness.state_mut().error = Some(message);
    write_single_case(&link, "ok", "row-failure", "detail-failure");
    fs::write(sidecar(&link, ".feature"), "").expect("feature sidecar");
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .start_sync(&ctx, super::SyncCommand::Reload);
    settle_sync(&mut harness);
    if let Screen::Repo(repo) = &mut harness.state_mut().screen {
        for listed in &mut repo.branches {
            listed.checked = true;
        }
    }
    let drawn = |harness: &Harness<'_, CthulhuApp>| match &harness.state().screen {
        Screen::Repo(repo) => repo.graph_selection.len(),
        Screen::Home => 0,
    };
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        if drawn(&harness) == 2 {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(drawn(&harness), 2, "the second history load did not land");
    assert_eq!(
        harness.state().error,
        None,
        "the old failure's banner stayed"
    );
    harness.step();
    assert_text(&harness, "row-failure");
    assert_eq!(
        count_text(&harness, "could not be read"),
        0,
        "{}",
        visible_text(&harness)
    );
    println!("CHILD_OK graph_failure");
}

#[test]
fn going_home_while_the_history_loads_keeps_settings() {
    let fake = FakeGit::install();
    let output = reexec_with_fake(
        &child_name("child_going_home_while_the_history_loads_keeps_settings"),
        &fake,
    );
    assert_child_ok(&output, "CHILD_OK home_during_graph_load");
}

#[test]
#[ignore = "helper run by going_home_while_the_history_loads_keeps_settings; isolated settings folder"]
fn child_going_home_while_the_history_loads_keeps_settings() {
    if !spawned() {
        return;
    }
    let link = fake_from_env();
    let (_tmp, root) = repo_dir("rlyeh-slow");
    write_single_case(&link, "slow", "row-rlyeh", "detail-rlyeh");

    let mut harness = app_harness(Some(root.clone()));
    settle_open(&mut harness);
    assert_opening_history(&harness, "rlyeh-slow", "row-rlyeh");
    let before_home = settings_bytes();

    // Home is the first button on the bottom row. The click is applied after
    // the repository view draws, so the release frame still shows the repo.
    // One more step paints Home.
    click_extreme_button(&harness, false);
    harness.step();
    harness.step();

    assert_home(&harness);
    assert_eq!(settings_bytes(), before_home, "Going Home rewrote settings");
    assert_last_repository(&root);

    // The late log exits with no load left to read it.
    settle_history(&mut harness, &link);
    assert_home(&harness);
    assert_eq!(
        settings_bytes(),
        before_home,
        "a late graph result rewrote settings"
    );
    assert_one_history_log(&link, &root);
    println!("CHILD_OK home_during_graph_load");
}

#[test]
fn a_second_open_never_shows_the_first_repositorys_history() {
    let fake = FakeGit::install();
    let output = reexec_with_fake(
        &child_name("child_a_second_open_never_shows_the_first_repositorys_history"),
        &fake,
    );
    assert_child_ok(&output, "CHILD_OK second_open_supersedes");
}

#[test]
#[ignore = "helper run by a_second_open_never_shows_the_first_repositorys_history; isolated settings folder"]
fn child_a_second_open_never_shows_the_first_repositorys_history() {
    if !spawned() {
        return;
    }
    let link = fake_from_env();
    let (_first_tmp, first) = repo_dir("alpha-repo");
    let (_second_tmp, second) = repo_dir("beta-repo");
    // The same tip hash on both repositories, so a late graph is not discarded
    // merely because the branch tips differ. The subjects are what show the leak.
    write_graph_cases(
        &link,
        &[
            GraphCase {
                action: "slow",
                subject: "row-alpha",
                message: "detail-alpha",
                root: &first,
            },
            GraphCase {
                action: "ok",
                subject: "row-beta",
                message: "detail-beta",
                root: &second,
            },
        ],
    );

    let mut harness = app_harness(Some(first.clone()));
    settle_open(&mut harness);
    assert_opening_history(&harness, "alpha-repo", "row-alpha");

    supersede_open(&mut harness, second.clone());
    settle_named_graph(&mut harness, "beta-repo", "row-beta");
    assert_second_repo_without_first(&harness);

    settle_history(&mut harness, &link);
    assert_second_repo_without_first(&harness);
    assert_history_contains(&link, &first);
    assert_history_contains(&link, &second);
    println!("CHILD_OK second_open_supersedes");
}

/// Launch waits for a quick open, so the first frame is the repository, and
/// shows the window on Home while a slow one runs.
#[test]
fn launch_shows_the_window_while_a_slow_open_runs() {
    let fake = FakeGit::install();
    let output = reexec_with_fake(
        &child_name("child_launch_shows_the_window_while_a_slow_open_runs"),
        &fake,
    );
    assert_child_ok(&output, "CHILD_OK slow_launch");
}

#[test]
#[ignore = "helper run by launch_shows_the_window_while_a_slow_open_runs; isolated settings folder"]
fn child_launch_shows_the_window_while_a_slow_open_runs() {
    if !spawned() {
        return;
    }
    let link = fake_from_env();
    let (_tmp, root) = repo_dir("launch-repo");
    write_single_case(&link, "ok", "row-launch", "detail-launch");
    // (for-each-ref sleeps, seconds; opened before the first frame)
    for case @ (openwait, installed) in [(None, true), (Some("3"), false)] {
        if let Some(seconds) = openwait {
            fs::write(sidecar(&link, ".openwait"), seconds).expect("openwait sidecar");
        }
        let mut harness = app_harness(Some(root.clone()));
        let state = harness.state();
        assert_eq!(state.opening.is_none(), installed, "{case:?}");
        assert_eq!(
            matches!(state.screen, Screen::Repo(_)),
            installed,
            "{case:?}"
        );
        if !installed {
            harness.step();
            assert_text(&harness, "Opening launch-repo…");
            settle_open(&mut harness);
        }
        assert_repo(&harness, "launch-repo");
    }
    println!("CHILD_OK slow_launch");
}

/// A failed open and a new selection both leave the history log in flight
/// alone, and the graph that loads afterwards keeps the open's banner.
#[test]
fn the_history_in_flight_outlives_a_failed_open_and_a_new_selection() {
    let fake = FakeGit::install();
    let output = reexec_with_fake(
        &child_name("child_the_history_in_flight_outlives_a_failed_open_and_a_new_selection"),
        &fake,
    );
    assert_child_ok(&output, "CHILD_OK new_selection_waits");
}

#[test]
#[ignore = "helper run by the_history_in_flight_outlives_a_failed_open_and_a_new_selection; isolated settings folder"]
fn child_the_history_in_flight_outlives_a_failed_open_and_a_new_selection() {
    if !spawned() {
        return;
    }
    let link = fake_from_env();
    let (_tmp, root) = repo_dir("selection-repo");
    write_single_case(&link, "slow", "row-selection", "detail-selection");
    fs::write(sidecar(&link, ".feature"), "").expect("feature sidecar");

    let mut harness = app_harness(Some(root.clone()));
    settle_open(&mut harness);
    assert_opening_history(&harness, "selection-repo", "row-selection");

    // A folder that fails to open keeps this repository and its log.
    let ctx = harness.ctx.clone();
    harness.state_mut().open(&ctx, root.join("missing"));
    settle_open(&mut harness);
    assert_opening_history(&harness, "selection-repo", "row-selection");
    let failed_open = harness.state().error.clone();
    assert!(failed_open.is_some(), "the failed open said nothing");

    // Checking a second branch while the first log runs waits for it.
    {
        let Screen::Repo(repo) = &mut harness.state_mut().screen else {
            panic!("expected the repository screen");
        };
        let feature = repo
            .branches
            .iter_mut()
            .find(|listed| listed.branch.name == "feature")
            .expect("feature branch");
        feature.checked = true;
    }
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        thread::sleep(Duration::from_millis(100));
        let hits = history_hits(&link);
        if hits.iter().all(|hit| hit.finished) {
            break;
        }
        assert_eq!(
            hits.len(),
            1,
            "a second history log started while the first ran: {hits:?}"
        );
    }

    // The selection asked for last is the one the graph ends on.
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        let Screen::Repo(repo) = &harness.state().screen else {
            panic!("expected the repository screen");
        };
        if repo.graph_selection.len() == 2 {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let Screen::Repo(repo) = &harness.state().screen else {
        panic!("expected the repository screen");
    };
    let names: Vec<_> = repo
        .graph_selection
        .iter()
        .map(|tip| tip.name.as_str())
        .collect();
    assert_eq!(names, ["main", "feature"], "the last selection was lost");
    assert_eq!(
        harness.state().error,
        failed_open,
        "the history that loaded cleared the failed open's banner"
    );
    settle_history(&mut harness, &link);
    assert_eq!(history_hits(&link).len(), 2, "{:?}", history_hits(&link));
    println!("CHILD_OK new_selection_waits");
}

fn assert_second_repo_without_first(harness: &Harness<'_, CthulhuApp>) {
    assert!(
        matches!(harness.state().screen, Screen::Repo(_)),
        "the second open left the screen as Home, error={:?}\n{}",
        harness.state().error,
        visible_text(harness)
    );
    assert_repo(harness, "beta-repo");
    assert_text(harness, "row-beta");
    assert_eq!(
        count_text(harness, "row-alpha"),
        0,
        "the first repository's commit appeared on the second\n{}",
        visible_text(harness)
    );
    assert_eq!(
        count_text(harness, "alpha-repo"),
        0,
        "the first repository's name appeared on the second\n{}",
        visible_text(harness)
    );
    assert_eq!(
        count_text(harness, "Opening history…"),
        0,
        "the second repository is still opening history\n{}",
        visible_text(harness)
    );
}
