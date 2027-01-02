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
//! Linux and macOS what is left in its session. After the shell exits on its
//! own, Unix stops nothing: its jobs live or die by the shell's rules, as in
//! any terminal, and its pid may already name another process. Windows, where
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
    Modifiers, OutputCommand, Painter, PointerButton, Pos2, Rect, RichText, Sense, Stroke, Ui,
    Vec2,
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

/// Why the shell could not start, which the strip shows.
#[derive(Debug, thiserror::Error)]
pub enum TerminalError {
    #[error("Could not find PowerShell.")]
    NoPowerShell,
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
            |path| Path::new(path).is_file(),
        );
    }
    let program = chosen_unix_shell(host, shell, passwd_shell, unix_shell_is_executable);
    let args = if host == HostOs::Macos {
        vec!["-l".to_owned()]
    } else {
        Vec::new()
    };
    Ok(ShellArgv { program, args })
}

fn chosen_unix_shell(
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
        // Not `Path::is_absolute`: this choice is also tested on Windows,
        // where that is false for `/bin/sh`.
        if candidate.starts_with('/') && executable(candidate) {
            return candidate.to_owned();
        }
    }
    "/bin/sh".to_owned()
}

/// A missing path or a mode without an execute bit falls through so the PTY
/// is not pointed at a file `execve` will reject.
fn unix_shell_is_executable(path: &str) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        // Permission bits are a Unix property.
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

/// `TERM` (`alacritty` when that terminfo entry is installed), `COLORTERM`, a
/// `LANG` when no locale is set, and on Windows the two token names, empty.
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
    let term = if alacritty_installed {
        "alacritty"
    } else {
        "xterm-256color"
    };
    env.insert("TERM".to_owned(), term.to_owned());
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
    /// What is being composed and is not typed yet, such as the `´` of a
    /// dead key.
    composing: String,
}

pub struct ShellSession {
    term: Arc<FairMutex<Term<Bridge>>>,
    io: EventLoopSender,
    size: WindowSize,
    notices: Receiver<Notice>,
    /// Keyboard and pointer state that lasts across frames.
    input: InputState,
    /// Disconnects once [`Closer::run`] has stopped the shell.
    stopped: Receiver<()>,
    #[cfg(unix)]
    jobs: Jobs,
}

/// Tells whether the shell is running a program in the foreground.
#[cfg(unix)]
#[derive(Clone)]
struct Jobs {
    shell: u32,
    /// A second handle on the PTY, which [`Closer::run`] takes before the
    /// PTY closes: it hangs up only once its last handle is closed.
    pty: Arc<std::sync::Mutex<Option<std::fs::File>>>,
}

#[cfg(unix)]
impl Jobs {
    fn pty(&self) -> std::sync::MutexGuard<'_, Option<std::fs::File>> {
        self.pty
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// An interactive shell gives the terminal to the group of the program
    /// it runs, and takes it back at the prompt.
    fn in_foreground(&self) -> bool {
        self.pty().as_ref().is_some_and(|pty| {
            rustix::termios::tcgetpgrp(pty).is_ok_and(|group| {
                u32::try_from(group.as_raw_nonzero().get()).is_ok_and(|group| group != self.shell)
            })
        })
    }
}

/// Whether a program runs in the foreground of the terminal, so that closing
/// it would stop that program. The window asks before it does. Each system
/// answers here; one that cannot tell answers `false`.
pub fn is_busy(terminal: Option<&Terminal>) -> bool {
    let Some(Terminal::Live(session)) = terminal else {
        return false;
    };
    #[cfg(unix)]
    {
        session.jobs.in_foreground()
    }
    #[cfg(not(unix))]
    {
        let _ = session;
        false
    }
}

/// Closes the PTY once its event loop has stopped: after the shell exited, or
/// on `Msg::Shutdown` when the session is dropped.
struct Closer {
    join: JoinHandle<(EventLoop<Pty, Bridge>, State)>,
    pid: u32,
    #[cfg(unix)]
    jobs: Jobs,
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
    Exited,
    Color(usize, Arc<dyn Fn(Rgb) -> String + Sync + Send + 'static>),
    Size(Arc<dyn Fn(WindowSize) -> String + Sync + Send + 'static>),
}

impl EventListener for Bridge {
    fn send_event(&self, event: TermEvent) {
        let notice = match event {
            TermEvent::PtyWrite(text) => Some(Notice::Write(text)),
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
            | TermEvent::ClipboardStore(_, _)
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
            #[cfg(unix)]
            let pty = self.jobs.pty().take();
            #[cfg(not(unix))]
            let pty: Option<std::fs::File> = None;
            if cfg!(windows) || !self.reaped.load(Ordering::Relaxed) {
                stop_session(self.pid, pty.as_ref());
            }
            // The PTY hangs up only once its last handle is closed.
            drop(pty);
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
        #[cfg(unix)]
        let jobs = Jobs {
            shell: pid,
            pty: Arc::new(std::sync::Mutex::new(pty.file().try_clone().ok())),
        };
        let notices_tx = bridge.tx.clone();
        let event_loop = EventLoop::new(Arc::clone(&term), bridge, pty, false, false)
            .map_err(TerminalError::Spawn)?;
        let io = event_loop.channel();
        let join = event_loop.spawn();
        let (stopped_tx, stopped) = mpsc::channel();
        let session = Self {
            term,
            io,
            size,
            notices,
            input: InputState::default(),
            stopped,
            #[cfg(unix)]
            jobs: jobs.clone(),
        };
        Ok((
            session,
            Closer {
                join,
                pid,
                #[cfg(unix)]
                jobs,
                reaped,
                stopped: stopped_tx,
                ctx: ctx.clone(),
                notices: notices_tx,
            },
        ))
    }

    /// Answers what programs asked. True once the shell has gone.
    fn poll(&self, ctx: &egui::Context) -> bool {
        loop {
            match self.notices.try_recv() {
                Ok(Notice::Write(text)) => self.write(text.as_bytes()),
                Ok(Notice::Color(index, format)) => {
                    let palette = super::theme::current(ctx).palette;
                    let rgb = reported_color(self.term.lock().colors(), index, &palette);
                    self.write(format(rgb).as_bytes());
                }
                Ok(Notice::Size(format)) => self.write(format(self.size).as_bytes()),
                Ok(Notice::Exited) | Err(TryRecvError::Disconnected) => return true,
                Err(TryRecvError::Empty) => return false,
            }
        }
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
        // alacritty exits the process if that ioctl fails. A shell that has
        // just exited needs no guard: on a PTY master neither Linux
        // (`pty_resize`) nor macOS (`ttioctl_locked`) fails it once the slave
        // hung up. Compare cell pixels too, so a move between 1x and 2x still
        // updates `ws_xpixel`.
        let size = window_size(metrics, pixels_per_point);
        if same_window_size(self.size, size) {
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

/// Rounded pixels. `as` saturates, and turns NaN into 0; [`clamp_cell_px`]
/// raises a 0 to one pixel.
fn px(points: f32) -> u16 {
    points.round() as u16
}

/// `cols * cell_px` is stored in a `u16` by alacritty's `Winsize`. Clamp the
/// product so it cannot wrap, and keep a cell at least one pixel wide.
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

/// How long programs in the terminal have to save their work and remove
/// their locks after SIGHUP. Well under what the app waits on exit.
#[cfg(unix)]
const HANG_UP_GRACE: Duration = Duration::from_millis(500);

/// Stop the shell and its descendants. A reaped leader is left alone so the
/// pid cannot be recycled into an unrelated process. The caller's own session
/// is never signaled. Descendants are still reaped when the leader shares
/// that session, including a child that called `setsid`.
///
/// Unix sends SIGHUP first, so an editor keeps a recovery file and git
/// removes its lock, and SIGKILL to what stays. `pty` is read meanwhile.
fn stop_session(leader: u32, pty: Option<&std::fs::File>) {
    #[cfg(unix)]
    {
        use std::io::Read;

        if !should_signal(leader) {
            return;
        }
        // Snapshot before anyone is signaled. A `setsid` child is absent here
        // and is reaped from the process tree instead. If our session cannot
        // be read, the leader's may be ours, so nothing is swept.
        let members = session_to_sweep(session_of(std::process::id()), session_of(leader))
            .map_or_default(processes_in_session);
        // Nobody reads the PTY any more, and a program that is ending can
        // block on output left in it. A bounded amount each time: `yes`
        // never stops.
        let drain = || {
            let mut sink = [0u8; 4096];
            if let Some(mut pty) = pty {
                for _ in 0..16 {
                    if !matches!(pty.read(&mut sink), Ok(read) if read > 0) {
                        break;
                    }
                }
            }
        };
        cthulhu_git::git::hang_up_tree(leader, members, HANG_UP_GRACE, drain);
    }
    #[cfg(windows)]
    {
        let _ = pty;
        cthulhu_git::git::reap_process_tree(leader);
    }
}

/// The leader's session, when both sessions are known and differ.
#[cfg(unix)]
fn session_to_sweep(mine: Option<i32>, leader: Option<i32>) -> Option<i32> {
    let (mine, leader) = (mine?, leader?);
    (leader != mine).then_some(leader)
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
    // `getsid`, not `ps -o sess`: that prints a kernel pointer that XNU
    // leaves at 0 for every process, and a sweep of that 0 would reach them
    // all.
    #[cfg(target_os = "macos")]
    {
        let pid = rustix::process::Pid::from_raw(i32::try_from(pid).ok()?)?;
        let session = rustix::process::getsid(Some(pid)).ok()?;
        Some(session.as_raw_nonzero().get())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = pid;
        None
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn processes_in_session(session: i32) -> Vec<u32> {
    cthulhu_git::git::proc_pids()
        .filter(|&pid| session_of(pid) == Some(session))
        .collect()
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
fn processes_in_session(_session: i32) -> Vec<u32> {
    Vec::new()
}

pub fn focus_id(view_id: Id) -> Id {
    view_id.with("terminal")
}

/// Takes the keyboard from the terminal. True when it had it as this frame
/// began: a click elsewhere may have taken it earlier in the frame.
pub fn surrender_focus(ctx: &egui::Context, terminal: &mut Option<Terminal>, view_id: Id) -> bool {
    if let Some(Terminal::Live(session)) = terminal {
        report_focus(session, false);
    }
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

/// Applies PTY replies and notices a shell that exited on its own. Returns
/// true on the frame it did, so the caller can read again what its commands
/// may have changed.
pub fn service(ctx: &egui::Context, terminal: &mut Option<Terminal>) -> bool {
    adopt_starting(terminal);
    let Some(Terminal::Live(session)) = terminal else {
        return false;
    };
    let exited = session.poll(ctx);
    if exited {
        *terminal = Some(Terminal::Exited {
            message: "The shell exited.".to_owned(),
        });
    }
    exited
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

/// `filled[row]` is set when that screen row has prompt content, and
/// `cursor_row` is one of those rows.
///
/// The range always includes `cursor_row`. It walks up through filled rows
/// and stops at the first blank. `max_lines` keeps the end nearest the cursor.
fn prompt_rows(filled: &[bool], cursor_row: usize, max_lines: usize) -> Range<usize> {
    let cursor = cursor_row;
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
/// frame the strip loses the keyboard, to another widget or with the window's
/// focus, so the caller can read again what a command typed there may have
/// changed.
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
        surrender_focus(ui.ctx(), terminal, view_id);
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
                // A click that brings the window back can land elsewhere in
                // the same frame, so the widget is asked too. Once: egui's
                // `lost_focus` stays true for two frames.
                let moved = ui.memory(|memory| {
                    memory.had_focus_last_frame(response.id) && !memory.has_focus(response.id)
                });
                left = report_focus(session, focused) || moved;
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
                    if TAKES_COMPOSITION {
                        allow_composition(ui, session, visible, &metrics);
                    }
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
            if !session.input.composing.is_empty() {
                let at = cursor_cell(session, origin, &metrics);
                let galley = painter.layout_no_wrap(
                    session.input.composing.clone(),
                    metrics.font.clone(),
                    palette.text,
                );
                let under = Rect::from_min_size(at.min, galley.size());
                painter.rect_filled(under, 0.0, palette.selection);
                painter.galley(at.min, galley, palette.text);
                for line in text_lines(Flags::UNDERLINE, under) {
                    painter.rect_filled(line, 0.0, palette.text);
                }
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

/// For a test of another screen: an interactive `/bin/sh` that runs
/// `sleep 30` in the foreground.
#[cfg(all(test, unix))]
pub(crate) fn begin_busy_test_shell(ctx: &egui::Context, cwd: &Path) -> Terminal {
    let metrics = Metrics {
        cols: 80,
        rows: 24,
        cell_w: 8.0,
        cell_h: 16.0,
        font: FontId::monospace(14.0),
    };
    let argv = ShellArgv {
        program: "/usr/bin/env".to_owned(),
        args: ["-u", "ENV", "--", "/bin/sh"].map(str::to_owned).to_vec(),
    };
    let (session, closer) =
        ShellSession::spawn(cwd, ctx, &metrics, argv).unwrap_or_else(|error| panic!("{error}"));
    thread::spawn(move || closer.run());
    session.write(b"sleep 30\r");
    Terminal::Live(session)
}

/// Ends the shell of [`begin_test_shell`] as Ctrl+D does.
#[cfg(all(test, unix))]
pub(crate) fn end_test_shell(terminal: Option<&Terminal>) {
    if let Some(Terminal::Live(session)) = terminal {
        session.write(b"\x04");
    }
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
    // Asking for a layout allocates and hashes its text, even one egui has
    // cached, and a screen shows the same few characters many times. Each
    // cell gives the color when it is painted.
    let layout =
        |text: String| painter.layout_no_wrap(text, metrics.font.clone(), Color32::PLACEHOLDER);
    let mut galleys = HashMap::new();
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
                let galley = match indexed.zerowidth() {
                    Some(marks) => layout([&[indexed.c], marks].concat().iter().collect()),
                    None => Arc::clone(
                        galleys
                            .entry(indexed.c)
                            .or_insert_with(|| layout(indexed.c.to_string())),
                    ),
                };
                painter.galley(cell.min, galley, fg);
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
/// window's focus. Returns true when the terminal has just lost it.
fn report_focus(session: &mut ShellSession, focused: bool) -> bool {
    if session.input.focused == focused {
        return false;
    }
    session.input.focused = focused;
    // The system drops what was being composed without saying so.
    session.input.composing.clear();
    if session.term.lock().mode().contains(TermMode::FOCUS_IN_OUT) {
        session.write(if focused {
            b"\x1b[I".as_slice()
        } else {
            b"\x1b[O"
        });
    }
    !focused
}

fn handle_pointer(
    ui: &mut Ui,
    session: &mut ShellSession,
    response: &egui::Response,
    rect: Rect,
    metrics: &Metrics,
) {
    let (pressed, released, middle_paste, scroll_y, modifiers) = ui.input(|input| {
        let pointer = &input.pointer;
        (
            BUTTONS.map(|button| pointer.button_pressed(button)),
            BUTTONS.map(|button| pointer.button_released(button)),
            input.events.iter().find_map(|event| match event {
                Event::MiddleClickPaste { text, .. } => Some(text.clone()),
                _ => None,
            }),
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
        // egui counts the clicks when the button goes up.
        let word_or_line = if response.triple_clicked() {
            Some(SelectionType::Lines)
        } else {
            response.double_clicked().then_some(SelectionType::Semantic)
        };
        if let Some(kind) = word_or_line {
            session.term.lock().selection = Some(Selection::new(kind, hit.point, hit.side));
        }
        // Linux keeps the last text selected in any program, and the middle
        // button pastes it. An empty selection must not take the place of
        // another program's.
        if released[0]
            && let Some(text) = selected_text(session)
        {
            ui.send_cmd(OutputCommand::TextSelectionSettled(text));
        }
        // It comes with the press of the button, and only if the system has
        // such a text: the press itself pastes nothing.
        if response.hovered()
            && let Some(text) = middle_paste
        {
            type_bytes(session, paste_bytes(&text, bracketed(session)));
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

/// macOS composes the accents of dead keys, and the text of input methods,
/// only for a widget that asks for composition. Linux and Windows deliver
/// dead keys as plain text, and asking there would change how every key
/// arrives.
const TAKES_COMPOSITION: bool = cfg!(target_os = "macos");

/// Asks the system to compose text for the terminal, beside its cursor.
fn allow_composition(ui: &Ui, session: &ShellSession, visible: Rect, metrics: &Metrics) {
    let cursor_rect = cursor_cell(session, visible.min, metrics);
    ui.ctx().output_mut(|output| {
        output.ime = Some(egui::output::IMEOutput {
            purpose: egui::IMEPurpose::Normal,
            rect: visible,
            cursor_rect,
            should_interrupt_composition: false,
        });
    });
}

/// The cell of the cursor, or the strip's last row while the view is
/// scrolled past it.
fn cursor_cell(session: &ShellSession, origin: Pos2, metrics: &Metrics) -> Rect {
    let term = session.term.lock();
    let cursor = term.grid().cursor.point;
    let row = usize::try_from(cursor.line.0).unwrap_or(0) + term.grid().display_offset();
    cell_rect(
        origin,
        metrics,
        cursor.column.0.min(metrics.cols.saturating_sub(1)),
        row.min(metrics.rows.saturating_sub(1)),
        false,
    )
}

fn handle_keys(ui: &mut Ui, session: &mut ShellSession) {
    let ctx = ui.ctx().clone();
    let frame = ctx.cumulative_frame_nr();
    let asked = session.input.paste_asked.take_if(|asked| *asked < frame);
    let pasting = asked.is_some_and(|asked| asked + 1 == frame);
    let events = ui.input_mut(|input| std::mem::take(&mut input.events));
    // egui stamps each key with the modifiers held when it went down, and
    // puts every change of them in the stream. Text and pastes, which carry
    // none, take them from there: Alt can be up again by the frame's end.
    // Before the first of either, the frame's last state stands in.
    let mut held = ui.input(|input| input.modifiers);
    let mut kept = Vec::new();
    let mut events = events.into_iter().peekable();
    while let Some(event) = events.next() {
        if let Event::Key { modifiers, .. } | Event::ModifiersChanged(modifiers) = &event {
            held = *modifiers;
        }
        // egui puts a key's text right after it. With Alt, a letter key and
        // another character are Option's composed one on macOS, or a layout
        // such as the Russian one, where egui names the key by its place. The
        // text is what was typed; the letter would be a second key.
        if alt_letter_key(&event)
            && matches!(events.peek(), Some(Event::Text(text)) if !is_ascii_letter(text))
        {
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
        Event::Text(_)
        | Event::Ime(_)
        | Event::Paste(_)
        | Event::PasteImage(_)
        | Event::Copy
        | Event::Cut => true,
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
        Event::Ime(egui::ImeEvent::Preedit { text, .. }) => session.input.composing = text,
        // Composed text is text whatever is held: Option may still be down
        // from the dead key. Control characters come as keys.
        Event::Ime(egui::ImeEvent::Commit(text)) => {
            session.input.composing.clear();
            let text: String = text.chars().filter(|ch| !ch.is_control()).collect();
            if !text.is_empty() {
                type_bytes(session, text.into_bytes());
            }
        }
        Event::Paste(_) | Event::PasteImage(_) if !pasting && is_ctrl_v(modifiers) => {
            type_bytes(session, b"\x16");
        }
        Event::Paste(text) => type_bytes(session, paste_bytes(&text, bracketed(session))),
        Event::Copy => {
            let copied = copy_selection(ctx, session);
            if cfg!(target_os = "macos") {
                return;
            }
            // Ctrl+C. It copies once: with the selection still there, the
            // next one could not interrupt a program.
            if copied {
                session.term.lock().selection = None;
            } else {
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
/// to the bottom, where the shell answers, and nothing stays selected, so
/// Ctrl+C interrupts what was just typed.
fn type_bytes(session: &ShellSession, bytes: impl Into<Cow<'static, [u8]>>) {
    let bytes = bytes.into();
    {
        let mut term = session.term.lock();
        term.selection = None;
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

/// Copies the selection, which stays, as in gnome-terminal after
/// Ctrl+Shift+C. `false` when nothing is selected.
fn copy_selection(ctx: &egui::Context, session: &ShellSession) -> bool {
    let Some(text) = selected_text(session) else {
        return false;
    };
    ctx.copy_text(text);
    true
}

fn selected_text(session: &ShellSession) -> Option<String> {
    let text = session.term.lock().selection_to_string();
    text.filter(|text| !text.is_empty())
}

enum Clipboard {
    Copy,
    Paste,
}

/// The keys Linux and Windows terminals copy and paste with: Ctrl+Shift+C or
/// Ctrl+Insert copies, Ctrl+Shift+V or Shift+Insert pastes. Ctrl+V stays with
/// the shell, and so does Ctrl+C when nothing is selected. macOS copies and
/// pastes with Cmd, which egui sends as `Event::Copy` and `Event::Paste`.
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
    // is then typed as a command, and a DEL erases what came before it. Every
    // control other than tab and newline is removed before the markers are
    // added. CR is the newline the PTY uses.
    let sanitized: String = text
        .chars()
        .filter(|ch| !ch.is_control() || matches!(ch, '\t' | '\n' | '\r'))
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

fn alt_letter_key(event: &Event) -> bool {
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
/// Backspace. Ctrl and Shift would change Enter and Tab only under xterm's
/// modifyOtherKeys, which no program can turn on here: alacritty's `Term`
/// does not track it. Ctrl+Backspace is DEL, as Backspace alone; X11 keymaps
/// give it ^H.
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
        let code = control_code(key, modifiers.shift)?;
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
/// the codes vim and emacs read for Ctrl and Space, `[`, `\`, `]`, `^`, `_` or
/// `/`. egui has no key for `^` or `_` and names the one they are on, 6 or `-`
/// on a US keyboard. Ctrl+6 is `^` without Shift too, but Ctrl and `-` has no
/// code.
fn control_code(key: Key, shift: bool) -> Option<u8> {
    match key {
        Key::Space => Some(0x00),
        Key::OpenBracket => Some(0x1b),
        Key::Backslash => Some(0x1c),
        Key::CloseBracket => Some(0x1d),
        Key::Num6 => Some(0x1e),
        Key::Slash => Some(0x1f),
        Key::Minus if shift => Some(0x1f),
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
#[path = "terminal_tests.rs"]
mod tests;
