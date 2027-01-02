//! Discovery against fake git executables, and what a discovered fake's
//! run returns when a helper that left its group holds stderr.
//!
//! On Unix every fake is a symlink to one shared shell script that prints the
//! version stored next to the link. On Windows the fake is a native `git.exe`
//! that answers `--version` from that sidecar.
//! These tests never change the parent process environment or cwd: the
//! relative-override cases re-exec a child when they must `chdir`.
#[path = "common/mod.rs"]
mod common;
#[path = "common/discover_inputs.rs"]
mod discover_inputs;

use discover_inputs::inputs as shared_inputs;

/// Windows fakes are `git.exe`. The library search already looks for that name.
fn inputs(path_dirs: &[&Path], fallbacks: Vec<PathBuf>) -> DiscoverInputs {
    let mut inputs = shared_inputs(path_dirs, fallbacks);
    if cfg!(windows) {
        inputs.exe_name = "git.exe";
    }
    inputs
}

use std::env;
use std::ffi::OsString;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(unix)]
use std::sync::{OnceLock, mpsc};
#[cfg(unix)]
use std::thread;
#[cfg(unix)]
use std::time::Duration;

use cthulhu_git::git::{DiscoverInputs, GitError, GitVersion, OVERRIDE_VAR, discover_with};
use tempfile::TempDir;

#[cfg(unix)]
const SCRIPT: &str = r#"#!/bin/sh
version=$(cat "$0.version")
[ "$version" = broken ] && exit 1
if [ "$version" = sleep ]; then
  sleep 30 &
  echo $! > "$0.sleeper"
  wait
  printf 'git version 2.43.0\n'
  exit 0
fi
if [ "$version" = setsid ]; then
  CTHULHU_HARNESS_SETSID_PIDFILE="$0.setsid" @TEST_EXE@ --exact harness_setsid_sleeper --include-ignored --test-threads=1
  exit 0
fi
if [ "$version" = stderr-held ] || [ "$version" = stdout-held ]; then
  if [ "$1" = --version ]; then
    printf 'git version 2.43.0\n'
    exit 0
  fi
  if [ "$version" = stdout-held ]; then
    CTHULHU_HARNESS_SETSID_PIDFILE="$0.setsid" @TEST_EXE@ --exact harness_setsid_sleeper --include-ignored --test-threads=1 2>/dev/null </dev/null &
  else
    CTHULHU_HARNESS_SETSID_PIDFILE="$0.setsid" @TEST_EXE@ --exact harness_setsid_sleeper --include-ignored --test-threads=1 >/dev/null </dev/null &
  fi
  i=0
  while [ ! -s "$0.setsid" ] && [ "$i" -lt 500 ]; do
    sleep 0.01
    i=$((i + 1))
  done
  printf 'the whole answer\n'
  exit "$(cat "$0.exit")"
fi
if [ "$version" = garbage ]; then
  printf 'this is not git version output\n'
  printf '\377\376'
  exit 0
fi
printf 'git version %s\n' "$version"
"#;

const CHILD_CWD_VAR: &str = "CTHULHU_DISCOVER_CHILD_CWD";
const CHILD_PATH_GIT_VAR: &str = "CTHULHU_DISCOVER_CHILD_PATH_GIT";
const CHILD_OVERRIDE_VAR: &str = "CTHULHU_DISCOVER_CHILD_OVERRIDE";

#[cfg(unix)]
fn shared_script() -> &'static Path {
    static SCRIPT_PATH: OnceLock<PathBuf> = OnceLock::new();
    SCRIPT_PATH.get_or_init(|| {
        let exe = common::sh_quote(&env::current_exe().expect("test binary"));
        let body = SCRIPT.replace("@TEST_EXE@", &exe);
        common::shared_script("cthulhu-discover-fake-git.sh", &body)
    })
}

/// Creates `dir/name` answering `git version <version>`.
///
/// `"broken"` exits 1. `"sleep"` backgrounds `sleep 30` (pid in `git.sleeper`)
/// then waits. `"setsid"` re-execs this test binary, which calls `setsid(2)`
/// and sleeps 30s (pid in `git.setsid`) while the shell waits.
/// `"stderr-held"` answers `--version`; any other call starts that sleeper
/// with only stderr open, waits until it has left the group, prints
/// `the whole answer` and exits with the code in `git.exit`. `"stdout-held"`
/// does the same with only stdout open.
/// `"garbage"` prints non-version stdout (including a non-UTF-8 byte) and exits 0.
fn fake(dir: &Path, name: &str, version: &str) -> PathBuf {
    fs::create_dir_all(dir).expect("fake dir");
    #[cfg(unix)]
    {
        let path = dir.join(name);
        fs::write(dir.join(format!("{name}.version")), version).expect("version file");
        let _ = fs::remove_file(&path);
        symlink(shared_script(), &path).expect("symlink");
        path
    }
    #[cfg(windows)]
    {
        // `--version` is answered by the executable: the probe budget is 1s,
        // and `cmd.exe` can miss it when the suite is loaded.
        common::fake_git::plant_version(dir, &format!("{name}.exe"), version)
    }
}

fn temp() -> TempDir {
    TempDir::with_prefix("cthulhu-discover-").expect("temp dir")
}

#[test]
fn path_wins_over_fallbacks() {
    let tmp = temp();
    let path_dir = tmp.path().join("path");
    let on_path = fake(&path_dir, "git", "2.43.0");
    let fallback = fake(&tmp.path().join("fallback"), "git", "2.40.0");

    let git = discover_with(&inputs(&[&path_dir], vec![fallback])).expect("git on PATH");
    assert_eq!(git.path, on_path);
    assert_eq!(git.version.raw, "2.43.0");
}

#[test]
fn fallback_is_used_when_path_has_no_git() {
    let tmp = temp();
    let empty = tmp.path().join("empty");
    fs::create_dir_all(&empty).expect("empty dir");
    let fallback = fake(&tmp.path().join("fallback"), "git", "2.40.0");

    let git = discover_with(&inputs(&[&empty], vec![fallback.clone()])).expect("fallback");
    assert_eq!(git.path, fallback);
}

#[test]
fn override_takes_priority_over_path() {
    let tmp = temp();
    let path_dir = tmp.path().join("path");
    fake(&path_dir, "git", "2.43.0");
    let pinned = fake(&tmp.path().join("pinned"), "my-git", "2.30.1");

    let mut inputs = inputs(&[&path_dir], Vec::new());
    inputs.override_path = Some(pinned.clone().into());
    let git = discover_with(&inputs).expect("override");
    assert_eq!(git.path, pinned);
    assert_eq!(git.version.raw, "2.30.1");
}

/// A git that does not run is named with its error: it is not missing. One
/// that is too old says more, so that goes first.
#[test]
fn a_git_that_does_not_run_is_named() {
    let tmp = temp();
    let broken_dir = tmp.path().join("broken");
    let old_dir = tmp.path().join("old");
    let broken = fake(&broken_dir, "git", "broken");
    fake(&old_dir, "git", "2.14.1");

    let error = discover_with(&inputs(&[&broken_dir], Vec::new())).expect_err("only a broken git");
    assert!(
        matches!(&error, GitError::Broken(path, _) if *path == broken),
        "{error:?}"
    );
    let named = format!(
        "Git at {} could not be used: git --version failed",
        broken.display()
    );
    assert!(error.to_string().starts_with(&named), "{error}");

    let error = discover_with(&inputs(&[&broken_dir, &old_dir], Vec::new()))
        .expect_err("a broken git and an old one");
    assert!(matches!(error, GitError::TooOld(_)), "{error:?}");
}

/// (what the pinned git answers, the error discovery returns).
#[test]
fn an_override_without_a_usable_version_is_rejected() {
    type Expected = fn(&GitError) -> bool;
    assert_eq!(GitVersion::parse("this is not git version output\n"), None);
    assert_eq!(GitVersion::parse("\u{fffd}\n"), None);
    let cases: [(&str, Expected); 3] = [
        (
            "2.14.1",
            |error| matches!(error, GitError::TooOld(version) if version.numbers() == (2, 14, 1)),
        ),
        ("broken", |error| matches!(error, GitError::Command { .. })),
        ("garbage", |error| {
            matches!(error, GitError::Rejected { .. })
        }),
    ];
    let tmp = temp();
    for (answer, expected) in cases {
        let pinned = fake(&tmp.path().join(answer), "git", answer);
        let mut inputs = inputs(&[], Vec::new());
        inputs.override_path = Some(pinned.into());
        let error = discover_with(&inputs).expect_err(answer);
        assert!(expected(&error), "{answer}: {error:?}");
    }
}

#[test]
fn broken_candidate_falls_through_to_the_next() {
    let tmp = temp();
    let broken = tmp.path().join("broken");
    let working = tmp.path().join("working");
    fake(&broken, "git", "broken");
    let good = fake(&working, "git", "2.43.0");

    let git = discover_with(&inputs(&[&broken, &working], Vec::new())).expect("working");
    assert_eq!(git.path, good);
}

#[test]
fn old_candidate_is_skipped_for_a_newer_one() {
    let tmp = temp();
    let old = tmp.path().join("old");
    let new = tmp.path().join("new");
    fake(&old, "git", "2.9.5");
    let good = fake(&new, "git", "2.43.0");

    let git = discover_with(&inputs(&[&old, &new], Vec::new())).expect("newer");
    assert_eq!(git.path, good);
}

#[test]
fn only_old_candidates_report_too_old() {
    let tmp = temp();
    fake(tmp.path(), "git", "2.9.5");

    let error = discover_with(&inputs(&[tmp.path()], Vec::new())).expect_err("too old");
    assert!(
        matches!(&error, GitError::TooOld(version) if version.raw == "2.9.5"),
        "{error:?}"
    );
}

#[cfg(unix)]
#[test]
fn simulated_windows_layout_uses_git_exe_and_fallbacks() {
    let tmp = temp();
    let path_dir = tmp.path().join("path");
    fake(&path_dir, "git", "2.43.0");
    fake(&path_dir, "git.cmd", "2.43.0");
    let program_files_git = fake(
        &tmp.path().join("Program Files").join("Git").join("cmd"),
        "git.exe",
        "2.43.0.windows.1",
    );

    let inputs = DiscoverInputs {
        override_path: None,
        path_var: Some(env::join_paths([&path_dir]).expect("PATH")),
        exe_name: "git.exe",
        fallbacks: vec![program_files_git.clone()],
        skip_paths: Vec::new(),
    };
    let git = discover_with(&inputs).expect("Git for Windows fallback");
    assert_eq!(git.path, program_files_git);
    assert_eq!(git.version.raw, "2.43.0.windows.1");
    assert_eq!(git.version.numbers(), (2, 43, 0));
}

fn child_path(path_git_dir: &Path) -> OsString {
    let mut path = OsString::from(path_git_dir);
    #[cfg(unix)]
    path.push(":/usr/bin:/bin");
    #[cfg(windows)]
    {
        path.push(";");
        path.push(std::env::var_os("PATH").unwrap_or_default());
    }
    path
}

fn reexec_child(relative: &str, cwd: &Path, path_git_dir: &Path) -> std::process::Output {
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    Command::new(env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "child_relative_override_runs_the_git_in_the_start_directory",
            "--include-ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_OVERRIDE_VAR, relative)
        .env(CHILD_CWD_VAR, cwd)
        .env(CHILD_PATH_GIT_VAR, path_git_dir)
        // `Command::new("git")` searches the process PATH, not DiscoverInputs.
        // System directories stay so the fake script can run `cat`, with the
        // decoy git directory first.
        .env("PATH", child_path(path_git_dir))
        .env_remove(OVERRIDE_VAR)
        .output()
        .expect("spawn child test")
}

/// Bare `git` has no slash. Discovery anchors it, like `./git`, to the
/// directory it runs in, so the executable there (`2.43.0`) wins over a
/// different git on PATH, and the stored program is absolute.
#[test]
fn a_relative_override_runs_the_git_in_the_start_directory() {
    let tmp = temp();
    let cwd = tmp.path().join("cwd");
    let path_dir = tmp.path().join("path");
    fake(&cwd, "git", "2.43.0");
    fake(&path_dir, "git", "2.40.0");

    let relatives: &[&str] = if cfg!(windows) {
        &["git.exe", "./git.exe"]
    } else {
        &["git", "./git"]
    };
    for relative in relatives {
        let output = reexec_child(relative, &cwd, &path_dir);
        common::child::assert_child_ok(&output, &format!("CTHULHU_GIT={relative}"));
    }
}

#[test]
#[ignore = "helper run by a_relative_override_runs_the_git_in_the_start_directory; chdir is not allowed in the parent test process"]
fn child_relative_override_runs_the_git_in_the_start_directory() {
    let Some(cwd) = env::var_os(CHILD_CWD_VAR) else {
        return;
    };
    let path_dir = env::var_os(CHILD_PATH_GIT_VAR).expect("PATH git dir");
    let relative = env::var_os(CHILD_OVERRIDE_VAR).expect("relative override");
    env::set_current_dir(&cwd).expect("chdir");
    let expected = dunce::canonicalize(Path::new(&relative)).expect("canon cwd git");
    // The window leaves that directory on Windows, here for the one with
    // the other git. A folder that is gone is passed over.
    let gone = Path::new(&cwd).join("gone");
    assert!(
        cthulhu_git::git::leave_start_directory(&[gone, PathBuf::from(&path_dir)]),
        "no folder was entered"
    );
    assert_eq!(
        dunce::canonicalize(".").expect("canon cwd"),
        dunce::canonicalize(&path_dir).expect("canon PATH git dir")
    );

    let mut inputs = inputs(&[], Vec::new());
    inputs.override_path = Some(relative.clone());
    inputs.path_var = Some(path_dir);
    let git = discover_with(&inputs).expect("relative override");

    assert!(
        git.path.is_absolute(),
        "a relative override must be stored absolute, got {}",
        git.path.display()
    );
    assert_eq!(
        dunce::canonicalize(&git.path).expect("canon stored"),
        expected
    );
    assert_eq!(
        git.version.raw,
        "2.43.0",
        "CTHULHU_GIT={relative:?} must run the git in the directory where it was discovered (2.43.0), not the different git on PATH (2.40.0); got {} from {}",
        git.version.raw,
        git.path.display()
    );
}

#[cfg(unix)]
fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().expect("file name").to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

#[cfg(unix)]
#[test]
#[ignore = "helper run by a fake git, as in a_timed_out_version_probe_stops_its_setsid_grandchild; setsid and sleep"]
fn harness_setsid_sleeper() {
    let Ok(path) = std::env::var(common::SETSID_PIDFILE_VAR) else {
        return;
    };
    common::become_setsid_sleeper(Path::new(&path));
}

#[cfg(unix)]
#[test]
fn a_timed_out_version_probe_stops_its_setsid_grandchild() {
    let tmp = temp();
    let pinned = fake(tmp.path(), "git", "setsid");
    let recorded = sidecar(&pinned, ".setsid");
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let inputs = DiscoverInputs {
            override_path: Some(pinned.into()),
            path_var: None,
            exe_name: "git",
            fallbacks: Vec::new(),
            skip_paths: Vec::new(),
        };
        let _ = tx.send(discover_with(&inputs));
    });

    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Err(GitError::TimedOut { .. })) => {}
        Ok(Err(other)) => panic!("an override that calls setsid must time out, got {other:?}"),
        Ok(Ok(git)) => panic!(
            "CTHULHU_GIT whose --version calls setsid returned a version ({}); the probe budget is 1s",
            git.version.raw
        ),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            panic!("setsid grandchild kept discovery running after 5s; the probe timeout is 1s")
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            panic!("discovery thread ended without a result");
        }
    }
    common::assert_recorded_pid_is_dead(&recorded);
}

/// A helper that leaves git's group and keeps stderr open, as ssh's
/// `ControlPersist` master can, does not cost a git that succeeded its
/// output. A git that failed still fails: its stderr would say why. A
/// helper that holds stdout fails even a git that succeeded: what it read
/// may be cut short.
#[cfg(unix)]
#[test]
fn a_git_whose_stderr_a_setsid_helper_holds_returns_its_output_if_it_succeeded() {
    // (case, the stream the helper holds, git's exit code, the output comes back)
    const CASES: [(&str, &str, u8, bool); 3] = [
        ("git succeeds", "stderr-held", 0, true),
        ("git fails", "stderr-held", 1, false),
        ("stdout held, git succeeds", "stdout-held", 0, false),
    ];
    for (case, held, exit, returned) in CASES {
        let tmp = temp();
        let pinned = fake(tmp.path(), "git", held);
        fs::write(sidecar(&pinned, ".exit"), exit.to_string()).expect("exit file");
        let helper = sidecar(&pinned, ".setsid");
        let git = discover_with(&DiscoverInputs {
            override_path: Some(pinned.into()),
            path_var: None,
            exe_name: "git",
            fallbacks: Vec::new(),
            skip_paths: Vec::new(),
        })
        .unwrap_or_else(|error| panic!("{case:?}: the fake answers --version: {error}"));
        let result = git.run(tmp.path(), &["status"]);
        stop_recorded(&helper);
        match result {
            Ok(output) if returned => {
                assert_eq!(output.stdout, b"the whole answer\n", "{case:?}");
            }
            Err(_) if !returned => {}
            other => panic!("{case:?}: {other:?}"),
        }
    }
}

/// Stops the sleeper a fake git recorded, so it does not outlive the test.
#[cfg(unix)]
fn stop_recorded(path: &Path) {
    let pid = fs::read_to_string(path)
        .ok()
        .and_then(|text| text.trim().parse::<i32>().ok())
        .filter(|pid| *pid > 1)
        .and_then(rustix::process::Pid::from_raw);
    if let Some(pid) = pid {
        let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
    }
}

#[cfg(unix)]
#[test]
fn a_silent_git_on_path_is_skipped_for_the_next_one() {
    let tmp = temp();
    let slow_dir = tmp.path().join("slow");
    let fast_dir = tmp.path().join("fast");
    let slow = fake(&slow_dir, "git", "sleep");
    let fast = fake(&fast_dir, "git", "2.43.0");
    let inputs = inputs(&[&slow_dir, &fast_dir], Vec::new());
    let fast_path = fast.clone();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(discover_with(&inputs).map(|git| git.path));
    });
    // `tmp` stays here so the sleeper pid file is not deleted before the assert.
    // The probe budget is 1s. Five seconds leaves room for `/bin/ps` while
    // the timed-out candidate is reaped.

    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(path)) => {
            assert_eq!(
                path, fast_path,
                "discover_with should use the later git that answers --version promptly"
            );
            common::assert_recorded_pid_is_dead(&sidecar(&slow, ".sleeper"));
        }
        Ok(Err(error)) => panic!("discover_with failed: {error}"),
        Err(mpsc::RecvTimeoutError::Timeout) => panic!(
            "discover_with still running after 5s while probing a git --version that sleeps; the probe budget is 1s and a later candidate is good"
        ),
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            panic!("discover thread exited without a result");
        }
    }
    drop(tmp);
}
