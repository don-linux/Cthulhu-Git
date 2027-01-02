//! The app as a whole: launch, opening, Home and the settings file. Each
//! test gives the app a settings file in a folder of its own, so none reads
//! or writes the user's, and a network and a keychain that are not real.
//!
//! Opening a repository shows a spinner, which repaints forever.
//! [`Harness::run`](egui_kittest::Harness::run) is not used; settle with
//! [`Harness::step`](egui_kittest::Harness::step) instead.
//!
//! `settle_open` waits until the repository chrome is installed. The history
//! graph is a second worker and is not part of that wait; the graph cases in
//! `workers.rs` wait on it separately.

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
use egui_kittest::kittest::{NodeT, Queryable};
use tempfile::TempDir;

use super::github_auth::tests::offline;
use super::task::Task;
#[cfg(unix)]
use super::terminal::{begin_test_shell, end_test_shell};
use super::test_support::{
    PIXELS_PER_POINT, WINDOW_SIZE, assert_text, button_dump, button_label, buttons_labeled,
    click_labeled, count_text, harness, hover_tooltip, label_rect, open_typefaces, painted,
    temp_dir, visible_text,
};
use super::{AvatarService, CthulhuApp, Intro, Screen};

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

    /// The app without the startup animation.
    fn harness(&self, command_line: Option<PathBuf>) -> Harness<'static, CthulhuApp> {
        self.launch(command_line, None)
    }

    fn launch(
        &self,
        command_line: Option<PathBuf>,
        intro: Option<Intro>,
    ) -> Harness<'static, CthulhuApp> {
        let path = self.path.clone();
        Harness::builder()
            .with_size(WINDOW_SIZE)
            .with_pixels_per_point(PIXELS_PER_POINT)
            .build_eframe(|cc| {
                CthulhuApp::new(
                    &cc.egui_ctx,
                    command_line,
                    Some(path),
                    AvatarService::disabled(),
                    offline(),
                    intro,
                )
            })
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
        // person's hooks never run here and a test's own hook does. Its
        // attributesFile, which names no file, wins too: theirs could mark
        // every file binary, and a patch would show no lines.
        run_git(&root, &["config", "core.hooksPath", ".git/hooks"]);
        run_git(
            &root,
            &["config", "core.attributesFile", ".git/no-attributes"],
        );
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

/// The startup animation gives way to the screen the launch leads to, and a
/// click skips it without pressing what it still covers. Turned off in
/// Settings, the next launch goes straight there.
#[test]
fn the_startup_animation_ends_on_the_first_screen() {
    let repo = GitRepo::init("rlyeh-intro");
    repo.empty_commit("Awaken");
    // (turned off, opens a repository, clicks while the icon is drawn)
    for case @ (off, opens, clicks) in [
        (false, false, false),
        (false, false, true),
        (false, true, false),
        (false, true, true),
        (true, false, false),
        (true, true, false),
    ] {
        let config = AppSettings::new();
        let mut settings = Settings::default();
        settings.remember_repository(&repo.root);
        settings.forget_last_repository();
        settings.save_to(&config.path).expect("seed");
        if off {
            let mut harness = config.harness(None);
            harness.state_mut().settings_open = true;
            harness.step();
            harness
                .get_by_role_and_label(Role::CheckBox, "Show the startup animation")
                .click();
            harness.step();
        }
        let mut harness = config.launch(opens.then(|| repo.root.clone()), Some(Intro::new()));
        let ctx = harness.ctx.clone();
        harness
            .state_mut()
            .poll_opening(&ctx, Duration::from_secs(20));
        harness.step();
        harness.step();
        assert_eq!(harness.state().intro.is_none(), off, "{case:?}: at launch");

        if clicks {
            click_labeled(&harness, "Settings");
            harness.step();
            assert!(harness.state().intro.is_none(), "{case:?}: not skipped");
            assert!(!harness.state().settings_open, "{case:?}: pressed");
        }
        // Twice as many frames as it takes: each one moves it 0.1 s at most.
        for _ in 0..40 {
            harness.step();
        }
        assert!(harness.state().intro.is_none(), "{case:?}: never ends");
        if opens {
            assert_repo(&harness, "rlyeh-intro");
        } else {
            settle_glances(&mut harness);
            assert_home(&harness);
        }
    }
}

#[test]
fn a_folder_outside_a_repository_shows_its_error_where_it_was_picked() {
    const TYPEFACES: &str = "Every face here is bundled with the app.";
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
    harness.state_mut().open(&ctx, repo.root.clone(), false);
    settle_open(&mut harness);
    assert_repo(&harness, "rlyeh-kept");
    let (_tmp, path) = plain_dir("not-a-repo-either");
    harness.state_mut().open(&ctx, path.clone(), false);
    settle_open(&mut harness);
    harness.step();
    assert_repo(&harness, "rlyeh-kept");
    assert_text(&harness, "not inside a Git repository");

    // Picked from Settings, the folder's error is shown, not Settings, nor the
    // list of typefaces once Settings opens again.
    harness.state_mut().settings_open = true;
    harness.state_mut().error = None;
    harness.step();
    open_typefaces(&mut harness);
    assert_text(&harness, TYPEFACES);
    harness.state_mut().open(&ctx, path, false);
    settle_open(&mut harness);
    harness.step();
    assert!(
        !harness.state().settings_open,
        "Settings still covers the repository"
    );
    assert_repo(&harness, "rlyeh-kept");
    assert_text(&harness, "not inside a Git repository");
    harness.state_mut().settings_open = true;
    harness.run_steps(3);
    assert_eq!(count_text(&harness, TYPEFACES), 0, "the list is still open");
}

#[test]
fn a_path_that_is_no_folder_on_the_command_line_opens_home_with_the_error() {
    let tmp = temp_dir("cthulhu-ui-no-folder-");
    let file = tmp.path().join("notes.txt");
    fs::write(&file, "not a repository\n").expect("write file");
    for (case, path) in [
        ("missing", tmp.path().join("does-not-exist")),
        ("a file", file),
    ] {
        let config = AppSettings::new();
        let mut harness = config.harness(Some(path));
        settle_open(&mut harness);
        assert_home(&harness);
        assert_eq!(
            count_text(&harness, "is not a directory"),
            1,
            "{case:?}\n{}",
            visible_text(&harness)
        );
    }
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

    // The click is applied after the repository view draws, so the release
    // frame still shows the repo. One more step paints Home.
    click_labeled(&harness, "Open another repository");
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
    let parent = repo.root.parent().expect("the folder above").to_owned();
    harness::strip_acls(&git_dir);
    harness::strip_acls(&parent);
    let rows = [
        ("git fails", false),
        ("broken HEAD", false),
        ("unreadable .git", false),
        ("unreadable folder above", false),
        (".git gone", true),
        ("folder gone", true),
    ];
    // Mode bits are Unix only: Windows skips the unreadable rows.
    for (case, forgotten) in rows
        .into_iter()
        .filter(|(case, _)| cfg!(unix) || !case.starts_with("unreadable"))
    {
        match case {
            "git fails" => fs::write(git_dir.join("refs/heads/main"), missing_commit),
            "broken HEAD" => fs::write(git_dir.join("HEAD"), "this is not a ref\n"),
            #[cfg(unix)]
            "unreadable .git" => fs::set_permissions(&git_dir, fs::Permissions::from_mode(0o000)),
            #[cfg(unix)]
            "unreadable folder above" => {
                fs::set_permissions(&parent, fs::Permissions::from_mode(0o000))
            }
            #[cfg(unix)]
            ".git gone" => fs::set_permissions(&parent, fs::Permissions::from_mode(0o755))
                .and_then(|()| fs::set_permissions(&git_dir, fs::Permissions::from_mode(0o755)))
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

/// Settings is where a change is made, so it says there that the change was
/// not saved.
#[test]
fn a_save_that_fails_shows_in_settings() {
    let config = AppSettings::new();
    let mut harness = config.harness(None);
    harness.run_steps(4);
    // A folder in its place: the file can be neither read nor written.
    let _ = fs::remove_file(&config.path);
    fs::create_dir_all(&config.path).expect("folder in place of the file");
    for label in ["Settings", "History"] {
        click_labeled(&harness, label);
        harness.run_steps(2);
    }
    let failure = "Changes are not saved.";
    assert_eq!(count_text(&harness, failure), 0, "before any change");
    harness
        .query_all_by_role(Role::CheckBox)
        .next()
        .expect("the avatars checkbox")
        .click();
    harness.run_steps(2);
    assert_text(&harness, "History");
    assert_text(&harness, failure);
}

#[test]
fn corrupt_settings_show_an_error_and_are_never_overwritten() {
    const OTHER: &str = "The last folder was not a repository.";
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
        assert_text(&harness, "changes are not saved");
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

    // A repository opened from the command line never shows Home first.
    let repo = GitRepo::init("unread-settings");
    repo.empty_commit("Awaken");
    let mut harness = config.harness(Some(repo.root.clone()));
    settle_open(&mut harness);
    assert_repo(&harness, "unread-settings");
    for (case, other) in [("alone", None), ("beside another error", Some(OTHER))] {
        harness.state_mut().error = other.map(str::to_owned);
        harness.run_steps(2);
        assert_eq!(
            count_text(&harness, "is invalid"),
            1,
            "{case:?}\n{}",
            visible_text(&harness)
        );
        assert_eq!(
            count_text(&harness, OTHER),
            usize::from(other.is_some()),
            "{case:?}"
        );
    }
    config.assert_only_file(b"{");
}

/// Each sidebar button hides its own sidebar and saves that, and only that.
#[test]
fn hiding_a_sidebar_is_saved() {
    // (button, the setting it saves, the title of its sidebar)
    let cases = [
        ("Hide branches", "history_sidebar_hidden", "Branches (1)"),
        (
            "Hide commit details",
            "detail_sidebar_hidden",
            "Latest commit",
        ),
    ];
    for case @ (button, key, hidden) in cases {
        let config = AppSettings::new();
        let repo = GitRepo::init("sidebar-repo");
        repo.empty_commit("Awaken");
        let mut harness = config.harness(Some(repo.root.clone()));
        // Room for both sidebars.
        harness.set_size(eframe::egui::vec2(1000.0, 600.0));
        settle_open(&mut harness);
        assert_repo(&harness, "sidebar-repo");
        for (_, _, title) in cases {
            assert_text(&harness, title);
        }
        let before = config.json();
        assert_eq!(before[key].as_bool(), Some(false), "{case:?}");

        buttons_labeled(&harness, button)[0].click_accesskit();
        // The sidebar slides out over a few frames.
        harness.run_steps(4);

        let mut expected = before;
        expected[key] = serde_json::Value::Bool(true);
        assert_eq!(
            config.json(),
            expected,
            "{case:?}: not saved, or more changed"
        );
        for (_, _, title) in cases {
            assert_eq!(
                count_text(&harness, title) > 0,
                title != hidden,
                "{case:?}: {title:?}\n{}",
                visible_text(&harness)
            );
        }
    }
}

/// The history is drawn with the saved widths. Resetting them in Settings
/// draws and saves the default ones, and nothing else changes in the file.
#[test]
fn new_column_widths_are_drawn_and_saved() {
    let config = AppSettings::new();
    let repo = GitRepo::init("columns-repo");
    repo.empty_commit("Awaken");
    let mut settings = Settings::default();
    settings.history_columns.hash = 500;
    settings
        .save_to(&config.path)
        .expect("settings with a wide column");
    let mut harness = config.harness(Some(repo.root.clone()));
    // Wide enough that no column sits at its minimum.
    harness.set_size(eframe::egui::vec2(1600.0, 900.0));
    settle_open(&mut harness);
    // The column headers appear with the history rows, which can still be
    // loading after the repository itself is open.
    step_until_text(&mut harness, "Commit Message");
    let hash_width = |harness: &Harness<'_, CthulhuApp>| {
        label_rect(harness, "Commit Message").left() - label_rect(harness, "Commit Hash").left()
    };
    let wide = hash_width(&harness);
    let mut expected = config.json();
    for label in ["Settings", "History", "Reset all column widths", "Back"] {
        click_labeled(&harness, label);
        harness.run_steps(2);
    }
    let default = cthulhu_git::settings::HistoryColumns::default();
    expected["history_columns"] = serde_json::to_value(default).expect("columns");
    assert_eq!(config.json(), expected);
    let reset = hash_width(&harness);
    assert!(
        reset < wide,
        "the hash column is {wide} wide with the saved width and {reset} once reset"
    );
}

/// Settings covers a shell that is still running. What it did to the
/// repository is read when it ends, and when Settings takes the keyboard
/// from it, as when the user leaves the terminal on screen.
#[cfg(unix)]
#[test]
fn leaving_a_shell_under_settings_reads_the_repository_again() {
    use eframe::egui;

    for case in ["the shell ends", "Settings takes the keyboard"] {
        let config = AppSettings::new();
        let repo = GitRepo::init("left-repo");
        repo.empty_commit("Awaken");
        let mut harness = config.harness(Some(repo.root.clone()));
        settle_open(&mut harness);
        stop_watching(&mut harness);
        let Screen::Repo(opened) = &harness.state().screen else {
            panic!("{case}: the repository closed");
        };
        let typing = super::terminal::focus_id(opened.view_id);
        if case == "the shell ends" {
            click_labeled(&harness, "Settings");
            harness.run_steps(2);
            let ui = egui::Ui::new(
                harness.ctx.clone(),
                egui::Id::unique("shell"),
                egui::UiBuilder::new()
                    .max_rect(egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW_SIZE)),
            );
            let shell = begin_test_shell(&ui, &repo.root, "$ ");
            let Screen::Repo(opened) = &mut harness.state_mut().screen else {
                panic!("{case}: the repository closed");
            };
            opened.terminal = Some(shell);
        } else {
            harness
                .ctx
                .memory_mut(|memory| memory.request_focus(typing));
            harness.state_mut().settings_open = true;
        }
        run_git(&repo.root, &["checkout", "-b", "switched-in-the-shell"]);
        let switched = Head::Branch("switched-in-the-shell".to_owned());
        let read = (0..OPEN_ATTEMPTS).any(|_| {
            let Screen::Repo(opened) = &harness.state().screen else {
                panic!("{case}: the repository closed");
            };
            if opened.info.head == switched {
                return true;
            }
            // Nothing happens until the shell has started.
            end_test_shell(opened.terminal.as_ref());
            harness.step();
            thread::sleep(Duration::from_millis(100));
            false
        });
        assert!(
            read,
            "{case}: the branch the shell switched to was not read"
        );
    }
}

/// Home reads its cards when it appears, and again each time it comes back,
/// so a card shows the branch its repository is on now.
#[test]
fn home_reads_the_cards_again_when_it_comes_back() {
    let config = AppSettings::new();
    let repo = GitRepo::init("glance-repo");
    repo.empty_commit("Awaken");
    let card = dunce::canonicalize(&repo.root)
        .expect("canonical repo")
        .display()
        .to_string();
    let mut harness = config.harness(Some(repo.root.clone()));
    settle_open(&mut harness);
    for branch in ["main", "switched-elsewhere"] {
        if branch != "main" {
            // A switch made in another program while the repository was open.
            run_git(&repo.root, &["checkout", "-b", branch]);
        }
        click_labeled(&harness, "Open another repository");
        harness.step();
        harness.step();
        assert_home(&harness);
        settle_glances(&mut harness);
        harness.step();
        assert_text(&harness, branch);

        buttons_labeled(&harness, &card)[0].click_accesskit();
        harness.step();
        settle_open(&mut harness);
        assert_repo(&harness, "glance-repo");
    }
}

/// While a folder opens or a command runs, nothing starts a second open or a
/// command: the branch menu waits, the settings' folder button says why, and
/// the "Open repository…" button on Home is off.
#[test]
fn a_running_job_holds_every_screen() {
    let config = AppSettings::new();
    let repo = GitRepo::init("held-repo");
    repo.empty_commit("Awaken");
    for (job, why) in [
        ("an open", super::FOLDER_BUSY),
        ("a fetch", "Wait for the fetch to finish."),
    ] {
        let mut harness = config.harness(Some(repo.root.clone()));
        settle_open(&mut harness);
        // Neither job answers while its sender lives.
        let (_opened, open) = std::sync::mpsc::channel();
        let (_fetched, fetch) = std::sync::mpsc::channel();
        if job == "an open" {
            harness.state_mut().opening = Some(super::Opening {
                path: repo.root.join("elsewhere"),
                task: Task::from_receiver(open),
            });
        } else {
            let Screen::Repo(opened) = &harness.state().screen else {
                panic!("{job}: the repository closed");
            };
            let view_id = opened.view_id;
            harness.state_mut().sync_job = Some(super::SyncJob {
                view_id,
                kind: Some(super::SyncKind::Fetch),
                task: Task::from_receiver(fetch),
                reread: false,
                cancel: cthulhu_git::git::Cancel::default(),
            });
        }
        harness.run_steps(2);
        // The branch button at the bottom: a switch started now would run on
        // after the folder lands.
        let branch = buttons_labeled(&harness, "main")
            .into_iter()
            .max_by(|a, b| a.rect().center().y.total_cmp(&b.rect().center().y))
            .expect("the branch button");
        assert!(
            branch.accesskit_node().is_disabled(),
            "{job}: the branch menu is open to a switch"
        );

        harness.state_mut().settings_open = true;
        harness.run_steps(2);
        let folder = buttons_labeled(&harness, "Open a folder")[0].rect();
        assert_eq!(hover_tooltip(&mut harness, folder), why, "{job}: settings");

        // A command keeps the repository on screen, so only an open reaches Home.
        if job == "an open" {
            harness.state_mut().settings_open = false;
            harness.state_mut().screen = Screen::Home;
            harness.run_steps(2);
            assert!(
                buttons_labeled(&harness, "Open repository…")[0]
                    .accesskit_node()
                    .is_disabled(),
                "{job}: Home offers another open"
            );
        }
    }
}

/// Without its `.git`, the folder is part of the repository around it. That
/// one does not take its place on screen, where a pull would change it: not
/// on a reload, not at launch as the last repository, and not from its card,
/// which does not show it either.
#[test]
fn a_repository_that_lost_its_git_folder_does_not_turn_into_the_one_around_it() {
    let config = AppSettings::new();
    let outer = GitRepo::init("outer-repo");
    outer.empty_commit("Awaken");
    let inner = outer.root.join("inner-repo");
    fs::create_dir(&inner).expect("inner folder");
    run_git(&inner, &["init"]);
    run_git(&inner, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    let mut harness = config.harness(Some(inner.clone()));
    settle_open(&mut harness);
    assert_repo(&harness, "inner-repo");

    fs::remove_dir_all(inner.join(".git")).expect("remove .git");
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .start_sync(&ctx, super::SyncCommand::Reload);
    settle_sync(&mut harness);
    harness.step();
    assert_repo(&harness, "inner-repo");
    let gone = cthulhu_git::git::GitError::NotARepository(
        dunce::canonicalize(&inner).expect("canonical repo"),
    );
    assert_eq!(harness.state().error, Some(gone.to_string()), "reload");
    drop(harness);

    let mut harness = config.harness(None);
    settle_open(&mut harness);
    assert_home(&harness);
    assert_eq!(harness.state().error, Some(gone.to_string()), "launch");
    assert_eq!(config.json()["last_repository"].as_str(), None, "launch");
    settle_glances(&mut harness);
    harness.step();
    assert_eq!(
        count_text(&harness, "Awaken"),
        0,
        "the card shows the repository around it\n{}",
        visible_text(&harness)
    );
    harness
        .query_all_by_role(Role::Button)
        .find(|node| button_label(node).contains("inner-repo"))
        .expect("the card")
        .click_accesskit();
    settle_open(&mut harness);
    assert_home(&harness);
    assert_eq!(harness.state().error, Some(gone.to_string()), "card");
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
            harness::write_executable(&hook, "#!/bin/sh\necho 'lfs hook failed' >&2\nexit 1\n");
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
        assert_eq!(
            checked(&harness),
            [target],
            "{case}: the graph has to show where HEAD landed, and only that"
        );
        let message = harness.state().error.clone().unwrap_or_default();
        assert!(message.contains(banner), "{case}: error={message}");
        assert_text(&harness, banner);
    }
}

/// Deleting a branch always asks, and says what is lost. The branch stays after
/// Cancel or Escape, and once deleted the window says where it was. One that is
/// checked out elsewhere is not asked about: it cannot be deleted.
#[test]
fn a_branch_is_deleted_only_after_asking() {
    let config = AppSettings::new();
    let repo = GitRepo::init("delete-branch");
    repo.empty_commit("Awaken");
    for branch in ["elsewhere", "merged"] {
        run_git(&repo.root, &["branch", branch]);
    }
    run_git(&repo.root, &["checkout", "-b", "topic"]);
    repo.empty_commit("Seal");
    run_git(&repo.root, &["checkout", "main"]);
    run_git(&repo.root, &["worktree", "add", "../linked", "elsewhere"]);
    let mut harness = config.harness(Some(repo.root.clone()));
    settle_open(&mut harness);
    harness.set_size(eframe::egui::vec2(1280.0, 900.0));
    stop_watching(&mut harness);
    // The branches slide in now that they fit.
    harness.run_steps(4);

    let has = |harness: &Harness<'_, CthulhuApp>, name: &str| {
        let Screen::Repo(opened) = &harness.state().screen else {
            panic!("no repository on screen");
        };
        let mut listed = opened.branches.iter();
        listed.any(|listed| listed.branch.name == name)
    };
    let choose_delete = |harness: &mut Harness<'_, CthulhuApp>, name: &str| {
        harness
            .get_by_role_and_label(Role::CheckBox, name)
            .click_secondary();
        harness.run_steps(2);
        click_labeled(harness, "Delete branch…");
        harness.step();
        settle_sync(harness);
        harness.step();
    };

    for (name, loss, agree) in [
        ("merged", "none is lost", "Delete"),
        ("topic", "1 commit is on no other branch", "Delete anyway"),
    ] {
        let question = format!("Delete {name}?");
        let notice = format!("Deleted {name} (was ");
        for answer in ["Cancel", "Escape", agree] {
            choose_delete(&mut harness, name);
            assert_text(&harness, &question);
            assert_text(&harness, loss);
            assert!(has(&harness, name), "{name}: deleted without asking");
            if answer == "Escape" {
                harness.key_press(eframe::egui::Key::Escape);
            } else {
                click_labeled(&harness, answer);
            }
            harness.step();
            settle_sync(&mut harness);
            harness.step();
            let case = format!("{name}, {answer}");
            assert_eq!(count_text(&harness, &question), 0, "{case}: still asking");
            assert_eq!(has(&harness, name), answer != agree, "{case}");
            let said = count_text(&harness, &notice) > 0;
            assert_eq!(said, answer == agree, "{case}: the notice");
            assert_eq!(harness.state().error, None, "{case}");
        }
    }

    choose_delete(&mut harness, "elsewhere");
    assert_eq!(count_text(&harness, "Delete elsewhere?"), 0);
    assert_text(&harness, "elsewhere is checked out at ");
    assert!(has(&harness, "elsewhere"));
}

/// The sidebar reads the latest commit with the window's own git, and View
/// changes reads the file's patch the same way: nothing here is seeded.
#[test]
fn view_changes_reads_the_patch_with_git() {
    let config = AppSettings::new();
    let repo = GitRepo::init("view-changes");
    let seal = repo.root.join("seal.txt");
    fs::write(&seal, "vault door shuts\n").expect("write the file");
    run_git(&repo.root, &["add", "seal.txt"]);
    run_git(&repo.root, &["commit", "-m", "Seal the vault"]);
    fs::write(&seal, "vault door opens\n").expect("change the file");
    run_git(&repo.root, &["commit", "-am", "Open the vault"]);

    let mut harness = config.harness(Some(repo.root.clone()));
    settle_open(&mut harness);
    // At the smallest window the button sits at the bottom edge of the
    // sidebar, by the bottom bar, and the click does not reach it.
    harness.set_size(eframe::egui::vec2(1280.0, 900.0));
    step_until_text(&mut harness, "View changes");
    click_labeled(&harness, "View changes");
    step_until(&mut harness, "the change", |harness| {
        !painted(harness, "vault door opens").is_empty()
    });
    assert_ne!(painted(&harness, "vault door shuts"), []);
}

/// Steps until `needle` is on screen, while a git child reads in the background.
fn step_until_text(harness: &mut Harness<'_, CthulhuApp>, needle: &str) {
    step_until(harness, needle, |harness| count_text(harness, needle) > 0);
}

/// Steps until `shown`, while a git child reads in the background.
fn step_until(
    harness: &mut Harness<'_, CthulhuApp>,
    what: &str,
    mut shown: impl FnMut(&Harness<'_, CthulhuApp>) -> bool,
) {
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        if shown(harness) {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
    panic!("{what:?} never showed\n{}", visible_text(harness));
}

/// The branches drawn in the graph.
fn checked(harness: &Harness<'_, CthulhuApp>) -> Vec<String> {
    let Screen::Repo(opened) = &harness.state().screen else {
        panic!("no repository on screen");
    };
    let checked = opened.branches.iter().filter(|listed| listed.checked);
    checked.map(|listed| listed.branch.name.clone()).collect()
}

/// As where the system cannot watch the folder: the repository is read again
/// only for the reason the test is about.
fn stop_watching(harness: &mut Harness<'_, CthulhuApp>) {
    let Screen::Repo(opened) = &mut harness.state_mut().screen else {
        panic!("no repository on screen");
    };
    opened.watched = super::watch::Watched::default();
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

mod commit;
mod leave;
mod shortcuts;
mod watch;
mod workers;
