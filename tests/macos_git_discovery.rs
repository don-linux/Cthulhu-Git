//! The argv and environment of a git child, the error when it cannot start,
//! and the kill when it does not end.
//!
//! Fake executables are symlinks to a script written in the test's temp
//! directory before anything is spawned. Each link has its own sidecar, so
//! two tests never exec a file the other is writing.

use std::fs;
use std::path::PathBuf;

use cthulhu_git::git::{Git, GitError, GitVersion};
use tempfile::TempDir;

#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};
#[cfg(unix)]
use std::path::Path;
#[cfg(unix)]
use std::process::Command;

#[cfg(unix)]
const SCRIPT: &str = r#"#!/bin/sh
if [ -f "$0.lazy" ]; then
  if [ -n "${GIT_NO_LAZY_FETCH+x}" ]; then
    printf '%s' "$GIT_NO_LAZY_FETCH" > "$(cat "$0.lazy")"
  else
    : > "$(cat "$0.lazy")"
  fi
fi
if [ -f "$0.argv" ]; then
  : > "$(cat "$0.argv")"
  for arg in "$@"; do
    printf '%s\0' "$arg" >> "$(cat "$0.argv")"
  done
fi
exit 0
"#;

fn sample_git(path: PathBuf) -> Git {
    Git {
        path,
        version: GitVersion {
            major: 2,
            minor: 43,
            patch: 0,
            raw: "2.43.0".to_owned(),
        },
    }
}

#[cfg(unix)]
fn write_script(dir: &Path) -> PathBuf {
    let path = dir.join("fake-git.sh");
    fs::write(&path, SCRIPT).expect("write fake git script");
    let mut permissions = fs::metadata(&path).expect("script metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("chmod fake git script");
    path
}

#[cfg(unix)]
fn sidecar(link: &Path, suffix: &str) -> PathBuf {
    let mut name = link.file_name().expect("link name").to_os_string();
    name.push(suffix);
    link.with_file_name(name)
}

#[cfg(unix)]
fn link_fake(dir: &Path, script: &Path) -> PathBuf {
    fs::create_dir_all(dir).expect("fake dir");
    let path = dir.join("git");
    symlink(script, &path).expect("symlink fake git");
    path
}

/// fsmonitor is turned off with an empty value. `false` is read as a hook
/// program by Git 2.16–2.35, which then runs a command named `false` on every
/// index read; empty means "off" in every version.
#[cfg(unix)]
#[test]
fn fsmonitor_is_turned_off_with_an_empty_value() {
    let recorded = record_git_run(&["status"]);
    assert!(
        recorded
            .argv
            .windows(2)
            .any(|pair| pair == ["-c", "core.fsmonitor="]),
        "argv was {:?}",
        recorded.argv
    );
}

#[cfg(unix)]
#[test]
fn git_no_lazy_fetch_is_set_without_overriding_a_parent_value() {
    reexec_lazy(None);
    reexec_lazy(Some("keep-me"));
}

#[cfg(unix)]
fn reexec_lazy(preset: Option<&str>) {
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    let mut command = Command::new(std::env::current_exe().expect("test binary"));
    command.args([
        "--exact",
        "child_records_git_no_lazy_fetch",
        "--include-ignored",
        "--nocapture",
        "--test-threads=1",
    ]);
    command.env("CTHULHU_EXPECT_LAZY", preset.unwrap_or("1"));
    match preset {
        Some(value) => {
            command.env("GIT_NO_LAZY_FETCH", value);
        }
        None => {
            command.env_remove("GIT_NO_LAZY_FETCH");
        }
    }
    let output = command.output().expect("spawn child test");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "preset {preset:?} child failed:\n{stdout}\n{stderr}"
    );
    assert!(
        stdout.contains("1 passed"),
        "preset {preset:?} child did not run:\n{stdout}\n{stderr}"
    );
}

#[cfg(unix)]
#[test]
#[ignore = "helper run by git_no_lazy_fetch_is_set_without_overriding_a_parent_value"]
fn child_records_git_no_lazy_fetch() {
    let expected = std::env::var("CTHULHU_EXPECT_LAZY").expect("parent sets the expected value");
    let recorded = record_git_run(&["status"]);
    assert_eq!(recorded.lazy, expected);
}

#[cfg(unix)]
struct Recorded {
    argv: Vec<String>,
    lazy: String,
}

#[cfg(unix)]
fn record_git_run(args: &[&str]) -> Recorded {
    let tmp = TempDir::with_prefix("cthulhu-record-").expect("temp dir");
    let script = write_script(tmp.path());
    let dir = tmp.path().join("bin");
    let link = link_fake(&dir, &script);
    let lazy_file = tmp.path().join("lazy");
    let argv_file = tmp.path().join("argv");
    fs::write(sidecar(&link, ".lazy"), lazy_file.display().to_string()).expect("lazy sidecar");
    fs::write(sidecar(&link, ".argv"), argv_file.display().to_string()).expect("argv sidecar");

    let git = sample_git(link);
    let output = git.run(tmp.path(), args).expect("run fake git");
    assert!(output.status.success(), "{}", output.stderr);

    let argv_bytes = fs::read(&argv_file).expect("argv log");
    let argv = argv_bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8(part.to_vec()).expect("argv utf-8"))
        .collect();
    Recorded {
        argv,
        lazy: fs::read_to_string(&lazy_file).expect("lazy log"),
    }
}

#[test]
fn missing_workdir_is_not_a_spawn_error() {
    let tmp = TempDir::with_prefix("cthulhu-missing-cwd-").expect("temp dir");
    let program = tmp
        .path()
        .join(if cfg!(windows) { "git.exe" } else { "git" });
    // Never run: the missing folder is refused before the spawn.
    fs::write(&program, b"").expect("program");
    let gone = tmp.path().join("gone");
    fs::create_dir(&gone).expect("workdir");
    fs::remove_dir(&gone).expect("delete workdir");

    let error = sample_git(program)
        .run(&gone, &["status"])
        .expect_err("deleted workdir");
    assert!(
        matches!(error, GitError::NotADirectory(ref path) if path == &gone),
        "{error:?}"
    );

    let missing = tmp.path().join("no-such-git");
    let missing_error = sample_git(missing)
        .run(tmp.path(), &["status"])
        .expect_err("missing git");
    assert!(
        matches!(missing_error, GitError::Spawn(ref io) if io.kind() == std::io::ErrorKind::NotFound),
        "a missing git binary must stay a spawn error, got {missing_error:?}"
    );
}

/// Windows has no process group here: the timeout kills git itself. cmd's
/// `for /l` with a zero step loops inside cmd.exe, so no grandchild holds the
/// pipes. A live process keeps its working folder open, so the folder can be
/// removed only once cmd.exe is gone. cmd.exe skips the hardening flags in
/// front of `/c`: none of them holds a `/`.
#[cfg(windows)]
#[test]
fn a_hung_git_is_killed_after_the_timeout() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    const SPIN: [&str; 7] = ["for", "/l", "%i", "in", "(1,0,1)", "do", "@rem"];
    let cmd = PathBuf::from(std::env::var_os("ComSpec").expect("ComSpec names cmd.exe"));
    let tmp = TempDir::with_prefix("cthulhu-hung-git-").expect("temp dir");
    let held = tmp.path().join("held");
    fs::create_dir(&held).expect("working folder");

    // Control: a cmd.exe that is still running holds its working folder.
    #[expect(
        clippy::disallowed_methods,
        reason = "the control is cmd.exe started by hand, not a git child"
    )]
    let mut control = Command::new(&cmd)
        .args(["/c", "echo", "ready&"])
        .args(SPIN)
        .current_dir(&held)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn the control cmd.exe");
    let mut ready = String::new();
    BufReader::new(control.stdout.take().expect("piped stdout"))
        .read_line(&mut ready)
        .expect("control output");
    let removed = fs::remove_dir(&held);
    let _ = control.kill();
    let _ = control.wait();
    assert!(
        removed.is_err(),
        "control: the folder of a running cmd.exe was removed"
    );

    let git = sample_git(cmd);
    let cwd = held.clone();
    let (sender, result) = mpsc::channel();
    thread::spawn(move || {
        let args: Vec<&str> = ["/c"].into_iter().chain(SPIN).collect();
        let _ = sender.send(git.run_for(&cwd, &args, Duration::from_millis(500)));
    });
    match result.recv_timeout(Duration::from_secs(10)) {
        Ok(Err(GitError::TimedOut { .. })) => {}
        Ok(other) => panic!("a git that never exits must time out, got {other:?}"),
        Err(error) => panic!("the timed-out git pinned the caller: {error}"),
    }
    // Hang limit: the folder frees when cmd.exe is gone, which may lag the kill.
    let deadline = Instant::now() + Duration::from_secs(10);
    while let Err(error) = fs::remove_dir(&held) {
        assert!(
            Instant::now() < deadline,
            "the timed-out cmd.exe still holds its working folder: {error}"
        );
        thread::sleep(Duration::from_millis(50));
    }
}
