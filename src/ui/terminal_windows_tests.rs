//! The tests of `terminal.rs` that start a real shell on Windows.

use std::fs;
use std::process::Command;

use super::*;

/// `cmd.exe` without its `AutoRun` commands, so a test runs nothing of
/// whoever runs the tests.
fn plain_cmd(args: &[&str]) -> ShellArgv {
    ShellArgv {
        program: system32().join("cmd.exe").display().to_string(),
        args: ["/D"]
            .iter()
            .chain(args)
            .map(|arg| (*arg).to_owned())
            .collect(),
    }
}

fn system32() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").expect("SystemRoot")).join("System32")
}

fn grid() -> Metrics {
    Metrics {
        cols: 120,
        rows: 30,
        cell_w: 8.0,
        cell_h: 16.0,
        font: FontId::monospace(14.0),
    }
}

/// A shell whose closer already runs, as in the app.
struct Running {
    session: ShellSession,
    closed: Receiver<()>,
}

fn start(dir: &Path, argv: ShellArgv) -> Running {
    let ctx = egui::Context::default();
    let (session, closer) =
        ShellSession::spawn(dir, &ctx, &grid(), argv).unwrap_or_else(|error| panic!("{error}"));
    let (done, closed) = mpsc::channel();
    thread::spawn(move || {
        closer.run();
        let _ = done.send(());
    });
    Running { session, closed }
}

impl Running {
    fn close(self) {
        drop(self.session);
        self.closed
            .recv_timeout(PATIENCE)
            .expect("the closer did not finish");
    }
}

/// A bound for a hung shell, not a speed check. PowerShell takes seconds to
/// start on a loaded runner.
const PATIENCE: Duration = Duration::from_secs(30);

/// This test binary again, running only the helper `name`.
fn helper(name: &str) -> Command {
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    let mut command = Command::new(std::env::current_exe().expect("test binary"));
    command.args([
        "--exact",
        &format!("ui::terminal::windows_tests::{name}"),
        "--include-ignored",
        "--nocapture",
        "--test-threads=1",
    ]);
    command
}

const PLANTED: &str = "CTHULHU_PLANTED_CONPTY";

/// A library named `conpty.dll` that has the three calls and refuses to
/// create a console: whoever loads it cannot start a shell.
const REFUSING_CONPTY: &str = r#"
#[unsafe(no_mangle)]
pub extern "system" fn CreatePseudoConsole(_: u32, _: usize, _: usize, _: u32, _: usize) -> i32 {
    -1
}
#[unsafe(no_mangle)]
pub extern "system" fn ResizePseudoConsole(_: usize, _: u32) -> i32 {
    -1
}
#[unsafe(no_mangle)]
pub extern "system" fn ClosePseudoConsole(_: usize) {}
"#;

/// The working directory may be a repository, and so may a folder of `PATH`.
#[test]
fn a_planted_conpty_library_is_not_loaded() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let source = dir.path().join("planted.rs");
    fs::write(&source, REFUSING_CONPTY).expect("source");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; it builds the planted library"
    )]
    let built = Command::new(rustc)
        .args(["--edition", "2024", "--crate-type", "cdylib"])
        .args(["--crate-name", "conpty", "-o"])
        .arg(dir.path().join("conpty.dll"))
        .arg(&source)
        .output()
        .expect("start rustc");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let path = std::env::join_paths(std::iter::once(dir.path().to_path_buf()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .expect("PATH");
    let output = helper("child_a_planted_conpty_library_is_not_loaded")
        .current_dir(dir.path())
        .env("PATH", path)
        .env(PLANTED, dir.path())
        .output()
        .expect("spawn child test");
    crate::ui::test_support::harness::child::assert_child_ok(&output, "planted conpty.dll");
}

#[test]
#[ignore = "helper run by a_planted_conpty_library_is_not_loaded"]
fn child_a_planted_conpty_library_is_not_loaded() {
    let Some(dir) = std::env::var_os(PLANTED) else {
        return;
    };
    start(Path::new(&dir), plain_cmd(&[])).close();
}

/// Threads and handles this process has.
fn resources() -> (usize, usize) {
    let ask = format!(
        "$p = Get-Process -Id {}; \"$($p.Threads.Count) $($p.HandleCount)\"",
        std::process::id()
    );
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; it counts the threads of this process"
    )]
    let output = Command::new(system32().join(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", &ask])
        .output()
        .expect("start PowerShell");
    let text = String::from_utf8_lossy(&output.stdout);
    let mut counts = text
        .split_whitespace()
        .map(|count| count.parse().expect("a count"));
    (
        counts.next().expect("threads"),
        counts.next().expect("handles"),
    )
}

const COUNTED: &str = "CTHULHU_COUNTED_SESSIONS";

/// In a process of its own, where no other test starts threads.
#[test]
fn a_closed_session_leaves_no_thread_or_handle() {
    let output = helper("child_a_closed_session_leaves_no_thread_or_handle")
        .env(COUNTED, "1")
        .output()
        .expect("spawn child test");
    crate::ui::test_support::harness::child::assert_child_ok(&output, "counted sessions");
}

#[test]
#[ignore = "helper run by a_closed_session_leaves_no_thread_or_handle"]
fn child_a_closed_session_leaves_no_thread_or_handle() {
    const SESSIONS: usize = 12;
    if std::env::var_os(COUNTED).is_none() {
        return;
    }
    let dir = tempfile::TempDir::new().expect("temp dir");
    // Closed by the window, and ended by the shell itself.
    let cycle = |turn: usize| {
        if turn.is_multiple_of(2) {
            start(dir.path(), plain_cmd(&[])).close();
        } else {
            let running = start(dir.path(), plain_cmd(&["/C", "exit"]));
            running
                .closed
                .recv_timeout(PATIENCE)
                .expect("the shell did not exit");
        }
    };
    // What the first sessions set up for the whole process stays.
    (0..2).for_each(cycle);
    let (threads, handles) = resources();
    (0..SESSIONS).for_each(cycle);
    let deadline = Instant::now() + PATIENCE;
    loop {
        let (threads_now, handles_now) = resources();
        // Some versions of Windows keep one handle of each pseudoconsole
        // they close. One more for each session is a leak of this code.
        if threads_now < threads + SESSIONS / 2 && handles_now < handles + SESSIONS * 3 / 2 {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{SESSIONS} sessions took the threads from {threads} to {threads_now} and the handles from {handles} to {handles_now}"
        );
        thread::sleep(Duration::from_millis(200));
    }
}
