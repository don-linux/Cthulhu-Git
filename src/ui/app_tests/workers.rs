//! The app's git workers (opening, the history, the version probe, and the
//! reload after the terminal). Each case runs in a child process of its own,
//! where `HOME` and the XDG folders are empty, so neither the user's git
//! config nor their shell's startup files reach it. Most cases name a fake
//! git through `CTHULHU_GIT` or `PATH`; the two about the terminal run the
//! git found on this machine. On Windows the fake is a native `git.exe` that
//! starts the shell script, and the slow-launch case stays on Unix.

use std::ffi::OsStr;
use std::io::ErrorKind;
#[cfg(unix)]
use std::os::unix::fs::symlink;
use std::process::Output;

use eframe::egui;

use super::*;
use crate::ui::terminal::Terminal;
use crate::ui::test_support::click_labeled;
use crate::ui::test_support::harness::child;
#[cfg(unix)]
use crate::ui::test_support::quota_temp_root;
use crate::ui::{SyncCommand, SyncKind};

const CHILD_ENV: &str = "CTHULHU_UI_APP_CHILD";

fn spawned() -> bool {
    std::env::var_os(CHILD_ENV).is_some()
}

fn reexec(test_name: &str) -> Output {
    reexec_env(test_name, &[], false)
}

/// `clear_git_override` drops `CTHULHU_GIT`, so the fake on `PATH` is the one
/// that gets probed.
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
        .env("USERPROFILE", home.path())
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
    child::assert_child_ok(output, marker);
    assert!(
        stdout.contains(marker),
        "{marker} missing from child stdout:\n{stdout}\n{stderr}"
    );
}

/// The window started on `command_line` with `settings` already saved,
/// once that open has landed.
fn opened_with(
    config: &AppSettings,
    settings: &Settings,
    command_line: Option<PathBuf>,
) -> Harness<'static, CthulhuApp> {
    settings.save_to(&config.path).expect("seed settings");
    let mut harness = config.harness(command_line);
    settle_open(&mut harness);
    harness
}

fn child_name(name: &str) -> String {
    format!("ui::app_tests::workers::{name}")
}

/// A git that cannot run is named once on Home, not on every card nor again
/// for the repository it could not open, and About says why, asking again on
/// the next visit. Once git runs, coming back from Settings takes it off.
#[test]
fn a_broken_git_is_named_once_on_home_and_in_about() {
    let tmp = temp_dir("cthulhu-ui-bad-git-");
    // Unix refuses a file without the execute bit. Windows treats every file
    // as runnable, so the override names a path that is not there.
    let not_git = tmp
        .path()
        .join(if cfg!(windows) { "git.exe" } else { "git" });
    #[cfg(unix)]
    fs::write(&not_git, "not a program\n").expect("write");
    let output = reexec_env(
        &child_name("child_a_broken_git_is_named_once_on_home_and_in_about"),
        &[("CTHULHU_GIT", not_git.as_os_str())],
        false,
    );
    assert_child_ok(&output, "CHILD_OK about_git_failure");
}

#[test]
#[ignore = "helper run by a_broken_git_is_named_once_on_home_and_in_about; a git and HOME of its own"]
fn child_a_broken_git_is_named_once_on_home_and_in_about() {
    if !spawned() {
        return;
    }
    let config = AppSettings::new();
    let (_tmp, recent) = plain_dir("recent-rlyeh");
    let seeded = Settings {
        last_repository: Some(recent.clone()),
        recent_repositories: vec![recent.clone(), recent.join("second")],
        ..Settings::default()
    };
    // Neither folder holds a repository, which a card says once git runs.
    let assert_said = |harness: &mut Harness<'_, CthulhuApp>, when: &str, git_runs: bool| {
        settle_glances(harness);
        harness.step();
        assert_eq!(
            count_text(harness, "which is not an executable file"),
            usize::from(!git_runs),
            "{when}\n{}",
            visible_text(harness)
        );
        assert_eq!(
            count_text(harness, "Can't read this repository"),
            if git_runs { 2 } else { 0 },
            "{when}\n{}",
            visible_text(harness)
        );
    };
    let mut harness = opened_with(&config, &seeded, None);
    assert_said(&mut harness, "at launch", false);
    let card = recent.display().to_string();
    buttons_labeled(&harness, &card)[0].click_accesskit();
    settle_open(&mut harness);
    assert_said(&mut harness, "after a card", false);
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
    assert_said(&mut harness, "back from Settings", false);

    click_labeled(&harness, "Settings");
    harness.run_steps(2);
    let git = PathBuf::from(std::env::var_os("CTHULHU_GIT").expect("CTHULHU_GIT"));
    let _ = fs::remove_file(&git);
    install_fake_at(&git);
    click_labeled(&harness, "Back");
    harness.run_steps(2);
    assert_said(&mut harness, "once git runs", true);
    println!("CHILD_OK about_git_failure");
}

#[test]
fn leaving_the_terminal_reads_what_it_changed() {
    let output = reexec(&child_name(
        "child_leaving_the_terminal_reads_what_it_changed",
    ));
    assert_child_ok(&output, "CHILD_OK reload");
}

#[test]
#[ignore = "helper run by leaving_the_terminal_reads_what_it_changed; a HOME of its own"]
fn child_leaving_the_terminal_reads_what_it_changed() {
    if !spawned() {
        return;
    }
    let config = AppSettings::new();
    let repo = GitRepo::init("reload-repo");
    repo.empty_commit("Awaken");
    run_git(&repo.root, &["branch", "other"]);
    let shown = Settings {
        terminal_hidden: false,
        ..Settings::default()
    };
    let mut harness = opened_with(&config, &shown, Some(repo.root.clone()));
    stop_watching(&mut harness);
    let ctx = harness.ctx.clone();
    let kind =
        |harness: &Harness<'_, CthulhuApp>| harness.state().sync_job.as_ref().map(|job| job.kind);
    let terminal = |harness: &Harness<'_, CthulhuApp>| match &harness.state().screen {
        Screen::Repo(opened) => (
            matches!(opened.terminal, Some(Terminal::Live(_))),
            crate::ui::terminal::focus_id(opened.view_id),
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
            Some(crate::ui::hover::CachedCommit::Failed(_))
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
    let head = match &harness.state().screen {
        Screen::Repo(opened) => opened.latest.as_ref().expect("a commit").oid.clone(),
        Screen::Home => panic!("the repository closed"),
    };
    let wait_for_tags = |harness: &mut Harness<'_, CthulhuApp>, expected: &[&str]| {
        for _ in 0..OPEN_ATTEMPTS {
            if let Screen::Repo(opened) = &mut harness.state_mut().screen {
                opened.hover.request(&head);
                if let Some(crate::ui::hover::CachedCommit::Ready(hover)) =
                    opened.hover.cached(&head)
                    && hover.tags == expected
                {
                    return;
                }
            }
            harness.step();
            thread::sleep(Duration::from_millis(50));
        }
        panic!("the commit's card does not show the tags {expected:?}");
    };
    wait_for_tags(&mut harness, &[]);

    // What `git switch other`, typed in the terminal, leaves behind. Leaving
    // the terminal reads the repository again, without disabling the bar.
    run_git(&repo.root, &["checkout", "other"]);
    run_git(&repo.root, &["tag", "typed"]);
    // Only the press, so that each step is one frame. The harness draws the
    // release in the same step, and the reload can land before it returns.
    harness.input_mut().events.push(egui::Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::CTRL,
    });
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
    wait_for_tags(&mut harness, &["typed"]);

    // Another reload waits for the one running, and starts once it lands:
    // the shell may have changed the repository after the first read.
    let app = harness.state_mut();
    app.start_sync(&ctx, SyncCommand::Reload);
    app.start_sync(&ctx, SyncCommand::Reload);
    assert!(
        harness
            .state()
            .sync_job
            .as_ref()
            .is_some_and(|job| job.kind.is_none() && job.reread),
        "a second reload started beside the first"
    );
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        if harness
            .state()
            .sync_job
            .as_ref()
            .is_some_and(|job| !job.reread)
        {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert!(
        kind(&harness) == Some(None),
        "the reload asked for while the first ran did not start"
    );
    settle_sync(&mut harness);

    // A command takes the place of a running reload, and not the other way.
    let app = harness.state_mut();
    app.start_sync(&ctx, SyncCommand::Reload);
    app.start_sync(&ctx, SyncCommand::Checkout("main".to_owned()));
    app.start_sync(&ctx, SyncCommand::Reload);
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

#[test]
fn showing_the_terminal_shows_its_sidebar_and_closing_the_window_takes_it() {
    let output = reexec(&child_name(
        "child_showing_the_terminal_shows_its_sidebar_and_closing_the_window_takes_it",
    ));
    assert_child_ok(&output, "CHILD_OK terminal_toggle");
}

#[test]
#[ignore = "helper run by showing_the_terminal_shows_its_sidebar_and_closing_the_window_takes_it; a HOME of its own"]
fn child_showing_the_terminal_shows_its_sidebar_and_closing_the_window_takes_it() {
    if !spawned() {
        return;
    }
    let config = AppSettings::new();
    let repo = GitRepo::init("toggle-repo");
    repo.empty_commit("Awaken");
    let hidden = Settings {
        terminal_hidden: true,
        detail_sidebar_hidden: true,
        ..Settings::default()
    };
    let mut harness = opened_with(&config, &hidden, Some(repo.root.clone()));

    // The strip lives in the commit details, so showing it shows them too.
    click_labeled(&harness, "Show terminal");
    harness.step();
    let saved = config.json();
    assert_eq!(
        (
            saved["terminal_hidden"].as_bool(),
            saved["detail_sidebar_hidden"].as_bool()
        ),
        (Some(false), Some(false)),
        "the terminal button did not show the terminal and its sidebar"
    );
    let live = |harness: &Harness<'_, CthulhuApp>| {
        matches!(&harness.state().screen,
            Screen::Repo(opened) if matches!(opened.terminal, Some(Terminal::Live(_))))
    };
    for _ in 0..OPEN_ATTEMPTS {
        if live(&harness) {
            break;
        }
        thread::sleep(Duration::from_millis(50));
        harness.step();
    }
    assert!(live(&harness), "the shell did not start");

    // Closing the window takes the shell from the repository and hands it to
    // `terminal::close_all`, whose own test checks that it stops.
    eframe::App::on_exit(harness.state_mut());
    assert!(
        matches!(&harness.state().screen, Screen::Repo(opened) if opened.terminal.is_none()),
        "closing the window left the shell to outlive the app"
    );
    println!("CHILD_OK terminal_toggle");
}

/// Stderr the fake git writes when the history log is told to fail.
/// Not a "not a git repository" line, so the open is not reclassified.
const GRAPH_FAIL_TEXT: &str = "fatal: graph log failed on purpose";

/// One shared script. Each case symlinks `git` at it and writes its own sidecars,
/// so parallel tests do not rewrite an executable that another child is running.
const FAKE_GIT_SCRIPT: &str = r#"#!/bin/sh
# Metadata commands return immediately. Only `log` with `--max-count` waits or fails.
# `log -1` is the latest-commit read and must not take either path.
# Sidecars, next to the invoked launcher: .mode .subject .message .failtext .paths .hits
# .hold (a slow history log waits until it is gone, or a minute)
# .feature (a second branch, `feature`, on the same commit)
# .openwait (seconds `for-each-ref` sleeps, so the open is slow)
# Windows starts git.exe, which sets CTHULHU_FAKE_SELF to that launcher.
self=${CTHULHU_FAKE_SELF:-$0}

# Git's sh prints `/c/...` for `pwd -P`. The client and the path rules use
# the Windows path with forward slashes.
repo_pwd() {
  if command -v cygpath >/dev/null 2>&1; then
    cygpath -m "$(pwd -P)"
  else
    pwd -P
  fi
}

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
  hit_root=$self.hits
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
  if [ -f "$self.paths" ]; then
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
    done < "$self.paths"
    echo "fake git: no history rule for $here" >&2
    exit 1
  fi
  RULE_ACTION=$(cat "$self.mode" 2>/dev/null || echo ok)
  RULE_SUBJECT=$(cat "$self.subject" 2>/dev/null || echo row-subject)
  if [ -f "$self.message" ]; then
    RULE_MESSAGE=$(cat "$self.message")
  else
    RULE_MESSAGE=$RULE_SUBJECT
  fi
}

history_log() {
  here=$(repo_pwd) || exit 1
  record_start "$here"
  resolve_rule "$here"
  case "$RULE_ACTION" in
    slow)
      tries=0
      while [ -e "$self.hold" ] && [ "$tries" -lt 600 ]; do
        sleep 0.1
        tries=$((tries + 1))
      done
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
  here=$(repo_pwd) || exit 1
  resolve_rule "$here"
  emit_detail "$RULE_MESSAGE"
}

OID=$(cat "$self.oid" 2>/dev/null || echo aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
FAIL_TEXT=$(cat "$self.failtext" 2>/dev/null || echo "fatal: graph log failed on purpose")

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
      repo_pwd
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
    if [ -f "$self.openwait" ]; then
      sleep "$(cat "$self.openwait")"
    fi
    printf '%s\037%s\037%s\037%s\037%s\037%s\n' main "$OID" "" "" "" 1700000000
    if [ -f "$self.feature" ]; then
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

#[cfg(unix)]
fn shared_fake_script() -> &'static Path {
    static SCRIPT: OnceLock<PathBuf> = OnceLock::new();
    SCRIPT.get_or_init(|| {
        let root = quota_temp_root();
        fs::create_dir_all(&root).expect("fake git script directory");
        let path = root.join("cthulhu-ui-fake-git.sh");
        harness::write_executable(&path, FAKE_GIT_SCRIPT);
        path
    })
}

fn install_fake_at(link: &Path) {
    #[cfg(unix)]
    {
        let _ = fs::remove_file(link);
        symlink(shared_fake_script(), link).expect("symlink fake git");
    }
    #[cfg(windows)]
    {
        let dir = link.parent().expect("fake git directory");
        let name = link
            .file_name()
            .and_then(|name| name.to_str())
            .expect("fake git name");
        let planted = harness::fake_git::plant_script(dir, name, "fake-git.sh", FAKE_GIT_SCRIPT);
        assert_eq!(planted, link, "planted fake git path");
    }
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
        let link = dir
            .path()
            .join(if cfg!(windows) { "git.exe" } else { "git" });
        install_fake_at(&link);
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
    // Windows searches PATH for git.exe only, so the fake is named through
    // CTHULHU_GIT. Unix keeps the fake first on PATH.
    #[cfg(windows)]
    {
        let _ = path;
        reexec_env(
            test_name,
            &[
                ("CTHULHU_GIT", fake.link.as_os_str()),
                ("CTHULHU_UI_FAKE_GIT", fake.link.as_os_str()),
            ],
            false,
        )
    }
    #[cfg(unix)]
    {
        reexec_env(
            test_name,
            &[
                ("PATH", path.as_os_str()),
                ("CTHULHU_UI_FAKE_GIT", fake.link.as_os_str()),
            ],
            true,
        )
    }
}

fn fake_from_env() -> PathBuf {
    PathBuf::from(std::env::var_os("CTHULHU_UI_FAKE_GIT").expect("CTHULHU_UI_FAKE_GIT"))
}

fn repo_dir(name: &str) -> (TempDir, PathBuf) {
    let tmp = temp_dir("cthulhu-ui-fake-repo-");
    let root = tmp.path().join(name);
    fs::create_dir(&root).expect("repo dir");
    (tmp, root)
}

fn canonical_repo(root: &Path) -> PathBuf {
    harness::canonical(root)
}

struct GraphCase<'a> {
    action: &'a str,
    subject: &'a str,
    message: &'a str,
    root: &'a Path,
}

/// A `slow` history log runs until [`release_history`].
fn hold_history(link: &Path) {
    fs::write(sidecar(link, ".hold"), "").expect("hold sidecar");
}

fn release_history(link: &Path) {
    fs::remove_file(sidecar(link, ".hold")).expect("a held history");
}

fn write_single_case(link: &Path, action: &str, subject: &str, message: &str) {
    fs::write(sidecar(link, ".mode"), action).expect("mode sidecar");
    fs::write(sidecar(link, ".subject"), subject).expect("subject sidecar");
    fs::write(sidecar(link, ".message"), message).expect("message sidecar");
    fs::write(sidecar(link, ".failtext"), GRAPH_FAIL_TEXT).expect("failure sidecar");
    hold_history(link);
}

fn write_graph_cases(link: &Path, cases: &[GraphCase<'_>]) {
    let mut body = String::new();
    for case in cases {
        let path = canonical_repo(case.root);
        let path = path.to_str().expect("utf-8 repo path");
        // Git's sh reports the working directory with forward slashes.
        let path = if cfg!(windows) {
            path.replace('\\', "/")
        } else {
            path.to_owned()
        };
        let path = path.as_str();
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
    hold_history(link);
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
    let ran = harness::canonical(Path::new(&hits[0].path));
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

fn assert_last_repository(config: &AppSettings, root: &Path) {
    assert_eq!(
        config.json()["last_repository"].as_str().map(PathBuf::from),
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
    app.open(&ctx, path, false);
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
            .any(|hit| harness::canonical(Path::new(&hit.path)) == expected),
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
#[ignore = "helper run by a_loading_history_shows_opening_history_then_the_rows; a git and HOME of its own"]
fn child_a_loading_history_shows_opening_history_then_the_rows() {
    if !spawned() {
        return;
    }
    let config = AppSettings::new();
    let link = fake_from_env();
    let (_tmp, root) = repo_dir("lantern-repo");
    write_single_case(&link, "slow", "row-lantern", "detail-lantern");

    let mut harness = config.harness(Some(root.clone()));
    settle_open(&mut harness);
    assert_opening_history(&harness, "lantern-repo", "row-lantern");

    release_history(&link);
    settle_graph(&mut harness, "row-lantern");
    assert_repo(&harness, "lantern-repo");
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
#[ignore = "helper run by a_failed_history_keeps_the_repository_open; a git and HOME of its own"]
fn child_a_failed_history_keeps_the_repository_open() {
    if !spawned() {
        return;
    }
    let config = AppSettings::new();
    let link = fake_from_env();
    let (_tmp, root) = repo_dir("failure-repo");
    write_single_case(&link, "fail", "row-failure", "detail-failure");

    let mut harness = config.harness(Some(root.clone()));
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
    assert_last_repository(&config, &root);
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
    harness.state_mut().start_sync(&ctx, SyncCommand::Reload);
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
#[ignore = "helper run by going_home_while_the_history_loads_keeps_settings; a git and HOME of its own"]
fn child_going_home_while_the_history_loads_keeps_settings() {
    if !spawned() {
        return;
    }
    let config = AppSettings::new();
    let link = fake_from_env();
    let (_tmp, root) = repo_dir("rlyeh-slow");
    write_single_case(&link, "slow", "row-rlyeh", "detail-rlyeh");

    let mut harness = config.harness(Some(root.clone()));
    settle_open(&mut harness);
    assert_opening_history(&harness, "rlyeh-slow", "row-rlyeh");
    let before_home = config.bytes();

    // The click is applied after the repository view draws, so the release
    // frame still shows the repo. One more step paints Home.
    click_labeled(&harness, "Open another repository");
    harness.step();
    harness.step();

    assert_home(&harness);
    assert_eq!(config.bytes(), before_home, "Going Home rewrote settings");
    assert_last_repository(&config, &root);

    // The late log exits with no load left to read it.
    release_history(&link);
    settle_history(&mut harness, &link);
    assert_home(&harness);
    assert_eq!(
        config.bytes(),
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
#[ignore = "helper run by a_second_open_never_shows_the_first_repositorys_history; a git and HOME of its own"]
fn child_a_second_open_never_shows_the_first_repositorys_history() {
    if !spawned() {
        return;
    }
    let config = AppSettings::new();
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

    let mut harness = config.harness(Some(first.clone()));
    settle_open(&mut harness);
    assert_opening_history(&harness, "alpha-repo", "row-alpha");

    supersede_open(&mut harness, second.clone());
    settle_named_graph(&mut harness, "beta-repo", "row-beta");
    assert_second_repo_without_first(&harness);

    release_history(&link);
    settle_history(&mut harness, &link);
    assert_second_repo_without_first(&harness);
    assert_history_contains(&link, &first);
    assert_history_contains(&link, &second);
    println!("CHILD_OK second_open_supersedes");
}

/// Launch waits for a quick open, so the first frame is the repository, and
/// shows the window on Home while a slow one runs.
#[cfg(unix)]
#[test]
fn launch_shows_the_window_while_a_slow_open_runs() {
    let fake = FakeGit::install();
    let output = reexec_with_fake(
        &child_name("child_launch_shows_the_window_while_a_slow_open_runs"),
        &fake,
    );
    assert_child_ok(&output, "CHILD_OK slow_launch");
}

#[cfg(unix)]
#[test]
#[ignore = "helper run by launch_shows_the_window_while_a_slow_open_runs; a git and HOME of its own"]
fn child_launch_shows_the_window_while_a_slow_open_runs() {
    if !spawned() {
        return;
    }
    let config = AppSettings::new();
    let link = fake_from_env();
    let (_tmp, root) = repo_dir("launch-repo");
    write_single_case(&link, "ok", "row-launch", "detail-launch");
    // (for-each-ref sleeps, seconds; opened before the first frame)
    for case @ (openwait, installed) in [(None, true), (Some("3"), false)] {
        if let Some(seconds) = openwait {
            fs::write(sidecar(&link, ".openwait"), seconds).expect("openwait sidecar");
        }
        let mut harness = config.harness(Some(root.clone()));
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

/// A failed open, a new selection and taking away the last branch all leave
/// the history log in flight alone, and the graph that loads afterwards keeps
/// the open's banner.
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
#[ignore = "helper run by the_history_in_flight_outlives_a_failed_open_and_a_new_selection; a git and HOME of its own"]
fn child_the_history_in_flight_outlives_a_failed_open_and_a_new_selection() {
    if !spawned() {
        return;
    }
    let config = AppSettings::new();
    let link = fake_from_env();
    let (_tmp, root) = repo_dir("selection-repo");
    write_single_case(&link, "slow", "row-selection", "detail-selection");
    fs::write(sidecar(&link, ".feature"), "").expect("feature sidecar");

    let mut harness = config.harness(Some(root.clone()));
    settle_open(&mut harness);
    assert_opening_history(&harness, "selection-repo", "row-selection");

    // A folder that fails to open keeps this repository and its log.
    let ctx = harness.ctx.clone();
    harness.state_mut().open(&ctx, root.join("missing"), false);
    settle_open(&mut harness);
    assert_opening_history(&harness, "selection-repo", "row-selection");
    let failed_open = harness.state().error.clone();
    assert!(failed_open.is_some(), "the failed open said nothing");

    // Checking a second branch while the first log runs waits for it.
    check_branch(&mut harness, "feature", true);
    no_other_log_starts(&mut harness, &link);
    release_history(&link);

    // The selection asked for last is the one the graph ends on.
    wait_for_graph(
        &mut harness,
        &["main", "feature"],
        "the last selection was lost",
    );
    assert_eq!(
        harness.state().error,
        failed_open,
        "the history that loaded cleared the failed open's banner"
    );
    settle_history(&mut harness, &link);
    assert_eq!(history_hits(&link).len(), 2, "{:?}", history_hits(&link));

    // Taking away the last branch while a log runs keeps that log: checking
    // the branch again waits for it instead of starting a second one.
    hold_history(&link);
    check_branch(&mut harness, "feature", false);
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        if history_hits(&link).len() == 3 {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(history_hits(&link).len(), 3, "{:?}", history_hits(&link));
    for checked in [false, true] {
        check_branch(&mut harness, "main", checked);
        harness.step();
    }
    no_other_log_starts(&mut harness, &link);
    release_history(&link);
    wait_for_graph(&mut harness, &["main"], "the branch checked again was lost");
    println!("CHILD_OK new_selection_waits");
}

fn check_branch(harness: &mut Harness<'_, CthulhuApp>, name: &str, checked: bool) {
    let Screen::Repo(repo) = &mut harness.state_mut().screen else {
        panic!("expected the repository screen");
    };
    repo.branches
        .iter_mut()
        .find(|listed| listed.branch.name == name)
        .unwrap_or_else(|| panic!("{name} is not listed"))
        .checked = checked;
}

/// Steps for a second with a held history log, which stays the only one.
/// The held log is waited for first: on Windows the fake starts through
/// `cmd` and `sh`, and the hit file can land after the repository is open.
fn no_other_log_starts(harness: &mut Harness<'_, CthulhuApp>, link: &Path) {
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        if history_hits(link).iter().any(|hit| !hit.finished) {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    for _ in 0..10 {
        harness.step();
        thread::sleep(Duration::from_millis(100));
        let hits = history_hits(link);
        let running = hits.iter().filter(|hit| !hit.finished).count();
        assert_eq!(running, 1, "{hits:?}");
    }
}

fn wait_for_graph(harness: &mut Harness<'_, CthulhuApp>, expected: &[&str], lost: &str) {
    let names = |harness: &Harness<'_, CthulhuApp>| {
        let Screen::Repo(repo) = &harness.state().screen else {
            panic!("expected the repository screen");
        };
        repo.graph_selection
            .iter()
            .map(|tip| tip.name.clone())
            .collect::<Vec<_>>()
    };
    for _ in 0..OPEN_ATTEMPTS {
        harness.step();
        if names(harness) == expected {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(
        names(harness),
        expected,
        "{lost}; error={:?}\n{}",
        harness.state().error,
        visible_text(harness)
    );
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
