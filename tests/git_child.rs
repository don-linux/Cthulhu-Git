//! The environment of a git child, the error when it cannot start, the kill
//! when it does not end, and what is left running when it does.
//!
//! The fake git is a script planted with `write_executable` in a temp
//! directory of its own. What it records goes next to it, at `$0.<suffix>`.

use std::fs;
use std::path::PathBuf;

use cthulhu_git::git::{Git, GitError, GitVersion};
use tempfile::TempDir;

#[cfg(unix)]
#[path = "common/child.rs"]
mod child;
#[cfg(unix)]
#[path = "common/executable.rs"]
mod executable;

#[cfg(unix)]
use std::path::Path;
#[cfg(unix)]
use std::process::Command;
#[cfg(unix)]
use std::time::{Duration, Instant};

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

/// A git that runs `body`, a shell script, planted at `git` in `dir`.
#[cfg(unix)]
fn fake_git(dir: &Path, body: &str) -> Git {
    let path = dir.join("git");
    executable::write_executable(&path, &format!("#!/bin/sh\n{body}\n"));
    sample_git(path)
}

#[cfg(unix)]
#[test]
fn a_git_child_keeps_what_the_user_set_and_fills_in_the_rest() {
    const LAZY: &str = "GIT_NO_LAZY_FETCH";
    const ASKPASS: &str = "SSH_ASKPASS_REQUIRE";
    // (variable, the parent's value, what the git of a read and of a write
    // see: GIT_NO_LAZY_FETCH, the protocols it may use, SSH_ASKPASS_REQUIRE).
    // A read may use none unless the parent turned GIT_NO_LAZY_FETCH off: git
    // before 2.45 does not read that name. A write connects anyway, and a
    // partial clone needs it to.
    for (name, preset, seen) in [
        (LAZY, None, "1||force unset|unset|force"),
        (LAZY, Some("keep-me"), "keep-me||force keep-me|unset|force"),
        (LAZY, Some("1"), "1||force 1|unset|force"),
        (LAZY, Some("0"), "0|unset|force 0|unset|force"),
        (LAZY, Some("False"), "False|unset|force False|unset|force"),
        (LAZY, Some(""), "||force |unset|force"),
        // Git reads any integer that is zero as false, and any other as true.
        (
            LAZY,
            Some(" -0x0k"),
            " -0x0k|unset|force  -0x0k|unset|force",
        ),
        (LAZY, Some("010"), "010||force 010|unset|force"),
        (ASKPASS, Some("never"), "1||never unset|unset|never"),
    ] {
        #[expect(
            clippy::disallowed_methods,
            reason = "this program is not git; repository commands are built in git::exec"
        )]
        let mut command = Command::new(std::env::current_exe().expect("test binary"));
        command
            .args([
                "--exact",
                "child_records_the_git_environment",
                "--include-ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .env_remove(LAZY)
            .env_remove(ASKPASS)
            .env("CTHULHU_EXPECT_ENV", seen);
        if let Some(value) = preset {
            command.env(name, value);
        }
        let output = command.output().expect("spawn child test");
        child::assert_child_ok(&output, &format!("{name} preset {preset:?}"));
    }
}

#[cfg(unix)]
#[test]
#[ignore = "helper run by a_git_child_keeps_what_the_user_set_and_fills_in_the_rest"]
fn child_records_the_git_environment() {
    let expected = std::env::var("CTHULHU_EXPECT_ENV").expect("parent sets the expected value");
    let tmp = TempDir::with_prefix("cthulhu-record-").expect("temp dir");
    let git = fake_git(
        tmp.path(),
        r#"printf '%s|%s|%s' "${GIT_NO_LAZY_FETCH-unset}" "${GIT_ALLOW_PROTOCOL-unset}" "${SSH_ASKPASS_REQUIRE-unset}" > "$0.env""#,
    );
    // A write refuses a folder without one.
    fs::create_dir(tmp.path().join(".git")).expect("a .git folder");

    let recorded = || fs::read_to_string(tmp.path().join("git.env")).expect("recorded");
    git.run(tmp.path(), &["status"]).expect("run fake git");
    let read = recorded();
    git.require_ok_online(tmp.path(), &["switch"])
        .expect("run fake git");
    assert_eq!(format!("{read} {}", recorded()), expected);
}

/// A job that a hook puts in the background, and the daemon the credential
/// cache starts, outlive git, as they do in a terminal. Both close git's
/// output, so git's answer does not wait for them.
#[cfg(unix)]
#[test]
fn a_job_git_leaves_in_the_background_is_not_stopped() {
    let tmp = TempDir::with_prefix("cthulhu-background-").expect("temp dir");
    let git = fake_git(
        tmp.path(),
        r#"(sleep 1; echo done > "$0.done") >/dev/null 2>&1 &"#,
    );
    git.run(tmp.path(), &["status"]).expect("run fake git");

    let done = tmp.path().join("git.done");
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done.exists() {
        assert!(
            Instant::now() < deadline,
            "the background job was stopped with git"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A git out of time is asked to end first, with what it started, and what
/// ignores that is killed, also outside git's group.
#[cfg(unix)]
#[test]
fn a_git_out_of_time_is_asked_to_end_before_it_is_killed() {
    let exe = std::env::current_exe().expect("test binary");
    let exe = exe.to_str().expect("UTF-8 path");
    let polite = r#"trap 'echo asked > "$0.asked"; exit 0' TERM"#;
    // (case, script, whether git had time to clean up)
    let cases = [
        (
            "git cleans up",
            format!("{polite}\nsleep 30 & echo $! > \"$0.pid\"\nwait"),
            true,
        ),
        (
            "git ignores the request",
            "trap '' TERM\nsleep 30 & echo $! > \"$0.pid\"\nwait".to_owned(),
            false,
        ),
        (
            "a helper outside the group ignores it",
            format!(
                "CTHULHU_STUBBORN=\"$0.pid\" '{exe}' --exact stubborn_helper --include-ignored >/dev/null 2>&1 &\nwait"
            ),
            false,
        ),
    ];
    for (case, body, asked) in cases {
        let tmp = TempDir::with_prefix("cthulhu-asked-").expect("temp dir");
        let git = fake_git(tmp.path(), &body);
        let result = git.run_for(tmp.path(), &["add"], Duration::from_millis(1500));
        assert!(
            matches!(result, Err(GitError::TimedOut { .. })),
            "{case:?}: {result:?}"
        );
        assert_eq!(tmp.path().join("git.asked").exists(), asked, "{case:?}");
        let pid = fs::read_to_string(tmp.path().join("git.pid")).expect(case);
        let pid = rustix::process::Pid::from_raw(pid.trim().parse().expect(case)).expect(case);
        let deadline = Instant::now() + Duration::from_secs(10);
        while rustix::process::test_kill_process(pid).is_ok() {
            assert!(
                Instant::now() < deadline,
                "{case:?}: the helper outlived git"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[cfg(unix)]
#[test]
#[ignore = "helper run by a_git_out_of_time_is_asked_to_end_before_it_is_killed"]
fn stubborn_helper() {
    use std::os::unix::process::CommandExt;
    let Some(record) = std::env::var_os("CTHULHU_STUBBORN") else {
        return;
    };
    rustix::process::setsid().expect("setsid");
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; it is a helper that ignores SIGTERM"
    )]
    let error = Command::new("/bin/sh")
        .args(["-c", r#"trap '' TERM; echo $$ > "$0"; exec sleep 30"#])
        .arg(record)
        .exec();
    panic!("{error}");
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

/// A git that cannot start in a folder that is fine is git's own failure, with
/// the same two errors a missing or a closed folder gives.
#[cfg(unix)]
#[test]
fn a_git_that_cannot_start_is_not_blamed_on_the_folder() {
    use std::io::ErrorKind;
    use std::os::unix::fs::PermissionsExt;

    let tmp = TempDir::with_prefix("cthulhu-no-start-").expect("temp dir");
    // (case, script, mode, the error of the spawn)
    let cases = [
        (
            "its interpreter is missing",
            "#!/no/such/interpreter\n",
            0o755,
            ErrorKind::NotFound,
        ),
        (
            "it may not be run",
            "#!/bin/sh\n",
            0o644,
            ErrorKind::PermissionDenied,
        ),
    ];
    for case @ (_, script, mode, kind) in cases {
        let program = tmp.path().join(format!("git-{mode:o}"));
        executable::write_executable(&program, script);
        fs::set_permissions(&program, fs::Permissions::from_mode(mode)).expect("mode");
        let error = sample_git(program)
            .run(tmp.path(), &["status"])
            .expect_err("a git that cannot start");
        assert!(
            matches!(&error, GitError::Spawn(reason) if reason.kind() == kind),
            "{case:?}: {error:?}"
        );
    }
}

/// The timeout kills git and what it started: here cmd.exe and the ping it
/// waits for. A live process keeps its working folder open, so the folder can
/// be removed only once both are gone. cmd.exe skips the hardening flags in
/// front of `/c`: none of them holds a `/`.
#[cfg(windows)]
#[test]
fn a_hung_git_is_killed_with_its_children_after_the_timeout() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    const PING: [&str; 4] = ["ping", "-n", "60", "127.0.0.1"];
    let cmd = PathBuf::from(std::env::var_os("ComSpec").expect("ComSpec names cmd.exe"));
    let tmp = TempDir::with_prefix("cthulhu-hung-git-").expect("temp dir");
    let held = tmp.path().join("held");
    fs::create_dir(&held).expect("working folder");

    // Control: a ping that is still running holds its working folder.
    #[expect(
        clippy::disallowed_methods,
        reason = "the control is ping started by hand, not a git child"
    )]
    let mut control = Command::new(PING[0])
        .args(&PING[1..])
        .current_dir(&held)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn the control ping");
    let mut ready = String::new();
    BufReader::new(control.stdout.take().expect("piped stdout"))
        .read_line(&mut ready)
        .expect("control output");
    let removed = fs::remove_dir(&held);
    let _ = control.kill();
    let _ = control.wait();
    assert!(
        removed.is_err(),
        "control: the folder of a running ping was removed"
    );

    let git = sample_git(cmd);
    let cwd = held.clone();
    let (sender, result) = mpsc::channel();
    thread::spawn(move || {
        let args: Vec<&str> = ["/c"].into_iter().chain(PING).collect();
        let _ = sender.send(git.run_for(&cwd, &args, Duration::from_secs(1)));
    });
    match result.recv_timeout(Duration::from_secs(20)) {
        Ok(Err(GitError::TimedOut { .. })) => {}
        Ok(other) => panic!("a git that never exits must time out, got {other:?}"),
        Err(error) => panic!("the timed-out git pinned the caller: {error}"),
    }
    // Hang limit: the folder frees when both are gone, which may lag the kill.
    let deadline = Instant::now() + Duration::from_secs(10);
    while let Err(error) = fs::remove_dir(&held) {
        assert!(
            Instant::now() < deadline,
            "cmd.exe or its ping outlived the timeout and holds its folder: {error}"
        );
        thread::sleep(Duration::from_millis(50));
    }
}
