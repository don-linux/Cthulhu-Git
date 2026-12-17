//! Interactive shell for the open repository.
//!
//! The PTY is `alacritty_terminal`, not `Git::run`. The child is not killed
//! after 60 seconds. On Unix it does not see `GIT_*` (except ssh and
//! askpass), `GH_TOKEN` / `GITHUB_TOKEN`, or the window ids alacritty sets.
//! Windows ConPTY merges `Options.env` with the parent environment, so no
//! name can be removed there: the two token names are given empty, and
//! `GIT_*` are inherited. It is given `TERM` and `COLORTERM` so `clear` and
//! Ctrl+L erase the screen, and `LANG` when no locale is set. It starts the
//! first time the strip is shown. Closing the [`OpenedRepo`](super::OpenedRepo)
//! or the app ([`close_all`]) stops the shell and its descendants, and on
//! Linux what is left in its session. After the shell exits on its own, Unix
//! stops nothing: its jobs live or die by the shell's rules, as in any
//! terminal, and its pid may already name another process. Windows, where
//! the PTY keeps the pid, still runs `taskkill` on it.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event as TermEvent, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg, State};
use alacritty_terminal::grid::{Dimensions, GridIterator, Indexed, Scroll};
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{
    Config as TermConfig, Osc52, RenderableCursor, Term, TermMode, color, point_to_viewport,
    viewport_to_point,
};
use alacritty_terminal::tty::{self, Pty};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Event, EventFilter, FocusDirection, FontId, Id, Key,
    Modifiers, Painter, PointerButton, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2,
};

use super::theme::Palette;

const DETAIL_MIN_HEIGHT: f32 = 120.0;
const TERMINAL_MIN_HEIGHT: f32 = 80.0;
const SPLITTER_HEIGHT: f32 = 6.0;
const INITIAL_FRACTION: f32 = 0.40;

/// Which OS the shell choice is for. Tests pass each; the app passes its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostOs {
    Linux,
    Macos,
    Windows,
}

/// Why the shell could not start, which the strip shows, or why `taskkill`
/// could not stop it on Windows, which [`stop_session`] drops: nothing is left
/// to try.
#[derive(Debug, thiserror::Error)]
pub enum TerminalError {
    #[error("Could not find PowerShell.")]
    NoPowerShell,
    #[cfg(any(windows, test))]
    #[error("SystemRoot is unset or not absolute.")]
    NoSystemRoot,
    #[cfg(any(windows, test))]
    #[error("taskkill is not at {0}.")]
    NoTaskkill(String),
    #[cfg(windows)]
    #[error("Could not run {program}: {reason}")]
    Taskkill { program: String, reason: io::Error },
    #[cfg(windows)]
    #[error("taskkill exited with {0}")]
    TaskkillFailed(std::process::ExitStatus),
    #[cfg(unix)]
    #[error("Cannot enter {}: {reason}", .path.display())]
    CannotEnter {
        path: PathBuf,
        reason: rustix::io::Errno,
    },
    #[cfg(not(unix))]
    #[error("Cannot enter {}.", .0.display())]
    NotAFolder(PathBuf),
    #[error("Could not start the shell: {0}")]
    Spawn(io::Error),
}

/// Program and arguments for the PTY child.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellArgv {
    pub program: String,
    pub args: Vec<String>,
}

/// Argv for the embedded shell.
///
/// macOS is a login shell (`-l`) so `/etc/zprofile` and `~/.zprofile` run.
/// Linux stays non-login, so an interactive bash still reads `~/.bashrc`.
/// A relative, empty, non-Unicode, missing, or non-executable `SHELL` uses
/// an absolute executable `passwd_shell`. macOS then tries `/bin/zsh`.
/// `/bin/sh` is the last resort.
/// `unset` is applied with `/usr/bin/env -u`, which can remove names.
/// `Options.env` can only add them. On Windows that map is merged into the
/// parent environment, so `unset` is not applied.
pub fn shell_argv(
    host: HostOs,
    shell: Option<&OsStr>,
    passwd_shell: Option<&str>,
    unset: &[&str],
) -> Result<ShellArgv, TerminalError> {
    let argv = bare_shell(host, shell, passwd_shell)?;
    if host == HostOs::Windows || unset.is_empty() {
        // Windows `tty::Options.env` cannot drop inherited names.
        return Ok(argv);
    }
    let mut args = Vec::with_capacity(unset.len() * 2 + 2 + argv.args.len());
    for name in unset {
        if !env_name_is_safe(name) {
            continue;
        }
        args.push("-u".to_owned());
        args.push((*name).to_owned());
    }
    if args.is_empty() {
        return Ok(argv);
    }
    args.push("--".to_owned());
    args.push(argv.program);
    args.extend(argv.args);
    Ok(ShellArgv {
        program: "/usr/bin/env".to_owned(),
        args,
    })
}

fn bare_shell(
    host: HostOs,
    shell: Option<&OsStr>,
    passwd_shell: Option<&str>,
) -> Result<ShellArgv, TerminalError> {
    if host == HostOs::Windows {
        // `Command` searches the working directory before `PATH`. A bare
        // `powershell.exe` would run a binary planted in the repository.
        return windows_shell_argv(
            std::env::var("ProgramFiles").ok().as_deref(),
            std::env::var("SystemRoot").ok().as_deref(),
            std::env::var("COMSPEC").ok().as_deref(),
            |path| Path::new(path).is_file(),
        );
    }
    let program = chosen_unix_shell(host, shell, passwd_shell);
    let args = if host == HostOs::Macos {
        vec!["-l".to_owned()]
    } else {
        Vec::new()
    };
    Ok(ShellArgv { program, args })
}

fn chosen_unix_shell(host: HostOs, shell: Option<&OsStr>, passwd_shell: Option<&str>) -> String {
    chosen_unix_shell_with(host, shell, passwd_shell, unix_shell_is_executable)
}

fn chosen_unix_shell_with(
    host: HostOs,
    shell: Option<&OsStr>,
    passwd_shell: Option<&str>,
    executable: impl Fn(&str) -> bool,
) -> String {
    let shell_text = shell.and_then(OsStr::to_str);
    let candidates = [
        shell_text,
        passwd_shell,
        (host == HostOs::Macos).then_some("/bin/zsh"),
        Some("/bin/sh"),
    ];
    for candidate in candidates.into_iter().flatten() {
        if unix_shell_is_absolute(candidate) && executable(candidate) {
            return candidate.to_owned();
        }
    }
    "/bin/sh".to_owned()
}

/// Absolute and executable. A missing path or a mode without an execute bit
/// falls through so the PTY is not pointed at a file `execve` will reject.
fn unix_shell_is_executable(path: &str) -> bool {
    if !unix_shell_is_absolute(path) {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let Ok(meta) = std::fs::metadata(path) else {
            return false;
        };
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        // Permission bits are a Unix property. Callers on this target still
        // require an absolute path via [`unix_shell_is_absolute`].
        let _ = path;
        true
    }
}

/// PowerShell, as a pure function of the Windows environment.
///
/// Order is `%ProgramFiles%\PowerShell\7\pwsh.exe`, then
/// `%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`.
/// Relative paths are skipped. `COMSPEC` is not a candidate: a relative
/// value would search the repository, and an absolute one is often `cmd.exe`.
fn windows_shell_argv(
    program_files: Option<&str>,
    system_root: Option<&str>,
    _comspec: Option<&str>,
    exists: impl Fn(&str) -> bool,
) -> Result<ShellArgv, TerminalError> {
    let candidates = [
        program_files.map(|root| windows_join(root, r"PowerShell\7\pwsh.exe")),
        system_root
            .map(|root| windows_join(root, r"System32\WindowsPowerShell\v1.0\powershell.exe")),
    ];
    for candidate in candidates.into_iter().flatten() {
        if windows_path_is_absolute(&candidate) && exists(&candidate) {
            return Ok(ShellArgv {
                program: candidate,
                args: vec!["-NoLogo".to_owned()],
            });
        }
    }
    Err(TerminalError::NoPowerShell)
}

/// alacritty builds the ConPTY command line by pasting the program in
/// unquoted, and `CreateProcessW` then splits `C:\Program Files\...` at the
/// space and tries `C:\Program.exe` first. Windows paths cannot contain `"`.
fn conpty_program(path: &str) -> String {
    format!("\"{path}\"")
}

fn windows_join(base: &str, child: &str) -> String {
    let base = base.trim_end_matches(['\\', '/']);
    format!("{base}\\{child}")
}

/// Drive path (`C:\...`) or UNC (`\\server\share`). `Path::is_absolute` is
/// false for both when this code is tested on Unix.
fn windows_path_is_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/')
    {
        return true;
    }
    bytes.len() >= 3 && bytes[0] == b'\\' && bytes[1] == b'\\'
}

#[cfg(any(windows, test))]
fn windows_taskkill_path(
    system_root: Option<&str>,
    exists: impl Fn(&str) -> bool,
) -> Result<String, TerminalError> {
    let Some(root) = system_root.filter(|root| windows_path_is_absolute(root)) else {
        return Err(TerminalError::NoSystemRoot);
    };
    let path = windows_join(root, r"System32\taskkill.exe");
    if windows_path_is_absolute(&path) && exists(&path) {
        Ok(path)
    } else {
        Err(TerminalError::NoTaskkill(path))
    }
}

/// Absolute Unix path. On Unix this is [`Path::is_absolute`].
///
/// The Linux shell choice is also unit-tested on Windows, where `Path` does
/// not treat `/bin/sh` as absolute.
fn unix_shell_is_absolute(text: &str) -> bool {
    if cfg!(unix) {
        Path::new(text).is_absolute()
    } else {
        text.starts_with('/')
    }
}

fn env_name_is_safe(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn this_host() -> HostOs {
    if cfg!(windows) {
        HostOs::Windows
    } else if cfg!(target_os = "macos") {
        HostOs::Macos
    } else {
        HostOs::Linux
    }
}

/// Names the shell must not see: the inherited ones git commands scrub, the
/// GitHub token variables, and on Unix the window ids alacritty sets. The
/// `GIT_*` ones are not a security rule here: they keep a `GIT_DIR` the app
/// inherited, such as from a hook, from pointing the user's git at another
/// repository. A preference such as `GIT_EDITOR` goes with them. A name
/// that is not Unicode is skipped, as the git scrub does; a value that is not
/// Unicode does not matter.
fn vars_to_unset(vars: impl IntoIterator<Item = (OsString, OsString)>) -> Vec<String> {
    let mut names: Vec<String> = vars
        .into_iter()
        .filter_map(|(name, _)| name.into_string().ok())
        .filter(|name| {
            cthulhu_git::git::inherited_git_var_is_cleared(name)
                || ["GH_TOKEN", "GITHUB_TOKEN"]
                    .iter()
                    .any(|token| cthulhu_git::git::env_names_match(token, name))
        })
        .chain(alacritty_window_vars())
        .collect();
    names.sort();
    names
}

#[cfg(unix)]
fn passwd_shell() -> Option<String> {
    let uid = rustix::process::getuid().as_raw().to_string();
    let text = std::fs::read_to_string("/etc/passwd").ok()?;
    shell_in_passwd(&text, &uid)
}

/// The shell of `uid` in the text of `/etc/passwd`. A line with fewer than
/// seven fields, such as a NIS `+` entry, is skipped, not the end of the
/// file. An empty shell field is no shell.
#[cfg(unix)]
fn shell_in_passwd(text: &str, uid: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let fields: Vec<&str> = line.splitn(7, ':').collect();
        match fields[..] {
            [_name, _password, id, _gid, _gecos, _home, shell]
                if id == uid && !shell.is_empty() =>
            {
                Some(shell.to_owned())
            }
            _ => None,
        }
    })
}

#[cfg(not(unix))]
fn passwd_shell() -> Option<String> {
    None
}

fn ensure_cwd(path: &Path) -> Result<(), TerminalError> {
    #[cfg(unix)]
    {
        rustix::fs::access(path, rustix::fs::Access::EXEC_OK).map_err(|reason| {
            TerminalError::CannotEnter {
                path: path.to_path_buf(),
                reason,
            }
        })
    }
    #[cfg(not(unix))]
    {
        if path.is_dir() {
            Ok(())
        } else {
            Err(TerminalError::NotAFolder(path.to_path_buf()))
        }
    }
}

/// Environment applied only to the PTY child.
///
/// `clear` and the shell binding for Ctrl+L (`clear-screen`) write the
/// terminfo `clear` capability. A parent `TERM` of `dumb`, or an empty one,
/// writes nothing, so the screen stays as it was. Alacritty's `setup_env`
/// chooses the same name and also sets `COLORTERM`, but it stores both on the
/// whole process. `tty::Options.env` overrides them for the child only.
fn shell_env() -> HashMap<String, String> {
    shell_env_from(
        alacritty_terminfo_installed(),
        std::env::var("LANG").ok().as_deref(),
        std::env::var("LC_ALL").ok().as_deref(),
        std::env::var("LC_CTYPE").ok().as_deref(),
    )
}

/// `TERM`, `COLORTERM`, a `LANG` when no locale is set, and on Windows the
/// two token names, empty.
///
/// A Dock launch, or a Linux session without a locale, leaves `LANG`,
/// `LC_ALL` and `LC_CTYPE` unset, and the shell then treats the stream as
/// ASCII. An existing locale is left alone so the child inherits it.
fn shell_env_from(
    alacritty_installed: bool,
    lang: Option<&str>,
    lc_all: Option<&str>,
    lc_ctype: Option<&str>,
) -> HashMap<String, String> {
    let mut env = HashMap::new();
    env.insert("TERM".to_owned(), term_name(alacritty_installed).to_owned());
    env.insert("COLORTERM".to_owned(), "truecolor".to_owned());
    if locale_is_unset(lang, lc_all, lc_ctype) {
        // Linux ships `C.UTF-8` without a generated locale. `en_US.UTF-8`
        // exists only where it was generated, and bash warns when it is
        // missing. macOS ships `en_US.UTF-8`.
        let locale = if cfg!(target_os = "linux") {
            "C.UTF-8"
        } else {
            "en_US.UTF-8"
        };
        env.insert("LANG".to_owned(), locale.to_owned());
    }
    // ConPTY cannot drop an inherited name. An empty value is what gh reads
    // as no token. An empty `GIT_DIR` is not an unset one, so those stay.
    if cfg!(windows) {
        env.insert("GH_TOKEN".to_owned(), String::new());
        env.insert("GITHUB_TOKEN".to_owned(), String::new());
    }
    env
}

/// What alacritty would set from the window id passed to `tty::new`. The
/// strip has no window of its own, so both would be `0`.
fn alacritty_window_vars() -> impl Iterator<Item = String> {
    #[cfg(unix)]
    {
        ["ALACRITTY_WINDOW_ID", "WINDOWID"]
            .into_iter()
            .map(str::to_owned)
    }
    #[cfg(not(unix))]
    {
        std::iter::empty()
    }
}

fn locale_is_unset(lang: Option<&str>, lc_all: Option<&str>, lc_ctype: Option<&str>) -> bool {
    fn blank(value: Option<&str>) -> bool {
        value.is_none_or(str::is_empty)
    }
    blank(lang) && blank(lc_all) && blank(lc_ctype)
}

/// `alacritty` when that terminfo entry is installed, otherwise `xterm-256color`.
fn term_name(alacritty_installed: bool) -> &'static str {
    if alacritty_installed {
        "alacritty"
    } else {
        "xterm-256color"
    }
}

fn alacritty_terminfo_installed() -> bool {
    terminfo_installed("alacritty", |key| std::env::var_os(key))
}

/// Same lookup as `alacritty_terminal::tty::setup_env`: `TERMINFO`, otherwise
/// `~/.terminfo`, then `TERMINFO_DIRS`, `PREFIX`, and the system databases.
/// `var` reads the environment.
fn terminfo_installed(name: &str, var: impl Fn(&str) -> Option<OsString>) -> bool {
    let Some(first) = name.chars().next() else {
        return false;
    };
    let letter = first.to_string();
    let hex = format!("{:x}", u32::from(first));
    let text = |key: &str| var(key).and_then(|value| value.into_string().ok());
    let mut dirs = Vec::new();
    if let Some(dir) = var("TERMINFO") {
        dirs.push(PathBuf::from(dir));
    } else if let Some(home) = var("HOME").or_else(|| var("USERPROFILE")) {
        dirs.push(PathBuf::from(home).join(".terminfo"));
    }
    if let Some(list) = text("TERMINFO_DIRS") {
        dirs.extend(list.split(':').map(PathBuf::from));
    }
    if let Some(prefix) = text("PREFIX") {
        let prefix = PathBuf::from(prefix);
        dirs.push(prefix.join("etc/terminfo"));
        dirs.push(prefix.join("lib/terminfo"));
        dirs.push(prefix.join("share/terminfo"));
    }
    dirs.push(PathBuf::from("/etc/terminfo"));
    dirs.push(PathBuf::from("/lib/terminfo"));
    dirs.push(PathBuf::from("/usr/share/terminfo"));
    dirs.push(PathBuf::from("/boot/system/data/terminfo"));
    dirs.iter()
        .any(|dir| dir.join(&letter).join(name).exists() || dir.join(&hex).join(name).exists())
}

/// One shell for the open repository, or the message left after it exits.
pub enum Terminal {
    /// `tty::new` is running off the egui thread. A second frame must not start another.
    Starting(StartingShell),
    Live(ShellSession),
    Exited {
        message: String,
    },
}

pub(crate) struct StartingShell {
    rx: Receiver<Result<ShellSession, TerminalError>>,
}

/// What the keyboard and the pointer leave for later frames.
#[derive(Default)]
struct InputState {
    /// The frame that sent `RequestPaste`. eframe answers it with an
    /// `Event::Paste` in the next frame.
    paste_asked: Option<u64>,
    /// Wheel points not yet turned into lines.
    wheel: f32,
    /// Whether the terminal had the keyboard last frame.
    focused: bool,
    /// The cell under the pointer last frame. Motion is news only when the
    /// pointer leaves it.
    cell: Option<(usize, usize)>,
    /// The buttons whose press the program heard and whose release it has not.
    buttons: [bool; 3],
}

pub struct ShellSession {
    term: Arc<FairMutex<Term<Bridge>>>,
    io: EventLoopSender,
    pid: u32,
    size: WindowSize,
    notices: Receiver<Notice>,
    /// Set once the PTY child has exited. A resize after that is skipped:
    /// alacritty exits the process if `TIOCSWINSZ` fails, and only Linux and
    /// macOS were checked not to fail it once the slave hung up.
    child_exited: bool,
    /// Keyboard and pointer state that lasts across frames.
    input: InputState,
    /// Disconnects once [`Closer::run`] has stopped the shell.
    stopped: Receiver<()>,
}

/// Closes the PTY once its event loop has stopped: after the shell exited, or
/// on `Msg::Shutdown` when the session is dropped.
struct Closer {
    join: JoinHandle<(EventLoop<Pty, Bridge>, State)>,
    pid: u32,
    reaped: Arc<AtomicBool>,
    /// Dropped when [`Closer::run`] returns, so [`close_all`] can wait.
    stopped: mpsc::Sender<()>,
    ctx: egui::Context,
    /// Tells the strip the shell is gone, including when the loop ended
    /// without alacritty reaping an exit.
    notices: mpsc::Sender<Notice>,
}

struct GridSize {
    columns: usize,
    screen_lines: usize,
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.screen_lines
    }

    fn screen_lines(&self) -> usize {
        self.screen_lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

#[derive(Clone)]
struct Metrics {
    cols: usize,
    rows: usize,
    cell_w: f32,
    cell_h: f32,
    font: FontId,
}

#[derive(Clone)]
struct Bridge {
    ctx: egui::Context,
    tx: mpsc::Sender<Notice>,
    /// alacritty reports the exit only after it reaped the shell.
    reaped: Arc<AtomicBool>,
}

enum Notice {
    Write(String),
    Copy(String),
    Exited,
    Color(usize, Arc<dyn Fn(Rgb) -> String + Sync + Send + 'static>),
    Size(Arc<dyn Fn(WindowSize) -> String + Sync + Send + 'static>),
}

impl EventListener for Bridge {
    fn send_event(&self, event: TermEvent) {
        let notice = match event {
            TermEvent::PtyWrite(text) => Some(Notice::Write(text)),
            TermEvent::ClipboardStore(_, text) => Some(Notice::Copy(text)),
            TermEvent::Exit | TermEvent::ChildExit(_) => {
                self.reaped.store(true, Ordering::Relaxed);
                Some(Notice::Exited)
            }
            TermEvent::ColorRequest(index, format) => Some(Notice::Color(index, format)),
            TermEvent::TextAreaSizeRequest(format) => Some(Notice::Size(format)),
            TermEvent::Wakeup
            | TermEvent::Bell
            | TermEvent::MouseCursorDirty
            | TermEvent::CursorBlinkingChange
            | TermEvent::Title(_)
            | TermEvent::ResetTitle
            | TermEvent::ClipboardLoad(_, _) => None,
        };
        if let Some(notice) = notice {
            let _ = self.tx.send(notice);
        }
        self.ctx.request_repaint();
    }
}

impl Drop for ShellSession {
    fn drop(&mut self) {
        // The `Closer` stops the shell once the event loop has ended. Waiting
        // for that here would freeze the window.
        let _ = self.io.send(Msg::Shutdown);
    }
}

impl Closer {
    /// Wait for the event loop, then stop the shell unless alacritty reaped
    /// it. The loop is the only one that reaps it until the PTY is dropped, so
    /// once it has ended, whether it did cannot change. A reaped shell's pid
    /// may name another process. Windows keeps the pid while the PTY holds
    /// the child's handle.
    fn run(self) {
        if let Ok((event_loop, _)) = self.join.join() {
            // `join` orders the loop's last store before this load.
            if cfg!(windows) || !self.reaped.load(Ordering::Relaxed) {
                stop_session(self.pid);
            }
            // Stop the session before the PTY is closed. Dropping the PTY
            // SIGHUPs the leader and waits for it, which reparents a `setsid`
            // child before that child can be reaped.
            drop(event_loop);
        }
        drop(self.stopped);
        // alacritty reports only an exit it reaped. A loop that ended on a
        // PTY error, or whose thread panicked, would leave the strip live.
        let _ = self.notices.send(Notice::Exited);
        self.ctx.request_repaint();
    }
}

impl ShellSession {
    fn spawn(
        cwd: &Path,
        ctx: &egui::Context,
        metrics: &Metrics,
        argv: ShellArgv,
    ) -> Result<(Self, Closer), TerminalError> {
        let (tx, notices) = mpsc::channel();
        let reaped = Arc::new(AtomicBool::new(false));
        let bridge = Bridge {
            ctx: ctx.clone(),
            tx,
            reaped: Arc::clone(&reaped),
        };
        let grid = GridSize {
            columns: metrics.cols,
            screen_lines: metrics.rows,
        };
        let term = Arc::new(FairMutex::new(Term::new(
            term_config(),
            &grid,
            bridge.clone(),
        )));
        let program = if cfg!(windows) {
            conpty_program(&argv.program)
        } else {
            argv.program
        };
        let options = tty::Options {
            shell: Some(tty::Shell::new(program, argv.args)),
            working_directory: Some(cwd.to_path_buf()),
            env: shell_env(),
            ..tty::Options::default()
        };
        let size = window_size(metrics, ctx.pixels_per_point());
        let pty = tty::new(&options, size, 0).map_err(TerminalError::Spawn)?;
        let pid = pty_pid(&pty);
        let notices_tx = bridge.tx.clone();
        let event_loop = EventLoop::new(Arc::clone(&term), bridge, pty, false, false)
            .map_err(TerminalError::Spawn)?;
        let io = event_loop.channel();
        let join = event_loop.spawn();
        let (stopped_tx, stopped) = mpsc::channel();
        let session = Self {
            term,
            io,
            pid,
            size,
            notices,
            child_exited: false,
            input: InputState::default(),
            stopped,
        };
        Ok((
            session,
            Closer {
                join,
                pid,
                reaped,
                stopped: stopped_tx,
                ctx: ctx.clone(),
                notices: notices_tx,
            },
        ))
    }

    fn poll(&mut self, ctx: &egui::Context) -> bool {
        let mut exited = false;
        loop {
            match self.notices.try_recv() {
                Ok(Notice::Write(text)) => self.write(text.as_bytes()),
                Ok(Notice::Copy(text)) => ctx.copy_text(text),
                Ok(Notice::Exited) => {
                    self.child_exited = true;
                    exited = true;
                }
                Ok(Notice::Color(index, format)) => {
                    let palette = super::theme::current(ctx).palette;
                    let rgb = reported_color(self.term.lock().colors(), index, &palette);
                    self.write(format(rgb).as_bytes());
                }
                Ok(Notice::Size(format)) => self.write(format(self.size).as_bytes()),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.child_exited = true;
                    exited = true;
                    break;
                }
            }
        }
        exited
    }

    fn write(&self, bytes: impl AsRef<[u8]>) {
        let bytes = bytes.as_ref();
        if bytes.is_empty() {
            return;
        }
        let _ = self.io.send(Msg::Input(Cow::Owned(bytes.to_vec())));
    }

    fn resize(&mut self, metrics: &Metrics, pixels_per_point: f32) {
        // `Msg::Resize` runs `TIOCSWINSZ` on the event-loop thread, and
        // alacritty exits the process if that ioctl fails. On a PTY master
        // neither Linux (`pty_resize`) nor macOS (`ttioctl_locked`) fails it,
        // for a zero size or after the slave hung up; other systems were not
        // checked, so a child that is gone and a zero size are left alone.
        // Compare cell pixels too, so a move between 1x and 2x still updates
        // `ws_xpixel`.
        if self.child_exited || !child_can_be_resized(self.pid) {
            return;
        }
        let size = window_size(metrics, pixels_per_point);
        if !pty_size_is_safe(size) || same_window_size(self.size, size) {
            return;
        }
        self.size = size;
        self.term.lock().resize(GridSize {
            columns: usize::from(size.num_cols),
            screen_lines: usize::from(size.num_lines),
        });
        let _ = self.io.send(Msg::Resize(size));
    }
}

/// OSC 52 is off. A program in the shell must not write the clipboard.
fn term_config() -> TermConfig {
    TermConfig {
        osc52: Osc52::Disabled,
        ..TermConfig::default()
    }
}

fn window_size(metrics: &Metrics, pixels_per_point: f32) -> WindowSize {
    let num_lines = u16::try_from(metrics.rows).unwrap_or(u16::MAX).max(1);
    let num_cols = u16::try_from(metrics.cols).unwrap_or(u16::MAX).max(1);
    WindowSize {
        num_lines,
        num_cols,
        cell_width: clamp_cell_px(num_cols, px(metrics.cell_w * pixels_per_point)),
        cell_height: clamp_cell_px(num_lines, px(metrics.cell_h * pixels_per_point)),
    }
}

fn px(points: f32) -> u16 {
    // Rounded pixels, at least one, so a cell is never reported 0 pixels wide.
    // `as u16` would turn NaN and infinities into 0.
    if !points.is_finite() {
        return 1;
    }
    let pixels = points.round();
    if !pixels.is_finite() || pixels <= 1.0 {
        1
    } else if pixels >= f32::from(u16::MAX) {
        u16::MAX
    } else {
        pixels as u16
    }
}

/// `cols * cell_px` is stored in a `u16` by alacritty's `Winsize`. Clamp the
/// product so it cannot wrap.
fn clamp_cell_px(cells: u16, cell_px: u16) -> u16 {
    let cells = u32::from(cells.max(1));
    let max_cell = u16::try_from(u32::from(u16::MAX) / cells).unwrap_or(1);
    cell_px.min(max_cell.max(1)).max(1)
}

fn same_window_size(left: WindowSize, right: WindowSize) -> bool {
    left.num_cols == right.num_cols
        && left.num_lines == right.num_lines
        && left.cell_width == right.cell_width
        && left.cell_height == right.cell_height
}

fn pty_size_is_safe(size: WindowSize) -> bool {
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

fn child_can_be_resized(pid: u32) -> bool {
    #[cfg(unix)]
    {
        unix_child_is_alive(pid)
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        true
    }
}

#[cfg(unix)]
fn unix_child_is_alive(pid: u32) -> bool {
    if pid <= 1 {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        linux_pid_is_alive(pid)
    }
    #[cfg(not(target_os = "linux"))]
    {
        should_signal(pid)
    }
}

#[cfg(target_os = "linux")]
fn linux_pid_is_alive(pid: u32) -> bool {
    let Ok(text) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    let Some((_, rest)) = text.rsplit_once(')') else {
        return false;
    };
    let state = rest.split_whitespace().next().unwrap_or("");
    // A zombie still owns the pid, but no shell runs to take a new size.
    !state.is_empty() && !matches!(state, "Z" | "X" | "x")
}

fn pty_pid(pty: &Pty) -> u32 {
    #[cfg(unix)]
    {
        pty.child().id()
    }
    #[cfg(windows)]
    {
        pty.child_watcher()
            .pid()
            .map_or(0, std::num::NonZeroU32::get)
    }
}

/// `true` when `pid` is a live process we are allowed to signal.
/// A reaped pid, pid 1, and this process are not.
#[cfg(unix)]
fn should_signal(pid: u32) -> bool {
    if pid <= 1 {
        return false;
    }
    let Some(parsed) = rustix::process::Pid::from_raw(pid.cast_signed()) else {
        return false;
    };
    if parsed == rustix::process::getpid() || parsed == rustix::process::getpgrp() {
        return false;
    }
    rustix::process::test_kill_process(parsed).is_ok()
}

/// Stop the shell and its descendants. A reaped leader is left alone so the
/// pid cannot be recycled into an unrelated process. The caller's own session
/// is never signaled. Descendants are still reaped when the leader shares
/// that session, including a child that called `setsid`.
fn stop_session(leader: u32) {
    #[cfg(unix)]
    {
        if !should_signal(leader) {
            return;
        }
        // Snapshot before anyone is killed. A `setsid` child is absent here
        // and is reaped from the process tree instead. If our session cannot
        // be read, the leader's may be ours, so nothing is swept.
        let members = session_to_sweep(session_of(std::process::id()), session_of(leader))
            .map(processes_in_session);
        cthulhu_git::git::reap_process_tree(leader);
        if let Some(members) = members {
            for pid in &members {
                signal_pid(*pid, rustix::process::Signal::HUP);
            }
            thread::sleep(Duration::from_millis(50));
            for pid in members {
                signal_pid(pid, rustix::process::Signal::KILL);
            }
        }
    }
    #[cfg(windows)]
    {
        let _ = kill_process_tree(leader);
    }
}

/// The leader's session, when both sessions are known and differ.
#[cfg(unix)]
fn session_to_sweep(mine: Option<i32>, leader: Option<i32>) -> Option<i32> {
    let (mine, leader) = (mine?, leader?);
    (leader != mine).then_some(leader)
}

#[cfg(unix)]
fn signal_pid(pid: u32, signal: rustix::process::Signal) {
    if !should_signal(pid) {
        return;
    }
    let Some(pid) = rustix::process::Pid::from_raw(pid.cast_signed()) else {
        return;
    };
    let _ = rustix::process::kill_process(pid, signal);
}

/// Session id from a `/proc/<pid>/stat` line. `comm` may contain spaces and
/// parentheses, so the split is the last `)`.
#[cfg(target_os = "linux")]
fn session_from_stat(text: &str) -> Option<i32> {
    let rest = text.rsplit_once(')')?.1;
    let mut fields = rest.split_whitespace();
    let _state = fields.next()?;
    let _ppid = fields.next()?;
    let _pgrp = fields.next()?;
    fields.next()?.parse().ok()
}

#[cfg(unix)]
fn session_of(pid: u32) -> Option<i32> {
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        session_from_stat(&text)
    }
    // No session sweep off Linux. On macOS `ps -o sess` prints a kernel
    // pointer that XNU leaves at 0 for every process, so it tells no session
    // apart, and a sweep of that 0 would reach every process.
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        None
    }
}

#[cfg(target_os = "linux")]
fn processes_in_session(session: i32) -> Vec<u32> {
    cthulhu_git::git::proc_pids()
        .filter(|&pid| session_of(pid) == Some(session))
        .collect()
}

#[cfg(all(unix, not(target_os = "linux")))]
fn processes_in_session(_session: i32) -> Vec<u32> {
    Vec::new()
}

#[cfg(windows)]
fn kill_process_tree(pid: u32) -> Result<(), TerminalError> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if pid <= 1 {
        return Ok(());
    }
    // A bare `taskkill` searches the working directory and flashes a console.
    let program = windows_taskkill_path(std::env::var("SystemRoot").ok().as_deref(), |path| {
        Path::new(path).is_file()
    })?;
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    let status = std::process::Command::new(&program)
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|reason| TerminalError::Taskkill {
            program: program.clone(),
            reason,
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(TerminalError::TaskkillFailed(status))
    }
}

pub fn focus_id(view_id: Id) -> Id {
    view_id.with("terminal")
}

/// Takes the keyboard from the terminal. True when it had it as this frame
/// began: a click elsewhere may have taken it earlier in the frame.
pub fn surrender_focus(ctx: &egui::Context, view_id: Id) -> bool {
    let id = focus_id(view_id);
    ctx.memory_mut(|memory| {
        let had = memory.had_focus_last_frame(id) || memory.has_focus(id);
        memory.surrender_focus(id);
        had
    })
}

/// Stops every shell the way closing its panel does, and waits up to `limit`
/// in all for the closers to finish. Once `main` returns, those threads die
/// with the process, and a job that ignores SIGHUP or left the session
/// outlives the app.
pub fn close_all(terminals: impl IntoIterator<Item = Terminal>, limit: Duration) {
    let deadline = Instant::now() + limit;
    let left = || deadline.saturating_duration_since(Instant::now());
    let mut sessions = Vec::new();
    for terminal in terminals {
        match terminal {
            Terminal::Starting(starting) => {
                if let Ok(Ok(session)) = starting.rx.recv_timeout(left()) {
                    sessions.push(session);
                }
            }
            Terminal::Live(session) => sessions.push(session),
            Terminal::Exited { .. } => {}
        }
    }
    for session in &sessions {
        let _ = session.io.send(Msg::Shutdown);
    }
    for session in &sessions {
        let _ = session.stopped.recv_timeout(left());
    }
}

/// Applies PTY replies and notices a shell that exited on its own.
pub fn service(ctx: &egui::Context, terminal: &mut Option<Terminal>) {
    adopt_starting(terminal);
    let Some(Terminal::Live(session)) = terminal else {
        return;
    };
    if session.poll(ctx) {
        *terminal = Some(Terminal::Exited {
            message: "The shell exited.".to_owned(),
        });
    }
}

fn adopt_starting(terminal: &mut Option<Terminal>) {
    let Some(Terminal::Starting(starting)) = terminal else {
        return;
    };
    match starting.rx.try_recv() {
        Ok(Ok(session)) => *terminal = Some(Terminal::Live(session)),
        Ok(Err(error)) => {
            *terminal = Some(Terminal::Exited {
                message: error.to_string(),
            });
        }
        Err(TryRecvError::Empty) => {}
        Err(TryRecvError::Disconnected) => {
            *terminal = Some(Terminal::Exited {
                message: "Could not start the shell.".to_owned(),
            });
        }
    }
}

/// Rows the settings preview keeps on the PTY. The widget draws only the
/// prompt block. A short screen scrolls a multi-line prompt away before it
/// can be measured, and a pixel height shrinks to a handful of rows when the
/// terminal face is large.
const PREVIEW_SCREEN_ROWS: usize = 32;

/// Most lines the settings preview draws. A longer block keeps the rows
/// nearest the cursor, so a noisy startup file does not take the page.
const PREVIEW_MAX_LINES: usize = 8;

/// Rows the settings preview should reserve for the current prompt.
///
/// One row until the shell is on screen. A live shell reports the prompt
/// block that ends at the cursor.
pub fn preview_line_count(terminal: Option<&Terminal>) -> usize {
    let Some(Terminal::Live(session)) = terminal else {
        return 1;
    };
    let term = session.term.lock();
    prompt_span(&term).len().max(1)
}

/// A grid coordinate. A terminal taller than `i32::MAX` rows is not a real window.
fn grid_i32(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Screen rows of the prompt block, ending at the cursor.
///
/// A blank row ends the walk upward. Starship prints one before the prompt,
/// and a shell leaves one after command output. That blank stays out of the
/// preview. A block longer than [`PREVIEW_MAX_LINES`] keeps the rows nearest
/// the cursor.
fn prompt_span<T: EventListener>(term: &Term<T>) -> Range<usize> {
    let rows = term.screen_lines();
    if rows == 0 {
        return 0..1;
    }
    let content = term.renderable_content();
    let offset = grid_i32(content.display_offset);
    let cursor_line = content.cursor.point.line.0;
    let mut filled = vec![false; rows];
    for indexed in content.display_iter {
        if indexed
            .flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
        {
            continue;
        }
        let row = indexed.point.line.0 + offset;
        if row < 0 || row >= grid_i32(rows) {
            continue;
        }
        if cell_holds_prompt(indexed.cell) {
            filled[row as usize] = true;
        }
    }
    let cursor_row = (cursor_line + offset).clamp(0, grid_i32(rows) - 1) as usize;
    prompt_rows(&filled, cursor_row, PREVIEW_MAX_LINES)
}

/// A cell the preview treats as prompt content.
///
/// A colored or inverse space still counts. Powerline prompts pad with those.
fn cell_holds_prompt(cell: &Cell) -> bool {
    if cell.flags.contains(Flags::HIDDEN) {
        return false;
    }
    if cell.flags.contains(Flags::INVERSE) || cell.c != ' ' {
        return true;
    }
    if cell.zerowidth().is_some_and(|extra| !extra.is_empty()) {
        return true;
    }
    !matches!(cell.bg, Color::Named(NamedColor::Background))
}

/// `filled[row]` is set when that screen row has prompt content.
///
/// The range always includes `cursor_row`. It walks up through filled rows
/// and stops at the first blank. `max_lines` keeps the end nearest the cursor.
fn prompt_rows(filled: &[bool], cursor_row: usize, max_lines: usize) -> Range<usize> {
    if filled.is_empty() {
        return 0..1;
    }
    let cursor = cursor_row.min(filled.len() - 1);
    let max_lines = max_lines.max(1);
    let mut start = cursor;
    while start > 0 && filled[start - 1] {
        start -= 1;
    }
    let shown = cursor + 1 - start;
    if shown > max_lines {
        start = cursor + 1 - max_lines;
    }
    start..cursor + 1
}

/// Paint the strip and, the first time, start the shell. Returns true on the
/// frame the strip loses the keyboard, so the caller can read again what a
/// command typed there may have changed.
///
/// When `interactive` is false the shell still runs, so the prompt uses the
/// current face, but pointer and keyboard are ignored. The widget shows the
/// prompt block. The PTY stays [`PREVIEW_SCREEN_ROWS`] tall so that block is
/// not scrolled away.
pub fn show(
    ui: &mut Ui,
    terminal: &mut Option<Terminal>,
    cwd: &Path,
    view_id: Id,
    palette: &Palette,
    interactive: bool,
) -> bool {
    let visible = ui.available_rect_before_wrap();
    let mut metrics = metrics(ui, visible);
    if !interactive {
        metrics.rows = PREVIEW_SCREEN_ROWS;
    }
    let painter = ui.painter().with_clip_rect(visible);
    painter.rect_filled(visible, 0.0, palette.background);

    adopt_starting(terminal);
    if terminal.is_none() {
        *terminal = Some(begin_shell(ui.ctx(), cwd, &metrics, user_shell));
        adopt_starting(terminal);
    }
    if matches!(terminal, Some(Terminal::Starting(_))) {
        ui.ctx().request_repaint();
        painter.text(
            visible.center(),
            Align2::CENTER_CENTER,
            "Starting shell…",
            metrics.font.clone(),
            palette.text_muted,
        );
    }

    if !interactive {
        surrender_focus(ui.ctx(), view_id);
    }

    let mut restart = false;
    let mut left = false;
    match terminal {
        Some(Terminal::Exited { message }) => {
            restart = exited_prompt(ui, visible, message, palette, interactive);
        }
        Some(Terminal::Live(session)) => {
            let mut origin = visible.min;
            if interactive {
                // Before `interact`: egui moves focus when the focused widget
                // registers, and Tab itself belongs to the shell.
                if ui.memory(|memory| memory.has_focus(focus_id(view_id)))
                    && let Some(direction) = leave_direction(ui)
                {
                    ui.memory_mut(|memory| memory.move_focus(direction));
                }
                let response = ui.interact(visible, focus_id(view_id), Sense::click_and_drag());
                // Only the name: the screen's text, which can hold a token, stays
                // out of the accessibility tree.
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Terminal, true, "Terminal")
                });
                let response = response.on_hover_cursor(CursorIcon::Text);
                if response.hovered() && ui.input(|input| input.pointer.primary_pressed()) {
                    response.request_focus();
                }
                session.resize(&metrics, ui.pixels_per_point());
                let focused = response.has_focus();
                // Once: egui's `lost_focus` stays true for two frames.
                left = !focused && ui.memory(|memory| memory.had_focus_last_frame(response.id));
                report_focus(session, focused);
                handle_pointer(ui, session, &response, visible, &metrics);
                if focused {
                    // egui moves focus on Tab and the arrows and drops it on
                    // Escape. In a terminal those keys belong to the shell.
                    let shell_keys = EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    };
                    ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, shell_keys));
                    handle_keys(ui, session);
                }
            } else {
                session.resize(&metrics, ui.pixels_per_point());
                let span = {
                    let term = session.term.lock();
                    prompt_span(&term)
                };
                origin.y -= span.start as f32 * metrics.cell_h;
                // A column change reflows the prompt after the box was sized.
                let reserved = visible.height() / metrics.cell_h;
                if (reserved - span.len() as f32).abs() > 0.5 {
                    ui.ctx().request_repaint();
                }
            }
            {
                let term = session.term.lock();
                paint(&painter, &term, origin, &metrics, palette);
            }
        }
        Some(Terminal::Starting(_)) | None => {}
    }
    if restart {
        *terminal = Some(begin_shell(ui.ctx(), cwd, &metrics, user_shell));
    }
    left
}

/// Ctrl+Tab and Ctrl+Shift+Tab move focus out of the terminal, as they do
/// out of GTK and Qt text views, which keep Tab for themselves.
fn leave_direction(ui: &mut Ui) -> Option<FocusDirection> {
    ui.input_mut(|input| {
        if input.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab) {
            Some(FocusDirection::Previous)
        } else if input.consume_key(Modifiers::CTRL, Key::Tab) {
            Some(FocusDirection::Next)
        } else {
            None
        }
    })
}

/// The user's shell, from `SHELL` and the passwd entry of this process.
fn user_shell() -> Result<ShellArgv, TerminalError> {
    let unset = vars_to_unset(std::env::vars_os());
    let unset_refs: Vec<&str> = unset.iter().map(String::as_str).collect();
    shell_argv(
        this_host(),
        std::env::var_os("SHELL").as_deref(),
        passwd_shell().as_deref(),
        &unset_refs,
    )
}

/// `shell` runs on the worker: the app passes [`user_shell`], which reads
/// `/etc/passwd`.
fn begin_shell(
    ctx: &egui::Context,
    cwd: &Path,
    metrics: &Metrics,
    shell: impl FnOnce() -> Result<ShellArgv, TerminalError> + Send + 'static,
) -> Terminal {
    if let Err(error) = ensure_cwd(cwd) {
        return Terminal::Exited {
            message: error.to_string(),
        };
    }
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    let cwd = cwd.to_path_buf();
    let metrics = metrics.clone();
    let started = move || shell().and_then(|argv| ShellSession::spawn(&cwd, &ctx, &metrics, argv));
    thread::spawn(move || match started() {
        Ok((session, closer)) => {
            // A dropped receiver means the repository closed first. Drop the
            // session on this worker, not on the egui thread.
            let _ = tx.send(Ok(session));
            closer.run();
        }
        Err(error) => {
            let _ = tx.send(Err(error));
        }
    });
    Terminal::Starting(StartingShell { rx })
}

/// For a test of another screen: `/bin/sh` prints `prompt` and waits, as a
/// shell does after its prompt. Never the developer's shell, and nothing that
/// redraws on a resize, as readline does.
#[cfg(all(test, unix))]
pub(crate) fn begin_test_shell(ui: &Ui, cwd: &Path, prompt: &str) -> Terminal {
    let metrics = metrics(ui, ui.available_rect_before_wrap());
    let script = r#"printf %s "$1"; exec cat"#;
    let args = ["-u", "ENV", "--", "/bin/sh", "-c", script, "sh", prompt];
    let argv = ShellArgv {
        program: "/usr/bin/env".to_owned(),
        args: args.map(str::to_owned).to_vec(),
    };
    begin_shell(ui.ctx(), cwd, &metrics, move || Ok(argv))
}

fn exited_prompt(
    ui: &mut Ui,
    rect: Rect,
    message: &str,
    palette: &Palette,
    interactive: bool,
) -> bool {
    if !interactive {
        let font = egui::TextStyle::Body.resolve(ui.style());
        ui.painter().text(
            rect.left_top(),
            Align2::LEFT_TOP,
            message,
            font,
            palette.text_muted,
        );
        return false;
    }
    let mut restart = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space((rect.height() * 0.3).max(0.0));
            ui.label(RichText::new(message).color(palette.text_muted));
            ui.add_space(8.0);
            if ui.button("Start shell again").clicked() {
                restart = true;
            }
        });
    });
    restart
}

fn metrics(ui: &Ui, rect: Rect) -> Metrics {
    let font = super::fonts::terminal_font_id(ui);
    let (cell_w, cell_h) = ui.ctx().fonts_mut(|fonts| {
        (
            fonts.glyph_width(&font, 'M').max(1.0),
            fonts.row_height(&font).max(1.0),
        )
    });
    Metrics {
        cols: ((rect.width() / cell_w).floor() as usize).max(1),
        rows: ((rect.height() / cell_h).floor() as usize).max(1),
        cell_w,
        cell_h,
        font,
    }
}

/// The cells on screen and where, scrolled `offset` lines back. A wide
/// character's spacer is skipped: the character itself spans both columns.
fn screen_cells(
    cells: GridIterator<'_, Cell>,
    offset: usize,
) -> impl Iterator<Item = (Point<usize>, Indexed<&Cell>)> {
    cells.filter_map(move |indexed| {
        if indexed
            .flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
        {
            return None;
        }
        Some((point_to_viewport(offset, indexed.point)?, indexed))
    })
}

/// The strength alacritty gives a dim color it derives from a normal one
/// (`DIM_FACTOR` in its `display/color.rs`).
const DIM_FACTOR: f32 = 0.66;

/// The screen, its top-left cell at `origin`.
fn paint<T: EventListener>(
    painter: &Painter,
    term: &Term<T>,
    origin: Pos2,
    metrics: &Metrics,
    palette: &Palette,
) {
    let content = term.renderable_content();
    let offset = content.display_offset;
    let cursor = content.cursor;
    let selection = content.selection;
    let colors = content.colors;
    // The grid has the strip's size, and the painter clips to the strip.
    for (point, indexed) in screen_cells(content.display_iter, offset) {
        let selected = selection
            .is_some_and(|range| range.contains_cell(&indexed, cursor.point, cursor.shape));
        let mut fg = resolve_color(indexed.fg, colors, palette);
        let mut bg = resolve_color(indexed.bg, colors, palette);
        if indexed.flags.contains(Flags::DIM) {
            fg = dim(fg);
        }
        if indexed.flags.contains(Flags::INVERSE) {
            std::mem::swap(&mut fg, &mut bg);
        }
        // Selected text takes the theme's text color: black and bright
        // black would vanish on the selection.
        if selected {
            bg = palette.selection;
            fg = palette.text;
        }
        let on_cursor = cursor.point == indexed.point && cursor.shape != CursorShape::Hidden;
        if on_cursor && cursor.shape == CursorShape::Block {
            std::mem::swap(&mut fg, &mut bg);
        }
        let wide = indexed.flags.contains(Flags::WIDE_CHAR);
        let cell = cell_rect(origin, metrics, point.column.0, point.line, wide);
        if bg != palette.background || selected || on_cursor {
            painter.rect_filled(cell, 0.0, bg);
        }
        if !indexed.flags.contains(Flags::HIDDEN) {
            if indexed.c != ' ' {
                let mut text = String::new();
                text.push(indexed.c);
                if let Some(extra) = indexed.zerowidth() {
                    text.extend(extra);
                }
                painter.text(cell.min, Align2::LEFT_TOP, text, metrics.font.clone(), fg);
            }
            for line in text_lines(indexed.flags, cell) {
                painter.rect_filled(line, 0.0, fg);
            }
        }
        if on_cursor && cursor.shape != CursorShape::Block {
            paint_cursor(painter, cell, cursor, fg);
        }
    }
}

fn paint_cursor(painter: &Painter, cell: Rect, cursor: RenderableCursor, color: Color32) {
    let rect = match cursor.shape {
        CursorShape::Underline => {
            Rect::from_min_max(Pos2::new(cell.min.x, cell.max.y - 2.0), cell.max)
        }
        CursorShape::Beam => Rect::from_min_max(cell.min, Pos2::new(cell.min.x + 2.0, cell.max.y)),
        CursorShape::HollowBlock => {
            painter.rect_stroke(cell, 0.0, Stroke::new(1.0, color), egui::StrokeKind::Inside);
            return;
        }
        CursorShape::Block | CursorShape::Hidden => return,
    };
    painter.rect_filled(rect, 0.0, color);
}

/// The lines SGR draws across a cell, one point thick: one under it for SGR 4
/// (its double, curly, dotted and dashed styles look the same here), and one
/// through its middle for SGR 9.
fn text_lines(flags: Flags, cell: Rect) -> impl Iterator<Item = Rect> {
    let under = flags
        .intersects(Flags::ALL_UNDERLINES)
        .then(|| Rect::from_min_max(Pos2::new(cell.min.x, cell.max.y - 1.0), cell.max));
    let through = flags.contains(Flags::STRIKEOUT).then(|| {
        let y = cell.center().y;
        Rect::from_x_y_ranges(cell.x_range(), y - 0.5..=y + 0.5)
    });
    under.into_iter().chain(through)
}

/// SGR 2: the color at alacritty's [`DIM_FACTOR`] of its strength.
fn dim(color: Color32) -> Color32 {
    let scale = |channel: u8| (f32::from(channel) * DIM_FACTOR) as u8;
    Color32::from_rgb(scale(color.r()), scale(color.g()), scale(color.b()))
}

fn cell_rect(origin: Pos2, metrics: &Metrics, col: usize, row: usize, wide: bool) -> Rect {
    let span = if wide { 2.0 } else { 1.0 };
    let min = Pos2::new(
        origin.x + col as f32 * metrics.cell_w,
        origin.y + row as f32 * metrics.cell_h,
    );
    Rect::from_min_size(min, Vec2::new(metrics.cell_w * span, metrics.cell_h))
}

/// What `color` paints with: the color the program set, else this widget's.
/// Text, bright text and the cursor are the palette's text; the ANSI colors
/// and the 256-color cube are [`ansi_color`], the dim ones at normal strength.
fn resolve_color(color: Color, colors: &color::Colors, palette: &Palette) -> Color32 {
    let index = match color {
        Color::Spec(rgb) => return Color32::from_rgb(rgb.r, rgb.g, rgb.b),
        Color::Indexed(index) => usize::from(index),
        Color::Named(named) => named as usize,
    };
    if let Some(rgb) = colors[index] {
        return Color32::from_rgb(rgb.r, rgb.g, rgb.b);
    }
    let dim = NamedColor::DimBlack as usize;
    match color {
        Color::Named(NamedColor::Background) => palette.background,
        Color::Named(NamedColor::DimForeground) => palette.text_muted,
        // Past the 256 colors: read as a color number, the cursor would be
        // green and the bright text yellow.
        Color::Named(
            NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::Cursor,
        ) => palette.text,
        Color::Named(_) if index >= dim => ansi_color((index - dim) as u8),
        // A color number: below 256.
        _ => ansi_color(index as u8),
    }
}

/// The answer to a color query (OSC 4, 10, 11, 12): the color the program set,
/// or else the one this widget paints.
fn reported_color(colors: &color::Colors, index: usize, palette: &Palette) -> Rgb {
    let color = match u8::try_from(index) {
        Ok(ansi) => Color::Indexed(ansi),
        Err(_) if index == NamedColor::Background as usize => Color::Named(NamedColor::Background),
        Err(_) if index == NamedColor::Cursor as usize => Color::Named(NamedColor::Cursor),
        Err(_) => Color::Named(NamedColor::Foreground),
    };
    let painted = resolve_color(color, colors, palette);
    Rgb {
        r: painted.r(),
        g: painted.g(),
        b: painted.b(),
    }
}

/// The sixteen ANSI colors, the 6×6×6 cube and the gray ramp, as xterm
/// numbers them.
fn ansi_color(index: u8) -> Color32 {
    const ANSI: [[u8; 3]; 16] = [
        [0x1a, 0x1b, 0x26],
        [0xf7, 0x76, 0x8e],
        [0x9e, 0xce, 0x6a],
        [0xe0, 0xaf, 0x68],
        [0x7a, 0xa2, 0xf7],
        [0xbb, 0x9a, 0xf7],
        [0x7d, 0xcf, 0xff],
        [0xc0, 0xca, 0xf5],
        // Light enough for 4.5:1 on the background: zsh-autosuggestions
        // draws its suggestions in bright black.
        [0x73, 0x7c, 0xa8],
        [0xff, 0x9e, 0x64],
        [0x73, 0xda, 0xca],
        [0xfa, 0xba, 0x4a],
        [0x2a, 0xc3, 0xde],
        [0xc7, 0xa9, 0xff],
        [0xb4, 0xf9, 0xf8],
        [0xd5, 0xdb, 0xe6],
    ];
    if index < 16 {
        let [r, g, b] = ANSI[usize::from(index)];
        return Color32::from_rgb(r, g, b);
    }
    if index < 232 {
        let cube = index - 16;
        let level = |step: u8| {
            if step == 0 { 0 } else { 55 + step * 40 }
        };
        return Color32::from_rgb(level(cube / 36), level((cube / 6) % 6), level(cube % 6));
    }
    let gray = 8 + 10 * (index - 232);
    Color32::from_gray(gray)
}

/// The buttons a program hears of, in the order of their codes.
const BUTTONS: [PointerButton; 3] = [
    PointerButton::Primary,
    PointerButton::Middle,
    PointerButton::Secondary,
];

/// Tells a program that asked (`?1004h`, as tmux and vim do) when the
/// terminal gains or loses the keyboard. egui's `has_focus` already counts the
/// window's focus.
fn report_focus(session: &mut ShellSession, focused: bool) {
    if session.input.focused == focused {
        return;
    }
    session.input.focused = focused;
    if session.term.lock().mode().contains(TermMode::FOCUS_IN_OUT) {
        session.write(if focused {
            b"\x1b[I".as_slice()
        } else {
            b"\x1b[O"
        });
    }
}

fn handle_pointer(
    ui: &mut Ui,
    session: &mut ShellSession,
    response: &egui::Response,
    rect: Rect,
    metrics: &Metrics,
) {
    let (pressed, released, scroll_y, modifiers) = ui.input(|input| {
        let pointer = &input.pointer;
        (
            BUTTONS.map(|button| pointer.button_pressed(button)),
            BUTTONS.map(|button| pointer.button_released(button)),
            input.smooth_scroll_delta.y,
            input.modifiers,
        )
    });
    let (mode, offset) = {
        let term = session.term.lock();
        (*term.mode(), term.grid().display_offset())
    };
    let selecting = !mode.intersects(TermMode::MOUSE_MODE) || modifiers.shift;
    let over = response.hovered() || response.dragged();
    let Some(pos) = response
        .interact_pointer_pos()
        .or_else(|| ui.input(|input| input.pointer.hover_pos()))
    else {
        return;
    };
    let hit = hit_at(rect, pos, metrics, offset);
    let cell = (hit.col, hit.row);
    let moved = session.input.cell.replace(cell) != Some(cell);

    if selecting {
        // A press anywhere in the window lands here and starts an empty
        // selection, which clears the old one as egui's labels do. Only a
        // drag of the strip extends it. Output that scrolls the screen before
        // the drag begins moves its start along with the text.
        if pressed[0] {
            let selection = Selection::new(SelectionType::Simple, hit.point, hit.side);
            session.term.lock().selection = Some(selection);
        } else if response.dragged_by(PointerButton::Primary)
            && let Some(selection) = session.term.lock().selection.as_mut()
        {
            selection.update(hit.point, hit.side);
        }
    } else if over {
        // As in alacritty: the move first, with the buttons held before it.
        if moved && let Some(code) = motion_code(mode, session.input.buttons) {
            report(session, mode, button_code(code, modifiers), &hit, false);
        }
        for (index, code) in [0_u8, 1, 2].into_iter().enumerate() {
            if pressed[index] {
                session.input.buttons[index] = true;
                report(session, mode, button_code(code, modifiers), &hit, false);
            }
        }
    }
    // A program hears the release of a press it heard wherever the pointer
    // is, as after a drag past the strip, but not under Shift.
    for (index, code) in [0_u8, 1, 2].into_iter().enumerate() {
        if released[index] && std::mem::take(&mut session.input.buttons[index]) && !selecting {
            report(session, mode, button_code(code, modifiers), &hit, true);
        }
    }

    if over && scroll_y != 0.0 {
        ui.input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
        scroll_or_report(session, scroll_y, metrics.cell_h, &hit, modifiers, mode);
    }
}

/// The code of a move, as xterm has it: 32 plus the first button held under
/// `?1002` or `?1003`, or 35 with none held under `?1003`.
fn motion_code(mode: TermMode, buttons: [bool; 3]) -> Option<u8> {
    match (32..).zip(buttons).find(|&(_, held)| held) {
        Some((code, _)) => mode
            .intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION)
            .then_some(code),
        None => mode.contains(TermMode::MOUSE_MOTION).then_some(35),
    }
}

fn report(session: &ShellSession, mode: TermMode, code: u8, hit: &CellHit, release: bool) {
    if let Some(bytes) = mouse_report(mode, code, hit.col, hit.row, release) {
        session.write(bytes);
    }
}

fn scroll_or_report(
    session: &mut ShellSession,
    scroll_y: f32,
    cell_h: f32,
    hit: &CellHit,
    modifiers: Modifiers,
    mode: TermMode,
) {
    let lines = scroll_steps(&mut session.input.wheel, scroll_y, cell_h);
    if mode.intersects(TermMode::MOUSE_MODE) {
        let button = if lines > 0 { 64 } else { 65 };
        let code = button_code(button, modifiers);
        for _ in 0..lines.unsigned_abs() {
            report(session, mode, code, hit, false);
        }
        return;
    }
    if !mode.contains(TermMode::ALT_SCREEN) {
        session.term.lock().scroll_display(Scroll::Delta(lines));
        return;
    }
    // The alternate screen has no history. As in alacritty, with
    // ALTERNATE_SCROLL (on unless a program turns it off) the wheel sends
    // arrows, which less, man and git's pager scroll with.
    if mode.contains(TermMode::ALTERNATE_SCROLL) {
        let letter = if lines > 0 { b'A' } else { b'B' };
        let arrow = cursor_key(letter, 1, mode.contains(TermMode::APP_CURSOR));
        session.write(arrow.repeat(lines.unsigned_abs() as usize));
    }
}

/// Whole lines, up positive, in the wheel points `pending` from earlier
/// frames plus this frame's `delta`, at most 8 a frame; the fraction left
/// stays pending. egui spreads one notch of a wheel over about ten frames,
/// and a trackpad sends a few points a frame.
fn scroll_steps(pending: &mut f32, delta: f32, cell_h: f32) -> i32 {
    *pending += delta;
    let lines = (*pending / cell_h).trunc();
    *pending -= lines * cell_h;
    lines.clamp(-8.0, 8.0) as i32
}

struct CellHit {
    point: Point,
    side: Side,
    col: usize,
    row: usize,
}

/// The cell under `pos`, clamped to the screen, its grid point while the view
/// is scrolled `offset` lines back, and the half of it `pos` is on. As in
/// alacritty, past the last column is the right half of that column.
fn hit_at(rect: Rect, pos: Pos2, metrics: &Metrics, offset: usize) -> CellHit {
    let x = (pos.x - rect.min.x) / metrics.cell_w;
    let col = x.floor().clamp(0.0, (metrics.cols - 1) as f32);
    let row = ((pos.y - rect.min.y) / metrics.cell_h).floor();
    let row = row.clamp(0.0, (metrics.rows - 1) as f32) as usize;
    let side = if x - col > 0.5 {
        Side::Right
    } else {
        Side::Left
    };
    let col = col as usize;
    CellHit {
        point: viewport_to_point(offset, Point::new(row, Column(col))),
        side,
        col,
        row,
    }
}

fn button_code(button: u8, modifiers: Modifiers) -> u8 {
    let mut code = button;
    if modifiers.shift {
        code += 4;
    }
    if modifiers.alt {
        code += 8;
    }
    if modifiers.ctrl {
        code += 16;
    }
    code
}

/// A mouse report as the program asked for it: SGR under `?1006`, or else
/// xterm's bytes, which have one release code for all buttons and one byte
/// per coordinate from 33. Those cannot reach past 222, or 2014 in UTF-8
/// under `?1005`, so a report there is dropped, as in alacritty.
fn mouse_report(
    mode: TermMode,
    code: u8,
    col: usize,
    row: usize,
    release: bool,
) -> Option<Vec<u8>> {
    if mode.contains(TermMode::SGR_MOUSE) {
        let action = if release { 'm' } else { 'M' };
        return Some(format!("\x1b[<{code};{};{}{action}", col + 1, row + 1).into_bytes());
    }
    let code = if release { code | 3 } else { code };
    let mut report = vec![0x1b, b'[', b'M', 32 + code];
    for coordinate in [col, row] {
        let value = coordinate + 33;
        if mode.contains(TermMode::UTF8_MOUSE) {
            let value = char::from_u32(u32::try_from(value).ok()?).filter(|c| c.len_utf8() <= 2)?;
            report.extend_from_slice(value.encode_utf8(&mut [0; 4]).as_bytes());
        } else {
            report.push(u8::try_from(value).ok()?);
        }
    }
    Some(report)
}

fn handle_keys(ui: &mut Ui, session: &mut ShellSession) {
    let ctx = ui.ctx().clone();
    let frame = ctx.cumulative_frame_nr();
    let asked = session.input.paste_asked.take_if(|asked| *asked < frame);
    let pasting = asked.is_some_and(|asked| asked + 1 == frame);
    let mut events = ui.input_mut(|input| std::mem::take(&mut input.events));
    // egui emits `Key` before `Text`. Option+key produces a composed
    // character; writing ESC+letter as well would discard it.
    let composed = events
        .iter()
        .any(|event| matches!(event, Event::Text(text) if option_text_is_composed(text)));
    // egui stamps each key with the modifiers held when it went down, and
    // puts every change of them in the stream. Text and pastes, which carry
    // none, take them from there: Alt can be up again by the frame's end.
    // Before the first of either, the frame's last state stands in.
    let mut held = ui.input(|input| input.modifiers);
    let mut kept = Vec::new();
    for event in events.drain(..) {
        if let Event::Key { modifiers, .. } | Event::ModifiersChanged(modifiers) = &event {
            held = *modifiers;
        }
        if composed && alt_letter_key_is_redundant(&event) {
            continue;
        }
        if consumes(&event) {
            apply_key(&ctx, session, event, held, pasting);
        } else {
            kept.push(event);
        }
    }
    ui.input_mut(|input| input.events = kept);
}

fn consumes(event: &Event) -> bool {
    match event {
        Event::Text(_) | Event::Paste(_) | Event::PasteImage(_) | Event::Copy | Event::Cut => true,
        Event::Key { modifiers, .. } => !(cfg!(target_os = "macos") && modifiers.command),
        _ => false,
    }
}

/// `modifiers` are the ones held when `event` came. `pasting` says the frame
/// brings the clipboard the terminal asked for.
fn apply_key(
    ctx: &egui::Context,
    session: &mut ShellSession,
    event: Event,
    modifiers: Modifiers,
    pasting: bool,
) {
    match event {
        Event::Text(text) => {
            if let Some(bytes) = text_input_bytes(&text, modifiers) {
                type_bytes(session, bytes);
            }
        }
        Event::Paste(_) | Event::PasteImage(_) if !pasting && is_ctrl_v(modifiers) => {
            type_bytes(session, b"\x16");
        }
        Event::Paste(text) => type_bytes(session, paste_bytes(&text, bracketed(session))),
        Event::Copy => {
            if !copy_selection(ctx, session) && !cfg!(target_os = "macos") {
                type_bytes(session, b"\x03");
            }
        }
        Event::Cut => {
            if !cfg!(target_os = "macos") {
                type_bytes(session, b"\x18");
            }
        }
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => match clipboard_key(key, modifiers) {
            Some(Clipboard::Copy) => {
                copy_selection(ctx, session);
            }
            Some(Clipboard::Paste) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                session.input.paste_asked = Some(ctx.cumulative_frame_nr());
            }
            None => {
                let app_cursor = session.term.lock().mode().contains(TermMode::APP_CURSOR);
                if let Some(bytes) = encode_key(key, modifiers, app_cursor) {
                    type_bytes(session, bytes);
                }
            }
        },
        _ => {}
    }
}

/// Writes what the user typed or pasted. As in alacritty, the view goes back
/// to the bottom, where the shell answers.
fn type_bytes(session: &ShellSession, bytes: impl Into<Cow<'static, [u8]>>) {
    let bytes = bytes.into();
    {
        let mut term = session.term.lock();
        if term.grid().display_offset() != 0 {
            term.scroll_display(Scroll::Bottom);
        }
    }
    session.write(bytes);
}

fn bracketed(session: &ShellSession) -> bool {
    session
        .term
        .lock()
        .mode()
        .contains(TermMode::BRACKETED_PASTE)
}

/// Copies the selection, which stays, as in gnome-terminal. `false` when
/// nothing is selected.
fn copy_selection(ctx: &egui::Context, session: &ShellSession) -> bool {
    let text = session.term.lock().selection_to_string();
    let Some(text) = text.filter(|text| !text.is_empty()) else {
        return false;
    };
    ctx.copy_text(text);
    true
}

enum Clipboard {
    Copy,
    Paste,
}

/// The keys Linux and Windows terminals copy and paste with, so that Ctrl+C
/// and Ctrl+V stay with the shell: Ctrl+Shift+C or Ctrl+Insert copies,
/// Ctrl+Shift+V or Shift+Insert pastes. macOS copies and pastes with Cmd,
/// which egui sends as `Event::Copy` and `Event::Paste`.
fn clipboard_key(key: Key, modifiers: Modifiers) -> Option<Clipboard> {
    if cfg!(target_os = "macos") || modifiers.alt {
        return None;
    }
    match (key, modifiers.ctrl, modifiers.shift) {
        (Key::C, true, true) | (Key::Insert, true, false) => Some(Clipboard::Copy),
        (Key::V, true, true) | (Key::Insert, false, true) => Some(Clipboard::Paste),
        _ => None,
    }
}

/// Whether a paste the terminal did not ask for is Ctrl+V, which egui turns
/// into a paste on Linux and Windows. The shell gets ^V for it, which vim's
/// block selection and readline's quoted-insert need. With nothing on the
/// clipboard egui sends no event for Ctrl+V at all.
fn is_ctrl_v(modifiers: Modifiers) -> bool {
    !cfg!(target_os = "macos") && modifiers.ctrl && !modifiers.shift && !modifiers.alt
}

fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    // Bracketed paste ends at ESC [201~. A paste that contains that sequence
    // is then typed as a command. C0 controls other than tab and newline are
    // removed before the markers are added. CR is the newline the PTY uses.
    let sanitized: String = text
        .chars()
        .filter(|ch| paste_char_is_allowed(*ch))
        .collect();
    let mut payload = sanitized.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed {
        payload = format!("\x1b[200~{payload}\x1b[201~");
    }
    payload.into_bytes()
}

/// Bytes for `Event::Text`. Alt and an ASCII letter is sent by its key event
/// as ESC+letter, so the text adds nothing. Other text with Alt is Option's
/// composed character on macOS, and goes after ESC elsewhere, as xterm sends
/// Alt+. or Alt+1 for readline.
fn text_input_bytes(text: &str, modifiers: Modifiers) -> Option<Vec<u8>> {
    if modifiers.ctrl || text.is_empty() {
        return None;
    }
    if !modifiers.alt || option_text_is_composed(text) {
        return Some(text.as_bytes().to_vec());
    }
    (!is_ascii_letter(text)).then(|| [b"\x1b", text.as_bytes()].concat())
}

/// Text that macOS composed with Option, such as å or ≥: anything but a plain
/// ASCII letter.
fn option_text_is_composed(text: &str) -> bool {
    cfg!(target_os = "macos") && !text.is_empty() && !is_ascii_letter(text)
}

fn is_ascii_letter(text: &str) -> bool {
    let mut chars = text.chars();
    matches!((chars.next(), chars.next()), (Some(ch), None) if ch.is_ascii_alphabetic())
}

fn alt_letter_key_is_redundant(event: &Event) -> bool {
    match event {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => modifiers.alt && !modifiers.ctrl && letter(*key).is_some(),
        _ => false,
    }
}

fn paste_char_is_allowed(ch: char) -> bool {
    match u32::from(ch) {
        0x09 | 0x0A | 0x0D => true,
        code if code < 0x20 => false,
        _ => true,
    }
}

/// The bytes xterm sends for `key`. `app_cursor` is the terminal's
/// application cursor mode (DECCKM). A plain letter is text, not a key, so it
/// sends nothing here.
fn encode_key(key: Key, modifiers: Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    let modified = xterm_mod(modifiers);
    let bytes = match key {
        Key::Enter => meta(modifiers, b"\r"),
        Key::Backspace => meta(modifiers, b"\x7f"),
        Key::Tab if modifiers.shift => meta(modifiers, b"\x1b[Z"),
        Key::Tab => meta(modifiers, b"\t"),
        Key::Escape => vec![0x1b],
        Key::ArrowUp => cursor_key(b'A', modified, app_cursor),
        Key::ArrowDown => cursor_key(b'B', modified, app_cursor),
        Key::ArrowRight => cursor_key(b'C', modified, app_cursor),
        Key::ArrowLeft => cursor_key(b'D', modified, app_cursor),
        Key::Home => cursor_key(b'H', modified, app_cursor),
        Key::End => cursor_key(b'F', modified, app_cursor),
        Key::PageUp => csi_tilde(5, modified),
        Key::PageDown => csi_tilde(6, modified),
        Key::Delete => csi_tilde(3, modified),
        Key::Insert => csi_tilde(2, modified),
        // F1–F4 are SS3 alone (`kf1`) and `CSI 1;<mod>` with modifiers
        // (`kf13`, `kf25`, …), as xterm's terminfo describes them.
        Key::F1 => cursor_key(b'P', modified, true),
        Key::F2 => cursor_key(b'Q', modified, true),
        Key::F3 => cursor_key(b'R', modified, true),
        Key::F4 => cursor_key(b'S', modified, true),
        Key::F5 => csi_tilde(15, modified),
        Key::F6 => csi_tilde(17, modified),
        Key::F7 => csi_tilde(18, modified),
        Key::F8 => csi_tilde(19, modified),
        Key::F9 => csi_tilde(20, modified),
        Key::F10 => csi_tilde(21, modified),
        Key::F11 => csi_tilde(23, modified),
        Key::F12 => csi_tilde(24, modified),
        _ => return letter_key(key, modifiers),
    };
    Some(bytes)
}

/// `bytes`, after ESC when Alt is held, as xterm sends Enter, Tab and
/// Backspace. Ctrl and Shift would change them only under xterm's
/// modifyOtherKeys, which no program can turn on here: alacritty's `Term`
/// does not track it.
fn meta(modifiers: Modifiers, bytes: &[u8]) -> Vec<u8> {
    let escape: &[u8] = if modifiers.alt { b"\x1b" } else { b"" };
    [escape, bytes].concat()
}

/// The arrows, Home and End, as xterm sends them: `CSI <letter>`, or SS3
/// (`ESC O <letter>`) in application cursor mode. With modifiers,
/// `CSI 1;<mod> <letter>` in either mode.
fn cursor_key(letter: u8, modified: u8, app_cursor: bool) -> Vec<u8> {
    if modified == 1 {
        if app_cursor {
            vec![0x1b, b'O', letter]
        } else {
            vec![0x1b, b'[', letter]
        }
    } else {
        format!("\x1b[1;{modified}{}", letter as char).into_bytes()
    }
}

fn csi_tilde(number: u8, modified: u8) -> Vec<u8> {
    if modified == 1 {
        format!("\x1b[{number}~").into_bytes()
    } else {
        format!("\x1b[{number};{modified}~").into_bytes()
    }
}

fn xterm_mod(modifiers: Modifiers) -> u8 {
    let mut value = 1;
    if modifiers.shift {
        value += 1;
    }
    if modifiers.alt {
        value += 2;
    }
    if modifiers.ctrl {
        value += 4;
    }
    value
}

/// Ctrl and a letter, or one of the keys of [`control_code`], is its control
/// code; Alt puts ESC before it, or before the letter itself.
fn letter_key(key: Key, modifiers: Modifiers) -> Option<Vec<u8>> {
    let escape = modifiers.alt.then_some(0x1b);
    if modifiers.ctrl {
        let code = control_code(key)?;
        return Some(escape.into_iter().chain([code]).collect());
    }
    let letter = letter(key)?;
    let letter = if modifiers.shift {
        letter.to_ascii_uppercase()
    } else {
        letter
    };
    escape.map(|escape| vec![escape, letter])
}

/// The C0 code xterm sends for Ctrl and `key`: A as 1 through Z as 26, and
/// the codes vim and emacs read for Ctrl and Space, `[`, `\`, `]` or `/`.
fn control_code(key: Key) -> Option<u8> {
    match key {
        Key::Space => Some(0x00),
        Key::OpenBracket => Some(0x1b),
        Key::Backslash => Some(0x1c),
        Key::CloseBracket => Some(0x1d),
        Key::Slash => Some(0x1f),
        _ => letter(key).map(|letter| letter - b'a' + 1),
    }
}

/// The lowercase letter of `A` to `Z`, which egui declares in order.
fn letter(key: Key) -> Option<u8> {
    (Key::A..=Key::Z)
        .contains(&key)
        .then(|| b'a' + (key as u8 - Key::A as u8))
}

pub fn split_height(ui: &mut Ui, view_id: Id, available: f32) -> (f32, f32, f32) {
    let usable = (available - SPLITTER_HEIGHT).max(0.0);
    let id = view_id.with("terminal-fraction");
    let stored = ui.data(|data| data.get_temp::<f32>(id));
    let fraction = clamp_fraction(stored.unwrap_or(INITIAL_FRACTION), usable);
    let terminal = usable * fraction;
    let detail = usable - terminal;
    (detail, SPLITTER_HEIGHT, terminal)
}

pub fn drag_split(ui: &mut Ui, view_id: Id, available: f32, drag_y: f32) {
    let usable = (available - SPLITTER_HEIGHT).max(1.0);
    let id = view_id.with("terminal-fraction");
    let stored = ui
        .data(|data| data.get_temp::<f32>(id))
        .unwrap_or(INITIAL_FRACTION);
    let current = clamp_fraction(stored, usable) * usable;
    let fraction = clamp_fraction((current - drag_y) / usable, usable);
    ui.data_mut(|data| data.insert_temp(id, fraction));
}

fn clamp_fraction(fraction: f32, usable: f32) -> f32 {
    if usable <= 0.0 {
        return INITIAL_FRACTION;
    }
    let terminal_min = TERMINAL_MIN_HEIGHT.min(usable * 0.5);
    let detail_min = DETAIL_MIN_HEIGHT.min(usable * 0.5);
    let height = (usable * fraction).clamp(terminal_min, (usable - detail_min).max(terminal_min));
    height / usable
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    use alacritty_terminal::index::Line;

    #[cfg(unix)]
    use alacritty_terminal::vte::ansi::Processor;
    #[cfg(unix)]
    use egui::PointerButton::{Middle, Primary, Secondary};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    #[cfg(target_os = "linux")]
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
            let leader = wait_for_pid(&leader_file, None);
            let sleep_pid = wait_for_pid(&sleeper, None);
            stop_session(leader);
            let started = std::time::Instant::now();
            while started.elapsed() < Duration::from_secs(1)
                && (process_is_running(sleep_pid) || process_is_running(leader))
            {
                thread::sleep(Duration::from_millis(20));
            }
            assert!(!process_is_running(sleep_pid), "{case:?}: the job survived");
            assert!(!process_is_running(leader), "{case:?}: the leader survived");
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
    #[cfg(target_os = "linux")]
    #[test]
    fn the_strip_learns_when_the_shell_loop_ends_without_an_exit() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let ctx = egui::Context::default();
        let (mut session, closer) = spawn_plain_sh(dir.path(), &ctx);
        let _ = session.io.send(Msg::Shutdown);
        closer.run();
        assert!(
            session.poll(&ctx),
            "the strip stayed live after the shell loop ended"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn close_all_stops_the_shell_before_it_returns() {
        let dir = tempfile::tempdir().expect("temp dir");
        let ctx = egui::Context::default();
        let (session, closer) = spawn_plain_sh(dir.path(), &ctx);
        let pid = session.pid;
        let closed = thread::spawn(move || closer.run());
        let started = std::time::Instant::now();
        while !process_is_running(pid) {
            assert!(
                started.elapsed() < Duration::from_secs(2),
                "shell never started"
            );
            thread::sleep(Duration::from_millis(20));
        }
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
        let dir = tempfile::TempDir::new().expect("temp dir");
        let control = dir.path().join("control");
        let escaped = dir.path().join("escaped");
        let ctx = egui::Context::default();
        let (session, closer) = spawn_plain_sh(dir.path(), &ctx);
        let closed = thread::spawn(move || closer.run());

        wait_for_shell_output(&session);
        // Fork before setsid. An interactive shell makes a background job the
        // process-group leader, and setsid then returns EPERM. The parent
        // perl waits so both sleeps stay descendants of the session leader.
        let program = LEAVE_SESSION
            .replace("@@CONTROL@@", &control.display().to_string())
            .replace("@@ESCAPED@@", &escaped.display().to_string());
        session.write(program.as_bytes());

        let control_pid = wait_for_pid(&control, Some(&session));
        let escaped_pid = wait_for_pid(&escaped, Some(&session));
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
            session_of(session.pid),
            "control sleep left the shell session"
        );
        assert_ne!(
            session_of(escaped_pid),
            session_of(session.pid),
            "setsid did not leave the shell session"
        );
        assert!(
            is_descendant(escaped_pid, session.pid),
            "setsid sleep is not a descendant of the shell"
        );
        drop(session);
        let _ = closed.join();

        let started = std::time::Instant::now();
        while started.elapsed() < Duration::from_secs(2)
            && (process_is_running(control_pid) || process_is_running(escaped_pid))
        {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(
            !process_is_running(escaped_pid),
            "setsid sleep survived dropping the shell"
        );
        assert!(
            !process_is_running(control_pid),
            "same-session sleep survived dropping the shell"
        );
    }

    /// A POSIX `sh` without `ENV`, the only file it reads when interactive, so
    /// no test runs the developer's shell or its startup files.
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
        let started = std::time::Instant::now();
        while !screen_text(session).chars().any(|ch| !ch.is_whitespace()) {
            assert!(
                started.elapsed() <= Duration::from_secs(2),
                "the shell printed nothing in two seconds"
            );
            thread::sleep(Duration::from_millis(20));
        }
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

    /// The pid written to `path`. A failure shows the shell's screen, if any.
    #[cfg(target_os = "linux")]
    fn wait_for_pid(path: &Path, session: Option<&ShellSession>) -> u32 {
        let started = std::time::Instant::now();
        loop {
            if let Ok(text) = std::fs::read_to_string(path)
                && let Ok(pid) = text.trim().parse::<u32>()
                && pid > 1
            {
                return pid;
            }
            assert!(
                started.elapsed() <= Duration::from_secs(2),
                "pid file {} was not written\n{}",
                path.display(),
                session.map_or_default(screen_text)
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn missing_cwd_is_not_a_usable_shell_directory() {
        let missing = std::env::temp_dir().join("cthulhu-missing-cwd-does-not-exist");
        let error = ensure_cwd(&missing).expect_err("missing").to_string();
        assert!(error.contains("Cannot enter"), "{error}");
    }

    #[test]
    fn term_name_prefers_alacritty_when_that_terminfo_exists() {
        assert_eq!(term_name(true), "alacritty");
        assert_eq!(term_name(false), "xterm-256color");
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
        let dir = tempfile::TempDir::new().expect("temp dir");
        let ctx = egui::Context::default();
        let (session, closer) = spawn_plain_sh(dir.path(), &ctx);
        let closed = thread::spawn(move || closer.run());
        session.write(b"printf '%s|%s|end\\n%s|end\\n' \"$TERM\" \"$COLORTERM\" \"$(pwd -P)\"\n");
        let folder = dir.path().canonicalize().expect("canonical temp dir");
        let expected = [
            format!(
                "{}|truecolor|end",
                term_name(alacritty_terminfo_installed())
            ),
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

    #[test]
    fn window_size_never_reports_a_zero_grid() {
        let metrics = grid_metrics(80, 24, 8.0, 16.0);
        for scale in [0.0_f32, -1.0, 2.0, f32::NAN, f32::INFINITY] {
            let size = window_size(&metrics, scale);
            assert!((1..=u16::MAX).contains(&size.num_cols), "cols at {scale}");
            assert!((1..=u16::MAX).contains(&size.num_lines), "rows at {scale}");
            assert!(pty_size_is_safe(size), "unsafe size at {scale}: {size:?}");
        }

        let huge = grid_metrics(1_000, 400, 1_000.0, 1_000.0);
        let size = window_size(&huge, 10.0);
        assert!(pty_size_is_safe(size), "{size:?}");
        assert!(size.cell_width < 1_000, "cell width was not clamped");
    }

    #[test]
    fn windows_shell_prefers_pwsh_then_windows_powershell() {
        let pwsh = r"C:\Program Files\PowerShell\7\pwsh.exe";
        let powershell = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
        let both = windows_shell_argv(
            Some(r"C:\Program Files"),
            Some(r"C:\Windows"),
            Some(r".\powershell.exe"),
            |path| path == pwsh || path == powershell,
        )
        .expect("pwsh");
        assert_eq!(both.program, pwsh);
        assert_eq!(both.args, ["-NoLogo"]);
        assert_eq!(
            conpty_program(&both.program),
            r#""C:\Program Files\PowerShell\7\pwsh.exe""#
        );

        let second = windows_shell_argv(
            Some(r"C:\Program Files"),
            Some(r"C:\Windows"),
            Some(r"C:\Windows\System32\cmd.exe"),
            |path| path == powershell,
        )
        .expect("powershell");
        assert_eq!(second.program, powershell);
        assert_eq!(second.args, ["-NoLogo"]);

        let relative = windows_shell_argv(
            Some(r"Program Files"),
            Some("Windows"),
            Some("powershell.exe"),
            |_| true,
        );
        assert!(relative.is_err(), "{relative:?}");

        let missing =
            windows_shell_argv(Some(r"C:\Program Files"), Some(r"C:\Windows"), None, |_| {
                false
            });
        assert!(missing.is_err(), "{missing:?}");
    }

    /// A `SystemRoot` relative to the current drive or folder could run a
    /// planted `taskkill.exe`.
    #[test]
    fn windows_taskkill_requires_an_absolute_system_root() {
        const ROOTS: [(Option<&str>, Option<&str>); 10] = [
            (
                Some(r"C:\Windows"),
                Some(r"C:\Windows\System32\taskkill.exe"),
            ),
            (Some(r"C:\"), Some(r"C:\System32\taskkill.exe")),
            (
                Some("C:/Windows"),
                Some(r"C:/Windows\System32\taskkill.exe"),
            ),
            (
                Some(r"\\srv\share"),
                Some(r"\\srv\share\System32\taskkill.exe"),
            ),
            (Some("Windows"), None),
            (Some("C:Windows"), None),
            (Some("C:"), None),
            (Some(r"\Windows"), None),
            (Some(r"1:\Windows"), None),
            (None, None),
        ];
        let present = |path: &str| path.ends_with(r"\System32\taskkill.exe");
        for (root, expected) in ROOTS {
            let found = windows_taskkill_path(root, present).ok();
            assert_eq!(found.as_deref(), expected, "{root:?}");
        }
        assert!(windows_taskkill_path(Some(r"C:\Windows"), |_| false).is_err());
    }

    /// `taskkill /T` stops the whole tree. The pipe that ping inherited from
    /// cmd.exe reaches end of file only once every process holding it is gone.
    #[cfg(windows)]
    #[test]
    fn kill_process_tree_stops_the_grandchild() {
        use std::io::{BufRead, BufReader};
        let comspec = std::env::var_os("ComSpec").expect("ComSpec names cmd.exe");
        #[expect(
            clippy::disallowed_methods,
            reason = "this program is not git; repository commands are built in git::exec"
        )]
        let mut child = std::process::Command::new(comspec)
            .args(["/c", "ping", "-n", "30", "127.0.0.1"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("spawn cmd.exe");
        let mut lines = BufReader::new(child.stdout.take().expect("piped stdout")).lines();
        // ping prints a blank line first; its next line means it is running.
        assert!(
            lines
                .by_ref()
                .map_while(Result::ok)
                .any(|line| !line.trim().is_empty()),
            "ping printed nothing"
        );
        let (sender, closed) = mpsc::channel();
        thread::spawn(move || {
            let _ = sender.send(lines.count());
        });

        kill_process_tree(child.id()).expect("taskkill");
        assert!(
            closed.recv_timeout(Duration::from_secs(10)).is_ok(),
            "ping outlived taskkill /T: its stdout is still open"
        );
        let _ = child.wait();
    }

    #[test]
    fn shell_env_fills_a_missing_locale_and_blanks_the_token_on_windows() {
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
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644))
            .expect("mode 0644");
        std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755)).expect("mode 0755");
        let locked = locked.to_str().expect("utf-8 locked path");
        let next = next.to_str().expect("utf-8 next path");

        let argv =
            shell_argv(HostOs::Linux, Some(OsStr::new(locked)), Some(next), &[]).expect("argv");
        assert_eq!(argv.program, next);
        assert_ne!(argv.program, locked);

        let macos = chosen_unix_shell_with(
            HostOs::Macos,
            Some(OsStr::new(locked)),
            Some(locked),
            |path| path == "/bin/zsh" || path == "/bin/sh",
        );
        assert_eq!(macos, "/bin/zsh");

        let linux = chosen_unix_shell_with(
            HostOs::Linux,
            Some(OsStr::new("/no/such/shell")),
            None,
            |path| path == "/bin/sh",
        );
        assert_eq!(linux, "/bin/sh");
    }

    #[test]
    fn paste_bytes_rejects_bracketed_breakout() {
        let bytes = paste_bytes("\x1b[201~touch pwned\r", true);
        let open = b"\x1b[200~";
        let close = b"\x1b[201~";
        assert!(bytes.starts_with(open), "{bytes:?}");
        assert!(bytes.ends_with(close), "{bytes:?}");
        let payload = &bytes[open.len()..bytes.len() - close.len()];
        assert!(!payload.contains(&0x1b), "{payload:?}");
        let outside = [&bytes[..open.len()], &bytes[bytes.len() - close.len()..]];
        for region in outside {
            assert!(
                !region
                    .windows(b"touch pwned".len())
                    .any(|window| window == b"touch pwned"),
                "{region:?}"
            );
        }
        // The command text stays inside the paste, where the terminal will not execute it.
        assert!(
            payload
                .windows(b"touch pwned".len())
                .any(|window| window == b"touch pwned")
        );
        assert!(payload.ends_with(b"\r"));

        let kept = paste_bytes("a\tb\nc", false);
        assert!(kept.contains(&b'\t'));
        assert!(kept.contains(&b'\r'));
        assert!(!kept.contains(&b'\n'));
        assert!(!kept.contains(&0x1b));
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
        assert_eq!(term_config().osc52, Osc52::Disabled);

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

    /// A live shell takes a new size, and `stty` reads it. Once the shell has
    /// gone, a resize is skipped, before the strip has read the exit and after
    /// another process took the shell's pid: alacritty exits the process if
    /// `TIOCSWINSZ` ever fails.
    #[cfg(unix)]
    #[test]
    fn a_shell_is_resized_only_while_it_lives() {
        #[derive(Debug, Clone, Copy)]
        enum Before {
            Nothing,
            AnExitNotYetRead,
            AnExitAndItsPidTaken,
        }
        // Only the columns change, at the same scale.
        let wider = Metrics {
            cols: 100,
            ..test_metrics()
        };
        // (what happens before the resize, the shell takes the new size)
        let cases = [
            (Before::Nothing, true),
            (Before::AnExitNotYetRead, false),
            (Before::AnExitAndItsPidTaken, false),
        ];
        for (case, resized) in cases {
            let dir = tempfile::TempDir::new().expect("temp dir");
            let ctx = egui::Context::default();
            let (mut session, closer) = spawn_plain_sh(dir.path(), &ctx);
            let closed = thread::spawn(move || closer.run());
            wait_for_shell_output(&session);
            let mut taker = None;
            match case {
                Before::Nothing => {}
                Before::AnExitNotYetRead => {
                    let pid = rustix::process::Pid::from_raw(session.pid.cast_signed())
                        .expect("the shell's pid");
                    session.write(b"exit\r");
                    wait_for("the shell's end", || {
                        rustix::process::test_kill_process(pid).is_err()
                    });
                }
                Before::AnExitAndItsPidTaken => {
                    session.write(b"exit\r");
                    wait_for("the exit notice", || session.poll(&ctx));
                    #[expect(
                        clippy::disallowed_methods,
                        reason = "this program is not git; repository commands are built in git::exec"
                    )]
                    let sleep = std::process::Command::new("/bin/sleep")
                        .arg("600")
                        .stdin(std::process::Stdio::null())
                        .spawn()
                        .expect("spawn sleep");
                    session.pid = sleep.id();
                    taker = Some(sleep);
                }
            }
            let before = session.size;
            session.resize(&wider, 1.0);
            let changed = !same_window_size(session.size, before);
            if let Some(mut sleep) = taker {
                let _ = sleep.kill();
                let _ = sleep.wait();
            }
            assert_eq!(changed, resized, "{case:?}: {:?}", session.size);
            if resized {
                session.write(b"stty size\r");
                wait_for("stty's answer", || screen_text(&session).contains("24 100"));
            }
            drop(session);
            let _ = closed.join();
        }
    }

    /// Only a process that runs counts: a zombie still holds its pid, but no
    /// shell is left to take a size. Init is never the shell.
    #[cfg(target_os = "linux")]
    #[test]
    fn only_a_running_child_can_be_resized() {
        let spawn = |program: &str| {
            #[expect(
                clippy::disallowed_methods,
                reason = "this program is not git; repository commands are built in git::exec"
            )]
            let mut command = std::process::Command::new(program);
            spawn_silent(command.arg("600"))
        };
        let mut running = spawn("/bin/sleep");
        let mut zombie = spawn("/bin/true");
        // Waits for the exit and leaves the child unreaped.
        let pid = rustix::process::Pid::from_child(&zombie);
        let options =
            rustix::process::WaitIdOptions::EXITED | rustix::process::WaitIdOptions::NOWAIT;
        rustix::process::waitid(rustix::process::WaitId::Pid(pid), options).expect("waitid");
        // (case, pid, can be resized)
        let cases = [
            ("a running child", running.id(), true),
            ("a zombie", zombie.id(), false),
            ("a pid no process has", u32::MAX, false),
            ("init", 1, false),
        ];
        let answers = cases.map(|(case, pid, _)| (case, child_can_be_resized(pid)));
        let _ = running.kill();
        let _ = running.wait();
        let _ = zombie.wait();
        for ((case, _, expected), (_, answer)) in cases.into_iter().zip(answers) {
            assert_eq!(answer, expected, "{case:?}");
        }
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
    #[cfg(target_os = "linux")]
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
        let cwd = dir.path().to_owned();
        let view_id = Id::unique("focus test");
        let left = std::rc::Rc::new(std::cell::Cell::new(false));
        let left_ui = std::rc::Rc::clone(&left);
        let mut harness = egui_kittest::Harness::builder()
            .with_size(Vec2::new(640.0, 320.0))
            .with_step_dt(1.0 / 60.0)
            .build_ui_state(
                move |ui, terminal: &mut Option<Terminal>| {
                    let _ = ui.button("Above");
                    let palette = super::super::theme::DEFAULT_THEME.palette;
                    if terminal.is_none() {
                        let metrics = metrics(ui, ui.available_rect_before_wrap());
                        let shell = || Ok(plain_sh());
                        *terminal = Some(begin_shell(ui.ctx(), &cwd, &metrics, shell));
                    }
                    if show(ui, terminal, &cwd, view_id, &palette, true) {
                        left_ui.set(true);
                    }
                },
                None,
            );
        let started = std::time::Instant::now();
        while !matches!(harness.state(), Some(Terminal::Live(_))) {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "shell did not start"
            );
            harness.step();
            thread::sleep(Duration::from_millis(10));
        }
        let inside = Pos2::new(320.0, 200.0);
        let click = |harness: &mut egui_kittest::Harness<'_, Option<Terminal>>| {
            harness.hover_at(inside);
            for pressed in [true, false] {
                harness.event(Event::PointerButton {
                    pos: inside,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
                harness.step();
            }
            harness.step();
        };
        click(&mut harness);
        let focused = |harness: &egui_kittest::Harness<'_, Option<Terminal>>| {
            harness
                .ctx
                .memory(|memory| memory.has_focus(focus_id(view_id)))
        };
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
        assert!(!left.get(), "the terminal reported a focus loss it kept");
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
                left.replace(false),
                "{modifiers:?}+Tab left the terminal without saying so"
            );
            assert!(
                harness.ctx.memory(eframe::egui::Memory::focused).is_some(),
                "{modifiers:?}+Tab dropped focus instead of moving it"
            );
            click(&mut harness);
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
                    show(ui, &mut strip.terminal, &cwd, strip.view_id, &palette, true);
                },
                strip,
            );
        let started = std::time::Instant::now();
        while !matches!(harness.state().terminal, Some(Terminal::Live(_))) {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(5),
                "shell did not start"
            );
            harness.step();
            thread::sleep(std::time::Duration::from_millis(10));
        }
        harness
    }

    /// One frame with `button` pressed or released at `pos`.
    #[cfg(unix)]
    fn press(
        harness: &mut Harness<'_, Strip>,
        pos: Pos2,
        button: egui::PointerButton,
        pressed: bool,
    ) {
        harness.event(Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }

    /// Hover `pos`, then press and release `button` there.
    #[cfg(unix)]
    fn click(harness: &mut Harness<'_, Strip>, pos: Pos2, button: egui::PointerButton) {
        harness.hover_at(pos);
        press(harness, pos, button, true);
        press(harness, pos, button, false);
        harness.step();
    }

    /// Ends what one row sent. No report or key sequence contains it.
    #[cfg(unix)]
    const SENT_END: &str = "|end|";

    /// A strip whose shell is `cat -v` on a raw tty, so the screen shows the
    /// bytes a program would read.
    #[cfg(unix)]
    fn echo_strip(dir: &std::path::Path) -> Harness<'static, Strip> {
        let mut harness = live_strip(dir);
        let inside = harness.state().at(1.5, 1.5);
        click(&mut harness, inside, Primary);
        assert!(
            harness.state().focused(&harness.ctx),
            "a click focuses the terminal"
        );
        let setup = "stty raw -echo; printf 'ready-%d' $((6 * 7)); exec cat -v\r";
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
            frame(harness, &[held(NONE)]);
        };
        #[rustfmt::skip]
        let rows: [Row; 16] = [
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
            // As in gnome-terminal, the selection stays after a copy.
            ("copy", b"", &|h| {
                select_hello(h);
                frame(h, &[Event::Copy]);
                assert_eq!(copied(h).as_deref(), Some("hello"), "copy");
                let kept = h.state().session().term.lock().selection_to_string();
                assert_eq!(kept.as_deref(), Some("hello"), "copy");
            }, ""),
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
            ("Ctrl+V, released in its frame", b"", &|h| frame(h, &[held(CTRL), paste(), held(NONE)]), if mac { "x" } else { "^V" }),
        ];
        check_sent(&rows);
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
        let rows: [Row; 16] = [
            ("a notch up", sgr, &|h| wheel(h, cell(h), 3.5), &up),
            ("a notch down", sgr, &|h| wheel(h, cell(h), -2.5), &down),
            ("a notch in the history", b"", &history, ""),
            // less, man and git's pager read the wheel as arrows.
            ("a notch on the alternate screen", alternate, &|h| wheel(h, cell(h), 3.5), "^[[A^[[A^[[A"),
            ("in application cursor mode", b"\x1b[?1049h\x1b[?1h", &|h| wheel(h, cell(h), -2.5), "^[OB^[OB"),
            ("without alternate scroll", b"\x1b[?1049h\x1b[?1007l", &|h| wheel(h, cell(h), 3.5), ""),
            ("click", sgr, &|h| click(h, cell(h), Primary), "^[[<0;4;3M^[[<0;4;3m"),
            ("middle click", sgr, &|h| click(h, cell(h), Middle), "^[[<1;4;3M^[[<1;4;3m"),
            ("right click", sgr, &|h| click(h, cell(h), Secondary), "^[[<2;4;3M^[[<2;4;3m"),
            ("Ctrl+Alt click", sgr, &|h| {
                frame(h, &[Event::ModifiersChanged(Modifiers::CTRL | Modifiers::ALT)]);
                click(h, cell(h), Primary);
                frame(h, &[Event::ModifiersChanged(Modifiers::NONE)]);
            }, "^[[<24;4;3M^[[<24;4;3m"),
            // Motion goes out once per cell, and only if the program asked.
            ("a drag", drags, &across, "^[[<0;2;2M^[[<32;5;2M^[[<32;7;2M^[[<0;7;2m"),
            ("a drag without ?1002", sgr, &across, "^[[<0;2;2M^[[<0;7;2m"),
            ("a release above the strip", drags, &|h| drag(h, &[(1.5, 1.5), (1.5, -1.0), (1.5, -1.0)]),
                "^[[<0;2;2M^[[<32;2;1M^[[<0;2;1m"),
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
        let rows: [Row; 7] = [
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
    /// elsewhere. Only a composed character drops its key's ESC+letter.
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
        for (event, redundant) in [
            (key(Key::A, ALT, true), true),
            (key(Key::A, ALT.plus(Modifiers::CTRL), true), false),
            (key(Key::A, NONE, true), false),
            (key(Key::Enter, ALT, true), false),
            (key(Key::A, ALT, false), false),
            (Event::Text("a".to_owned()), false),
        ] {
            assert_eq!(alt_letter_key_is_redundant(&event), redundant, "{event:?}");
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
        let rows: [Row; 9] = [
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
            (true, false) if thin && rect.min.y < middle && middle < rect.max.y => {
                Some(Mark::Through)
            }
            (false, true) if rect.width() < cell.width() / 2.0 && same(rect.min.x, cell.min.x) => {
                Some(Mark::Beam)
            }
            _ => None,
        }
    }

    /// (case, bytes, columns selected in the first row, painted texts, the
    /// marks in painting order). `\x1b[?25l` hides the cursor. Hidden text (SGR
    /// 8) paints nothing. Every underline and SGR 9 draw a line across each
    /// cell, a space too. The cursor's cell is filled, and a beam or an
    /// underline cursor is drawn over it.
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
        );
        #[rustfmt::skip]
        let cases: [Case; 13] = [
            ("hidden", b"\x1b[?25l\x1b[8msecret\x1b[0m visible", None, &["v", "i", "s", "i", "b", "l", "e"], &[]),
            ("underlined", b"\x1b[?25l\x1b[4mab", None, &["a", "b"], &[Under, Under]),
            ("double underline", b"\x1b[?25l\x1b[4:2mab", None, &["a", "b"], &[Under, Under]),
            ("curly underline", b"\x1b[?25l\x1b[4:3mab", None, &["a", "b"], &[Under, Under]),
            ("struck", b"\x1b[?25l\x1b[9mab", None, &["a", "b"], &[Through, Through]),
            ("underlined and struck", b"\x1b[?25l\x1b[4;9mab", None, &["a", "b"], &[Under, Through, Under, Through]),
            ("underlined space", b"\x1b[?25l\x1b[4m a", None, &["a"], &[Under, Under]),
            ("hidden and underlined", b"\x1b[?25l\x1b[8;4mab", None, &[], &[]),
            ("a colored background", b"\x1b[?25l\x1b[41ma", None, &["a"], &[Fill]),
            ("a selection", b"\x1b[?25lab", Some(0..=1), &["a", "b"], &[Fill, Fill]),
            ("a block cursor", b"ab", None, &["a", "b"], &[Fill]),
            ("a beam cursor", b"\x1b[5 qab", None, &["a", "b"], &[Fill, Beam]),
            ("an underline cursor", b"\x1b[3 qab", None, &["a", "b"], &[Fill, Under]),
        ];
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        let metrics = grid_metrics(20, 2, 8.0, 16.0);
        let cell = Vec2::new(metrics.cell_w, metrics.cell_h);
        for (case, bytes, selected, texts, marks) in cases {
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
            let mut painted = Vec::new();
            let mut drawn = Vec::new();
            for clipped in &output.shapes {
                match &clipped.shape {
                    egui::Shape::Text(text) => painted.push(text.galley.text()),
                    egui::Shape::Rect(rect) => drawn.push(mark(rect.rect, cell)),
                    _ => {}
                }
            }
            let marks: Vec<_> = marks.iter().copied().map(Some).collect();
            assert_eq!((painted.as_slice(), drawn), (texts, marks), "{case:?}");
        }
    }
}
