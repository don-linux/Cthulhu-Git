//! The window's state without its screens: what a save, a sync, a history
//! load and the folder dialog leave in it and on the banner. The workers'
//! answers are planted, and the repositories do not exist.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use cthulhu_git::git::{Branch, GitError, Head, HistoryGraph, Moved, Person, RepoInfo, Upstream};
use cthulhu_git::github::{HttpError, HttpResponse, Transport};
use cthulhu_git::settings::Settings;
use eframe::egui;
use tempfile::TempDir;

use super::avatars::AvatarService;
use super::github_auth::GitHubAuth;
use super::github_auth::tests::{keychain_that_answers, offline};
use super::home::Glance;
use super::task::Task;
use super::test_support::{Offline, commit, describe_action, listed_branch, opened};
use super::watch::Watched;
use super::{
    Command, CthulhuApp, FolderPicker, GraphLoad, JobError, OpenedRepo, Opening, Refreshed, Screen,
    SyncCommand, SyncJob, SyncKind, SyncOutcome, apply_refresh, loaded_settings, selected_tips,
};

fn app_for_save(
    settings: Settings,
    settings_path: Option<PathBuf>,
    settings_unread: Option<String>,
) -> CthulhuApp {
    CthulhuApp::idle(
        settings,
        settings_path,
        settings_unread,
        super::fonts::FontService::default(),
        AvatarService::disabled(),
        offline(),
    )
}

/// An app saving to `settings.json` in a new folder, first written as `initial`.
fn app_saving(initial: Settings) -> (TempDir, PathBuf, CthulhuApp) {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("settings.json");
    initial.save_to(&path).expect("seed");
    let app = app_for_save(initial, Some(path.clone()), None);
    (dir, path, app)
}

/// Makes `path` fail `Settings::load_from` and restores it on drop.
///
/// Mode bits are restored only on Unix. Other platforms leave the field
/// unread: the load is pointed at a directory instead of a chmod'd file.
struct Unreadable<'a> {
    #[cfg_attr(not(unix), expect(dead_code, reason = "mode restore is Unix-only"))]
    path: &'a Path,
}

impl<'a> Unreadable<'a> {
    fn block(path: &'a Path) -> Self {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = fs::metadata(path).expect("metadata").permissions();
            permissions.set_mode(0o0);
            fs::set_permissions(path, permissions).expect("chmod");
        }
        Self { path }
    }
}

impl Drop for Unreadable<'_> {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = fs::metadata(self.path).expect("metadata").permissions();
            permissions.set_mode(0o644);
            fs::set_permissions(self.path, permissions).expect("restore mode");
        }
    }
}

#[test]
fn failed_load_never_overwrites_settings_file() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("settings.json");
    let original = b"{\n  \"github_token_in_keyring\": true,\n  \"theme\": \"abyss\"\n}\n";
    fs::write(&path, original).expect("write");

    let load_path = blocked_load_path(&path, dir.path());
    let guard = Unreadable::block(&path);
    let loaded = Settings::load_from(&load_path);
    let (settings, unread) = loaded_settings(Some(loaded));
    assert!(unread.is_some());

    let mut app = app_for_save(settings, Some(path.clone()), unread);
    app.update_settings(|settings| settings.theme = Some("ink".to_owned()));
    drop(guard);

    assert_eq!(fs::read(&path).expect("read"), original);
    assert_eq!(app.error, None, "a save was tried");
    assert_eq!(
        app.settings.theme.as_deref(),
        Some("ink"),
        "the change must still apply to this session"
    );

    // A file that fails later is named once, however many saves fail,
    // below what the banner already said.
    let folder = dir.path().join("folder");
    fs::create_dir(&folder).expect("dir");
    let earlier = "The last folder was not a repository.";
    for case @ (_, before) in [
        ("an empty banner", None),
        ("an earlier error", Some(earlier)),
    ] {
        let mut app = app_for_save(Settings::default(), Some(folder.clone()), None);
        app.error = before.map(str::to_owned);
        for _ in 0..2 {
            app.update_settings(|settings| settings.theme = Some("ink".to_owned()));
        }
        let error = app.error.unwrap_or_default();
        let lines: Vec<&str> = error.lines().collect();
        assert_eq!(
            lines.len(),
            1 + usize::from(before.is_some()),
            "{case:?}: {error}"
        );
        assert!(
            lines[lines.len() - 1].contains("folder"),
            "{case:?}: {error}"
        );
        if let Some(before) = before {
            assert_eq!(lines[0], before, "{case:?}");
        }
    }
}

/// A change that could not be saved is not undone by the next one that is,
/// and the banner stops saying it was not saved.
#[test]
fn a_change_that_was_not_saved_goes_in_with_the_next_save() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let path = dir.path().join("settings.json");
    let earlier = "The last folder was not a repository.";
    let mut app = app_for_save(Settings::default(), Some(path.clone()), None);
    app.error = Some(earlier.to_owned());
    // A folder in its place: the file can be neither read nor written.
    fs::create_dir(&path).expect("folder in place of the file");
    app.update_settings(|settings| settings.author_avatars = false);
    app.update_settings(|settings| settings.terminal_hidden = false);
    assert!(!app.settings.author_avatars, "the change was not applied");
    assert_ne!(
        app.error.as_deref(),
        Some(earlier),
        "the failure is not shown"
    );

    fs::remove_dir(&path).expect("remove the folder");
    app.update_settings(|settings| settings.theme = Some("ink".to_owned()));
    for (place, settings) in [
        ("file", &Settings::load_from(&path).expect("reload")),
        ("window", &app.settings),
    ] {
        assert!(
            !settings.author_avatars,
            "{place}: the first change was undone"
        );
        assert!(
            !settings.terminal_hidden,
            "{place}: the second change was undone"
        );
        assert_eq!(settings.theme.as_deref(), Some("ink"), "{place}");
    }
    assert_eq!(app.error.as_deref(), Some(earlier));

    // Written once: another window's later choice is not taken back.
    let mut other = Settings::load_from(&path).expect("other window");
    other.author_avatars = true;
    other.save_to(&path).expect("other saves");
    app.update_settings(|settings| settings.theme = None);
    assert!(
        app.settings.author_avatars,
        "an old change was applied again"
    );
}

/// Reports every URL asked for, and refuses it.
struct Asked(Mutex<mpsc::Sender<String>>);

impl Transport for Asked {
    fn get_once(&self, url: &str, _: &[(&str, String)]) -> Result<HttpResponse, HttpError> {
        let _ = self.0.lock().unwrap().send(url.to_owned());
        Err(HttpError::NotAllowed)
    }
}

/// The settings say at launch whether pictures are downloaded, and only a
/// user who saved a token has the keychain read, which can ask for a password.
/// Settings that cannot be read may have turned pictures off.
#[test]
fn a_launch_reaches_only_what_the_settings_allow() {
    // (the settings file, or a folder in its place; avatars on; a token was
    // saved)
    const CASES: [(Option<&str>, bool, bool); 6] = [
        (Some(r#"{"author_avatars": true}"#), true, false),
        (
            Some(r#"{"author_avatars": false, "github_token_in_keyring": true}"#),
            false,
            true,
        ),
        (Some("{}"), true, false),
        (
            Some(r#"{"author_avatars": false, "theme": 5}"#),
            false,
            false,
        ),
        (Some("{"), false, false),
        (None, false, false),
    ];
    let ada = Person::new("Ada", "ada@miskatonic.test");
    for case @ (file, author_avatars, saved_token) in CASES {
        let dir = TempDir::new().expect("temp dir");
        let path = dir.path().join("settings.json");
        match file {
            Some(json) => fs::write(&path, json).expect("seed"),
            None => fs::create_dir(&path).expect("folder in place of the file"),
        }
        let (sender, asked) = mpsc::channel();
        let transport = Arc::new(Asked(Mutex::new(sender)));
        let keychain = keychain_that_answers(Ok(Some("ghp_abcdefghijklmnopqrstuvwxyz")), Ok(()));
        let ctx = egui::Context::default();
        let mut app = CthulhuApp::new(
            &ctx,
            None,
            Some(path),
            AvatarService::with_transport(transport, None, !author_avatars),
            GitHubAuth::new(Arc::new(Offline), |_| None, keychain),
            None,
        );

        assert_eq!(app.github.busy(), saved_token, "{case:?}: the keychain");
        assert_eq!(
            app.settings.author_avatars, author_avatars,
            "{case:?}: the switch in Settings"
        );
        app.avatars.texture(&ctx, &ada, None, None);
        let wait = Duration::from_millis(if author_avatars { 10_000 } else { 500 });
        assert_eq!(
            asked.recv_timeout(wait).is_ok(),
            author_avatars,
            "{case:?}: a picture asked for"
        );
    }
}

#[test]
fn a_save_keeps_what_another_window_wrote() {
    let (dir, path, mut app) = app_saving(Settings {
        author_avatars: true,
        ..Settings::default()
    });
    let (sender, asked) = mpsc::channel();
    app.avatars = AvatarService::with_transport(Arc::new(Asked(Mutex::new(sender))), None, true);

    let mut other = Settings::load_from(&path).expect("other reads");
    other.author_avatars = false;
    other.remember_repository(dir.path());
    other.save_to(&path).expect("other saves");

    app.update_settings(|settings| settings.set_ui_font(Some("inter".to_owned())));
    let saved = Settings::load_from(&path).expect("reload");
    assert_eq!(saved.ui_font.as_deref(), Some("inter"));
    assert!(!saved.author_avatars);
    assert_eq!(saved.last_repository.as_deref(), Some(dir.path()));
    assert!(!app.settings.author_avatars);
    let ada = Person::new("Ada", "ada@miskatonic.test");
    app.avatars
        .texture(&egui::Context::default(), &ada, None, None);
    assert_eq!(
        asked.recv_timeout(Duration::from_millis(500)).ok(),
        None,
        "avatars are still fetched after the other window turned them off"
    );
}

/// The flag is what sends the next launch to the keychain: a removed
/// token clears it in the file, and a saved one sets it. The keychain
/// answers on a worker; the app's own frames collect the answer.
#[test]
fn the_keychain_flag_follows_the_token_into_the_settings_file() {
    let ctx = egui::Context::default();
    // (case, the flag in this window, in the file, in the file afterwards). A
    // load that finds no token clears the flag, as a remove does.
    for (case, here, in_file, after) in [
        ("removed", true, true, false),
        ("saved", false, false, true),
        ("saved after another window removed it", true, false, true),
        ("loaded from an empty keychain", true, true, false),
    ] {
        let with_flag = |stored| Settings {
            github_token_in_keyring: stored,
            ..Settings::default()
        };
        let (_dir, path, mut app) = app_saving(with_flag(here));
        with_flag(in_file).save_to(&path).expect("the file's flag");
        match case {
            "saved" | "saved after another window removed it" => {
                app.github.draft = "ghp_abcdefghijklmnopqrstuvwxyz".to_owned();
                app.github.save_draft(&ctx, true);
            }
            "removed" => app.github.remove(&ctx),
            _ => app.github.load(&ctx),
        }
        for _ in 0..500 {
            if !app.github.busy() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            app.poll_github(&ctx);
        }
        let saved = Settings::load_from(&path).expect("reload");
        let notice = app.github.notice();
        assert_eq!(saved.github_token_in_keyring, after, "{case:?}: {notice:?}");
        let text = std::fs::read_to_string(&path).expect("read the settings file");
        assert!(
            !text.contains("ghp_abcdefghijklmnopqrstuvwxyz"),
            "{case:?}: the token reached settings.json"
        );
    }
}

/// Settings asks `git --version` once. Neither an answer nor a question
/// still on its way is asked again. A failure waits for Settings to open
/// again (`Action::OpenSettings`).
#[test]
fn settings_asks_git_for_its_version_once() {
    let ctx = egui::Context::default();
    // (case, answer in, question on its way, asks git)
    for (case, answer, waiting, asks) in [
        ("first visit", None, false, true),
        (
            "answered",
            Some(Ok("git version 2.43.0".to_owned())),
            false,
            false,
        ),
        (
            "failed",
            Some(Err(JobError::Stopped("no git"))),
            false,
            false,
        ),
        ("asking", None, true, false),
    ] {
        let mut app = app_for_save(Settings::default(), None, None);
        app.git_version = answer;
        let (sender, receiver) = mpsc::channel();
        if waiting {
            app.git_probe = Some(Task::from_receiver(receiver));
        }
        app.ensure_git_version(&ctx);
        // A new question drops the receiver of the one on its way.
        let asked =
            app.git_probe.is_some() && (!waiting || sender.send(Ok(String::new())).is_err());
        assert_eq!(asked, asks, "{case:?}");
    }
}

/// Home reads its cards when it appears, and again when a repository or
/// Settings gives way to it: git may have been fixed there. Until a card is
/// read again it says what it last said, and one that left the list is dropped.
#[test]
fn home_reads_its_cards_each_time_it_shows() {
    let ctx = egui::Context::default();
    let (kept, left) = (PathBuf::from("/repos/kept"), PathBuf::from("/repos/left"));
    let settings = Settings {
        recent_repositories: vec![kept.clone()],
        ..Settings::default()
    };
    let mut app = app_for_save(settings, None, None);
    for path in [&kept, &left] {
        app.glances.insert(path.clone(), Glance::Unreadable);
    }
    // (frame, Settings covers Home, the cards are read)
    let frames = [
        ("Home appears", false, true),
        ("the next one", false, false),
        ("Settings opens", true, false),
        ("Settings closes", false, true),
    ];
    for case @ (_, covered, read) in frames {
        app.settings_open = covered;
        app.glance_scan = None;
        app.sync_glances(&ctx);
        assert_eq!(app.glance_scan.is_some(), read, "{case:?}");
        let said: Vec<&PathBuf> = app.glances.keys().collect();
        assert_eq!(said, [&kept], "{case:?}: the cards with facts");
    }
}

/// The folder dialog starts beside the most recent repository. A click
/// while a dialog is open or a repository is opening opens nothing and
/// leaves the error on screen.
#[test]
fn browse_opens_one_dialog_beside_the_last_repository() {
    /// `None`: no dialog. `Some(start)`: a dialog that starts in `start`.
    type Dialog<'a> = Option<Option<&'a Path>>;
    let ctx = egui::Context::default();
    let recent = [PathBuf::from("/a/b/repo"), PathBuf::from("/c/d/other")];
    // (case, recent repositories, dialog open, repository opening, the dialog)
    let rows: [(&str, &[PathBuf], bool, bool, Dialog<'_>); 4] = [
        ("idle", &recent, false, false, Some(Some(Path::new("/a/b")))),
        ("no recent repository", &[], false, false, Some(None)),
        ("a dialog is open", &recent, true, false, None),
        ("a repository is opening", &recent, false, true, None),
    ];
    for (case, recent, dialog, opening, start) in rows {
        let settings = Settings {
            recent_repositories: recent.to_vec(),
            ..Settings::default()
        };
        let mut app = app_for_save(settings, None, None);
        app.error = Some("The last folder was not a repository.".to_owned());
        if dialog {
            app.picker = Some(FolderPicker::wait(&ctx, std::future::ready(None)));
        }
        if opening {
            app.opening = Some(Opening {
                path: recent[0].clone(),
                task: Task::from_receiver(mpsc::channel().1),
            });
        }
        let mut asked = None;
        app.browse(|from| {
            asked = Some(from.map(Path::to_path_buf));
            FolderPicker::wait(&ctx, std::future::ready(None))
        });
        assert_eq!(
            asked,
            start.map(|from| from.map(Path::to_path_buf)),
            "{case:?}: dialog opened, and where"
        );
        assert_eq!(app.error.is_none(), start.is_some(), "{case:?}: the error");
        assert_eq!(app.picker.is_some(), start.is_some() || dialog, "{case:?}");
    }
}

#[test]
fn a_failed_load_says_why_settings_will_not_be_saved() {
    let dir = TempDir::new().expect("temp dir");
    let missing = dir.path().join("missing.json");
    let (settings, unread) = loaded_settings(Some(Settings::load_from(&missing)));
    assert_eq!(settings, Settings::default());
    assert!(unread.is_none());

    let blocked = dir.path().join("not-a-file");
    fs::create_dir(&blocked).expect("dir");
    let (settings, unread) = loaded_settings(Some(Settings::load_from(&blocked)));
    let offline = Settings {
        author_avatars: false,
        ..Settings::default()
    };
    assert_eq!(settings, offline);
    let unread = unread.expect("the reason");
    assert!(unread.contains("Could not read settings from"), "{unread}");

    let (_, unread) = loaded_settings(None);
    let unread = unread.expect("the reason");
    assert!(unread.contains("settings will not be saved"), "{unread}");
}

/// The folder picked in the dialog opens; a cancelled dialog opens nothing.
#[test]
fn the_folder_picked_in_the_dialog_opens() {
    let ctx = egui::Context::default();
    let picked = PathBuf::from("/nonexistent/picked-in-the-dialog");
    for (case, answer) in [("picked", Some(picked)), ("cancelled", None)] {
        let mut app = app_for_save(Settings::default(), None, None);
        let handle = answer.clone().map(rfd::FileHandle::from);
        app.picker = Some(FolderPicker::wait(&ctx, std::future::ready(handle)));
        for _ in 0..200 {
            app.poll_picker(&ctx);
            if app.picker.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(app.picker.is_none(), "{case:?}: the answer was never taken");
        assert_eq!(
            app.opening.as_ref().map(|opening| opening.path.clone()),
            answer,
            "{case:?}"
        );
    }
}

fn refreshed(name: &str, branches: &[(&str, bool)]) -> Refreshed {
    Refreshed {
        info: RepoInfo {
            root: PathBuf::from("/repos").join(name),
            name: name.to_owned(),
            head: Head::Branch(branches[0].0.to_owned()),
        },
        branches: branches
            .iter()
            .map(|&(name, current)| Branch {
                name: name.to_owned(),
                oid: Some("0123456789abcdef0123456789abcdef01234567".to_owned()),
                committer_time: Some(1_700_000_000),
                upstream: Upstream::None,
                current,
            })
            .collect(),
        latest: None,
        detached_oid: None,
        github: Vec::new(),
    }
}

/// A shortcut does what its button does, and waits where that one is disabled
/// or is not on screen.
#[test]
fn a_shortcut_waits_where_its_button_does() {
    const COMMANDS: [Command; 6] = [
        Command::ToggleBranches,
        Command::ToggleDetail,
        Command::ToggleTerminal,
        Command::OpenSettings,
        Command::Home,
        Command::Browse,
    ];
    let toggles = [
        "ToggleBranchesSidebar",
        "ToggleDetailSidebar",
        "ToggleTerminal",
    ];
    let none = ["-"; 3];
    // (a repository is on screen, Settings covers it, a fetch runs, what each
    // of COMMANDS does)
    let cases = [
        (false, false, false, none, ["OpenSettings", "-", "Browse"]),
        (false, true, false, none, ["-", "Home", "Browse"]),
        (
            true,
            false,
            false,
            toggles,
            ["OpenSettings", "Home", "Browse"],
        ),
        (true, true, false, none, ["-", "Home", "Browse"]),
        (true, false, true, toggles, ["OpenSettings", "-", "-"]),
        (true, true, true, none, none),
    ];
    for case @ (on_repo, in_settings, fetching, sidebars, screens) in cases {
        let mut app = app_for_save(Settings::default(), None, None);
        if on_repo {
            app.screen = Screen::Repo(Box::new(opened("waits", &[commit("one")], false)));
        }
        app.settings_open = in_settings;
        // The job runs for as long as its sender lives.
        let _fetch = fetching.then(|| run_job(&mut app, Some(SyncKind::Fetch)));
        let done = COMMANDS.map(|command| {
            app.shortcut_action(command)
                .map_or_else(|| "-".to_owned(), |action| describe_action(&action))
        });
        assert_eq!(done.as_slice(), [sidebars, screens].concat(), "{case:?}");
        // Where the terminal goes is not a setting: the repository changes.
        let asked = app.shortcut_action(Command::ToggleFullTerminal);
        assert!(asked.is_none(), "{case:?}: the full terminal");
        let full = matches!(&app.screen, Screen::Repo(repo) if repo.full_terminal);
        assert_eq!(full, on_repo && !in_settings, "{case:?}: the full terminal");
    }
}

/// A sync job of `kind` running for the repository on screen; the
/// sender answers for it.
fn run_job(app: &mut CthulhuApp, kind: Option<SyncKind>) -> mpsc::Sender<SyncOutcome> {
    let (sender, receiver) = mpsc::channel();
    app.sync_job = Some(SyncJob {
        view_id: repo_on_screen(app).view_id,
        kind,
        task: Task::from_receiver(receiver),
        reread: false,
        cancel: cthulhu_git::git::Cancel::default(),
    });
    sender
}

/// A history load of the branches checked on screen; the sender answers
/// for it.
fn load_history(app: &mut CthulhuApp) -> mpsc::Sender<Result<HistoryGraph, GitError>> {
    let (sender, receiver) = mpsc::channel();
    app.graph_load = Some(GraphLoad {
        selection: selected_tips(&repo_on_screen(app).branches, None),
        task: Task::from_receiver(receiver),
    });
    sender
}

fn repo_on_screen(app: &CthulhuApp) -> &OpenedRepo {
    match &app.screen {
        Screen::Repo(repo) => repo,
        Screen::Home => panic!("no repository on screen"),
    }
}

/// Takes the place of the worker that counts, and returns the tips it was
/// started for with the sender that answers for it.
fn counting_worker(app: &mut CthulhuApp) -> Option<(Vec<String>, mpsc::Sender<CountAnswer>)> {
    let ctx = egui::Context::default();
    app.sync_counts(&ctx);
    let Screen::Repo(repo) = &mut app.screen else {
        panic!("no repository on screen");
    };
    let counting = repo.counting.as_mut()?;
    let (sender, receiver) = mpsc::channel();
    counting.task = Task::from_receiver(receiver);
    let tips = counting.tips.clone();
    // While it runs, no other starts.
    app.sync_counts(&ctx);
    let running = repo_on_screen(app).counting.as_ref();
    assert_eq!(running.map(|counting| &counting.tips), Some(&tips));
    Some((tips, sender))
}

type CountAnswer = (String, Option<u64>);

/// The current branch and the checked ones are counted, each tip once, and
/// by one worker at a time. A count that failed is asked for again after a
/// read that worked.
#[test]
fn only_the_current_and_the_checked_branches_are_counted() {
    /// The tip being counted, whose count this answers with `answer`.
    fn count(app: &mut CthulhuApp, answer: Option<u64>) -> Option<String> {
        let (tips, sender) = counting_worker(app)?;
        let [tip] = <[String; 1]>::try_from(tips).expect("one tip");
        sender.send((tip.clone(), answer)).expect("send");
        Some(tip)
    }
    let check = |app: &mut CthulhuApp, name: &str, on: bool| {
        let Screen::Repo(repo) = &mut app.screen else {
            panic!("no repository on screen");
        };
        let listed = repo.branches.iter_mut();
        let mut named = listed.filter(|listed| listed.branch.name == name);
        named.next().expect("a listed branch").checked = on;
    };
    let read = |tips: [&str; 3]| {
        let branches = [("main", true), ("feature", false), ("topic", false)];
        let mut read = refreshed("lanterns", &branches);
        for (branch, tip) in read.branches.iter_mut().zip(tips) {
            branch.oid = Some(tip.repeat(40));
        }
        read
    };
    let reread = |app: &mut CthulhuApp, tips| {
        let sender = run_job(app, None);
        let outcome = SyncOutcome {
            command: Ok(None),
            refreshed: Some(Ok(read(tips))),
        };
        sender.send(outcome).expect("send");
        app.poll_sync(&egui::Context::default());
    };
    let tip = |digit: &str| Some(digit.repeat(40));

    let mut app = app_for_save(Settings::default(), None, None);
    let path = Path::new("/repos/lanterns");
    app.finish_open(path, Ok((read(["a", "b", "c"]), Watched::default())));
    check(&mut app, "main", false);
    assert_eq!(count(&mut app, Some(12)), tip("a"), "the current branch");
    assert_eq!(count(&mut app, None), None, "no branch is checked");
    check(&mut app, "feature", true);
    assert_eq!(count(&mut app, None), tip("b"), "a checked branch");
    assert_eq!(count(&mut app, None), None, "a failure is not asked again");
    let counts = &repo_on_screen(&app).counts;
    assert_eq!(counts.get(&"a".repeat(40)), Some(&Some(12)));

    reread(&mut app, ["a", "b", "d"]);
    assert_eq!(count(&mut app, Some(3)), tip("b"), "after a read");
    reread(&mut app, ["e", "b", "d"]);
    assert_eq!(count(&mut app, Some(13)), tip("e"), "a new commit");
    assert_eq!(count(&mut app, None), None, "topic is not checked");
}

/// An app on a repository of `branches` branches on commits of their own,
/// all checked. The first is the current one, and `main` is the last.
fn app_with_every_branch_checked(branches: usize) -> CthulhuApp {
    let names: Vec<String> = (0..branches)
        .map(|n| match n {
            0 => "current".to_owned(),
            n if n + 1 == branches => "main".to_owned(),
            n => format!("b{n:03}"),
        })
        .collect();
    let listed: Vec<(&str, bool)> = names
        .iter()
        .enumerate()
        .map(|(n, name)| (name.as_str(), n == 0))
        .collect();
    let mut read = refreshed("lanterns", &listed);
    for (n, branch) in read.branches.iter_mut().enumerate() {
        branch.oid = Some(format!("{n:040x}"));
    }
    let mut app = app_for_save(Settings::default(), None, None);
    app.finish_open(Path::new("/repos/lanterns"), Ok((read, Watched::default())));
    check_every_branch(&mut app, true);
    app
}

fn check_every_branch(app: &mut CthulhuApp, on: bool) {
    let Screen::Repo(repo) = &mut app.screen else {
        panic!("no repository on screen");
    };
    for listed in &mut repo.branches {
        listed.checked = on;
    }
}

/// One worker counts every missing tip, and one frame takes all it counted.
/// Past the tips the graph follows, only the current branch is counted.
#[test]
fn the_tips_the_graph_follows_are_counted_together() {
    use cthulhu_git::git::MAX_TIPS;
    // (case, branches, the current one is checked, HEAD is detached on a
    // commit of its own, tips counted)
    const CASES: [(&str, usize, bool, bool, usize); 5] = [
        ("a few", 5, true, false, 5),
        ("a few, the current one unchecked", 5, false, false, 5),
        ("many", MAX_TIPS + 50, true, false, MAX_TIPS),
        (
            "many, the current one unchecked",
            MAX_TIPS + 50,
            false,
            false,
            MAX_TIPS + 1,
        ),
        ("many, detached", MAX_TIPS + 50, true, true, MAX_TIPS - 1),
    ];
    for case @ (_, branches, current_checked, detached, expected) in CASES {
        let mut app = app_with_every_branch_checked(branches);
        let Screen::Repo(repo) = &mut app.screen else {
            panic!("no repository on screen");
        };
        repo.branches[0].checked = current_checked;
        if detached {
            repo.branches[0].branch.current = false;
            repo.detached_oid = Some("f".repeat(40));
        }
        let (tips, sender) = counting_worker(&mut app).expect("a worker");
        assert_eq!(tips.len(), expected, "{case:?}");
        assert!(tips.contains(&format!("{:040x}", 0)), "{case:?}: the first");
        assert!(
            tips.contains(&format!("{:040x}", branches - 1)),
            "{case:?}: main"
        );
        for tip in tips {
            sender.send((tip, Some(3))).expect("send");
        }
        drop(sender);
        app.sync_counts(&egui::Context::default());
        let repo = repo_on_screen(&app);
        assert_eq!(repo.counts.len(), expected, "{case:?}");
        assert!(repo.counting.is_none(), "{case:?}: nothing is left");
    }
}

/// A worker that ends early fails the tips it left. One whose tips were
/// unchecked is told to stop, and what it left is counted when wanted again.
#[test]
fn tips_left_uncounted_fail_unless_they_were_unchecked() {
    use std::sync::atomic::Ordering;
    // (case, the branches are unchecked meanwhile, a tip left counts as failed)
    const CASES: [(&str, bool, bool); 2] =
        [("the worker died", false, true), ("unchecked", true, false)];
    let ctx = egui::Context::default();
    for case @ (_, unchecked, failed) in CASES {
        let mut app = app_with_every_branch_checked(3);
        let (tips, sender) = counting_worker(&mut app).expect("a worker");
        sender.send((tips[0].clone(), Some(3))).expect("send");
        if unchecked {
            check_every_branch(&mut app, false);
        }
        app.sync_counts(&ctx);
        let counting = repo_on_screen(&app).counting.as_ref().expect("it runs on");
        assert_eq!(
            counting.unwanted.load(Ordering::Relaxed),
            unchecked,
            "{case:?}"
        );
        drop(sender);
        app.sync_counts(&ctx);
        let repo = repo_on_screen(&app);
        assert_eq!(repo.counts.get(&tips[0]), Some(&Some(3)), "{case:?}");
        assert_eq!(
            repo.counts.get(&tips[1]),
            failed.then_some(&None),
            "{case:?}"
        );
        assert!(repo.counting.is_none(), "{case:?}");

        check_every_branch(&mut app, true);
        let again = counting_worker(&mut app).map(|(tips, _)| tips);
        assert_eq!(again, unchecked.then(|| tips[1..].to_vec()), "{case:?}");
    }
}

/// A reload still running when another repository opens answers for the
/// one it read, so the one on screen keeps its own branches.
#[test]
fn a_sync_result_lands_only_on_the_repository_that_ran_it() {
    // (case, a second repository opens before the reload answers)
    for case @ (_, another_opens) in [("same repository", false), ("another opened", true)] {
        let mut app = app_for_save(Settings::default(), None, None);
        app.finish_open(
            Path::new("/repos/first"),
            Ok((refreshed("first", &[("main", true)]), Watched::default())),
        );
        let sender = run_job(&mut app, None);
        if another_opens {
            let second = refreshed("second", &[("trunk", true)]);
            app.finish_open(Path::new("/repos/second"), Ok((second, Watched::default())));
        }
        let reread = refreshed("first", &[("main", true), ("feature", false)]);
        sender
            .send(SyncOutcome {
                command: Ok(None),
                refreshed: Some(Ok(reread)),
            })
            .expect("send");
        app.poll_sync(&egui::Context::default());
        let repo = repo_on_screen(&app);
        let names: Vec<&str> = repo
            .branches
            .iter()
            .map(|listed| listed.branch.name.as_str())
            .collect();
        let expected: &[&str] = if another_opens {
            &["trunk"]
        } else {
            &["main", "feature"]
        };
        assert_eq!(names, expected, "{case:?}");
    }
}

/// Every job reads the repository again and keeps the checkboxes the user
/// set. A read that fails says why beside what the banner and the command
/// said, until one works.
#[test]
fn a_failed_read_says_why_until_one_works() {
    const EARLIER: &str = "an earlier failure";
    const WARNING: &str = "Warning: you are leaving 1 commit behind";
    const STOPPED: &str = "The Git command stopped unexpectedly.";
    let branches = [("main", true), ("feature", false)];
    let reads = || Some(Ok(refreshed("reread", &branches)));
    let root = || PathBuf::from("/repos/reread");
    let gone = || Some(Err(GitError::NotADirectory(root())));
    let other = || Some(Err(GitError::NotARepository(root())));
    let gone_says = GitError::NotADirectory(root()).to_string();
    let other_says = GitError::NotARepository(root()).to_string();
    let (fetch, switch) = (Some(SyncKind::Fetch), Some(SyncKind::Checkout));
    // (step, the job's kind, what git said, the read after it, banner)
    let steps = [
        ("a reload", None, Ok(None), reads(), vec![EARLIER]),
        (
            "a reload fails",
            None,
            Ok(None),
            gone(),
            vec![EARLIER, &gone_says],
        ),
        (
            "and fails for another reason",
            None,
            Ok(None),
            other(),
            vec![EARLIER, &other_says],
        ),
        (
            "its worker stops",
            None,
            Err(JobError::Stopped(STOPPED)),
            None,
            vec![EARLIER, STOPPED],
        ),
        ("a reload works", None, Ok(None), reads(), vec![EARLIER]),
        (
            "the read after a fetch fails",
            fetch,
            Ok(None),
            gone(),
            vec![EARLIER, &gone_says],
        ),
        (
            "and the one after a switch that warned",
            switch,
            Ok(Some(WARNING.to_owned())),
            other(),
            vec![EARLIER, WARNING, &other_says],
        ),
        (
            "a fetch whose worker stops before it reads",
            fetch,
            Err(JobError::Stopped(STOPPED)),
            None,
            vec![EARLIER, WARNING, STOPPED, &other_says],
        ),
        (
            "a reload works again",
            None,
            Ok(None),
            reads(),
            vec![EARLIER, WARNING, STOPPED],
        ),
    ];
    let mut app = app_for_save(Settings::default(), None, None);
    let opened = refreshed("reread", &branches);
    app.finish_open(&root(), Ok((opened, Watched::default())));
    app.error = Some(EARLIER.to_owned());
    for (step, kind, command, refreshed, banner) in steps {
        let sender = run_job(&mut app, kind);
        sender
            .send(SyncOutcome { command, refreshed })
            .expect("send");
        app.poll_sync(&egui::Context::default());
        assert_eq!(app.error, Some(banner.join("\n")), "{step}");
        let checked: Vec<(&str, bool)> = repo_on_screen(&app)
            .branches
            .iter()
            .map(|listed| (listed.branch.name.as_str(), listed.checked))
            .collect();
        assert_eq!(checked, branches, "{step}");
    }
}

/// A switch, made here or in another program, leaves only the branch it landed
/// on in the graph, even one that was checked before. Everything else keeps
/// what the user checked.
#[test]
fn a_switch_leaves_only_its_branch_in_the_graph() {
    const NAMES: [&str; 4] = ["main", "one", "two", "three"];
    let on = |name: &str| Head::Branch(name.to_owned());
    let unborn = || Head::Unborn("bare".to_owned());
    let detached = || Head::Detached {
        short_oid: "0123456789ab".to_owned(),
    };
    let read = |head: &Head| {
        let mut names = NAMES.to_vec();
        if head.branch() == Some("bare") {
            names.push("bare");
        }
        let branches: Vec<_> = names
            .into_iter()
            .map(|name| (name, head.branch() == Some(name)))
            .collect();
        let mut read = refreshed("switched", &branches);
        read.info.head = head.clone();
        read
    };
    // (step, checked by the user before it, where HEAD is after it, what is
    // checked then)
    let steps: [(&str, &[&str], Head, &[&str]); 10] = [
        (
            "a commit",
            &["one", "two"],
            on("main"),
            &["main", "one", "two"],
        ),
        ("a switch", &[], on("one"), &["one"]),
        (
            "a rebase",
            &["main", "three"],
            detached(),
            &["main", "one", "three"],
        ),
        ("its end", &[], on("one"), &["main", "one", "three"]),
        (
            "a commit checked out",
            &[],
            detached(),
            &["main", "one", "three"],
        ),
        ("a branch after it", &[], on("two"), &["two"]),
        ("back to one", &["one"], on("one"), &["one"]),
        ("an empty branch", &["two"], unborn(), &["bare"]),
        ("its first commit", &["main"], on("bare"), &["main", "bare"]),
        ("back to main", &[], on("main"), &["main"]),
    ];
    for kind in [None, Some(SyncKind::Checkout)] {
        let mut app = app_for_save(Settings::default(), None, None);
        let opened = (read(&on("main")), Watched::default());
        app.finish_open(Path::new("/repos/switched"), Ok(opened));
        for (step, by_hand, head, expected) in &steps {
            let Screen::Repo(repo) = &mut app.screen else {
                panic!("no repository on screen");
            };
            for listed in &mut repo.branches {
                listed.checked |= by_hand.contains(&listed.branch.name.as_str());
            }
            let sender = run_job(&mut app, kind);
            sender
                .send(SyncOutcome {
                    command: Ok(None),
                    refreshed: Some(Ok(read(head))),
                })
                .expect("send");
            app.poll_sync(&egui::Context::default());
            let checked: Vec<&str> = repo_on_screen(&app)
                .branches
                .iter()
                .filter(|listed| listed.checked)
                .map(|listed| listed.branch.name.as_str())
                .collect();
            assert_eq!(checked, *expected, "{step}, a command: {}", kind.is_some());
        }
    }
}

/// Starting a command, opening a folder or going Home clears the banner,
/// but not what is still true.
#[test]
fn the_banner_keeps_what_is_still_true() {
    type Step = fn(&mut CthulhuApp, &egui::Context);
    const UNSAVED: &str = "Could not save the settings.";
    let ctx = egui::Context::default();
    let mut app = app_for_save(Settings::default(), None, None);
    let opened = refreshed("kept", &[("main", true)]);
    app.finish_open(Path::new("/repos/kept"), Ok((opened, Watched::default())));
    app.unsaved
        .push((Box::new(|_: &mut Settings| {}), UNSAVED.to_owned()));
    let Screen::Repo(repo) = &mut app.screen else {
        panic!("no repository on screen");
    };
    repo.read_failure = Some("unread".to_owned());
    repo.history_failure = Some("no history".to_owned());
    let repository = [UNSAVED, "unread", "no history"].join("\n");
    let missing = GitError::NotADirectory(PathBuf::from("/repos/missing"));
    // Opening a card clears the banner first; then the open fails.
    // (step, banner after it)
    let steps: [(&str, Step, String); 5] = [
        (
            "a command",
            |app, ctx| app.start_sync(ctx, SyncCommand::Checkout("main".to_owned())),
            repository.clone(),
        ),
        (
            "the folder dialog",
            |app, ctx| app.browse(|_| FolderPicker::wait(ctx, std::future::pending())),
            repository.clone(),
        ),
        (
            "an open that fails",
            |app, _| {
                app.clear_error();
                let path = PathBuf::from("/repos/missing");
                app.finish_open(&path, Err(GitError::NotADirectory(path.clone())));
            },
            format!("{repository}\n{missing}"),
        ),
        (
            "an open whose worker died",
            |app, ctx| {
                app.clear_error();
                app.opening = Some(Opening {
                    path: PathBuf::from("/repos/died"),
                    task: Task::from_receiver(mpsc::channel().1),
                });
                app.poll_opening(ctx, Duration::ZERO);
            },
            format!("{repository}\nOpening stopped unexpectedly. Try again."),
        ),
        ("Home", |app, _| app.go_home(), UNSAVED.to_owned()),
    ];
    for (step, act, banner) in steps {
        app.picker = None;
        app.error = Some("a fetch failed".to_owned());
        act(&mut app, &ctx);
        assert_eq!(app.error.as_deref(), Some(banner.as_str()), "{step}");
    }
}

/// Unchecking every branch leaves the load in flight running, and the
/// center says at once that no branch is selected.
#[test]
fn a_history_is_opening_only_while_a_branch_is_checked() {
    let ctx = egui::Context::default();
    for checked in [true, false] {
        let mut app = app_for_save(Settings::default(), None, None);
        let opened = refreshed("slow", &[("main", true)]);
        app.finish_open(Path::new("/repos/slow"), Ok((opened, Watched::default())));
        let _still_reading = load_history(&mut app);
        let Screen::Repo(repo) = &mut app.screen else {
            panic!("no repository on screen");
        };
        repo.branches[0].checked = checked;
        app.sync_graph(&ctx);
        assert!(app.graph_load.is_some(), "checked {checked}: dropped");
        assert_eq!(app.history_loading(), checked, "checked {checked}");
    }
}

/// What is typed in the terminal while a job runs may come after the job
/// read the repository, so leaving the terminal reads it once more.
#[test]
fn leaving_the_terminal_while_a_job_runs_reads_again_after_it() {
    let ctx = egui::Context::default();
    for (case, kind) in [("a fetch", Some(SyncKind::Fetch)), ("a reload", None)] {
        let mut app = app_for_save(Settings::default(), None, None);
        let opened = refreshed("busy", &[("main", true)]);
        app.finish_open(Path::new("/repos/busy"), Ok((opened, Watched::default())));
        let sender = run_job(&mut app, kind);
        app.start_sync(&ctx, SyncCommand::Reload);
        let job = app.sync_job.as_ref().expect("the job still runs");
        assert!(job.kind == kind, "{case}: the reload took its place");
        sender
            .send(SyncOutcome {
                command: Ok(None),
                refreshed: None,
            })
            .expect("send");
        app.poll_sync(&ctx);
        let next = app.sync_job.as_ref().map(|job| job.kind.is_none());
        assert_eq!(next, Some(true), "{case}: not read again");
    }
}

/// The watch sees what a command of the window writes while it runs, and the
/// command reads all of it when it ends. Only what is still unread then is
/// read again.
#[test]
fn the_watch_waits_for_the_command_that_runs() {
    let ctx = egui::Context::default();
    for (case, unread_after) in [("its own change", false), ("one from elsewhere", true)] {
        let mut app = app_for_save(Settings::default(), None, None);
        let opened = refreshed("watched", &[("main", true)]);
        app.finish_open(
            Path::new("/repos/watched"),
            Ok((opened, Watched::default())),
        );
        let sender = run_job(&mut app, Some(SyncKind::Fetch));
        let unread = repo_on_screen(&app).watched.unread.clone();
        unread.add(Moved::Refs, Instant::now());
        // The burst is over, and the fetch is not.
        std::thread::sleep(Duration::from_millis(300));
        app.poll_watch(&ctx);
        let job = app.sync_job.as_ref().expect("the fetch still runs");
        assert!(!job.reread, "{case}: asked for while the fetch runs");
        if !unread_after {
            unread.read_all();
        }
        sender
            .send(SyncOutcome {
                command: Ok(None),
                refreshed: None,
            })
            .expect("send");
        app.poll_sync(&ctx);
        app.poll_watch(&ctx);
        assert_eq!(app.sync_job.is_some(), unread_after, "{case}: read again");
    }
}

/// The history of a large repository may still be loading when another one
/// opens. The new one's is read as soon as it has a commit.
#[test]
fn opening_a_repository_does_not_wait_for_the_history_of_the_last() {
    let ctx = egui::Context::default();
    let mut app = app_for_save(Settings::default(), None, None);
    let first = refreshed("first", &[("main", true)]);
    app.finish_open(Path::new("/repos/first"), Ok((first, Watched::default())));
    let _still_reading = load_history(&mut app);
    let mut unborn = refreshed("second", &[("trunk", true)]);
    unborn.branches.clear();
    app.finish_open(Path::new("/repos/second"), Ok((unborn, Watched::default())));
    app.sync_graph(&ctx);
    assert!(app.graph_load.is_none(), "there is no history to read yet");

    let Screen::Repo(repo) = &mut app.screen else {
        panic!("no repository on screen");
    };
    apply_refresh(repo, refreshed("second", &[("trunk", true)]));
    repo.branches[0].checked = true;
    let tips = selected_tips(&repo.branches, None);
    app.sync_graph(&ctx);
    let asked = app.graph_load.map(|load| load.selection);
    assert_eq!(asked, Some(tips));
}

/// Launch waits for a quick open, and the frame that installs a repository
/// already draws its history opening, not "No commits yet."
#[test]
fn an_opened_repository_shows_its_history_opening_at_once() {
    let ctx = egui::Context::default();
    // (case, whether the repository has a commit, whether its history is
    // opening as the frame goes on)
    let cases = [("with commits", true, true), ("unborn", false, false)];
    for (case, born, opening) in cases {
        let mut app = app_for_save(Settings::default(), None, None);
        let mut fresh = refreshed("fresh", &[("main", true)]);
        if !born {
            fresh.branches.clear();
        }
        // Not there yet when the launch starts to wait for it.
        app.opening = Some(Opening {
            path: PathBuf::from("/repos/fresh"),
            task: Task::spawn(&ctx, || {
                std::thread::sleep(Duration::from_millis(50));
                Ok((fresh, Watched::default()))
            }),
        });
        app.poll_opening(&ctx, Duration::from_secs(10));
        assert!(matches!(app.screen, Screen::Repo(_)), "{case:?}");
        assert_eq!(app.history_loading(), opening, "{case:?}");
    }
}

/// A fetch or a reload may bring what the history failed on, so a history
/// that failed is read again after one that worked, and only then.
#[test]
fn a_failed_history_is_read_again_after_a_sync_that_worked() {
    let ctx = egui::Context::default();
    let failed = || Err(JobError::Stopped("Fetch failed."));
    for (worked, command) in [(true, Ok(None)), (false, failed())] {
        let mut app = app_for_save(Settings::default(), None, None);
        let mut repo = opened("failed", &[commit("one")], false);
        let tips = std::mem::take(&mut repo.graph_selection);
        repo.history_failure = Some("fatal: the history could not be read".to_owned());
        let (sender, receiver) = mpsc::channel();
        app.sync_job = Some(SyncJob {
            view_id: repo.view_id,
            kind: None,
            task: Task::from_receiver(receiver),
            reread: false,
            cancel: cthulhu_git::git::Cancel::default(),
        });
        app.screen = Screen::Repo(Box::new(repo));
        sender
            .send(SyncOutcome {
                command,
                refreshed: None,
            })
            .expect("send");
        app.poll_sync(&ctx);
        app.sync_graph(&ctx);
        let asked = app.graph_load.map(|load| load.selection);
        assert_eq!(asked, worked.then_some(tips), "the sync worked: {worked}");
    }
}

/// The bar waits for the command of the repository on screen, not for
/// one another repository started, nor for a reload.
#[test]
fn the_bar_waits_only_for_this_repositorys_command() {
    // (case, the job's kind, the job is this repository's, what the bar waits for)
    let cases = [
        (
            "this repository's fetch",
            Some(SyncKind::Fetch),
            true,
            Some(SyncKind::Fetch),
        ),
        (
            "another repository's fetch",
            Some(SyncKind::Fetch),
            false,
            None,
        ),
        ("a reload", None, true, None),
    ];
    for (case, kind, own, waits) in cases {
        let mut app = app_for_save(Settings::default(), None, None);
        app.finish_open(
            Path::new("/repos/bar"),
            Ok((refreshed("bar", &[("main", true)]), Watched::default())),
        );
        let view_id = if own {
            repo_on_screen(&app).view_id
        } else {
            egui::Id::unique("another repository")
        };
        app.sync_job = Some(SyncJob {
            view_id,
            kind,
            task: Task::from_receiver(mpsc::channel().1),
            reread: false,
            cancel: cthulhu_git::git::Cancel::default(),
        });
        // `SyncKind` has no `Debug`: the case names the row.
        assert!(app.sync_for_open_repo() == waits, "{case:?}");
    }
}

/// A history that fails says so beside what the banner said, such as the
/// commits a switch left behind, and takes back only that once it loads.
#[test]
fn a_history_adds_its_failure_to_the_banner_until_it_loads() {
    const EARLIER: &str = "Warning: you are leaving 1 commit behind";
    let root = || PathBuf::from("/repos/reloaded");
    let (first, second) = (
        GitError::NotADirectory(root()),
        GitError::NotARepository(root()),
    );
    let says = |error: &GitError| format!("{EARLIER}\n{error}");
    let (first_says, second_says) = (says(&first), says(&second));
    // (what each load in turn gives, banner after it)
    let steps = [
        (Err(first), first_says),
        (Err(second), second_says),
        (Ok(HistoryGraph::default()), EARLIER.to_owned()),
    ];
    let mut app = app_for_save(Settings::default(), None, None);
    let repo = opened("reloaded", &[commit("one")], false);
    app.screen = Screen::Repo(Box::new(repo));
    app.error = Some(EARLIER.to_owned());
    for (step, (read, banner)) in steps.into_iter().enumerate() {
        let loaded = read.is_ok();
        load_history(&mut app).send(read).expect("send");
        app.poll_graph();
        assert_eq!(app.error.as_deref(), Some(&*banner), "load {step}");
        let failed = repo_on_screen(&app).history_failure.is_some();
        assert_eq!(failed, !loaded, "load {step}");
    }
}

/// A history that failed is forgotten once what is checked is on screen
/// again, or nothing is, and checking its branch again reads it again. The
/// first load of a repository leaves no selection behind when it fails.
#[test]
fn going_back_from_a_failed_history_clears_it_and_asks_again() {
    const FAILURE: &str = "fatal: the history could not be read";
    let ctx = egui::Context::default();
    // (case, branches on screen, branches still checked, banner before,
    // banner after)
    let cases = [
        ("the first load", 0, 0, FAILURE, None),
        ("every branch", 1, 0, FAILURE, None),
        ("the branch that failed", 1, 1, FAILURE, None),
        (
            "another message",
            1,
            1,
            "Fetch failed.",
            Some("Fetch failed."),
        ),
    ];
    for case @ (_, shown, kept, before, after) in cases {
        let mut app = app_for_save(Settings::default(), None, None);
        let commits = [commit("two"), commit("one")];
        let mut repo = opened("failed", &commits, false);
        let mut topic = opened("topic", &commits[1..], false).branches;
        "topic".clone_into(&mut topic[0].branch.name);
        topic[0].branch.current = false;
        repo.branches.append(&mut topic);
        let check = |repo: &mut OpenedRepo, count: usize| {
            for (index, listed) in repo.branches.iter_mut().enumerate() {
                listed.checked = index < count;
            }
            selected_tips(&repo.branches, None)
        };
        repo.graph_selection = check(&mut repo, shown);
        let failed = check(&mut repo, 2);
        repo.graph_requested = failed.clone();
        repo.history_failure = Some(FAILURE.to_owned());
        check(&mut repo, kept);
        app.screen = Screen::Repo(Box::new(repo));
        app.error = Some(before.to_owned());

        app.sync_graph(&ctx);
        assert_eq!(repo_on_screen(&app).history_failure, None, "{case:?}");
        assert_eq!(app.error.as_deref(), after, "{case:?}");
        assert!(app.graph_load.is_none(), "{case:?}: read without need");

        let Screen::Repo(repo) = &mut app.screen else {
            panic!("{case:?}: the repository closed");
        };
        assert_eq!(check(repo, 2), failed, "{case:?}");
        app.sync_graph(&ctx);
        let asked = app.graph_load.map(|load| load.selection);
        assert_eq!(asked, Some(failed), "{case:?}: not read again");
    }
}

/// On Unix the settings file itself is unreadable. Elsewhere a directory
/// is not JSON, and the save still targets the original file.
#[cfg(unix)]
fn blocked_load_path(file: &Path, _dir: &Path) -> PathBuf {
    file.to_path_buf()
}

#[cfg(not(unix))]
fn blocked_load_path(_file: &Path, dir: &Path) -> PathBuf {
    dir.to_path_buf()
}

#[test]
fn checking_main_makes_it_the_principal_lane() {
    let mut branches = vec![listed_branch("feature", true), listed_branch("main", false)];
    let alone = selected_tips(&branches, None);
    assert_eq!(alone.len(), 1);
    assert!(alone[0].principal);
    assert!(alone[0].current);
    assert_eq!(alone[0].name, "feature");

    branches[1].checked = true;
    let both = selected_tips(&branches, None);
    assert_eq!(both.len(), 2);
    assert!(
        both.iter()
            .any(|tip| tip.name == "main" && tip.principal && tip.color == 0 && !tip.current)
    );
    assert!(
        both.iter()
            .any(|tip| tip.name == "feature" && !tip.principal && tip.current)
    );
}
