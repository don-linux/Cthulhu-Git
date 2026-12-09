//! Adversarial discovery cases: relative overrides, version edges, and
//! simulated Windows / macOS search inputs.
//!
//! Fakes are symlinks to one shared script (unique name under
//! `CARGO_TARGET_TMPDIR`) so forking tests do not race on `ETXTBSY`.
//! These tests never change the parent process environment or cwd. The
//! relative-override cases re-exec a child when they must `chdir`.
#![cfg(unix)]

#[path = "common/mod.rs"]
mod common;

use std::env;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{OnceLock, mpsc};
use std::thread;
use std::time::Duration;

use cthulhu_git::git::{DiscoverInputs, GitError, GitVersion, OVERRIDE_VAR, discover_with};
use tempfile::TempDir;

const SCRIPT: &str = r#"#!/bin/sh
version=$(cat "$0.version")
[ "$version" = broken ] && exit 1
if [ "$version" = setsid ]; then
  CTHULHU_HARNESS_SETSID_PIDFILE="$0.setsid" @TEST_EXE@ --exact harness_setsid_sleeper --include-ignored --test-threads=1
  exit 0
fi
if [ "$version" = garbage ]; then
  printf 'this is not git version output\n'
  printf '\377\376'
  exit 0
fi
printf 'git version %s\n' "$version"
"#;

const CHILD_CWD_VAR: &str = "CTHULHU_ADV_DISCOVER_CWD";
const CHILD_PATH_GIT_VAR: &str = "CTHULHU_ADV_DISCOVER_PATH_GIT";

fn shared_script() -> &'static Path {
    static SCRIPT_PATH: OnceLock<PathBuf> = OnceLock::new();
    SCRIPT_PATH.get_or_init(|| {
        let exe = common::sh_quote(&env::current_exe().expect("test binary"));
        let body = SCRIPT.replace("@TEST_EXE@", &exe);
        common::shared_script("cthulhu-adv-discover-fake.sh", &body)
    })
}

/// Creates `dir/name` answering `git version <version>`.
///
/// `"broken"` exits 1. `"setsid"` re-execs this test binary, which calls `setsid(2)`
/// and sleeps 30s (pid in `git.setsid`) while the shell waits.
/// `"garbage"` prints non-version stdout (including a non-UTF-8 byte) and exits 0.
/// A version string may itself contain a trailing `\r`.
fn fake(dir: &Path, name: &str, version: &str) -> PathBuf {
    fs::create_dir_all(dir).expect("fake dir");
    let path = dir.join(name);
    fs::write(dir.join(format!("{name}.version")), version).expect("version file");
    let _ = fs::remove_file(&path);
    symlink(shared_script(), &path).expect("symlink");
    path
}

fn temp() -> TempDir {
    TempDir::with_prefix("cthulhu-adv-discover-").expect("temp dir")
}

fn inputs(path_dirs: &[&Path], fallbacks: Vec<PathBuf>) -> DiscoverInputs {
    DiscoverInputs {
        override_path: None,
        path_var: Some(env::join_paths(path_dirs).expect("joinable PATH")),
        exe_name: "git",
        fallbacks,
        skip_paths: Vec::new(),
    }
}

fn assert_child_ok(output: &std::process::Output, label: &str) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "{label} child failed:\n{stdout}\n{stderr}"
    );
    assert!(
        stdout.contains("1 passed"),
        "{label} child did not run:\n{stdout}\n{stderr}"
    );
}

fn child_path(path_git_dir: &Path) -> OsString {
    let mut path = OsString::from(path_git_dir);
    path.push(":/usr/bin:/bin");
    path
}

fn reexec_child(test_name: &str, cwd: &Path, path_git_dir: &Path) -> std::process::Output {
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    Command::new(env::current_exe().expect("test binary"))
        .args([
            "--exact",
            test_name,
            "--include-ignored",
            "--nocapture",
            "--test-threads=1",
        ])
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

/// Bare `git` has no slash. Discovery anchors it to the directory it runs in,
/// so the executable there (`2.43.0`) wins over a different git on PATH, and
/// the stored program is absolute.
#[test]
fn relative_bare_override_uses_cwd_git_not_path() {
    let tmp = temp();
    let cwd = tmp.path().join("cwd");
    let path_dir = tmp.path().join("path");
    fake(&cwd, "git", "2.43.0");
    fake(&path_dir, "git", "2.40.0");

    let output = reexec_child("child_relative_bare_override_uses_cwd_git", &cwd, &path_dir);
    assert_child_ok(&output, "bare relative override");
}

#[test]
#[ignore = "helper run by relative_bare_override_uses_cwd_git_not_path; chdir is not allowed in the parent test process"]
fn child_relative_bare_override_uses_cwd_git() {
    let Some(cwd) = env::var_os(CHILD_CWD_VAR) else {
        return;
    };
    let path_dir = env::var_os(CHILD_PATH_GIT_VAR).expect("PATH git dir");
    env::set_current_dir(&cwd).expect("chdir");

    let git = discover_with(&DiscoverInputs {
        override_path: Some(OsString::from("git")),
        path_var: Some(path_dir),
        exe_name: "git",
        fallbacks: Vec::new(),
        skip_paths: Vec::new(),
    })
    .expect("bare relative override");

    assert!(
        git.path.is_absolute(),
        "a relative override must be stored absolute, got {}",
        git.path.display()
    );
    assert_eq!(
        dunce::canonicalize(&git.path).expect("canon stored"),
        dunce::canonicalize(Path::new("git")).expect("canon cwd git")
    );
    assert_eq!(
        git.version.raw,
        "2.43.0",
        "bare CTHULHU_GIT=git must run the git in the directory where it was discovered (2.43.0), not the different git on PATH (2.40.0); got {} from {}",
        git.version.raw,
        git.path.display()
    );
}

/// A relative override that contains a slash is anchored to the directory
/// where discovery runs, then stored absolute.
#[test]
fn relative_slash_override_uses_cwd_git() {
    let tmp = temp();
    let cwd = tmp.path().join("cwd");
    let path_dir = tmp.path().join("path");
    fake(&cwd, "git", "2.43.0");
    fake(&path_dir, "git", "2.40.0");

    let output = reexec_child(
        "child_relative_slash_override_uses_cwd_git",
        &cwd,
        &path_dir,
    );
    assert_child_ok(&output, "slash relative override");
}

#[test]
#[ignore = "helper run by relative_slash_override_uses_cwd_git; chdir is not allowed in the parent test process"]
fn child_relative_slash_override_uses_cwd_git() {
    let Some(cwd) = env::var_os(CHILD_CWD_VAR) else {
        return;
    };
    let path_dir = env::var_os(CHILD_PATH_GIT_VAR).expect("PATH git dir");
    env::set_current_dir(&cwd).expect("chdir");

    let git = discover_with(&DiscoverInputs {
        override_path: Some(OsString::from("./git")),
        path_var: Some(path_dir),
        exe_name: "git",
        fallbacks: Vec::new(),
        skip_paths: Vec::new(),
    })
    .expect("slash relative override");

    assert_eq!(git.version.raw, "2.43.0", "{git:?}");
    assert!(git.path.is_absolute(), "{}", git.path.display());
    assert_eq!(
        dunce::canonicalize(&git.path).expect("canon stored"),
        dunce::canonicalize(Path::new("./git")).expect("canon cwd git")
    );
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().expect("file name").to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

fn assert_recorded_pid_is_dead(path: &Path) {
    let text = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("missing pid file {}: {error}", path.display()));
    let pid: u32 = text
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("pid in {}: {text:?}", path.display()));
    assert!(pid > 1, "refusing to treat pid {pid} as the grandchild");
    assert!(
        common::wait_dead(pid, Duration::from_secs(2)),
        "grandchild pid {pid} is still alive after the git that spawned it was stopped"
    );
}

#[test]
#[ignore = "re-exec target: setsid and sleep, started by the setsid fake git"]
fn harness_setsid_sleeper() {
    let Ok(path) = std::env::var(common::SETSID_PIDFILE_VAR) else {
        return;
    };
    common::become_setsid_sleeper(Path::new(&path));
}

#[test]
fn setsid_grandchild_of_a_timed_out_git_is_dead() {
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
            "FINDING: CTHULHU_GIT whose --version calls setsid returned a version ({}); the probe budget is 250ms",
            git.version.raw
        ),
        Err(mpsc::RecvTimeoutError::Timeout) => panic!(
            "FINDING: setsid grandchild kept discovery running after 5s; the probe timeout is 250ms"
        ),
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            panic!("discovery thread ended without a result");
        }
    }
    assert_recorded_pid_is_dead(&recorded);
}

#[test]
fn garbage_stdout_is_an_error_not_a_panic() {
    assert_eq!(GitVersion::parse("this is not git version output\n"), None);
    assert_eq!(GitVersion::parse("\u{fffd}\n"), None);

    let tmp = temp();
    let pinned = fake(tmp.path(), "git", "garbage");
    let mut inputs = inputs(&[], Vec::new());
    inputs.override_path = Some(pinned.into());
    let error = discover_with(&inputs).expect_err("garbage stdout must be an error");
    assert!(
        matches!(error, GitError::Rejected { .. }),
        "garbage stdout must be Rejected, not a panic or another variant: {error:?}"
    );
}
