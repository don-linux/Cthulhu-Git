//! The tests of `terminal.rs`, a child module of it so they reach its private
//! items.

use super::*;

#[cfg(unix)]
use alacritty_terminal::index::Line;
#[cfg(unix)]
use alacritty_terminal::vte::ansi::Processor;
#[cfg(unix)]
use egui::PointerButton::{Middle, Primary, Secondary};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

#[cfg(unix)]
use crate::ui::test_support::press;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use crate::ui::test_support::spawn::spawn_silent;

/// Each side keeps its minimum while there is room for both, and below
/// that they share the column.
#[test]
fn the_terminal_split_keeps_both_sides_usable() {
    // (case, stored fraction, usable height, terminal fraction)
    for (case, fraction, usable, expected) in [
        ("detail at its minimum", 0.9, 600.0, 0.8),
        ("terminal at its minimum", 0.1, 600.0, 80.0 / 600.0),
        ("no room", 0.7, 0.0, INITIAL_FRACTION),
        ("both minimums past half", 0.1, 100.0, 0.5),
        ("detail minimum past half", 0.95, 200.0, 0.5),
    ] {
        let got = clamp_fraction(fraction, usable);
        assert!((got - expected).abs() < 1.0e-3, "{case}: {got}");
    }

    // (case, available height, drag, detail, terminal). The rows run in
    // order on one stored fraction.
    let steps = [
        ("opened", 606.0, None, 360.0, 240.0),
        ("shorter than the splitter", 3.0, None, 0.0, 0.0),
        ("dragged up", 606.0, Some(-60.0), 300.0, 300.0),
        ("dragged down", 606.0, Some(120.0), 420.0, 180.0),
    ];
    let mut done = false;
    let _harness = egui_kittest::Harness::builder().build_ui(move |ui| {
        if std::mem::replace(&mut done, true) {
            return;
        }
        let view = ui.scope_id().with("split");
        for (case, available, drag, detail, terminal) in steps {
            if let Some(drag) = drag {
                drag_split(ui, view, available, drag);
            }
            let got = split_height(ui, view, available);
            let want = (detail, SPLITTER_HEIGHT, terminal);
            assert!(
                (got.0 - want.0).abs() < 1.0e-3 && (got.2 - want.2).abs() < 1.0e-3,
                "{case}: {got:?}, want {want:?}"
            );
        }
    });
}

/// (host, `SHELL`, the passwd shell, names to unset, the program and its
/// arguments, or `None` for the Windows shell). A relative shell would
/// resolve against the repository the terminal opens in, so it never runs.
#[test]
fn shell_argv_runs_an_absolute_shell_and_unsets_only_safe_names() {
    use HostOs::{Linux, Macos, Windows};
    type Expected = Option<(&'static str, &'static [&'static str])>;
    type Case = (
        HostOs,
        Option<&'static str>,
        Option<&'static str>,
        &'static [&'static str],
        Expected,
    );
    let env_sh: &[&str] = &["-u", "GIT_DIR", "--", "/bin/sh"];
    let mut cases: Vec<Case> = vec![
        (
            Linux,
            Some("/bin/bash"),
            None,
            &[],
            Some(("/bin/bash", &[])),
        ),
        (
            Macos,
            Some("/bin/bash"),
            None,
            &[],
            Some(("/bin/bash", &["-l"])),
        ),
        (
            Macos,
            Some("/bin/bash"),
            None,
            &["GIT_DIR", "GH_TOKEN"],
            Some((
                "/usr/bin/env",
                &["-u", "GIT_DIR", "-u", "GH_TOKEN", "--", "/bin/bash", "-l"],
            )),
        ),
        (
            Linux,
            None,
            Some("/bin/bash"),
            &["GIT_EXEC_PATH"],
            Some(("/usr/bin/env", &["-u", "GIT_EXEC_PATH", "--", "/bin/bash"])),
        ),
        (Linux, Some(""), None, &[], Some(("/bin/sh", &[]))),
        (
            Linux,
            Some("/bin/sh"),
            None,
            &["GIT_DIR;touch /tmp/x", "GH_TOKEN"],
            Some(("/usr/bin/env", &["-u", "GH_TOKEN", "--", "/bin/sh"])),
        ),
        (
            Linux,
            Some("/bin/bash"),
            None,
            &["GIT_DIR"],
            Some(("/usr/bin/env", &["-u", "GIT_DIR", "--", "/bin/bash"])),
        ),
        (
            Linux,
            Some("./sh"),
            Some("/bin/bash"),
            &[],
            Some(("/bin/bash", &[])),
        ),
        (
            Linux,
            Some("bash"),
            Some("bin/zsh"),
            &[],
            Some(("/bin/sh", &[])),
        ),
        (Windows, Some("/bin/bash"), None, &["GIT_DIR"], None),
        (Windows, Some("./sh"), None, &["GIT_DIR"], None),
    ];
    for relative in ["./sh", "bash", "bin/zsh", "../sh"] {
        cases.push((Linux, Some(relative), None, &[], Some(("/bin/sh", &[]))));
        cases.push((
            Linux,
            Some(relative),
            None,
            &["GIT_DIR"],
            Some(("/usr/bin/env", env_sh)),
        ));
    }
    for (host, shell, passwd, unset, expected) in cases {
        let case = format!("{host:?} SHELL={shell:?} passwd={passwd:?} unset={unset:?}");
        let argv = shell_argv(host, shell.map(OsStr::new), passwd, unset);
        let Some((program, args)) = expected else {
            assert_windows_shell(argv);
            continue;
        };
        let argv = argv.unwrap_or_else(|error| panic!("{case}: {error}"));
        assert_eq!(argv.program, program, "{case}");
        assert_eq!(argv.args, args, "{case}");
    }
}

fn assert_windows_shell(argv: Result<ShellArgv, TerminalError>) {
    match argv {
        Ok(argv) => {
            assert!(
                windows_path_is_absolute(&argv.program),
                "relative program {}",
                argv.program
            );
            assert_eq!(argv.args, ["-NoLogo"]);
            assert_ne!(argv.program, "powershell.exe");
        }
        Err(error) => assert!(matches!(error, TerminalError::NoPowerShell), "{error}"),
    }
}

/// (our session, the leader's, the session swept). A session that cannot
/// be read is never swept.
#[cfg(unix)]
#[test]
fn a_session_that_cannot_be_read_is_never_swept() {
    for (mine, leader, swept) in [
        (Some(7), Some(9), Some(9)),
        (Some(7), Some(7), None),
        (None, Some(9), None),
        (Some(7), None, None),
    ] {
        assert_eq!(session_to_sweep(mine, leader), swept, "{mine:?} {leader:?}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn session_from_stat_uses_the_last_paren() {
    assert_eq!(session_from_stat("12 (bash) S 1 12 99 0"), Some(99));
    assert_eq!(session_from_stat("12 (weir)d) S 1 12 42 0"), Some(42));
}

/// Pid 1 tests the guard only when the tests run as root: for anyone else,
/// CI included, the kernel refuses `kill(1, 0)` too.
#[cfg(unix)]
#[test]
fn should_signal_refuses_init_and_this_process() {
    assert!(!should_signal(0));
    assert!(!should_signal(1));
    assert!(!should_signal(std::process::id()));
}

/// (shell, the job it starts). A job started with `set -m` leaves its
/// parent and has its own process group, so it is neither a descendant of
/// the shell nor in the shell's group: only the sweep of the shell's
/// session reaches it.
#[cfg(target_os = "linux")]
#[test]
fn stop_session_kills_jobs_that_ignore_hup() {
    let cases = [
        ("/bin/sh", r#"sleep 30 & echo $! > "$1""#),
        ("bash", r#"(set -m; sleep 30 & echo $! > "$1")"#),
    ];
    for case @ (shell, job) in cases {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let sleeper = dir.path().join("sleeper");
        let leader_file = dir.path().join("leader");
        let script = format!(r#"trap '' HUP; {job}; echo $$ > "$2"; wait"#);
        #[expect(
            clippy::disallowed_methods,
            reason = "this program is not git; repository commands are built in git::exec"
        )]
        let mut child = spawn_silent(
            std::process::Command::new("setsid")
                .args([shell, "-c", &script, "sh"])
                .args([&sleeper, &leader_file]),
        );
        let leader = wait_for_pid(&leader_file);
        let sleep_pid = wait_for_pid(&sleeper);
        stop_session(leader, None);
        wait_for(&format!("{case:?}: the end of the job"), || {
            !process_is_running(sleep_pid)
        });
        wait_for(&format!("{case:?}: the end of the leader"), || {
            !process_is_running(leader)
        });
        let _ = child.wait();
    }
}

#[cfg(unix)]
#[test]
fn relative_shell_does_not_execute_a_planted_binary() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let marker = dir.path().join("marker");
    let planted = dir.path().join("sh");
    let script = format!("#!/bin/sh\ntouch '{}'\n", marker.display());
    crate::ui::test_support::harness::write_executable(&planted, &script);
    // Control: run from its folder, the planted sh leaves the marker, so
    // a missing marker below means the terminal did not run it.
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    let control = std::process::Command::new("./sh")
        .current_dir(dir.path())
        .status()
        .expect("run the planted sh");
    assert!(
        control.success() && marker.exists(),
        "the planted sh did not run: {control}"
    );
    std::fs::remove_file(&marker).expect("reset the marker");
    // The shell that starts instead is the login shell of whoever runs
    // the tests. An empty home keeps their startup files out of it: a
    // slow one outlasts the wait for the prompt.
    let home = dir.path().join("home");
    std::fs::create_dir(&home).expect("empty home");

    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "ui::terminal::tests::child_relative_shell_does_not_execute_a_planted_binary",
            "--include-ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("SHELL", "./sh")
        .env("HOME", &home)
        .env_remove("ZDOTDIR")
        .env("CTHULHU_TERMINAL_RELATIVE_SHELL_DIR", dir.path())
        .current_dir(dir.path())
        .output()
        .expect("spawn child test");
    crate::ui::test_support::harness::child::assert_child_ok(&output, "relative shell");
}

/// Re-exec target for [`relative_shell_does_not_execute_a_planted_binary`].
/// `SHELL=./sh` and the planted folder as working directory are set on this
/// process only, as when the app is started from inside the repository.
#[cfg(unix)]
#[test]
#[ignore = "helper run by relative_shell_does_not_execute_a_planted_binary"]
fn child_relative_shell_does_not_execute_a_planted_binary() {
    let Some(dir) = std::env::var_os("CTHULHU_TERMINAL_RELATIVE_SHELL_DIR") else {
        return;
    };
    let dir = PathBuf::from(dir);
    let marker = dir.join("marker");
    let ctx = egui::Context::default();
    let metrics = test_metrics();
    let started = user_shell().and_then(|argv| ShellSession::spawn(&dir, &ctx, &metrics, argv));
    let (session, closer) = match started {
        Ok(started) => started,
        Err(error) => panic!("{error}"),
    };
    let closed = thread::spawn(move || closer.run());
    // The planted script leaves the marker and prints nothing; the shell
    // that should start prints a prompt. Stop at whichever comes first.
    let mut screen = String::new();
    for _ in 0..500 {
        screen = screen_text(&session);
        if marker.exists() || !screen.trim().is_empty() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !marker.exists(),
        "relative SHELL executed the planted binary"
    );
    assert!(!screen.trim().is_empty(), "no shell printed a prompt");
    drop(session);
    let _ = closed.join();
}

/// Shutting the event loop down is not an exit alacritty reaped, so the
/// closer has to tell the strip. Otherwise it stays live and frozen.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn the_strip_learns_when_the_shell_loop_ends_without_an_exit() {
    let (_dir, ctx, session, closer) = plain_sh_in_temp();
    let _ = session.io.send(Msg::Shutdown);
    closer.run();
    assert!(
        session.poll(&ctx),
        "the strip stayed live after the shell loop ended"
    );
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn close_all_stops_the_shell_before_it_returns() {
    let (_dir, _ctx, session, closer) = plain_sh_in_temp();
    let pid = closer.pid;
    let closed = thread::spawn(move || closer.run());
    wait_for("the shell's start", || process_is_running(pid));
    close_all(
        std::iter::once(Terminal::Live(session)),
        Duration::from_secs(2),
    );
    assert!(!process_is_running(pid), "the shell was still running");
    let _ = closed.join();
}

#[cfg(target_os = "linux")]
#[test]
fn dropped_shell_kills_a_job_that_left_the_session() {
    let (dir, _ctx, session, closer) = plain_sh_in_temp();
    let control = dir.path().join("control");
    let escaped = dir.path().join("escaped");
    let shell_pid = closer.pid;
    let closed = thread::spawn(move || closer.run());

    wait_for_shell_output(&session);
    // Fork before setsid. An interactive shell makes a background job the
    // process-group leader, and setsid then returns EPERM. The parent
    // perl waits so both sleeps stay descendants of the session leader.
    let program = LEAVE_SESSION
        .replace("@@CONTROL@@", &control.display().to_string())
        .replace("@@ESCAPED@@", &escaped.display().to_string());
    session.write(program.as_bytes());

    let control_pid = wait_for_pid(&control);
    let escaped_pid = wait_for_pid(&escaped);
    assert!(
        process_is_running(control_pid),
        "control sleep was not alive"
    );
    assert!(
        process_is_running(escaped_pid),
        "setsid sleep was not alive"
    );
    assert_eq!(
        session_of(control_pid),
        session_of(shell_pid),
        "control sleep left the shell session"
    );
    assert_ne!(
        session_of(escaped_pid),
        session_of(shell_pid),
        "setsid did not leave the shell session"
    );
    assert!(
        is_descendant(escaped_pid, shell_pid),
        "setsid sleep is not a descendant of the shell"
    );
    drop(session);
    let _ = closed.join();

    wait_for("the end of the sleep that left the session", || {
        !process_is_running(escaped_pid)
    });
    wait_for("the end of the sleep in the session", || {
        !process_is_running(control_pid)
    });
}

/// A POSIX `sh` without `ENV`, the only file it reads when interactive, so
/// a test runs neither the developer's shell nor its startup files. Only
/// [`relative_shell_does_not_execute_a_planted_binary`] starts that shell.
#[cfg(unix)]
fn plain_sh() -> ShellArgv {
    let args = ["-u", "ENV", "--", "/bin/sh"];
    ShellArgv {
        program: "/usr/bin/env".to_owned(),
        args: args.map(str::to_owned).to_vec(),
    }
}

#[cfg(unix)]
fn spawn_plain_sh(dir: &Path, ctx: &egui::Context) -> (ShellSession, Closer) {
    ShellSession::spawn(dir, ctx, &test_metrics(), plain_sh())
        .unwrap_or_else(|error| panic!("{error}"))
}

/// [`spawn_plain_sh`] in a temporary folder of its own, which lives as
/// long as the folder handed back.
#[cfg(unix)]
fn plain_sh_in_temp() -> (tempfile::TempDir, egui::Context, ShellSession, Closer) {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let ctx = egui::Context::default();
    let (session, closer) = spawn_plain_sh(dir.path(), &ctx);
    (dir, ctx, session, closer)
}

#[cfg(unix)]
fn test_metrics() -> Metrics {
    Metrics {
        cols: 80,
        rows: 24,
        cell_w: 8.0,
        cell_h: 16.0,
        font: egui::FontId::monospace(14.0),
    }
}

#[cfg(target_os = "linux")]
const LEAVE_SESSION: &str = r#"/usr/bin/perl <<'END'
use POSIX;
my $control_path = "@@CONTROL@@";
my $escaped_path = "@@ESCAPED@@";
my $control = fork();
die "fork control: $!" unless defined $control;
if ($control == 0) {
    open my $fh, ">", $control_path or die $!;
    print $fh $$;
    close $fh;
    exec "/bin/sleep", "30" or die $!;
}
my $escaped = fork();
die "fork escaped: $!" unless defined $escaped;
if ($escaped == 0) {
    defined POSIX::setsid() or die "setsid: $!";
    open my $fh, ">", $escaped_path or die $!;
    print $fh $$;
    close $fh;
    exec "/bin/sleep", "30" or die $!;
}
wait();
wait();
END
"#;

#[cfg(unix)]
fn screen_text(session: &ShellSession) -> String {
    let term = session.term.lock();
    let mut text = String::new();
    for index in 0..24i32 {
        for column in 0..80 {
            text.push(term.grid()[Line(index)][Column(column)].c);
        }
        text.push('\n');
    }
    text
}

/// Waits for `done`, five seconds at most: a bound for a hung shell, not a
/// speed check.
#[cfg(unix)]
fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..500 {
        if done() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("{what} did not come in five seconds");
}

#[cfg(unix)]
fn wait_for_shell_output(session: &ShellSession) {
    wait_for("the shell's first output", || {
        !screen_text(session).trim().is_empty()
    });
}

#[cfg(target_os = "linux")]
fn parent_pid(pid: u32) -> Option<u32> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let line = text.lines().find(|line| line.starts_with("PPid:"))?;
    line["PPid:".len()..].trim().parse().ok()
}

#[cfg(target_os = "linux")]
fn is_descendant(pid: u32, ancestor: u32) -> bool {
    let mut current = pid;
    for _ in 0..16 {
        if current == ancestor {
            return true;
        }
        let Some(parent) = parent_pid(current) else {
            return false;
        };
        if parent <= 1 {
            return false;
        }
        current = parent;
    }
    false
}

#[cfg(target_os = "linux")]
fn process_is_running(pid: u32) -> bool {
    let Ok(text) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    let Some((_, rest)) = text.rsplit_once(')') else {
        return false;
    };
    let state = rest.split_whitespace().next().unwrap_or("");
    matches!(state, "R" | "S" | "D" | "T")
}

/// `/bin/ps` is absolute so `PATH` cannot select a different binary. A
/// zombie is not running: `state` starts with `Z`.
#[cfg(target_os = "macos")]
fn process_is_running(pid: u32) -> bool {
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    let Ok(ps) = std::process::Command::new("/bin/ps")
        .args(["-o", "state=", "-p", &pid.to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .output()
    else {
        return false;
    };
    let state = String::from_utf8_lossy(&ps.stdout);
    let state = state.trim();
    !state.is_empty() && !state.starts_with('Z')
}

/// A program in the terminal hears SIGHUP and has time to clean up, as vim
/// and git do. One that ignores it, or floods the screen, still ends.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn closing_the_terminal_hangs_up_before_it_kills() {
    const SAVES: &str = r"trap 'sleep 0.1; echo saved > saved; exit 0' HUP; echo $$ > job; while :; do sleep 0.05; done";
    // (case, the program, what follows it in the shell, whether it saves)
    let cases = [
        ("in the foreground", SAVES, "", true),
        ("in the background", SAVES, " &", true),
        ("in place of the shell", SAVES, "exec", true),
        (
            "ignoring SIGHUP",
            "trap '' HUP; echo $$ > job; exec sleep 30",
            "",
            false,
        ),
        ("flooding the screen", "echo $$ > job; exec yes", "", false),
    ];
    for case @ (_, program, place, saves) in cases {
        let (dir, _ctx, session, closer) = plain_sh_in_temp();
        let closed = thread::spawn(move || closer.run());
        wait_for_shell_output(&session);
        std::fs::write(dir.path().join("job.sh"), program).expect("script");
        let line = if place == "exec" {
            "exec /bin/sh job.sh\r".to_owned()
        } else {
            format!("/bin/sh job.sh{place}\r")
        };
        session.write(line);
        let job = wait_for_pid(&dir.path().join("job"));
        drop(session);
        let _ = closed.join();
        wait_for(&format!("{case:?}: the end of the job"), || {
            !process_is_running(job)
        });
        assert_eq!(dir.path().join("saved").exists(), saves, "{case:?}");
    }
}

/// Only a program in the foreground makes the terminal busy.
#[cfg(unix)]
#[test]
fn the_terminal_is_busy_while_a_program_has_the_foreground() {
    let (dir, _ctx, session, closer) = plain_sh_in_temp();
    let closed = thread::spawn(move || closer.run());
    wait_for_shell_output(&session);
    let terminal = Some(Terminal::Live(session));
    let write = |line: &str| {
        if let Some(Terminal::Live(session)) = &terminal {
            session.write(line);
        }
    };
    // (case, what is typed, the file it leaves, busy afterwards)
    let cases = [
        ("at the prompt", ": > idle\r", "idle", false),
        ("a background job", "sleep 30 & : > back\r", "back", false),
        (
            "a foreground job",
            "sh -c ': > front; exec sleep 30'\r",
            "front",
            true,
        ),
        ("interrupted", "\x03", "front", false),
    ];
    for case @ (_, line, file, busy) in cases {
        write(line);
        wait_for(&format!("{case:?}"), || {
            dir.path().join(file).exists() && is_busy(terminal.as_ref()) == busy
        });
    }
    assert!(!is_busy(None), "no terminal");
    drop(terminal);
    let _ = closed.join();
}

/// `(sleep 30 &)`: the job's parent has ended, so only the sweep of the
/// session reaches it. One that ignores SIGHUP is killed all the same.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn closing_the_terminal_stops_orphans_in_its_session() {
    // (case, what runs before the job)
    for case @ (_, before) in [
        ("a plain job", ":"),
        ("a job that ignores SIGHUP", "trap '' HUP"),
    ] {
        let (dir, _ctx, session, closer) = plain_sh_in_temp();
        let closed = thread::spawn(move || closer.run());
        wait_for_shell_output(&session);
        let record = dir.path().join("job");
        session.write(format!(
            "({before}; sleep 30 >/dev/null 2>&1 & echo $! > '{}')\r",
            record.display()
        ));
        let job = wait_for_pid(&record);
        assert!(process_is_running(job), "{case:?}: the job did not start");
        drop(session);
        let _ = closed.join();
        wait_for(&format!("{case:?}: the end of the job"), || {
            !process_is_running(job)
        });
    }
}

/// The pid a shell writes to `path`.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn wait_for_pid(path: &Path) -> u32 {
    let mut pid = 0;
    wait_for(&format!("the pid in {}", path.display()), || {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        pid = text.trim().parse().unwrap_or(0);
        pid > 1
    });
    pid
}

#[test]
fn missing_cwd_is_not_a_usable_shell_directory() {
    let missing = std::env::temp_dir().join("cthulhu-missing-cwd-does-not-exist");
    let error = ensure_cwd(&missing).expect_err("missing").to_string();
    assert!(error.contains("Cannot enter"), "{error}");
}

/// The lookup reads the environment it is given and finds an entry under
/// its first letter or, as macOS stores it, under that letter in hex.
/// `TERMINFO_DIRS` is split on `:`, which a Windows drive also holds.
#[cfg(unix)]
#[test]
fn terminfo_is_found_where_alacritty_looks() {
    const NAME: &str = "cthulhu-probe";
    // (case, variables, entries planted, found). `{}` is the scratch folder.
    type Case = (
        &'static str,
        &'static [(&'static str, &'static str)],
        &'static [&'static str],
        bool,
    );
    let cases: [Case; 9] = [
        (
            "TERMINFO, by letter",
            &[("TERMINFO", "{}/ti")],
            &["ti/c"],
            true,
        ),
        (
            "TERMINFO, in hex",
            &[("TERMINFO", "{}/ti")],
            &["ti/63"],
            true,
        ),
        (
            "~/.terminfo",
            &[("HOME", "{}/home")],
            &["home/.terminfo/c"],
            true,
        ),
        (
            "USERPROFILE without HOME",
            &[("USERPROFILE", "{}/home")],
            &["home/.terminfo/63"],
            true,
        ),
        (
            "TERMINFO hides ~/.terminfo",
            &[("TERMINFO", "{}/ti"), ("HOME", "{}/home")],
            &["home/.terminfo/c"],
            false,
        ),
        (
            "the second of TERMINFO_DIRS",
            &[("TERMINFO_DIRS", "{}/a:{}/b")],
            &["b/c"],
            true,
        ),
        (
            "PREFIX",
            &[("PREFIX", "{}/p")],
            &["p/share/terminfo/c"],
            true,
        ),
        (
            "another letter",
            &[("TERMINFO", "{}/ti")],
            &["ti/d", "ti/64"],
            false,
        ),
        ("nothing planted", &[("TERMINFO", "{}/ti")], &[], false),
    ];
    for (case, vars, planted, found) in cases {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let root = dir.path().to_str().expect("a Unicode temp dir");
        for folder in planted {
            let folder = dir.path().join(folder);
            std::fs::create_dir_all(&folder).expect("terminfo folder");
            std::fs::write(folder.join(NAME), "").expect("terminfo entry");
        }
        let var = |key: &str| {
            vars.iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| OsString::from(value.replace("{}", root)))
        };
        assert_eq!(terminfo_installed(NAME, var), found, "{case:?}");
    }
    assert!(!terminfo_installed("", |_| None), "an empty name");
}

#[cfg(unix)]
#[test]
fn the_passwd_shell_is_the_one_on_this_users_line() {
    const ROOT: &str = "root:x:0:0:root:/root:/bin/bash";
    // (case, /etc/passwd, the shell of uid 1000)
    let cases: [(&str, String, Option<&str>); 6] = [
        (
            "our line after root",
            format!("{ROOT}\nada:x:1000:1000::/home/ada:/bin/zsh"),
            Some("/bin/zsh"),
        ),
        ("only root", ROOT.to_owned(), None),
        (
            "an empty shell field",
            "ada:x:1000:1000::/home/ada:".to_owned(),
            None,
        ),
        (
            "a NIS line before ours",
            "+\nada:x:1000:1000::/home/ada:/bin/zsh".to_owned(),
            Some("/bin/zsh"),
        ),
        (
            "a uid that only starts the same",
            "ada:x:10000:1000::/home/ada:/bin/zsh".to_owned(),
            None,
        ),
        (
            "a colon in the shell",
            "ada:x:1000:1000::/home/ada:/opt/a:b/sh".to_owned(),
            Some("/opt/a:b/sh"),
        ),
    ];
    for (case, passwd, shell) in cases {
        assert_eq!(
            shell_in_passwd(&passwd, "1000").as_deref(),
            shell,
            "{case:?}"
        );
    }
}

/// The child starts in the repository, not in the folder the app was
/// started from, and is told what terminal it runs in. A runner whose
/// `TERM` and `COLORTERM` already match would not notice the app stop
/// setting them.
#[cfg(unix)]
#[test]
fn the_shell_starts_in_the_repository_with_the_terminal_name_and_true_color() {
    let (dir, _ctx, session, closer) = plain_sh_in_temp();
    let closed = thread::spawn(move || closer.run());
    session.write(b"printf '%s|%s|end\\n%s|end\\n' \"$TERM\" \"$COLORTERM\" \"$(pwd -P)\"\n");
    let folder = dir.path().canonicalize().expect("canonical temp dir");
    let expected = [
        format!("{}|truecolor|end", shell_env()["TERM"]),
        format!("{}|end", folder.display()),
    ];
    let started = std::time::Instant::now();
    while !expected
        .iter()
        .all(|line| screen_text(&session).contains(line))
    {
        assert!(
            started.elapsed() <= Duration::from_secs(5),
            "no {expected:?} on the screen\n{}",
            screen_text(&session)
        );
        thread::sleep(Duration::from_millis(20));
    }
    drop(session);
    let _ = closed.join();
}

#[cfg(unix)]
#[test]
fn shell_program_ignores_non_unicode_shell() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    let raw = OsString::from_vec(vec![0xff]);
    assert_eq!(
        shell_argv(HostOs::Linux, Some(raw.as_os_str()), None, &[])
            .expect("argv")
            .program,
        "/bin/sh"
    );
}

fn grid_metrics(cols: usize, rows: usize, cell_w: f32, cell_h: f32) -> Metrics {
    Metrics {
        cols,
        rows,
        cell_w,
        cell_h,
        font: FontId::monospace(14.0),
    }
}

/// Every side at least one, and each product within alacritty's `u16`.
/// `resize` sends `window_size` as it is, and alacritty exits the process
/// if the resize fails.
fn fits_alacritty(size: WindowSize) -> bool {
    let cols = u32::from(size.num_cols);
    let rows = u32::from(size.num_lines);
    let width = u32::from(size.cell_width);
    let height = u32::from(size.cell_height);
    cols >= 1
        && rows >= 1
        && width >= 1
        && height >= 1
        && u16::try_from(cols * width).is_ok()
        && u16::try_from(rows * height).is_ok()
}

#[test]
fn window_size_never_reports_a_zero_grid() {
    let metrics = grid_metrics(80, 24, 8.0, 16.0);
    for scale in [0.0_f32, -1.0, 2.0, f32::NAN, f32::INFINITY] {
        let size = window_size(&metrics, scale);
        assert!(fits_alacritty(size), "unsafe size at {scale}: {size:?}");
    }
    let empty = window_size(&grid_metrics(0, 0, 8.0, 16.0), 1.0);
    assert!(fits_alacritty(empty), "{empty:?}");

    let huge = grid_metrics(1_000, 400, 1_000.0, 1_000.0);
    let size = window_size(&huge, 10.0);
    assert!(fits_alacritty(size), "{size:?}");
    assert!(size.cell_width < 1_000, "cell width was not clamped");
}

#[test]
fn windows_shell_prefers_pwsh_then_windows_powershell() {
    // A root relative to the current drive or folder could run a planted
    // PowerShell. A UNC share is absolute.
    const ROOTS: [(&str, Option<&str>); 6] = [
        (r"\\srv\share", Some(r"\\srv\share\PowerShell\7\pwsh.exe")),
        (
            "C:/Program Files",
            Some(r"C:/Program Files\PowerShell\7\pwsh.exe"),
        ),
        ("Program Files", None),
        ("C:Program Files", None),
        (r"\Program Files", None),
        ("a", None),
    ];
    let pwsh = r"C:\Program Files\PowerShell\7\pwsh.exe";
    let powershell = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
    let both = windows_shell_argv(Some(r"C:\Program Files"), Some(r"C:\Windows"), |path| {
        path == pwsh || path == powershell
    })
    .expect("pwsh");
    assert_eq!(both.program, pwsh);
    assert_eq!(both.args, ["-NoLogo"]);
    assert_eq!(
        conpty_program(&both.program),
        r#""C:\Program Files\PowerShell\7\pwsh.exe""#
    );

    let second = windows_shell_argv(Some(r"C:\Program Files"), Some(r"C:\Windows"), |path| {
        path == powershell
    })
    .expect("powershell");
    assert_eq!(second.program, powershell);
    assert_eq!(second.args, ["-NoLogo"]);

    for (root, expected) in ROOTS {
        let found = windows_shell_argv(Some(root), Some(root), |_| true)
            .ok()
            .map(|argv| argv.program);
        assert_eq!(found.as_deref(), expected, "{root:?}");
    }

    let missing = windows_shell_argv(Some(r"C:\Program Files"), Some(r"C:\Windows"), |_| false);
    assert!(missing.is_err(), "{missing:?}");
}

#[test]
fn shell_env_names_the_terminal_and_a_locale_and_blanks_the_token_on_windows() {
    for (installed, name) in [(true, "alacritty"), (false, "xterm-256color")] {
        let env = shell_env_from(installed, None, None, None);
        assert_eq!(env["TERM"], name, "terminfo installed: {installed}");
    }

    let env = shell_env_from(false, None, None, None);
    let locale = if cfg!(target_os = "linux") {
        "C.UTF-8"
    } else {
        "en_US.UTF-8"
    };
    assert_eq!(env.get("LANG").map(String::as_str), Some(locale));
    if cfg!(windows) {
        assert_eq!(env.get("GH_TOKEN").map(String::as_str), Some(""));
        assert_eq!(env.get("GITHUB_TOKEN").map(String::as_str), Some(""));
    }

    let kept = shell_env_from(false, Some("fr_FR.UTF-8"), None, None);
    assert_eq!(kept.get("LANG"), None);
    let lc_all = shell_env_from(false, None, Some("C"), None);
    assert_eq!(lc_all.get("LANG"), None);
    let lc_ctype = shell_env_from(false, None, None, Some("en_US.UTF-8"));
    assert_eq!(lc_ctype.get("LANG"), None);
}

#[cfg(unix)]
#[test]
fn non_executable_absolute_shell_falls_through() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::TempDir::new().expect("temp dir");
    let locked = dir.path().join("locked-shell");
    let next = dir.path().join("next-shell");
    std::fs::write(&locked, "#!/bin/sh\n").expect("write locked");
    std::fs::write(&next, "#!/bin/sh\n").expect("write next");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).expect("mode 0644");
    std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755)).expect("mode 0755");
    let locked = locked.to_str().expect("utf-8 locked path");
    let next = next.to_str().expect("utf-8 next path");

    let argv = shell_argv(HostOs::Linux, Some(OsStr::new(locked)), Some(next), &[]).expect("argv");
    assert_eq!(argv.program, next);
    assert_ne!(argv.program, locked);

    let macos = chosen_unix_shell(
        HostOs::Macos,
        Some(OsStr::new(locked)),
        Some(locked),
        |path| path == "/bin/zsh" || path == "/bin/sh",
    );
    assert_eq!(macos, "/bin/zsh");

    let linux = chosen_unix_shell(
        HostOs::Linux,
        Some(OsStr::new("/no/such/shell")),
        None,
        |path| path == "/bin/sh",
    );
    assert_eq!(linux, "/bin/sh");
}

/// (clipboard, bracketed paste, bytes). An ESC would end the paste early
/// and run the rest as a command; a DEL would erase what the user saw.
#[test]
fn a_paste_types_no_control_but_tab_and_enter() {
    #[rustfmt::skip]
    let rows: [(&str, bool, &[u8]); 3] = [
        ("\x1b[201~touch pwned\r", true, b"\x1b[200~[201~touch pwned\r\x1b[201~"),
        ("a\tb\nc\r\nd", false, b"a\tb\rc\rd"),
        ("a\x7fb\u{9b}c\0d", false, b"abcd"),
    ];
    for (text, bracketed, expected) in rows {
        assert_eq!(paste_bytes(text, bracketed), expected, "{text:?}");
    }
}

#[test]
fn osc52_store_is_disabled() {
    use std::sync::Mutex;

    struct Clipboard(Arc<Mutex<Vec<String>>>);

    impl EventListener for Clipboard {
        fn send_event(&self, event: TermEvent) {
            if let TermEvent::ClipboardStore(_, text) = event {
                self.0.lock().expect("clipboard").push(text);
            }
        }
    }

    let copies = Arc::new(Mutex::new(Vec::new()));
    let grid = GridSize {
        columns: 8,
        screen_lines: 2,
    };
    let mut term = Term::new(term_config(), &grid, Clipboard(Arc::clone(&copies)));
    let mut parser = alacritty_terminal::vte::ansi::Processor::<
        alacritty_terminal::vte::ansi::StdSyncHandler,
    >::new();
    // "hi" is aGk= in standard base64.
    parser.advance(&mut term, b"\x1b]52;c;aGk=\x07");
    assert_eq!(copies.lock().expect("clipboard").as_slice(), &[""; 0]);

    let accepted = Arc::new(Mutex::new(Vec::new()));
    let mut copying = Term::new(
        TermConfig {
            osc52: Osc52::OnlyCopy,
            ..term_config()
        },
        &grid,
        Clipboard(Arc::clone(&accepted)),
    );
    let mut parser = alacritty_terminal::vte::ansi::Processor::<
        alacritty_terminal::vte::ansi::StdSyncHandler,
    >::new();
    parser.advance(&mut copying, b"\x1b]52;c;aGk=\x07");
    assert_eq!(accepted.lock().expect("clipboard").as_slice(), ["hi"]);
}

#[test]
fn retina_cell_pixels_are_rounded_points() {
    let metrics = grid_metrics(80, 24, 8.4, 16.3);
    let one = window_size(&metrics, 1.0);
    let two = window_size(&metrics, 2.0);
    assert_eq!((two.cell_width, two.cell_height), (17, 33));
    assert_eq!(two.num_cols, one.num_cols);
    assert_ne!(two.cell_width, one.cell_width);
    assert!(!same_window_size(one, two));
}

/// The program in the terminal reads the new size, not only the grid.
#[cfg(unix)]
#[test]
fn a_shell_takes_a_new_size() {
    let (_dir, _ctx, mut session, closer) = plain_sh_in_temp();
    let closed = thread::spawn(move || closer.run());
    wait_for_shell_output(&session);
    // Only the columns change, at the same scale.
    let wider = Metrics {
        cols: 100,
        ..test_metrics()
    };
    session.resize(&wider, 1.0);
    session.write(b"stty size\r");
    wait_for("stty's answer", || screen_text(&session).contains("24 100"));
    drop(session);
    let _ = closed.join();
}

/// `service` takes the shell once it has started and turns the strip into
/// its exit once the shell has gone.
#[cfg(unix)]
#[test]
fn service_adopts_the_shell_and_notices_its_exit() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let ctx = egui::Context::default();
    let shell = || Ok(plain_sh());
    let mut terminal = Some(begin_shell(&ctx, dir.path(), &test_metrics(), shell));
    wait_for("the live shell", || {
        service(&ctx, &mut terminal);
        matches!(terminal, Some(Terminal::Live(_)))
    });
    if let Some(Terminal::Live(session)) = &terminal {
        session.write(b"exit\r");
    }
    wait_for("the exit", || {
        service(&ctx, &mut terminal);
        matches!(terminal, Some(Terminal::Exited { .. }))
    });
}

/// The strip of a shell that exited offers to start it again, and only a
/// click restarts it. The settings preview shows the message, no button.
#[test]
fn an_exited_shell_offers_a_restart_only_in_the_strip() {
    const RESTART: &str = "Start shell again";
    for interactive in [true, false] {
        let mut harness = Harness::builder()
            .with_size(Vec2::new(480.0, 240.0))
            .build_ui_state(
                move |ui, restarted: &mut bool| {
                    let palette = super::super::theme::DEFAULT_THEME.palette;
                    let rect = ui.available_rect_before_wrap();
                    *restarted |= exited_prompt(ui, rect, "gone", &palette, interactive);
                },
                false,
            );
        harness.run();
        assert!(
            !*harness.state(),
            "interactive {interactive}: a restart unasked"
        );
        let buttons = harness.query_all_by_label(RESTART).count();
        assert_eq!(
            buttons,
            usize::from(interactive),
            "interactive {interactive}"
        );
        let painted = harness.output().shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "gone")
        });
        assert!(
            painted,
            "interactive {interactive}: the message is not drawn"
        );
        if interactive {
            harness.get_by_label(RESTART).click_accesskit();
            harness.run();
            assert!(*harness.state(), "the click did not restart the shell");
        }
    }
}

/// The grid holds as many whole cells as the strip fits, and at least one.
#[test]
fn the_grid_fills_the_strip_with_whole_cells() {
    // (case, the strip's size)
    let cases = [
        ("a strip", Vec2::new(640.0, 320.0)),
        ("smaller than a cell", Vec2::new(3.0, 3.0)),
        ("no room", Vec2::ZERO),
    ];
    for (case, size) in cases {
        let mut harness = Harness::new_ui_state(
            move |ui, found: &mut Option<Metrics>| {
                let rect = Rect::from_min_size(ui.max_rect().min, size);
                *found = Some(metrics(ui, rect));
            },
            None,
        );
        harness.step();
        let grid = harness.state().clone().expect("metrics");
        for (axis, cells, cell, room) in [
            ("columns", grid.cols, grid.cell_w, size.x),
            ("rows", grid.rows, grid.cell_h, size.y),
        ] {
            let used = cells as f32 * cell;
            assert!(
                cells >= 1 && (cells == 1 || used <= room) && room < used + cell,
                "{case:?}: {cells} {axis} of {cell} in {room}"
            );
        }
    }
}

/// A pid taken by another process after the shell exited is not signaled.
/// The event loop reaped the shell before this closer runs, so the stop
/// is skipped. Without that, the sleep in the recycled pid's place dies
/// from the stop instead of from the TERM this test sends afterwards.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn closing_an_exited_shell_spares_the_process_that_took_its_pid() {
    use std::os::unix::process::CommandExt;
    use std::os::unix::process::ExitStatusExt;

    let dir = tempfile::TempDir::new().expect("temp dir");
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    let mut recycled = spawn_silent(
        std::process::Command::new("/bin/sleep")
            .arg("600")
            .process_group(0),
    );
    let ctx = egui::Context::default();
    let (session, mut closer) = spawn_plain_sh(dir.path(), &ctx);
    wait_for_shell_output(&session);
    session.write(b"exit\r");
    closer.pid = recycled.id();
    let (finished, done) = mpsc::channel();
    thread::spawn(move || {
        closer.run();
        let _ = finished.send(());
    });
    let exited = done.recv_timeout(Duration::from_secs(10));
    let term = rustix::process::Signal::TERM;
    let pid = rustix::process::Pid::from_child(&recycled);
    let _ = rustix::process::kill_process(pid, term);
    let signal = recycled.wait().ok().and_then(|status| status.signal());
    drop(session);
    assert!(exited.is_ok(), "the shell did not exit");
    assert_eq!(
        signal,
        Some(term.as_raw()),
        "the pid was signaled after the shell exited"
    );
}

/// Escape, Tab and the arrows belong to the shell (vim, completion,
/// history), so they must not move focus out of the terminal. Ctrl+Tab
/// does, so the keyboard is never trapped.
#[cfg(unix)]
#[test]
fn focused_terminal_keeps_escape_tab_and_arrows_until_ctrl_tab() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let mut harness = live_strip(dir.path());
    let inside = harness.state().at(1.5, 1.5);
    click(&mut harness, inside, Primary);
    let focused = |harness: &Harness<'_, Strip>| harness.state().focused(&harness.ctx);
    assert!(focused(&harness), "a click focuses the terminal");
    assert!(
        harness.get_by_label("Terminal").is_focused(),
        "the focused terminal has no accessible name"
    );
    for key in [Key::Escape, Key::Tab, Key::ArrowUp, Key::ArrowLeft] {
        harness.key_press(key);
        harness.step();
        harness.step();
        assert!(focused(&harness), "{key:?} moved focus out of the terminal");
    }
    assert!(
        !harness.state().left,
        "the terminal reported a focus loss it kept"
    );
    for modifiers in [Modifiers::CTRL, Modifiers::CTRL | Modifiers::SHIFT] {
        harness.key_press_modifiers(modifiers, Key::Tab);
        harness.step();
        harness.step();
        assert!(
            !focused(&harness),
            "{modifiers:?}+Tab kept focus in the terminal"
        );
        // The window reads the repository again when the user leaves the shell.
        assert!(
            std::mem::take(&mut harness.state_mut().left),
            "{modifiers:?}+Tab left the terminal without saying so"
        );
        assert!(
            harness.ctx.memory(eframe::egui::Memory::focused).is_some(),
            "{modifiers:?}+Tab dropped focus instead of moving it"
        );
        click(&mut harness, inside, Primary);
    }
}

#[cfg(unix)]
#[test]
fn unset_names_ignore_values_and_names_that_are_not_unicode() {
    use std::os::unix::ffi::OsStringExt;

    let raw = |bytes: &[u8]| OsString::from_vec(bytes.to_vec());
    let vars = [
        (raw(b"GIT_DIR"), raw(b"\xff")),
        (raw(b"LANG"), raw(b"\xff")),
        (raw(b"GIT_\xff"), raw(b"x")),
        (raw(b"GITHUB_TOKEN"), raw(b"\xff")),
        (raw(b"GIT_SSH_COMMAND"), raw(b"ssh")),
        // Another variable on Unix, which git and gh never read.
        (raw(b"github_token"), raw(b"mine")),
        (raw(b"git_prompt_style"), raw(b"short")),
    ];
    assert_eq!(
        vars_to_unset(vars),
        ["ALACRITTY_WINDOW_ID", "GITHUB_TOKEN", "GIT_DIR", "WINDOWID"]
    );
}

fn prompt_on_screen(columns: usize, screen_lines: usize, bytes: &[u8]) -> Range<usize> {
    let grid = GridSize {
        columns,
        screen_lines,
    };
    let mut term = Term::new(
        term_config(),
        &grid,
        alacritty_terminal::event::VoidListener,
    );
    let mut parser = alacritty_terminal::vte::ansi::Processor::<
        alacritty_terminal::vte::ansi::StdSyncHandler,
    >::new();
    parser.advance(&mut term, bytes);
    prompt_span(&term)
}

#[test]
fn prompt_span_finds_the_prompt_rows() {
    let ten_rows = ["x"; 10].join("\r\n");
    let nine_rows = ["x"; 9].join("\r\n");
    let below_output = format!("{ten_rows}\r\n\r\n> ");
    // (case, columns, bytes the shell printed, rows of the prompt)
    let cases: [(&str, usize, &[u8], Range<usize>); 9] = [
        ("one line", 40, b"$ ", 0..1),
        ("two-line prompt", 40, b"\r\n~/repo on main\r\n> ", 1..3),
        ("a colored space", 40, b"\x1b[41m \x1b[0m\r\n>", 0..2),
        ("an inverse space", 40, b"\x1b[7m \x1b[0m\r\n>", 0..2),
        ("the rows nearest the cursor", 8, ten_rows.as_bytes(), 2..10),
        ("one row past the limit", 8, nine_rows.as_bytes(), 1..9),
        ("blank line above", 40, b"hello\r\n\r\n$ ", 2..3),
        ("a prompt below output", 40, below_output.as_bytes(), 11..12),
        ("a mark on a space", 40, " \u{301}\r\n>".as_bytes(), 0..2),
    ];
    for (case, columns, bytes, rows) in cases {
        assert_eq!(prompt_on_screen(columns, 16, bytes), rows, "{case:?}");
    }
}

/// The strip of a [`live_strip`] harness, with where it is drawn and how
/// big its cells are, so a test can point at a cell.
#[cfg(unix)]
struct Strip {
    terminal: Option<Terminal>,
    view_id: Id,
    rect: Rect,
    cell: Vec2,
    /// Each frame asks egui for a second pass, which brings no events, as
    /// a widget that changes size does.
    twice: bool,
    /// [`show`] said that the strip lost the keyboard.
    left: bool,
}

#[cfg(unix)]
impl Strip {
    /// The point `col` cells right and `row` cells down from the strip's
    /// top left corner.
    fn at(&self, col: f32, row: f32) -> Pos2 {
        self.rect.min + Vec2::new(col * self.cell.x, row * self.cell.y)
    }

    fn session(&self) -> &ShellSession {
        match &self.terminal {
            Some(Terminal::Live(session)) => session,
            _ => panic!("the shell is not live"),
        }
    }

    fn focused(&self, ctx: &egui::Context) -> bool {
        ctx.memory(|memory| memory.has_focus(focus_id(self.view_id)))
    }
}

/// A button above a live shell in `dir`.
#[cfg(unix)]
fn live_strip(dir: &Path) -> Harness<'static, Strip> {
    let cwd = dir.to_owned();
    let strip = Strip {
        terminal: None,
        view_id: Id::unique("strip test"),
        rect: Rect::NOTHING,
        cell: Vec2::ZERO,
        twice: false,
        left: false,
    };
    let mut harness = Harness::builder()
        .with_size(Vec2::new(640.0, 320.0))
        .with_step_dt(1.0 / 60.0)
        .allow_missing_glyphs()
        .build_ui_state(
            move |ui, strip: &mut Strip| {
                if strip.twice {
                    ui.ctx().request_discard("the test runs this frame twice");
                }
                let _ = ui.button("Above");
                strip.rect = ui.available_rect_before_wrap();
                let metrics = metrics(ui, strip.rect);
                strip.cell = Vec2::new(metrics.cell_w, metrics.cell_h);
                let palette = super::super::theme::DEFAULT_THEME.palette;
                // Not the developer's shell: zsh with no startup file
                // drops the first key typed before its prompt is up.
                if strip.terminal.is_none() {
                    let shell = || Ok(plain_sh());
                    strip.terminal = Some(begin_shell(ui.ctx(), &cwd, &metrics, shell));
                }
                strip.left |= show(ui, &mut strip.terminal, &cwd, strip.view_id, &palette, true);
            },
            strip,
        );
    wait_for("the live shell", || {
        harness.step();
        matches!(harness.state().terminal, Some(Terminal::Live(_)))
    });
    harness
}

/// Hover `pos`, then press and release `button` there.
#[cfg(unix)]
fn click(harness: &mut Harness<'_, Strip>, pos: Pos2, button: egui::PointerButton) {
    harness.hover_at(pos);
    press(harness, pos, button, true);
    press(harness, pos, button, false);
    harness.step();
}

/// Clicks `pos` with the middle button. `selection` is what the system has
/// selected: egui-winit brings it in the frame of the press, after it.
#[cfg(unix)]
fn middle_click(harness: &mut Harness<'_, Strip>, pos: Pos2, selection: &str) {
    harness.hover_at(pos);
    let press_event = Event::PointerButton {
        pos,
        button: Middle,
        pressed: true,
        modifiers: Modifiers::NONE,
    };
    let text = selection.to_owned();
    frame(
        harness,
        &[press_event, Event::MiddleClickPaste { pos, text }],
    );
    press(harness, pos, Middle, false);
    harness.step();
}

/// Clicks `pos` with the primary button `times` in a row.
#[cfg(unix)]
fn click_in_a_row(harness: &mut Harness<'_, Strip>, pos: Pos2, times: usize) {
    // Long enough after any other click for egui to start counting again.
    for _ in 0..30 {
        harness.step();
    }
    for _ in 0..times {
        click(harness, pos, Primary);
    }
}

/// Ends what one row sent. No report or key sequence contains it.
#[cfg(unix)]
const SENT_END: &str = "|end|";

/// A strip whose shell is `cat -v` on a raw tty, so the screen shows the
/// bytes a program would read: in the C locale, `cat` shows each byte past
/// ASCII too.
#[cfg(unix)]
fn echo_strip(dir: &std::path::Path) -> Harness<'static, Strip> {
    let mut harness = live_strip(dir);
    let inside = harness.state().at(1.5, 1.5);
    click(&mut harness, inside, Primary);
    assert!(
        harness.state().focused(&harness.ctx),
        "a click focuses the terminal"
    );
    let setup = "stty raw -echo; printf 'ready-%d' $((6 * 7)); exec env LC_ALL=C cat -v\r";
    harness.state().session().write(setup.as_bytes());
    sent_until(&harness, "ready-42");
    harness
}

/// The screen up to `end`, once it is there, from its first character
/// that is not blank.
#[cfg(unix)]
fn sent_until(harness: &Harness<'_, Strip>, end: &str) -> String {
    let mut text = String::new();
    // A bound for a hung shell, not a speed check: 500 looks 10 ms apart.
    for _ in 0..500 {
        text = {
            let term = harness.state().session().term.lock();
            term.grid().display_iter().map(|cell| cell.c).collect()
        };
        if let Some(at) = text.find(end) {
            return text[..at].trim_start().to_owned();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{end:?} never reached the screen:\n{text}");
}

/// The bytes `act` sends, as `cat -v` shows them, after the screen and
/// the input state are reset and a program set `modes`.
#[cfg(unix)]
fn sent(
    harness: &mut Harness<'_, Strip>,
    modes: &[u8],
    act: &dyn Fn(&mut Harness<'_, Strip>),
) -> String {
    {
        let Some(Terminal::Live(session)) = &mut harness.state_mut().terminal else {
            panic!("the shell is not live");
        };
        session.input = InputState::default();
        <Processor>::new().advance(&mut *session.term.lock(), b"\x1bc");
    }
    // One frame takes in the strip's focus before a program asks for it.
    harness.step();
    <Processor>::new().advance(&mut *harness.state().session().term.lock(), modes);
    act(harness);
    harness.state().session().write(SENT_END.as_bytes());
    sent_until(harness, SENT_END)
}

/// (case, modes a program set, input, what the program reads).
#[cfg(unix)]
type Row<'a> = (
    &'a str,
    &'a [u8],
    &'a dyn Fn(&mut Harness<'_, Strip>),
    &'a str,
);

/// Runs `rows` on one shell, then again with a second pass in every
/// frame, which must change nothing: it brings no events, and a paste
/// asked for in a frame is still awaited in the next.
#[cfg(unix)]
fn check_sent(rows: &[Row<'_>]) {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let mut harness = echo_strip(dir.path());
    for twice in [false, true] {
        harness.state_mut().twice = twice;
        for (case, modes, act, expected) in rows {
            let sent = sent(&mut harness, modes, act);
            assert_eq!(sent, *expected, "{case:?}, two passes a frame: {twice}");
        }
    }
}

/// Events in one frame, which ends with the last modifiers they set.
#[cfg(unix)]
fn frame(harness: &mut Harness<'_, Strip>, events: &[Event]) {
    harness.input_mut().events.extend_from_slice(events);
    harness.step();
}

/// The terminal takes what is typed, pasted, copied or cut, and leaves
/// every other event to the rest of the frame. A Cmd shortcut stays with
/// the app on macOS; elsewhere the command key is Ctrl, which the shell
/// gets.
#[test]
fn the_terminal_takes_what_is_typed_and_leaves_other_events() {
    let mac = cfg!(target_os = "macos");
    // As egui-winit reports the command key: Cmd on macOS, Ctrl elsewhere.
    let command = if mac {
        Modifiers::MAC_CMD | Modifiers::COMMAND
    } else {
        Modifiers::CTRL | Modifiers::COMMAND
    };
    // (case, event, taken)
    let cases = [
        ("text", Event::Text("a".to_owned()), true),
        (
            "composed text",
            Event::Ime(egui::ImeEvent::Commit("é".to_owned())),
            true,
        ),
        ("a paste", Event::Paste("x".to_owned()), true),
        ("copy", Event::Copy, true),
        ("cut", Event::Cut, true),
        ("a key", key_event(Key::A, Modifiers::NONE, true), true),
        ("the command key", key_event(Key::W, command, true), !mac),
        ("a pointer move", Event::PointerMoved(Pos2::ZERO), false),
        ("the window's focus", Event::WindowFocused(false), false),
    ];
    for (case, event, taken) in cases {
        assert_eq!(consumes(&event), taken, "{case:?}");
    }
}

fn key_event(key: Key, modifiers: Modifiers, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

/// Whether the last frame asked eframe for the clipboard.
#[cfg(unix)]
fn asked(harness: &Harness<'_, Strip>) -> bool {
    let commands = &harness.output().viewport_output[&egui::ViewportId::ROOT].commands;
    commands
        .iter()
        .any(|command| matches!(command, egui::ViewportCommand::RequestPaste))
}

/// What the last frame gave the system for the middle button.
#[cfg(unix)]
fn settled(harness: &Harness<'_, Strip>) -> Option<String> {
    let commands = &harness.output().platform_output.commands;
    commands.iter().find_map(|command| match command {
        egui::OutputCommand::TextSelectionSettled(text) => Some(text.clone()),
        _ => None,
    })
}

/// What the last frame put on the clipboard.
#[cfg(unix)]
fn copied(harness: &Harness<'_, Strip>) -> Option<String> {
    let commands = &harness.output().platform_output.commands;
    commands.iter().find_map(|command| match command {
        egui::OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    })
}

/// "hello", selected where the echo starts, which then overwrites it.
#[cfg(unix)]
fn select_hello(harness: &Harness<'_, Strip>) {
    let mut term = harness.state().session().term.lock();
    <Processor>::new().advance(&mut *term, b"hello\x1b[H");
    let start = Point::new(Line(0), Column(0));
    let mut selection = Selection::new(SelectionType::Simple, start, Side::Left);
    selection.update(Point::new(Line(0), Column(4)), Side::Right);
    term.selection = Some(selection);
}

/// What a program reads for the keyboard and the clipboard, on a real
/// shell.
#[cfg(unix)]
#[test]
fn keys_and_the_clipboard_send_what_xterm_sends() {
    const NONE: Modifiers = Modifiers::NONE;
    const SHIFT: Modifiers = Modifiers::SHIFT;
    const ALT: Modifiers = Modifiers::ALT;
    const CTRL: Modifiers = Modifiers::CTRL;
    let mac = cfg!(target_os = "macos");
    let held = Event::ModifiersChanged;
    let down = |key, modifiers| key_event(key, modifiers, true);
    let paste = || Event::Paste("x".to_owned());
    let copy_with = |harness: &mut Harness<'_, Strip>, events: &[Event]| {
        select_hello(harness);
        frame(harness, events);
        let expected = (!mac).then(|| "hello".to_owned());
        assert_eq!(copied(harness), expected, "{events:?}");
        // As in gnome-terminal, the selection stays after this copy.
        let kept = harness.state().session().term.lock().selection_to_string();
        assert_eq!(kept, expected, "{events:?}");
        frame(harness, &[held(NONE)]);
    };
    let composing = |text: &str| {
        Event::Ime(egui::ImeEvent::Preedit {
            text: text.to_owned(),
            active_range_chars: None,
        })
    };
    let composed = |text: &str| Event::Ime(egui::ImeEvent::Commit(text.to_owned()));
    #[rustfmt::skip]
    let rows: [Row<'_>; 23] = [
        // A dead key, then its letter.
        ("a composed accent", b"", &|h| {
            frame(h, &[composing("´")]);
            assert_eq!(h.state().session().input.composing, "´", "composing");
            frame(h, &[composing(""), composed("é")]);
            assert_eq!(h.state().session().input.composing, "", "composed");
        }, "M-CM-)"),
        ("composed with Option still down", b"", &|h| {
            frame(h, &[held(ALT), composing("~"), composed("~"), held(NONE)]);
        }, "~"),
        ("a composition given up", b"", &|h| frame(h, &[composing("´"), composing(""), composed("")]), ""),
        ("a composed Enter", b"", &|h| frame(h, &[composed("\n")]), ""),
        ("paste", b"", &|h| frame(h, &[paste()]), "x"),
        ("bracketed paste", b"\x1b[?2004h", &|h| frame(h, &[paste()]), "^[[200~x^[[201~"),
        ("copy, nothing selected", b"", &|h| frame(h, &[Event::Copy]), if mac { "" } else { "^C" }),
        ("cut", b"", &|h| frame(h, &[Event::Cut]), if mac { "" } else { "^X" }),
        // egui turns Ctrl+V into a paste on Linux and Windows.
        ("Ctrl+V", b"", &|h| {
            frame(h, &[held(CTRL), paste()]);
            frame(h, &[held(NONE)]);
        }, if mac { "x" } else { "^V" }),
        ("Ctrl+Shift+V", b"", &|h| {
            frame(h, &[held(CTRL | SHIFT), down(Key::V, CTRL | SHIFT)]);
            assert_eq!(asked(h), !mac, "Ctrl+Shift+V asks for the clipboard");
            // Shift is up before the clipboard's answer comes in.
            frame(h, &[held(CTRL), paste()]);
            frame(h, &[held(NONE)]);
        }, if mac { "^Vx" } else { "x" }),
        ("Shift+Insert", b"", &|h| {
            frame(h, &[held(SHIFT), down(Key::Insert, SHIFT)]);
            assert_eq!(asked(h), !mac, "Shift+Insert asks for the clipboard");
            frame(h, &[held(NONE), paste()]);
        }, if mac { "^[[2;2~x" } else { "x" }),
        ("Ctrl+Shift+C", b"", &|h| copy_with(h, &[held(CTRL | SHIFT), down(Key::C, CTRL | SHIFT)]), if mac { "^C" } else { "" }),
        ("Ctrl+Insert", b"", &|h| copy_with(h, &[held(CTRL), down(Key::Insert, CTRL)]), if mac { "^[[2;5~" } else { "" }),
        // With Alt it is a key for the shell, not a copy.
        ("Ctrl+Alt+Shift+C", b"", &|h| {
            frame(h, &[held(CTRL | ALT | SHIFT), down(Key::C, CTRL | ALT | SHIFT)]);
            frame(h, &[held(NONE)]);
        }, "^[^C"),
        // Ctrl+C copies once and then interrupts; Cmd+C only copies.
        ("copy twice", b"", &|h| {
            select_hello(h);
            frame(h, &[Event::Copy]);
            assert_eq!(copied(h).as_deref(), Some("hello"), "copy twice");
            frame(h, &[Event::Copy]);
            assert_eq!(copied(h).as_deref(), mac.then_some("hello"), "copy twice");
        }, if mac { "" } else { "^C" }),
        ("copy after typing", b"", &|h| {
            select_hello(h);
            frame(h, &[Event::Text("a".to_owned())]);
            frame(h, &[Event::Copy]);
            assert_eq!(copied(h), None, "copy after typing");
        }, if mac { "a" } else { "a^C" }),
        ("typing in the history", b"", &|h| {
            {
                let mut term = h.state().session().term.lock();
                <Processor>::new().advance(&mut *term, &[b'\n'; 60]);
                term.scroll_display(Scroll::Delta(5));
            }
            frame(h, &[Event::Text("a".to_owned())]);
            let offset = h.state().session().term.lock().grid().display_offset();
            assert_eq!(offset, 0, "typing in the history");
        }, "a"),
        // tmux and vim ask for focus reports.
        ("focus out and in", b"\x1b[?1004h", &|h| {
            h.get_by_label("Above").click();
            h.step();
            let inside = h.state().at(1.5, 1.5);
            click(h, inside, Primary);
        }, "^[[O^[[I"),
        ("window focus", b"\x1b[?1004h", &|h| {
            h.input_mut().focused = false;
            h.step();
            h.input_mut().focused = true;
            h.step();
        }, "^[[O^[[I"),
        // The modifiers come from the event stream, not the frame's end.
        ("Alt+b, released in its frame", b"", &|h| {
            frame(h, &[held(ALT)]);
            frame(h, &[down(Key::B, ALT), Event::Text("b".to_owned()), held(NONE)]);
        }, "^[b"),
        // egui names a key of a Russian keyboard by its place, and its
        // text by what it types.
        ("Alt and a letter that is not Latin", b"", &|h| {
            frame(h, &[held(ALT), down(Key::B, ALT), Event::Text("и".to_owned())]);
            frame(h, &[held(NONE)]);
        }, if mac { "M-PM-8" } else { "^[M-PM-8" }),
        ("an arrow in application cursor mode", b"\x1b[?1h", &|h| frame(h, &[down(Key::ArrowUp, NONE)]), "^[OA"),
        ("Ctrl+V, released in its frame", b"", &|h| frame(h, &[held(CTRL), paste(), held(NONE)]), if mac { "x" } else { "^V" }),
    ];
    check_sent(&rows);
}

/// macOS composes nothing for a widget that does not ask.
#[cfg(unix)]
#[test]
fn the_focused_terminal_asks_macos_to_compose() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let mut harness = live_strip(dir.path());
    let asks = |harness: &Harness<'_, Strip>| harness.output().platform_output.ime.is_some();
    harness.step();
    assert!(!asks(&harness), "without the keyboard");
    let inside = harness.state().at(1.5, 1.5);
    click(&mut harness, inside, Primary);
    harness.step();
    assert_eq!(
        asks(&harness),
        cfg!(target_os = "macos"),
        "with the keyboard"
    );
    frame(
        &mut harness,
        &[Event::Ime(egui::ImeEvent::Preedit {
            text: "´".to_owned(),
            active_range_chars: None,
        })],
    );
    harness.get_by_label("Above").click();
    harness.run_steps(2);
    assert!(!asks(&harness), "after leaving");
    assert_eq!(
        harness.state().session().input.composing,
        "",
        "after leaving"
    );
}

/// One wheel notch of `lines` rows at `pos`, and the frames egui spreads
/// it over. egui's smoothing sums a notch back only to within `f32`
/// error, so a notch of whole lines could fall either side of the last.
#[cfg(unix)]
fn wheel(harness: &mut Harness<'_, Strip>, pos: Pos2, lines: f32) {
    harness.hover_at(pos);
    harness.step();
    let delta = Vec2::new(0.0, lines * harness.state().cell.y);
    frame(
        harness,
        &[Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        }],
    );
    for _ in 0..30 {
        harness.step();
    }
}

/// Presses the primary button on the first cell, moves through the middle
/// ones for two frames each, and reaches the last and releases there in
/// one frame, as egui-winit often brings them.
#[cfg(unix)]
fn drag(harness: &mut Harness<'_, Strip>, cells: &[(f32, f32)]) {
    let path: Vec<Pos2> = cells
        .iter()
        .map(|&(col, row)| harness.state().at(col, row))
        .collect();
    harness.hover_at(path[0]);
    press(harness, path[0], Primary, true);
    let (&last, middle) = path[1..].split_last().expect("a drag ends somewhere");
    for &pos in middle {
        harness.hover_at(pos);
        harness.step();
        harness.step();
    }
    let modifiers = Modifiers::NONE;
    let release = Event::PointerButton {
        pos: last,
        button: Primary,
        pressed: false,
        modifiers,
    };
    frame(harness, &[Event::PointerMoved(last), release]);
}

/// What a program reads from the mouse, as the modes it set ask, on a
/// real shell. The pointer is on the cell in column 4, row 3.
#[cfg(unix)]
#[test]
fn the_mouse_reports_what_programs_ask_for() {
    let cell = |harness: &Harness<'_, Strip>| harness.state().at(3.5, 2.5);
    let sgr = b"\x1b[?1000h\x1b[?1006h".as_slice();
    let alternate = b"\x1b[?1049h".as_slice();
    let (drags, moves, xterm) = (
        b"\x1b[?1002h\x1b[?1006h".as_slice(),
        b"\x1b[?1003h\x1b[?1006h".as_slice(),
        b"\x1b[?1000h".as_slice(),
    );
    let across = |h: &mut Harness<'_, Strip>| drag(h, &[(1.5, 1.5), (4.5, 1.5), (6.5, 1.5)]);
    let (up, down) = ("^[[<64;4;3M".repeat(3), "^[[<65;4;3M".repeat(2));
    // Lines back in the history, after a notch up inside the strip and
    // one above it.
    let history = |h: &mut Harness<'_, Strip>| {
        <Processor>::new().advance(&mut *h.state().session().term.lock(), &[b'\n'; 60]);
        wheel(h, cell(h), 3.5);
        let above = h.state().at(3.5, -1.0);
        wheel(h, above, 3.5);
        let mut term = h.state().session().term.lock();
        assert_eq!(term.grid().display_offset(), 3, "the wheel in the history");
        term.scroll_display(Scroll::Bottom);
    };
    #[rustfmt::skip]
    let rows: [Row<'_>; 22] = [
        ("a notch up", sgr, &|h| wheel(h, cell(h), 3.5), &up),
        ("a notch down", sgr, &|h| wheel(h, cell(h), -2.5), &down),
        ("a notch in the history", b"", &history, ""),
        // less, man and git's pager read the wheel as arrows.
        ("a notch on the alternate screen", alternate, &|h| wheel(h, cell(h), 3.5), "^[[A^[[A^[[A"),
        ("in application cursor mode", b"\x1b[?1049h\x1b[?1h", &|h| wheel(h, cell(h), -2.5), "^[OB^[OB"),
        ("without alternate scroll", b"\x1b[?1049h\x1b[?1007l", &|h| wheel(h, cell(h), 3.5), ""),
        ("click", sgr, &|h| click(h, cell(h), Primary), "^[[<0;4;3M^[[<0;4;3m"),
        ("middle click", sgr, &|h| middle_click(h, cell(h), "x"), "^[[<1;4;3M^[[<1;4;3m"),
        ("right click", sgr, &|h| click(h, cell(h), Secondary), "^[[<2;4;3M^[[<2;4;3m"),
        ("Ctrl+Alt click", sgr, &|h| {
            frame(h, &[Event::ModifiersChanged(Modifiers::CTRL | Modifiers::ALT)]);
            click(h, cell(h), Primary);
            frame(h, &[Event::ModifiersChanged(Modifiers::NONE)]);
        }, "^[[<24;4;3M^[[<24;4;3m"),
        // Shift keeps the mouse for selecting text here.
        ("Shift+click", sgr, &|h| {
            frame(h, &[Event::ModifiersChanged(Modifiers::SHIFT)]);
            click(h, cell(h), Primary);
            frame(h, &[Event::ModifiersChanged(Modifiers::NONE)]);
        }, ""),
        // Motion goes out once per cell, and only if the program asked.
        ("a drag", drags, &across, "^[[<0;2;2M^[[<32;5;2M^[[<32;7;2M^[[<0;7;2m"),
        ("a drag without ?1002", sgr, &across, "^[[<0;2;2M^[[<0;7;2m"),
        ("a release above the strip", drags, &|h| drag(h, &[(1.5, 1.5), (1.5, -1.0), (1.5, -1.0)]),
            "^[[<0;2;2M^[[<32;2;1M^[[<0;2;1m"),
        ("Shift+middle click", sgr, &|h| {
            frame(h, &[Event::ModifiersChanged(Modifiers::SHIFT)]);
            middle_click(h, cell(h), "x");
            frame(h, &[Event::ModifiersChanged(Modifiers::NONE)]);
        }, "x"),
        // Another program selected its text after the terminal did.
        ("the middle button pastes what the system has", b"git show\x1b[H", &|h| {
            let word = h.state().at(5.5, 0.5);
            click_in_a_row(h, word, 2);
            middle_click(h, cell(h), "their text");
        }, "their text"),
        ("a middle button that brings nothing", b"git show\x1b[H", &|h| {
            let word = h.state().at(5.5, 0.5);
            click_in_a_row(h, word, 2);
            click(h, cell(h), Middle);
        }, ""),
        ("the middle button in bracketed paste", b"\x1b[?2004h", &|h| {
            middle_click(h, cell(h), "\x1b[201~a\nb");
        }, "^[[200~[201~a^Mb^[[201~"),
        ("the middle button outside the strip", b"", &|h| {
            let above = h.state().at(3.5, -1.0);
            middle_click(h, above, "x");
        }, ""),
        // After a click, the button is no longer held.
        ("motion under ?1003", moves, &|h| {
            let (on, off) = (h.state().at(1.5, 1.5), h.state().at(4.5, 1.5));
            click(h, on, Primary);
            h.hover_at(off);
            h.step();
            h.step();
        }, "^[[<35;2;2M^[[<0;2;2M^[[<0;2;2m^[[<35;5;2M"),
        // Without ?1006: one byte per field from 32, one release for all.
        ("xterm's encoding", xterm, &|h| click(h, cell(h), Primary), "^[[M $#^[[M#$#"),
        ("the wheel in xterm's encoding", xterm, &|h| wheel(h, cell(h), 1.5), "^[[M`$#"),
    ];
    check_sent(&rows);
}

/// (case, screen, pointer at the press, output before the drag, pointer
/// at the release, selected text), in cells from the strip's corner. As
/// in alacritty, the selection starts at the side of the cell where the
/// press was, and follows output that scrolls the screen meanwhile.
#[cfg(unix)]
#[test]
fn a_drag_selects_from_the_side_it_starts_on() {
    type Row<'a> = (
        &'a str,
        &'a [u8],
        (f32, f32),
        &'a [u8],
        (f32, f32),
        Option<&'a str>,
    );
    const LINE: &[u8] = b"0123456789abcdef";
    // B and C on rows 4 and 5, and the cursor on the last row.
    const B_OVER_C: &[u8] = b"\x1b[5;1HB\r\nC\x1b[99;1H";
    #[rustfmt::skip]
    let rows: [Row<'_>; 7] = [
        ("rightward", LINE, (2.25, 0.5), b"", (5.75, 0.5), Some("2345")),
        ("leftward", LINE, (10.25, 0.5), b"", (5.25, 0.5), Some("56789")),
        ("leftward from a right half", LINE, (10.75, 0.5), b"", (5.25, 0.5), Some("56789a")),
        ("upward", b"0123456789\r\nabcdefghij", (3.75, 1.5), b"", (6.25, 0.5), Some("6789\nabcd")),
        ("out of the strip", LINE, (5.75, 0.5), b"", (-0.5, 0.5), Some("012345")),
        ("output between press and drag", B_OVER_C, (0.25, 4.5), b"\n\n", (0.75, 3.5), Some("B\nC")),
        ("a click", LINE, (2.25, 0.5), b"", (2.25, 0.5), None),
    ];
    let dir = tempfile::TempDir::new().expect("temp dir");
    let mut harness = echo_strip(dir.path());
    let advance = |harness: &Harness<'_, Strip>, bytes: &[u8]| {
        let mut term = harness.state().session().term.lock();
        <Processor>::new().advance(&mut *term, bytes);
    };
    for (case, screen, from, between, to, expected) in rows {
        advance(&harness, b"\x1bc");
        advance(&harness, screen);
        let (from, to) = (
            harness.state().at(from.0, from.1),
            harness.state().at(to.0, to.1),
        );
        harness.hover_at(from);
        press(&mut harness, from, Primary, true);
        advance(&harness, between);
        harness.hover_at(to);
        harness.step();
        press(&mut harness, to, Primary, false);
        let selected = harness.state().session().term.lock().selection_to_string();
        assert_eq!(selected.as_deref(), expected, "{case}");
        assert_eq!(settled(&harness).as_deref(), expected, "{case}, elsewhere");
    }
}

/// Two clicks select the word under the pointer, and three its line.
#[cfg(unix)]
#[test]
fn clicks_in_a_row_select_a_word_or_a_line() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let mut harness = echo_strip(dir.path());
    let screen = b"\x1bcgit show 1a2b3c\r\nsecond line";
    <Processor>::new().advance(&mut *harness.state().session().term.lock(), screen);
    // (clicks, where in cells from the strip's corner, selected text)
    for case @ (clicks, (col, row), expected) in [
        (1, (5.75, 0.5), None),
        (2, (5.75, 0.5), Some("show")),
        (3, (5.75, 0.5), Some("git show 1a2b3c\n")),
        // Clicking twice on something above the strip selects nothing in it.
        (2, (1.5, -1.0), None),
    ] {
        let pos = harness.state().at(col, row);
        click_in_a_row(&mut harness, pos, clicks - 1);
        harness.hover_at(pos);
        press(&mut harness, pos, Primary, true);
        press(&mut harness, pos, Primary, false);
        let selected = harness.state().session().term.lock().selection_to_string();
        assert_eq!(selected.as_deref(), expected, "{case:?}");
        assert_eq!(
            settled(&harness).as_deref(),
            expected,
            "{case:?}, elsewhere"
        );
    }
}

/// (key, modifiers, application cursor mode, bytes), as xterm sends them.
/// A plain letter is text, not a key, so it sends nothing here.
#[test]
fn keys_send_the_xterm_sequences() {
    const NONE: Modifiers = Modifiers::NONE;
    const SHIFT: Modifiers = Modifiers::SHIFT;
    const ALT: Modifiers = Modifiers::ALT;
    const CTRL: Modifiers = Modifiers::CTRL;
    #[rustfmt::skip]
    const KEYS: &[(Key, Modifiers, bool, &[u8])] = &[
        (Key::Enter, NONE, false, b"\r"),
        (Key::Enter, SHIFT, false, b"\r"),
        (Key::Enter, CTRL, false, b"\r"),
        (Key::Enter, CTRL.plus(ALT).plus(SHIFT), false, b"\x1b\r"),
        (Key::Backspace, NONE, false, b"\x7f"),
        (Key::Backspace, ALT, false, b"\x1b\x7f"),
        (Key::Tab, NONE, false, b"\t"),
        (Key::Tab, SHIFT, false, b"\x1b[Z"),
        (Key::Tab, CTRL, false, b"\t"),
        (Key::Tab, ALT, false, b"\x1b\t"),
        (Key::Tab, ALT.plus(SHIFT), false, b"\x1b\x1b[Z"),
        (Key::Escape, NONE, false, b"\x1b"),
        (Key::ArrowUp, NONE, false, b"\x1b[A"),
        (Key::ArrowDown, NONE, true, b"\x1bOB"),
        (Key::ArrowRight, NONE, false, b"\x1b[C"),
        (Key::ArrowLeft, NONE, true, b"\x1bOD"),
        (Key::ArrowLeft, CTRL, true, b"\x1b[1;5D"),
        (Key::Home, NONE, false, b"\x1b[H"),
        (Key::Home, NONE, true, b"\x1bOH"),
        (Key::End, NONE, true, b"\x1bOF"),
        (Key::End, NONE, false, b"\x1b[F"),
        (Key::Home, CTRL, true, b"\x1b[1;5H"),
        (Key::End, SHIFT, false, b"\x1b[1;2F"),
        (Key::PageUp, NONE, false, b"\x1b[5~"),
        (Key::PageDown, ALT, false, b"\x1b[6;3~"),
        (Key::Delete, NONE, false, b"\x1b[3~"),
        (Key::Insert, NONE, false, b"\x1b[2~"),
        (Key::F1, NONE, true, b"\x1bOP"),
        (Key::F1, SHIFT, false, b"\x1b[1;2P"),
        (Key::F1, CTRL, false, b"\x1b[1;5P"),
        (Key::F2, NONE, false, b"\x1bOQ"),
        (Key::F2, SHIFT, false, b"\x1b[1;2Q"),
        (Key::F3, NONE, false, b"\x1bOR"),
        (Key::F4, NONE, false, b"\x1bOS"),
        (Key::F4, SHIFT, false, b"\x1b[1;2S"),
        (Key::F5, NONE, false, b"\x1b[15~"),
        (Key::F6, NONE, false, b"\x1b[17~"),
        (Key::F7, NONE, false, b"\x1b[18~"),
        (Key::F8, NONE, false, b"\x1b[19~"),
        (Key::F9, NONE, false, b"\x1b[20~"),
        (Key::F10, NONE, false, b"\x1b[21~"),
        (Key::F11, NONE, false, b"\x1b[23~"),
        (Key::F12, CTRL.plus(SHIFT), false, b"\x1b[24;6~"),
        (Key::A, CTRL.plus(ALT), false, b"\x1b\x01"),
        (Key::B, ALT, false, b"\x1bb"),
        (Key::B, ALT.plus(SHIFT), false, b"\x1bB"),
        (Key::C, NONE, false, b""),
        (Key::Space, NONE, false, b""),
        (Key::Space, CTRL, false, b"\x00"),
        (Key::OpenBracket, CTRL, false, b"\x1b"),
        (Key::Backslash, CTRL, false, b"\x1c"),
        (Key::CloseBracket, CTRL.plus(ALT), false, b"\x1b\x1d"),
        (Key::Slash, CTRL, false, b"\x1f"),
        (Key::Slash, NONE, false, b""),
        (Key::Num6, CTRL, false, b"\x1e"),
        (Key::Num6, CTRL.plus(SHIFT), false, b"\x1e"),
        (Key::Minus, CTRL.plus(SHIFT), false, b"\x1f"),
        (Key::Minus, CTRL, false, b""),
    ];
    for &(key, modifiers, app_cursor, expected) in KEYS {
        let bytes = encode_key(key, modifiers, app_cursor);
        assert_eq!(
            bytes.unwrap_or_default(),
            expected,
            "{key:?} {modifiers:?}, application cursor {app_cursor}"
        );
    }
    // Ctrl and a letter is that letter's control code, A as 1 through Z as 26.
    let letters: Vec<(Key, u8)> = Key::ALL
        .iter()
        .filter_map(|key| match key.name().as_bytes() {
            [byte] if byte.is_ascii_uppercase() => Some((*key, byte - b'@')),
            _ => None,
        })
        .collect();
    assert_eq!(letters.len(), 26);
    for (key, code) in letters {
        assert_eq!(letter_key(key, CTRL), Some(vec![code]), "Ctrl+{key:?}");
    }
}

/// (text, modifiers, bytes on macOS, bytes elsewhere). Alt and an ASCII
/// letter is its key's ESC+letter, so the text sends nothing. Other text
/// with Alt is Option's composed character on macOS, and comes after ESC
/// elsewhere.
#[test]
fn text_with_alt_is_composed_only_on_macos() {
    const NONE: Modifiers = Modifiers::NONE;
    const ALT: Modifiers = Modifiers::ALT;
    let mac = cfg!(target_os = "macos");
    #[rustfmt::skip]
    let rows: [(&str, Modifiers, Option<&str>, Option<&str>); 8] = [
        ("a", NONE, Some("a"), Some("a")),
        ("a", Modifiers::CTRL, None, None),
        ("", NONE, None, None),
        ("a", ALT, None, None),
        ("A", ALT.plus(Modifiers::SHIFT), None, None),
        ("å", ALT, Some("å"), Some("\x1bå")),
        ("ab", ALT, Some("ab"), Some("\x1bab")),
        ("1", ALT, Some("1"), Some("\x1b1")),
    ];
    for (text, modifiers, on_mac, elsewhere) in rows {
        let expected = if mac { on_mac } else { elsewhere }.map(str::as_bytes);
        let bytes = text_input_bytes(text, modifiers);
        assert_eq!(bytes.as_deref(), expected, "{text:?} {modifiers:?}");
        let composed = mac && modifiers.alt && on_mac.is_some();
        assert_eq!(option_text_is_composed(text), composed, "{text:?}");
    }
    let key = key_event;
    for (event, alt_letter) in [
        (key(Key::A, ALT, true), true),
        (key(Key::A, ALT.plus(Modifiers::CTRL), true), false),
        (key(Key::A, NONE, true), false),
        (key(Key::Enter, ALT, true), false),
        (key(Key::A, ALT, false), false),
        (Event::Text("a".to_owned()), false),
    ] {
        assert_eq!(alt_letter_key(&event), alt_letter, "{event:?}");
    }
}

/// (wheel points each frame, lines each frame) with 16-point rows. The
/// fraction of a line waits for the next frame; a frame moves 8 lines at
/// most and drops the rest.
#[test]
fn the_wheel_moves_whole_lines() {
    for (deltas, expected) in [
        (&[48.0][..], &[3][..]),
        (&[16.0], &[1]),
        (&[-48.0], &[-3]),
        (&[400.0, 16.0], &[8, 1]),
        (&[10.0, 10.0, 10.0, 10.0], &[0, 1, 0, 1]),
        (&[-10.0, -10.0], &[0, -1]),
        (&[10.0, -20.0, -6.0], &[0, 0, -1]),
    ] {
        let mut pending = 0.0;
        let lines: Vec<i32> = deltas
            .iter()
            .map(|delta| scroll_steps(&mut pending, *delta, 16.0))
            .collect();
        assert_eq!(lines, expected, "{deltas:?}");
    }
}

/// (modes, code, column, row, release, report). Without `?1006` each
/// coordinate is a byte from 33, or UTF-8 under `?1005`; past its reach
/// there is no report. A release there keeps the modifiers, not the
/// button. Shift, Alt and Ctrl add 4, 8 and 16 to a button's code.
#[test]
fn mouse_reports_take_the_encoding_the_program_asked_for() {
    type Row<'a> = (TermMode, u8, usize, usize, bool, &'a [u8]);
    let (sgr, xterm, utf8) = (TermMode::SGR_MOUSE, TermMode::empty(), TermMode::UTF8_MOUSE);
    #[rustfmt::skip]
    let rows: [Row<'_>; 9] = [
        (sgr, 0, 0, 0, false, b"\x1b[<0;1;1M"),
        (sgr, 2, 4, 9, true, b"\x1b[<2;5;10m"),
        (xterm, 0, 0, 0, false, b"\x1b[M !!"),
        (xterm, 17, 1, 2, true, b"\x1b[M3\"#"),
        (xterm, 0, 222, 0, false, b"\x1b[M \xff!"),
        (xterm, 0, 0, 223, false, b""),
        (utf8, 0, 94, 0, false, b"\x1b[M \x7f!"),
        (utf8, 0, 95, 2014, false, b"\x1b[M \xc2\x80\xdf\xbf"),
        (utf8, 0, 2015, 0, false, b""),
    ];
    for (mode, code, col, row, release, expected) in rows {
        let report = mouse_report(mode, code, col, row, release).unwrap_or_default();
        assert_eq!(report, expected, "{mode:?} {code} {col} {row} {release}");
    }
    let all = Modifiers::SHIFT | Modifiers::ALT | Modifiers::CTRL;
    let modifiers = [Modifiers::SHIFT, Modifiers::ALT, Modifiers::CTRL, all];
    assert_eq!(
        modifiers.map(|modifiers| button_code(0, modifiers)),
        [4, 8, 16, 28]
    );
}

/// (pointer, row, column, grid line, side) on an 80x24 screen of 8x16
/// cells at (100, 50), scrolled 2 lines back. Outside the screen the hit
/// clamps to the nearest cell; past the last column is its right half.
#[test]
fn a_pointer_hits_the_cell_under_it() {
    let metrics = grid_metrics(80, 24, 8.0, 16.0);
    let rect = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(640.0, 390.0));
    for (x, y, row, col, line, side) in [
        (100.0, 50.0, 0, 0, -2, Side::Left),
        (104.0, 50.0, 0, 0, -2, Side::Left),
        (105.0, 50.0, 0, 0, -2, Side::Right),
        (125.0, 90.0, 2, 3, 0, Side::Left),
        (0.0, 0.0, 0, 0, -2, Side::Left),
        (900.0, 437.0, 23, 79, 21, Side::Right),
    ] {
        let hit = hit_at(rect, Pos2::new(x, y), &metrics, 2);
        let point = Point::new(alacritty_terminal::index::Line(line), Column(col));
        let found = (hit.row, hit.col, hit.point, hit.side);
        assert_eq!(found, (row, col, point, side), "{x},{y}");
    }
    // Painting agrees: the middle of a painted cell hits that cell, and a
    // wide character covers two from the same corner.
    for (col, row) in [(0, 0), (3, 2), (79, 23)] {
        let cell = cell_rect(rect.min, &metrics, col, row, false);
        let hit = hit_at(rect, cell.center(), &metrics, 0);
        let wide = cell_rect(rect.min, &metrics, col, row, true);
        let found = (hit.col, hit.row, wide.min, wide.width());
        assert_eq!(found, (col, row, cell.min, 2.0 * cell.width()));
    }
}

/// Colors the program did not set are this widget's. Programs such as vim
/// ask for the background (OSC 11) to pick light or dark colors, so an
/// unset color is answered with what is painted. Each of the sixteen ANSI
/// colors is its own, so bright text stands out from normal text, and dim
/// text (SGR 2) keeps two thirds of each channel, as in alacritty.
#[test]
fn unset_colors_paint_and_report_the_widgets_own() {
    let palette = crate::ui::theme::DEFAULT_THEME.palette;
    let unset = color::Colors::default();
    for (color, expected) in [
        (Color::Named(NamedColor::Foreground), palette.text),
        (Color::Named(NamedColor::BrightForeground), palette.text),
        (Color::Named(NamedColor::Cursor), palette.text),
        (Color::Named(NamedColor::DimForeground), palette.text_muted),
        (Color::Named(NamedColor::Background), palette.background),
        (Color::Named(NamedColor::BrightWhite), ansi_color(15)),
        (Color::Named(NamedColor::DimWhite), ansi_color(7)),
        // The table, the corners of the 6x6x6 cube, one inner step on
        // each axis (xterm's #5f87af), and the ends of the gray ramp.
        (Color::Indexed(1), Color32::from_rgb(0xf7, 0x76, 0x8e)),
        (Color::Indexed(16), Color32::from_rgb(0, 0, 0)),
        (Color::Indexed(67), Color32::from_rgb(95, 135, 175)),
        (Color::Indexed(231), Color32::from_rgb(255, 255, 255)),
        (Color::Indexed(232), Color32::from_gray(8)),
        (Color::Indexed(255), Color32::from_gray(238)),
        (
            Color::Spec(Rgb { r: 1, g: 2, b: 3 }),
            Color32::from_rgb(1, 2, 3),
        ),
    ] {
        assert_eq!(
            resolve_color(color, &unset, &palette),
            expected,
            "{color:?}"
        );
    }
    let ansi: Vec<Color32> = (0..16).map(ansi_color).collect();
    for (index, color) in ansi.iter().enumerate() {
        assert!(!ansi[..index].contains(color), "ANSI {index} repeats");
    }
    let dimmed = dim(Color32::from_rgb(200, 100, 3));
    assert_eq!(dimmed, Color32::from_rgb(132, 66, 1));

    let rgb = |color: Color32| Rgb {
        r: color.r(),
        g: color.g(),
        b: color.b(),
    };
    let set = Rgb { r: 1, g: 2, b: 3 };
    let mut colors = color::Colors::default();
    colors[NamedColor::Cursor] = Some(set);
    colors[5] = Some(set);
    for (index, expected) in [
        (NamedColor::Foreground as usize, rgb(palette.text)),
        (NamedColor::Background as usize, rgb(palette.background)),
        (NamedColor::Cursor as usize, set),
        (1, rgb(ansi_color(1))),
        (5, set),
    ] {
        assert_eq!(
            reported_color(&colors, index, &palette),
            expected,
            "{index}"
        );
    }
}

/// What `paint` draws in a cell besides its text.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mark {
    /// The whole cell: a background, the selection, the cursor's cell.
    Fill,
    /// A thin line along the bottom: an underline, an underline cursor.
    Under,
    /// A thin line through the middle: SGR 9.
    Through,
    /// A thin bar down the left side: a beam cursor.
    Beam,
}

/// The mark `rect` makes in the cell of size `cell` that holds its
/// center, or `None` if it is none of them or leaves that cell.
fn mark(rect: Rect, cell: Vec2) -> Option<Mark> {
    let corner = Pos2::new(
        (rect.center().x / cell.x).floor() * cell.x,
        (rect.center().y / cell.y).floor() * cell.y,
    );
    let cell = Rect::from_min_size(corner, cell);
    if !cell.contains_rect(rect) || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    let thin = rect.height() < cell.height() / 4.0;
    let middle = cell.center().y;
    let same = |a: f32, b: f32| (a - b).abs() < 0.01;
    match (
        same(rect.width(), cell.width()),
        same(rect.height(), cell.height()),
    ) {
        (true, true) => Some(Mark::Fill),
        (true, false) if thin && same(rect.max.y, cell.max.y) => Some(Mark::Under),
        (true, false) if thin && rect.min.y < middle && middle < rect.max.y => Some(Mark::Through),
        (false, true) if rect.width() < cell.width() / 2.0 && same(rect.min.x, cell.min.x) => {
            Some(Mark::Beam)
        }
        _ => None,
    }
}

/// With the view scrolled up, what a program goes on writing leaves the same
/// text on screen. (case, the rows it scrolls). A region that starts on the
/// first line sends its lines to the history, and one below it does not.
#[test]
fn output_does_not_move_a_view_that_is_scrolled_up() {
    use alacritty_terminal::vte::ansi::Processor;

    use crate::ui::terminal::{GridSize, term_config};

    let palette = crate::ui::theme::DEFAULT_THEME.palette;
    let metrics = grid_metrics(20, 10, 8.0, 16.0);
    for (case, region) in [
        ("the whole screen", "\x1b[r"),
        ("a region from the first line", "\x1b[1;8r"),
        ("a region below the first line", "\x1b[2;8r"),
    ] {
        let grid = GridSize {
            columns: 20,
            screen_lines: 10,
        };
        let listener = alacritty_terminal::event::VoidListener;
        let mut term = Term::new(term_config(), &grid, listener);
        let mut parser = <Processor>::new();
        for line in 0..15 {
            parser.advance(&mut term, format!("line {line}\r\n").as_bytes());
        }
        term.scroll_display(Scroll::Delta(1));
        let top_row = |term: &Term<_>| {
            let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
                paint(ui.painter(), term, Pos2::ZERO, &metrics, &palette);
            });
            output.textures_delta.clear();
            let texts = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.pos.y < metrics.cell_h => {
                        Some(text.galley.text())
                    }
                    _ => None,
                });
            texts.collect::<String>()
        };
        assert_eq!(top_row(&term), "line5", "{case:?} before the output");

        // Past the end of the screen, or of the region, on every line.
        let output = format!("{region}\x1b[8;1H{}", "x\r\n".repeat(50));
        parser.advance(&mut term, output.as_bytes());
        assert_eq!(top_row(&term), "line5", "{case:?}");
    }
}

/// Marks that combine with a character are kept in its cell. A program that
/// never stops writing them must not take all the memory.
#[test]
fn a_cell_keeps_the_marks_of_its_character_up_to_a_limit() {
    use alacritty_terminal::index::Line;
    use alacritty_terminal::vte::ansi::Processor;

    use crate::ui::terminal::{GridSize, term_config};

    let kept = |marks: usize| {
        let grid = GridSize {
            columns: 20,
            screen_lines: 2,
        };
        let listener = alacritty_terminal::event::VoidListener;
        let mut term = Term::new(term_config(), &grid, listener);
        let bytes = format!("e{}", "\u{301}".repeat(marks));
        <Processor>::new().advance(&mut term, bytes.as_bytes());
        term.grid()[Line(0)][Column(0)]
            .zerowidth()
            .map_or(0, <[char]>::len)
    };
    assert_eq!(kept(3), 3, "a character lost its marks");
    assert_eq!(
        kept(1_000),
        kept(10_000),
        "the marks of a cell have no limit"
    );
}

/// Cells that show the same character share one layout, so what differs
/// between them must not come from the first: the color, the place and the
/// combining marks.
#[test]
fn a_repeated_character_keeps_the_color_place_and_marks_of_each_cell() {
    use alacritty_terminal::vte::ansi::Processor;

    use crate::ui::terminal::{GridSize, term_config};

    let palette = crate::ui::theme::DEFAULT_THEME.palette;
    let metrics = grid_metrics(20, 2, 8.0, 16.0);
    let grid = GridSize {
        columns: 20,
        screen_lines: 2,
    };
    let listener = alacritty_terminal::event::VoidListener;
    let mut term = Term::new(term_config(), &grid, listener);
    let bytes = "\x1b[?25l\x1b[31me\x1b[32me\x1b[0me\u{301}e\x1b[2;1He";
    <Processor>::new().advance(&mut term, bytes.as_bytes());
    let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
        paint(ui.painter(), &term, Pos2::ZERO, &metrics, &palette);
    });
    output.textures_delta.clear();

    let painted: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => {
                let own = text.galley.job.sections[0].format.color;
                let color = if own == Color32::PLACEHOLDER {
                    text.fallback_color
                } else {
                    own
                };
                Some((text.galley.text(), color, text.pos))
            }
            _ => None,
        })
        .collect();
    let at = |column, line| cell_rect(Pos2::ZERO, &metrics, column, line, false).min;
    assert_eq!(
        painted,
        [
            ("e", ansi_color(1), at(0, 0)),
            ("e", ansi_color(2), at(1, 0)),
            ("e\u{301}", palette.text, at(2, 0)),
            ("e", palette.text, at(3, 0)),
            ("e", palette.text, at(0, 1)),
        ]
    );
}

/// (case, bytes, columns selected in the first row, painted texts, the
/// marks in painting order, the fill of the cursor's cell). `\x1b[?25l`
/// hides the cursor. Hidden text (SGR 8) paints nothing. Every underline
/// and SGR 9 draw a line across each cell, a space too. A block cursor
/// fills its cell with the text color; a beam or an underline cursor is
/// drawn over its cell filled with the background.
#[test]
fn paint_draws_the_text_and_each_fill_line_and_cursor_inside_its_cell() {
    use std::ops::RangeInclusive;

    use Mark::{Beam, Fill, Through, Under};
    use alacritty_terminal::vte::ansi::Processor;

    use crate::ui::terminal::{GridSize, term_config};

    type Case<'a> = (
        &'a str,
        &'a [u8],
        Option<RangeInclusive<usize>>,
        &'a [&'a str],
        &'a [Mark],
        Option<Color32>,
    );
    let palette = crate::ui::theme::DEFAULT_THEME.palette;
    let (text_color, background) = (Some(palette.text), Some(palette.background));
    #[rustfmt::skip]
    let cases: [Case<'_>; 14] = [
        ("hidden", b"\x1b[?25l\x1b[8msecret\x1b[0m visible", None, &["v", "i", "s", "i", "b", "l", "e"], &[], None),
        ("underlined", b"\x1b[?25l\x1b[4mab", None, &["a", "b"], &[Under, Under], None),
        ("double underline", b"\x1b[?25l\x1b[4:2mab", None, &["a", "b"], &[Under, Under], None),
        ("curly underline", b"\x1b[?25l\x1b[4:3mab", None, &["a", "b"], &[Under, Under], None),
        ("struck", b"\x1b[?25l\x1b[9mab", None, &["a", "b"], &[Through, Through], None),
        ("underlined and struck", b"\x1b[?25l\x1b[4;9mab", None, &["a", "b"], &[Under, Through, Under, Through], None),
        ("underlined space", b"\x1b[?25l\x1b[4m a", None, &["a"], &[Under, Under], None),
        ("hidden and underlined", b"\x1b[?25l\x1b[8;4mab", None, &[], &[], None),
        ("a colored background", b"\x1b[?25l\x1b[41ma", None, &["a"], &[Fill], None),
        ("inverse", b"\x1b[?25l\x1b[7ma", None, &["a"], &[Fill], None),
        ("a selection", b"\x1b[?25lab", Some(0..=1), &["a", "b"], &[Fill, Fill], None),
        ("a block cursor", b"ab", None, &["a", "b"], &[Fill], text_color),
        ("a beam cursor", b"\x1b[5 qab", None, &["a", "b"], &[Fill, Beam], background),
        ("an underline cursor", b"\x1b[3 qab", None, &["a", "b"], &[Fill, Under], background),
    ];
    let metrics = grid_metrics(20, 2, 8.0, 16.0);
    let cell = Vec2::new(metrics.cell_w, metrics.cell_h);
    for (case, bytes, selected, texts, marks, cursor_fill) in cases {
        let grid = GridSize {
            columns: 20,
            screen_lines: 2,
        };
        let listener = alacritty_terminal::event::VoidListener;
        let mut term = Term::new(term_config(), &grid, listener);
        <Processor>::new().advance(&mut term, bytes);
        if let Some(columns) = selected {
            let at = |column| Point::new(alacritty_terminal::index::Line(0), Column(column));
            let mut selection =
                Selection::new(SelectionType::Simple, at(*columns.start()), Side::Left);
            selection.update(at(*columns.end()), Side::Right);
            term.selection = Some(selection);
        }
        let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
            paint(ui.painter(), &term, Pos2::ZERO, &metrics, &palette);
        });
        output.textures_delta.clear();
        let at = term.renderable_content().cursor.point;
        let line = usize::try_from(at.line.0).expect("the cursor is on the screen");
        let cursor_cell = cell_rect(Pos2::ZERO, &metrics, at.column.0, line, false);
        let mut painted = Vec::new();
        let mut drawn = Vec::new();
        let mut fill = None;
        for clipped in &output.shapes {
            match &clipped.shape {
                egui::Shape::Text(text) => painted.push(text.galley.text()),
                egui::Shape::Rect(rect) => {
                    drawn.push(mark(rect.rect, cell));
                    if rect.rect == cursor_cell {
                        fill = fill.or(Some(rect.fill));
                    }
                }
                _ => {}
            }
        }
        let marks: Vec<_> = marks.iter().copied().map(Some).collect();
        assert_eq!(
            (painted.as_slice(), drawn, fill),
            (texts, marks, cursor_fill),
            "{case:?}"
        );
    }
}
