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

const ROLE_FILE: &str = "cthulhu-terminal-role";
const ROLE: &str = "CTHULHU_TERMINAL_ROLE";

/// Holds a lock on the file `name` until this process ends, and says so.
fn hold(dir: &Path, name: &str) -> fs::File {
    let file = fs::File::create(dir.join(name)).expect("lock file");
    file.lock().expect("lock");
    fs::write(dir.join(format!("{name}.held")), "").expect("held");
    file
}

fn holds(dir: &Path, name: &str) -> bool {
    let file = fs::File::open(dir.join(name)).expect("lock file");
    matches!(file.try_lock(), Err(fs::TryLockError::WouldBlock))
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "{what} did not come");
        thread::sleep(Duration::from_millis(20));
    }
}

/// Stands in for a shell and for what it starts. A shell gets no variable of
/// its own from a test, so a file in its folder says it is one.
#[test]
#[ignore = "helper run by closing_ends_what_runs_in_the_terminal_and_nothing_else"]
fn child_role() {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const DETACHED_PROCESS: u32 = 0x0000_0008;

    let dir = std::env::current_dir().expect("working directory");
    if !dir.join(ROLE_FILE).exists() {
        return;
    }
    let name = std::env::var(ROLE).unwrap_or_else(|_| "shell".to_owned());
    let _held = hold(&dir, &name);
    let mut children = Vec::new();
    if name == "shell" {
        for (child, flags) in [("inside", 0), ("outside", DETACHED_PROCESS)] {
            let mut command = helper("child_role");
            command.env(ROLE, child).creation_flags(flags);
            if flags != 0 {
                command
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
            }
            children.push(command.spawn().expect("start a child of the shell"));
        }
    }
    let deadline = Instant::now() + PATIENCE * 2;
    while Instant::now() < deadline && dir.join(ROLE_FILE).exists() && !dir.join("stop").exists() {
        if name == "shell" && dir.join("exit").exists() {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

/// Ends the helpers however the test ends, and waits for them: Windows
/// cannot replace a test binary that still runs.
struct Stop(PathBuf);

impl Drop for Stop {
    fn drop(&mut self) {
        let _ = fs::write(self.0.join("stop"), "");
        let deadline = Instant::now() + PATIENCE;
        for name in ["shell", "inside", "outside"] {
            while self.0.join(name).exists() && holds(&self.0, name) && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

/// An editor opened from the shell is a child outside its console. However
/// the session ends, that one goes on and the ones inside end.
#[test]
fn closing_ends_what_runs_in_the_terminal_and_nothing_else() {
    for case in ["closed", "the app closes", "the shell exits"] {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let dir = dir.path();
        let _stop = Stop(dir.to_path_buf());
        fs::write(dir.join(ROLE_FILE), "").expect("role");
        let command = helper("child_role");
        let argv = ShellArgv {
            program: command.get_program().to_string_lossy().into_owned(),
            args: command
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect(),
        };
        let running = start(dir, argv);
        for name in ["shell", "inside", "outside"] {
            wait_until(&format!("{case}: {name}"), || {
                dir.join(format!("{name}.held")).exists()
            });
        }
        match case {
            "closed" => running.close(),
            "the app closes" => close_all([Terminal::Live(running.session)], PATIENCE),
            _ => {
                fs::write(dir.join("exit"), "").expect("exit");
                running.closed.recv_timeout(PATIENCE).expect(case);
            }
        }
        assert!(!holds(dir, "shell"), "{case:?}: the shell is still running");
        wait_until(&format!("{case}: the end of the child inside"), || {
            !holds(dir, "inside")
        });
        assert!(
            holds(dir, "outside"),
            "{case:?}: the child outside the console was ended"
        );
    }
}

/// The shell that comes with Windows, without the profile of whoever runs
/// the tests.
#[test]
fn windows_powershell_starts_in_a_folder_with_brackets() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let folder = dir.path().join("repo [1]");
    fs::create_dir(&folder).expect("folder");
    let root = std::env::var("SystemRoot").expect("SystemRoot");
    let mut argv = windows_shell_argv(None, Some(&root), |path| Path::new(path).is_file())
        .expect("Windows PowerShell");
    argv.args.insert(0, "-NoProfile".to_owned());
    let running = start(&folder, argv);
    // The console keeps what is typed before the prompt. `Set-Content` would
    // read the brackets as a pattern too.
    running
        .session
        .write("[IO.File]::WriteAllText((Get-Location).ProviderPath + '\\here.txt', '1'); exit\r");
    running
        .closed
        .recv_timeout(PATIENCE)
        .expect("the shell did not exit");
    assert!(
        folder.join("here.txt").exists(),
        "the shell started elsewhere"
    );
}
