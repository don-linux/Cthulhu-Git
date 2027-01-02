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
