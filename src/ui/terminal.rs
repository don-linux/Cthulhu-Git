//! Interactive shell for the open repository.
//!
//! The PTY is `alacritty_terminal`, not `Git::run`. The child is not killed
//! after 60 seconds. On Unix it does not inherit `GIT_*` (except ssh and
//! askpass) or `GH_TOKEN` / `GITHUB_TOKEN`. Windows ConPTY merges
//! `Options.env` with the parent environment, so no name can be removed
//! there: the two token names are given empty, and `GIT_*` are inherited.
//! It is given `TERM` and `COLORTERM` so `clear` and Ctrl+L erase the
//! screen. It starts the first time the strip is shown. Closing the
//! [`OpenedRepo`](super::OpenedRepo) or the app ([`close_all`]) stops the
//! shell and every job it started, also one run with `nohup` or `setsid`.
//! After the shell exits on its own nothing is stopped: its background jobs
//! live or die by the shell's rules (bash keeps them, zsh hangs them up), as
//! in any terminal, and its pid may already name another process.

mod input;
mod launch;
mod paint;

use std::borrow::Cow;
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
use alacritty_terminal::grid::{Dimensions, GridIterator, Indexed};
use alacritty_terminal::index::Point;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Config as TermConfig, Osc52, Term, point_to_viewport};
use alacritty_terminal::tty::{self, Pty};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use eframe::egui::{
    self, Align2, CursorIcon, EventFilter, FocusDirection, FontId, Id, Key, Modifiers, Painter,
    Pos2, Rect, RichText, Sense, Ui, Vec2,
};

use super::theme::Palette;
use input::{handle_keys, handle_pointer, report_focus};
#[cfg(any(windows, test))]
use launch::windows_file;
use launch::{ensure_cwd, shell, shell_env};
use paint::{paint, reported_color};

/// Why the strip shows a message instead of a shell. The UI shows the text as
/// is.
#[derive(Debug, thiserror::Error)]
pub enum TerminalError {
    #[cfg(unix)]
    #[error("Cannot enter {path}: {source}")]
    Cwd {
        path: PathBuf,
        source: rustix::io::Errno,
    },
    #[cfg(not(unix))]
    #[error("Cannot enter {path}.")]
    Cwd { path: PathBuf },
    #[cfg(any(windows, test))]
    #[error("Could not find an absolute PowerShell.")]
    NoPowerShell,
    #[error("Could not start the shell: {0}")]
    Spawn(#[source] io::Error),
    /// The worker thread ended without an answer.
    #[error("Could not start the shell.")]
    WorkerLost,
    #[error("The shell exited.")]
    ShellExited,
}

/// One shell for the open repository, or the message left after it exits.
pub enum Terminal {
    /// `tty::new` is running off the egui thread. A second frame must not start another.
    Starting(StartingShell),
    Live(ShellSession),
    Exited(TerminalError),
}

pub(crate) struct StartingShell {
    rx: Receiver<Result<ShellSession, TerminalError>>,
}

pub struct ShellSession {
    term: Arc<FairMutex<Term<Bridge>>>,
    io: EventLoopSender,
    pid: u32,
    size: WindowSize,
    notices: Receiver<Notice>,
    input: input::InputState,
    /// Set once alacritty reported the exit.
    child_exited: bool,
    /// Disconnects once the [`Closer`] has stopped the shell.
    stopped: Receiver<()>,
}

/// Closes the PTY once its event loop has stopped: after the shell exited, on
/// a PTY error, or on `Msg::Shutdown` when the session is dropped.
struct Closer {
    join: JoinHandle<(EventLoop<Pty, Bridge>, State)>,
    pid: u32,
    bridge: Bridge,
    /// Dropped when [`Closer::run`] returns.
    _stopped: mpsc::Sender<()>,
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
        // The `Closer` stops the shell once the event loop has ended: waiting
        // for that here would freeze the window.
        let _ = self.io.send(Msg::Shutdown);
    }
}

impl Closer {
    /// Wait for the event loop, then stop the shell unless alacritty reaped
    /// it. The loop is the only one that reaps it until the PTY is dropped, so
    /// once it has ended, whether it did cannot change. A reaped shell's pid
    /// may name another process, even a child of this app; std's
    /// `Child::kill` refuses to signal one for the same reason. Windows keeps
    /// the pid while the PTY holds the child's handle.
    ///
    /// Then tell the strip. alacritty reports only an exit it reaped: a loop
    /// that ended on a PTY error, or whose thread panicked, would leave the
    /// strip live, frozen and without "Start shell again".
    fn run(self) {
        if let Ok((event_loop, _)) = self.join.join() {
            // `join` orders the loop's last store before this load.
            if cfg!(windows) || !self.bridge.reaped.load(Ordering::Relaxed) {
                #[cfg(unix)]
                cthulhu_git::git::stop_session(self.pid);
                #[cfg(windows)]
                kill_process_tree(self.pid);
            }
            // Stop the session before the PTY is closed. Dropping the PTY
            // SIGHUPs the leader and waits for it, which reparents a `setsid`
            // child before that child can be reaped.
            drop(event_loop);
        }
        // A dropped session has no receiver, and a second notice after
        // alacritty's own changes nothing.
        let _ = self.bridge.tx.send(Notice::Exited);
        self.bridge.ctx.request_repaint();
    }
}

impl ShellSession {
    fn spawn(
        cwd: &Path,
        ctx: &egui::Context,
        metrics: &Metrics,
    ) -> Result<(Self, Closer), TerminalError> {
        let (tx, notices) = mpsc::channel();
        let bridge = Bridge {
            ctx: ctx.clone(),
            tx,
            reaped: Arc::new(AtomicBool::new(false)),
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
        let argv = shell()?;
        let options = tty::Options {
            shell: Some(tty::Shell::new(argv.program, argv.args)),
            working_directory: Some(cwd.to_path_buf()),
            env: shell_env(
                std::env::var("LANG").ok().as_deref(),
                std::env::var("LC_ALL").ok().as_deref(),
                std::env::var("LC_CTYPE").ok().as_deref(),
            ),
            ..tty::Options::default()
        };
        let size = window_size(metrics, ctx.pixels_per_point());
        let pty = tty::new(&options, size, 0).map_err(TerminalError::Spawn)?;
        let pid = pty_pid(&pty);
        let event_loop = EventLoop::new(Arc::clone(&term), bridge.clone(), pty, false, false)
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
            input: input::InputState::default(),
            child_exited: false,
            stopped,
        };
        let closer = Closer {
            join,
            pid,
            bridge,
            _stopped: stopped_tx,
        };
        Ok((session, closer))
    }

    fn poll(&mut self, ctx: &egui::Context) -> bool {
        loop {
            match self.notices.try_recv() {
                Ok(Notice::Write(text)) => self.write(text.into_bytes()),
                Ok(Notice::Exited) => self.child_exited = true,
                Ok(Notice::Color(index, format)) => {
                    let palette = super::theme::current(ctx).palette;
                    let rgb = reported_color(self.term.lock().colors(), index, &palette);
                    self.write(format(rgb).into_bytes());
                }
                Ok(Notice::Size(format)) => self.write(format(self.size).into_bytes()),
                // `self.term` holds the sender, so the channel cannot close.
                Err(_) => break,
            }
        }
        self.child_exited
    }

    fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        let bytes = bytes.into();
        if bytes.is_empty() {
            return;
        }
        let _ = self.io.send(Msg::Input(bytes));
    }

    fn resize(&mut self, metrics: &Metrics, pixels_per_point: f32) {
        let size = window_size(metrics, pixels_per_point);
        if !should_resize(self.size, size, || child_can_be_resized(self.pid)) {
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

/// Rounded pixels, at least one, so a cell is never reported 0 pixels wide.
/// `as u16` would turn NaN into 0.
fn px(points: f32) -> u16 {
    if points.is_finite() {
        points.round().clamp(1.0, f32::from(u16::MAX)) as u16
    } else {
        1
    }
}

/// `cols * cell_px` is stored in a `u16` by alacritty's `Winsize`. Clamp the
/// product so it cannot wrap.
fn clamp_cell_px(cells: u16, cell_px: u16) -> u16 {
    cell_px.min(u16::MAX / cells.max(1)).max(1)
}

/// Whether the PTY should take `size`. `Msg::Resize` runs `TIOCSWINSZ` on
/// the event-loop thread, and alacritty exits the process if that ioctl
/// fails. On a PTY master neither Linux (`pty_resize`) nor macOS
/// (`ttioctl_locked`) fails it, for a zero size or after the slave hung up;
/// other systems were not checked, so a child that is gone is left alone.
/// Cell pixels count, so a move between 1x and 2x still updates
/// `ws_xpixel`. The size is compared first: it is the same on almost every
/// frame, and `alive` reads `/proc`.
fn should_resize(current: WindowSize, size: WindowSize, alive: impl FnOnce() -> bool) -> bool {
    let same = current.num_cols == size.num_cols
        && current.num_lines == size.num_lines
        && current.cell_width == size.cell_width
        && current.cell_height == size.cell_height;
    !same && alive()
}

fn child_can_be_resized(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        pid > 1 && linux_pid_is_alive(pid)
    }
    // No `/proc` to tell a zombie apart: a pid that still answers counts.
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        cthulhu_git::git::should_signal(pid).is_some()
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        true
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
    // A zombie still owns the pid, but the slave has hung up.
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

#[cfg(windows)]
#[expect(
    clippy::disallowed_methods,
    reason = "`taskkill` from `SystemRoot`, not git"
)]
fn kill_process_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    if pid <= 1 {
        return;
    }
    // A bare `taskkill` searches the working directory and flashes a console.
    let Some(program) =
        windows_taskkill_path(std::env::var("SystemRoot").ok().as_deref(), |path| {
            Path::new(path).is_file()
        })
    else {
        return;
    };
    // The session is gone either way, and nothing would show a failure.
    let _ = std::process::Command::new(program)
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(cthulhu_git::git::CREATE_NO_WINDOW)
        .status();
}

#[cfg(any(windows, test))]
fn windows_taskkill_path(
    system_root: Option<&str>,
    exists: impl Fn(&str) -> bool,
) -> Option<String> {
    windows_file(system_root, r"System32\taskkill.exe", &exists)
}

fn focus_id(view_id: Id) -> Id {
    view_id.with("terminal")
}

pub fn surrender_focus(ctx: &egui::Context, view_id: Id) {
    let id = focus_id(view_id);
    ctx.memory_mut(|memory| memory.surrender_focus(id));
}

/// Apply PTY replies and notice a shell that exited on its own.
pub fn service(ctx: &egui::Context, terminal: &mut Option<Terminal>) {
    adopt_starting(terminal);
    let Some(Terminal::Live(session)) = terminal else {
        return;
    };
    if session.poll(ctx) {
        *terminal = Some(Terminal::Exited(TerminalError::ShellExited));
    }
}

/// Stops every shell the way closing its panel does, and waits up to `limit`
/// in all for them to be stopped. For the app's exit: once `main` returns,
/// the threads that run the [`Closer`]s die with the process, and a job that
/// ignores SIGHUP (`nohup`) or left the session (`setsid`) outlives the app.
pub fn close_all(terminals: impl IntoIterator<Item = Terminal>, limit: Duration) {
    let deadline = Instant::now() + limit;
    let left = || deadline.saturating_duration_since(Instant::now());
    let sessions: Vec<ShellSession> = terminals
        .into_iter()
        .filter_map(|terminal| match terminal {
            Terminal::Starting(starting) => starting.rx.recv_timeout(left()).ok()?.ok(),
            Terminal::Live(session) => Some(session),
            Terminal::Exited(_) => None,
        })
        .collect();
    // All at once, so the shells stop side by side. Dropping the sessions
    // afterwards sends a second `Shutdown`, which an ended loop ignores.
    for session in &sessions {
        let _ = session.io.send(Msg::Shutdown);
    }
    for session in &sessions {
        let _ = session.stopped.recv_timeout(left());
    }
}

fn adopt_starting(terminal: &mut Option<Terminal>) {
    let Some(Terminal::Starting(starting)) = terminal else {
        return;
    };
    match starting.rx.try_recv() {
        Ok(Ok(session)) => *terminal = Some(Terminal::Live(session)),
        Ok(Err(error)) => *terminal = Some(Terminal::Exited(error)),
        Err(TryRecvError::Empty) => {}
        Err(TryRecvError::Disconnected) => {
            *terminal = Some(Terminal::Exited(TerminalError::WorkerLost));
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

/// Height the settings preview should reserve for the current prompt, in
/// rows as tall as the grid's, so `place_prompt` finds the box the right size.
///
/// One row until the shell is on screen. A live shell reports the prompt
/// block that ends at the cursor.
pub fn preview_height(ui: &Ui, terminal: Option<&Terminal>) -> f32 {
    let (_, _, cell_h) = cell_size(ui);
    let Some(Terminal::Live(session)) = terminal else {
        return cell_h;
    };
    let term = session.term.lock();
    prompt_span(&term).len().max(1) as f32 * cell_h
}

/// Screen rows of the prompt block, ending at the cursor.
///
/// A blank row ends the walk upward. Starship prints one before the prompt,
/// and a shell leaves one after command output. That blank stays out of the
/// preview. A block longer than [`PREVIEW_MAX_LINES`] keeps the rows nearest
/// the cursor.
fn prompt_span<T: EventListener>(term: &Term<T>) -> Range<usize> {
    let content = term.renderable_content();
    let offset = content.display_offset;
    // prompt_rows keeps the row inside the screen.
    let cursor_row = point_to_viewport(offset, content.cursor.point).map_or(0, |point| point.line);
    let mut filled = vec![false; term.screen_lines()];
    for (point, indexed) in screen_cells(content.display_iter, offset) {
        if cell_holds_prompt(indexed.cell)
            && let Some(row) = filled.get_mut(point.line)
        {
            *row = true;
        }
    }
    prompt_rows(&filled, cursor_row, PREVIEW_MAX_LINES)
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
    let nearest = (cursor + 1).saturating_sub(max_lines);
    start.max(nearest)..cursor + 1
}

/// Paints the strip and, the first time, starts the shell. The strip takes
/// the pointer and, once clicked, the keyboard.
pub fn show(
    ui: &mut Ui,
    terminal: &mut Option<Terminal>,
    cwd: &Path,
    view_id: Id,
    palette: &Palette,
) {
    let visible = ui.available_rect_before_wrap();
    let metrics = metrics(ui, visible);
    let painter = start(ui, terminal, cwd, visible, &metrics, palette);
    match terminal {
        Some(Terminal::Exited(error)) => {
            if exited_prompt(ui, visible, error.to_string(), palette) {
                *terminal = Some(begin_shell(ui.ctx(), cwd, &metrics));
            }
        }
        Some(Terminal::Live(session)) => {
            // Before `interact`: egui moves focus when the focused widget
            // registers, and Tab itself belongs to the shell.
            if ui.memory(|memory| memory.has_focus(focus_id(view_id)))
                && let Some(direction) = leave_direction(ui)
            {
                ui.memory_mut(|memory| memory.move_focus(direction));
            }
            let response = ui.interact(visible, focus_id(view_id), Sense::click_and_drag());
            let response = response.on_hover_cursor(CursorIcon::Text);
            if response.hovered() && ui.input(|input| input.pointer.primary_pressed()) {
                response.request_focus();
            }
            session.resize(&metrics, ui.pixels_per_point());
            let focused = response.has_focus();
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
            paint(
                &painter,
                &session.term.lock(),
                visible.min,
                &metrics,
                palette,
            );
        }
        Some(Terminal::Starting(_)) | None => {}
    }
}

/// The settings preview: the same shell in the current face, drawn as the
/// prompt block that ends at the cursor. Pointer and keyboard are ignored.
/// The PTY stays [`PREVIEW_SCREEN_ROWS`] tall so that block is not scrolled
/// away.
pub fn show_preview(ui: &mut Ui, terminal: &mut Option<Terminal>, cwd: &Path, palette: &Palette) {
    let visible = ui.available_rect_before_wrap();
    let metrics = Metrics {
        rows: PREVIEW_SCREEN_ROWS,
        ..metrics(ui, visible)
    };
    let painter = start(ui, terminal, cwd, visible, &metrics, palette);
    match terminal {
        Some(Terminal::Exited(error)) => {
            let font = egui::TextStyle::Body.resolve(ui.style());
            ui.painter().text(
                visible.left_top(),
                Align2::LEFT_TOP,
                error,
                font,
                palette.text_muted,
            );
        }
        Some(Terminal::Live(session)) => {
            session.resize(&metrics, ui.pixels_per_point());
            let span = {
                let term = session.term.lock();
                prompt_span(&term)
            };
            let (origin, resized) = place_prompt(visible, &span, metrics.cell_h);
            if resized {
                ui.ctx().request_repaint();
            }
            paint(&painter, &session.term.lock(), origin, &metrics, palette);
        }
        Some(Terminal::Starting(_)) | None => {}
    }
}

/// Where the screen is drawn so the prompt block `span` starts at the top of
/// `visible`, and whether `visible` is more than half a row off the block's
/// height. A column change reflows the prompt after the settings page sized
/// the box, so one more frame is needed.
fn place_prompt(visible: Rect, span: &Range<usize>, cell_h: f32) -> (Pos2, bool) {
    let origin = visible.min - Vec2::new(0.0, span.start as f32 * cell_h);
    let resized = (visible.height() / cell_h - span.len() as f32).abs() > 0.5;
    (origin, resized)
}

/// Fills the strip, starts the shell the first time, and says so until it
/// runs.
fn start(
    ui: &Ui,
    terminal: &mut Option<Terminal>,
    cwd: &Path,
    visible: Rect,
    metrics: &Metrics,
    palette: &Palette,
) -> Painter {
    let painter = ui.painter().with_clip_rect(visible);
    painter.rect_filled(visible, 0.0, palette.background);
    adopt_starting(terminal);
    if terminal.is_none() {
        *terminal = Some(begin_shell(ui.ctx(), cwd, metrics));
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
    painter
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

fn begin_shell(ctx: &egui::Context, cwd: &Path, metrics: &Metrics) -> Terminal {
    if let Err(error) = ensure_cwd(cwd) {
        return Terminal::Exited(error);
    }
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    let cwd = cwd.to_path_buf();
    let metrics = metrics.clone();
    let started = thread::Builder::new()
        .name("shell".to_owned())
        .spawn(move || match ShellSession::spawn(&cwd, &ctx, &metrics) {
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
    match started {
        Ok(_) => Terminal::Starting(StartingShell { rx }),
        Err(error) => Terminal::Exited(TerminalError::Spawn(error)),
    }
}

/// The exit message and a button to start again. `true` on a click.
fn exited_prompt(ui: &mut Ui, rect: Rect, message: String, palette: &Palette) -> bool {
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
    let (font, cell_w, cell_h) = cell_size(ui);
    Metrics {
        cols: ((rect.width() / cell_w).floor() as usize).max(1),
        rows: ((rect.height() / cell_h).floor() as usize).max(1),
        cell_w,
        cell_h,
        font,
    }
}

/// The terminal font, the width of its `M` and its row height.
fn cell_size(ui: &Ui) -> (FontId, f32, f32) {
    let font = super::fonts::terminal_font_id(ui);
    let (cell_w, cell_h) = ui.ctx().fonts_mut(|fonts| {
        (
            fonts.glyph_width(&font, 'M').max(1.0),
            fonts.row_height(&font).max(1.0),
        )
    });
    (font, cell_w, cell_h)
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::time::Duration;

    #[cfg(target_os = "linux")]
    use alacritty_terminal::index::Column;
    use alacritty_terminal::vte::ansi::Processor;
    #[cfg(unix)]
    use eframe::egui::Event;

    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a `setsid` session to stop, not git"
    )]
    fn stop_session_kills_a_background_job_that_ignores_hup() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let sleeper = dir.path().join("sleeper");
        let leader_file = dir.path().join("leader");
        let script = format!(
            "trap '' HUP; sleep 30 & echo $! > '{}'; echo $$ > '{}'; wait",
            sleeper.display(),
            leader_file.display()
        );
        let mut child = std::process::Command::new("setsid")
            .args(["/bin/sh", "-c", &script])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("setsid");
        let leader = wait_for_pid(&leader_file, None);
        let sleep_pid = wait_for_pid(&sleeper, None);
        cthulhu_git::git::stop_session(leader);
        let started = std::time::Instant::now();
        while started.elapsed() < Duration::from_secs(1)
            && (linux_pid_is_alive(sleep_pid) || linux_pid_is_alive(leader))
        {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(!linux_pid_is_alive(sleep_pid), "background sleep survived");
        assert!(!linux_pid_is_alive(leader), "session leader survived");
        let _ = child.wait();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn dropped_shell_kills_a_job_that_left_the_session() {
        let shell_before = std::env::var_os("SHELL");
        let dir = tempfile::TempDir::new().expect("temp dir");
        let control = dir.path().join("control");
        let escaped = dir.path().join("escaped");
        let ctx = egui::Context::default();
        let metrics = test_metrics();
        let (mut session, closer) = match ShellSession::spawn(dir.path(), &ctx, &metrics) {
            Ok(started) => started,
            Err(error) => panic!("{error}"),
        };
        assert_eq!(std::env::var_os("SHELL"), shell_before);

        wait_for_shell_output(&session);
        // The shell runs in the repository, with the terminal's TERM and
        // without alacritty's window ids, and follows the strip's size.
        let cwd = std::fs::read_link(format!("/proc/{}/cwd", session.pid));
        assert_eq!(cwd.ok(), dir.path().canonicalize().ok(), "shell directory");
        let environ = std::fs::read(format!("/proc/{}/environ", session.pid)).unwrap_or_default();
        let vars: Vec<&[u8]> = environ.split(|byte| *byte == 0).collect();
        let term = b"TERM=xterm-256color".as_slice();
        assert!(vars.contains(&term), "the shell has no TERM=xterm-256color");
        for name in ["WINDOWID=", "ALACRITTY_WINDOW_ID="] {
            let set = vars.iter().any(|var| var.starts_with(name.as_bytes()));
            assert!(!set, "the shell has {name}");
        }
        let taller = Metrics {
            rows: 40,
            ..metrics
        };
        session.resize(&taller, 1.0);
        assert_eq!(session.term.lock().screen_lines(), 40);
        // Fork before setsid. An interactive shell makes a background job the
        // process-group leader, and setsid then returns EPERM. The parent
        // perl waits so both sleeps stay descendants of the session leader.
        let program = LEAVE_SESSION
            .replace("@@CONTROL@@", &control.display().to_string())
            .replace("@@ESCAPED@@", &escaped.display().to_string());
        session.write(program.into_bytes());

        let control_pid = wait_for_pid(&control, Some(&session));
        let escaped_pid = wait_for_pid(&escaped, Some(&session));
        assert!(
            linux_pid_is_alive(control_pid),
            "control sleep was not alive"
        );
        assert!(
            linux_pid_is_alive(escaped_pid),
            "setsid sleep was not alive"
        );
        assert_eq!(
            session_id(control_pid),
            session_id(session.pid),
            "control sleep left the shell session"
        );
        assert_ne!(
            session_id(escaped_pid),
            session_id(session.pid),
            "setsid did not leave the shell session"
        );
        assert!(
            is_descendant(escaped_pid, session.pid),
            "setsid sleep is not a descendant of the shell"
        );
        drop(session);
        closer.run();

        let started = std::time::Instant::now();
        while started.elapsed() < Duration::from_secs(2)
            && (linux_pid_is_alive(control_pid) || linux_pid_is_alive(escaped_pid))
        {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(
            !linux_pid_is_alive(escaped_pid),
            "setsid sleep survived dropping the shell"
        );
        assert!(
            !linux_pid_is_alive(control_pid),
            "same-session sleep survived dropping the shell"
        );
    }

    /// alacritty reaps the shell before it reports the exit, so the pid may
    /// already name another process, even a child of this app. Once the
    /// report is in, closing the PTY spares it.
    #[cfg(target_os = "linux")]
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a process that took the shell's pid, not git"
    )]
    fn closing_an_exited_shell_spares_the_process_that_took_its_pid() {
        use std::os::unix::process::{CommandExt, ExitStatusExt};

        let dir = tempfile::TempDir::new().expect("temp dir");
        // A group leader, so a stop through its pid would kill it.
        let mut recycled = std::process::Command::new("/bin/sleep")
            .arg("600")
            .process_group(0)
            .spawn()
            .expect("sleep");
        let ctx = egui::Context::default();
        let (session, mut closer) = match ShellSession::spawn(dir.path(), &ctx, &test_metrics()) {
            Ok(started) => started,
            Err(error) => panic!("{error}"),
        };
        wait_for_shell_output(&session);
        session.write(b"exit\r");
        closer.pid = recycled.id();
        let (finished, done) = mpsc::channel();
        thread::spawn(move || {
            closer.run();
            let _ = finished.send(());
        });
        let exited = done.recv_timeout(Duration::from_secs(10));
        // A kill sent before this one already fixed how the process ends.
        let term = rustix::process::Signal::TERM;
        let pid = rustix::process::Pid::from_child(&recycled);
        let _ = rustix::process::kill_process(pid, term);
        let signal = recycled.wait().ok().and_then(|status| status.signal());
        assert!(exited.is_ok(), "the shell did not exit");
        assert_eq!(
            signal,
            Some(term.as_raw()),
            "the pid was signaled after the shell exited"
        );
    }

    /// The strip learns that the shell is gone. alacritty reports an exit it
    /// reaped; a loop that ended otherwise (here on `Shutdown`, in the app on
    /// a PTY error) is reported once the `Closer` is done.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_strip_learns_when_the_shell_is_gone() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let ctx = egui::Context::default();
        for case in ["exit", "loop ended"] {
            let (mut session, closer) = match ShellSession::spawn(dir.path(), &ctx, &test_metrics())
            {
                Ok(started) => started,
                Err(error) => panic!("{error}"),
            };
            wait_for_shell_output(&session);
            assert!(!session.poll(&ctx), "{case}: the shell is live");
            if case == "exit" {
                session.write(b"exit\r");
                let started = std::time::Instant::now();
                while !session.poll(&ctx) {
                    assert!(started.elapsed() < Duration::from_secs(10), "{case}");
                    thread::sleep(Duration::from_millis(20));
                }
            } else {
                let _ = session.io.send(Msg::Shutdown);
            }
            closer.run();
            assert!(session.poll(&ctx), "{case}");
        }
    }

    #[cfg(unix)]
    pub(super) fn test_metrics() -> Metrics {
        grid_metrics(80, 24, 8.0, 16.0)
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

    #[cfg(target_os = "linux")]
    fn screen_text(session: &ShellSession) -> String {
        use alacritty_terminal::index::Line;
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

    #[cfg(target_os = "linux")]
    fn wait_for_shell_output(session: &ShellSession) {
        let started = std::time::Instant::now();
        while started.elapsed() < Duration::from_secs(2) {
            if screen_text(session).chars().any(|ch| !ch.is_whitespace()) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[cfg(target_os = "linux")]
    /// The pid a command wrote to `path`. A failure shows the shell's screen,
    /// when there is one.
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
                session.map_or_else(String::new, screen_text)
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[cfg(target_os = "linux")]
    fn session_id(pid: u32) -> Option<rustix::process::Pid> {
        let pid = rustix::process::Pid::from_raw(i32::try_from(pid).ok()?)?;
        rustix::process::getsid(Some(pid)).ok()
    }

    /// `reap.rs` reads the same `/proc` fields, but the lib keeps them
    /// private: nothing there is opened for a test.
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

    pub(super) fn grid_metrics(cols: usize, rows: usize, cell_w: f32, cell_h: f32) -> Metrics {
        Metrics {
            cols,
            rows,
            cell_w,
            cell_h,
            font: FontId::monospace(14.0),
        }
    }

    /// At every scale each side is at least one cell of at least one pixel,
    /// and its pixel product fits the `u16` alacritty stores it in.
    #[test]
    fn window_size_never_reports_a_zero_grid() {
        let fits = |cells: u16, px: u16| {
            cells >= 1 && px >= 1 && u16::try_from(u32::from(cells) * u32::from(px)).is_ok()
        };
        let small = grid_metrics(80, 24, 8.0, 16.0);
        let huge = grid_metrics(1_000, 400, 1_000.0, 1_000.0);
        for (metrics, scale) in [
            (&small, 0.0_f32),
            (&small, -1.0),
            (&small, 2.0),
            (&small, f32::NAN),
            (&small, f32::INFINITY),
            (&huge, 10.0),
        ] {
            let size = window_size(metrics, scale);
            assert!(
                fits(size.num_cols, size.cell_width) && fits(size.num_lines, size.cell_height),
                "{scale}: {size:?}"
            );
        }
        assert!(
            window_size(&huge, 10.0).cell_width < 1_000,
            "cell width was not clamped"
        );
    }

    #[test]
    fn windows_taskkill_requires_an_absolute_system_root() {
        let present = |path: &str| path == r"C:\Windows\System32\taskkill.exe";
        assert_eq!(
            windows_taskkill_path(Some(r"C:\Windows"), present).expect("taskkill"),
            r"C:\Windows\System32\taskkill.exe"
        );
        assert!(windows_taskkill_path(Some("Windows"), present).is_none());
        assert!(windows_taskkill_path(None, present).is_none());
        assert!(windows_taskkill_path(Some(r"C:\Windows"), |_| false).is_none());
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

        let grid = GridSize {
            columns: 8,
            screen_lines: 2,
        };
        let copied = |config| {
            let copies = Arc::new(Mutex::new(Vec::new()));
            let mut term = Term::new(config, &grid, Clipboard(Arc::clone(&copies)));
            // "hi" is aGk= in standard base64.
            <Processor>::new().advance(&mut term, b"\x1b]52;c;aGk=\x07");
            copies.lock().expect("clipboard").clone()
        };
        assert_eq!(copied(term_config()), Vec::<String>::new());
        let copying = TermConfig {
            osc52: Osc52::OnlyCopy,
            ..term_config()
        };
        assert_eq!(copied(copying), ["hi"]);
    }

    /// (case, new size, child alive, resize). Cell pixels are
    /// rounded per scale, so a move from 1x to 2x is a new size. An unchanged
    /// size never asks whether the child is alive: that reads `/proc`.
    #[test]
    fn the_pty_takes_only_a_new_size_and_only_while_the_child_lives() {
        let metrics = grid_metrics(80, 24, 8.4, 16.0);
        let one = window_size(&metrics, 1.0);
        let two = window_size(&metrics, 2.0);
        assert_eq!((two.num_cols, two.cell_width), (one.num_cols, 17));
        assert_eq!((one.cell_height, two.cell_height), (16, 32));
        let wider = WindowSize {
            cell_width: 9,
            ..one
        };
        for (case, size, alive, resize) in [
            ("same size", one, true, false),
            ("2x", two, true, true),
            ("wider cells", wider, true, true),
            ("hung up", two, false, false),
        ] {
            let asked = std::cell::Cell::new(false);
            let decided = should_resize(one, size, || {
                asked.set(true);
                alive
            });
            assert_eq!(decided, resize, "{case}");
            assert!(!(asked.get() && case == "same size"), "{case}");
        }
        // Init is alive, but it is never the shell.
        #[cfg(unix)]
        assert!(!child_can_be_resized(1), "init");
    }

    /// The strip of a [`live_strip`] harness, with where it is drawn and how
    /// big its cells are, so a test can point at a cell.
    #[cfg(unix)]
    pub(super) struct Strip {
        pub(super) terminal: Option<Terminal>,
        pub(super) view_id: Id,
        rect: Rect,
        pub(super) cell: Vec2,
        /// Each frame asks egui for a second pass, which brings no events, as
        /// a widget that changes size does.
        pub(super) twice: bool,
    }

    #[cfg(unix)]
    impl Strip {
        /// The point `col` cells right and `row` cells down from the strip's
        /// top left corner.
        pub(super) fn at(&self, col: f32, row: f32) -> Pos2 {
            self.rect.min + Vec2::new(col * self.cell.x, row * self.cell.y)
        }

        pub(super) fn session(&self) -> &ShellSession {
            match &self.terminal {
                Some(Terminal::Live(session)) => session,
                _ => panic!("the shell is not live"),
            }
        }

        pub(super) fn focused(&self, ctx: &egui::Context) -> bool {
            ctx.memory(|memory| memory.has_focus(focus_id(self.view_id)))
        }
    }

    /// A button above a live shell in `dir`.
    #[cfg(unix)]
    pub(super) fn live_strip(dir: &Path) -> egui_kittest::Harness<'static, Strip> {
        let cwd = dir.to_owned();
        let strip = Strip {
            terminal: None,
            view_id: Id::unique("strip test"),
            rect: Rect::NOTHING,
            cell: Vec2::ZERO,
            twice: false,
        };
        // The user's prompt may use glyphs the test fonts lack.
        let mut harness = egui_kittest::Harness::builder()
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
                    let (_, cell_w, cell_h) = cell_size(ui);
                    strip.cell = Vec2::new(cell_w, cell_h);
                    let palette = super::super::theme::DEFAULT_THEME.palette;
                    show(ui, &mut strip.terminal, &cwd, strip.view_id, &palette);
                },
                strip,
            );
        let started = std::time::Instant::now();
        while !matches!(harness.state().terminal, Some(Terminal::Live(_))) {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "shell did not start"
            );
            harness.step();
            thread::sleep(Duration::from_millis(10));
        }
        harness
    }

    /// One frame with `button` pressed or released at `pos`.
    #[cfg(unix)]
    pub(super) fn press(
        harness: &mut egui_kittest::Harness<'_, Strip>,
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
    pub(super) fn click(
        harness: &mut egui_kittest::Harness<'_, Strip>,
        pos: Pos2,
        button: egui::PointerButton,
    ) {
        harness.hover_at(pos);
        press(harness, pos, button, true);
        press(harness, pos, button, false);
        harness.step();
    }

    /// Typing reaches the shell. Escape, Tab and the arrows belong to it too
    /// (vim, completion, history), so they must not move focus out of the
    /// terminal. Ctrl+Tab does, so the keyboard is never trapped. The app's
    /// exit waits for the shell.
    #[cfg(unix)]
    #[test]
    fn focused_terminal_keeps_escape_tab_and_arrows_until_ctrl_tab() {
        use egui::PointerButton::Primary;

        let dir = tempfile::TempDir::new().expect("temp dir");
        let mut harness = live_strip(dir.path());
        let started = std::time::Instant::now();
        let inside = Pos2::new(320.0, 200.0);
        click(&mut harness, inside, Primary);
        let focused =
            |harness: &egui_kittest::Harness<'_, Strip>| harness.state().focused(&harness.ctx);
        assert!(focused(&harness), "a click focuses the terminal");
        // Text and Enter reach the shell: only the command's output has 42.
        harness.event(Event::Text("echo cthulhu-$((6 * 7))".to_owned()));
        harness.key_press(Key::Enter);
        let shown = |harness: &egui_kittest::Harness<'_, Strip>| {
            let term = harness.state().session().term.lock();
            let cells = term.renderable_content().display_iter;
            cells.map(|cell| cell.c).collect::<String>()
        };
        while !shown(&harness).contains("cthulhu-42") {
            let late = started.elapsed() > Duration::from_secs(10);
            assert!(!late, "{}", shown(&harness));
            harness.step();
            thread::sleep(Duration::from_millis(10));
        }
        // A drag over the screen's top rows selects their text.
        for (at, pressed) in [(Pos2::new(20.0, 40.0), true), (inside, false)] {
            harness.hover_at(at);
            harness.step();
            press(&mut harness, at, Primary, pressed);
        }
        let selected = harness.state().session().term.lock().selection_to_string();
        assert!(selected.is_some_and(|text| text.contains("cthulhu-42")));
        for key in [Key::Escape, Key::Tab, Key::ArrowUp, Key::ArrowLeft] {
            harness.key_press(key);
            harness.step();
            harness.step();
            assert!(focused(&harness), "{key:?} moved focus out of the terminal");
        }
        for modifiers in [Modifiers::CTRL, Modifiers::CTRL | Modifiers::SHIFT] {
            harness.key_press_modifiers(modifiers, Key::Tab);
            harness.step();
            harness.step();
            assert!(
                !focused(&harness),
                "{modifiers:?}+Tab kept focus in the terminal"
            );
            assert!(
                harness.ctx.memory(egui::Memory::focused).is_some(),
                "{modifiers:?}+Tab dropped focus instead of moving it"
            );
            click(&mut harness, inside, Primary);
        }
        // The app's exit returns once the shell is stopped and reaped.
        let pid = harness.state().session().pid;
        close_all(harness.state_mut().terminal.take(), Duration::from_secs(10));
        let gone = cthulhu_git::git::should_signal(pid).is_none();
        assert!(gone, "the shell outlived the app's exit");
    }

    /// (box height, prompt rows, top of the screen, repaint), with 16-point
    /// rows in a box whose top is at 100. The block starts at the top of the
    /// box; a box more than half a row off its height asks for a frame.
    #[test]
    fn the_preview_puts_the_prompt_block_at_the_top() {
        for (height, span, top, repaint) in [
            (32.0, 0..2, 100.0, false),
            (32.0, 3..5, 52.0, false),
            (40.0, 3..5, 52.0, false),
            (48.0, 3..5, 52.0, true),
            (16.0, 3..5, 52.0, true),
        ] {
            let visible = Rect::from_min_size(Pos2::new(10.0, 100.0), Vec2::new(200.0, height));
            let placed = place_prompt(visible, &span, 16.0);
            let case = format!("{height} {span:?}");
            assert_eq!(placed, (Pos2::new(10.0, top), repaint), "{case}");
        }
    }

    /// (case, what the worker sent, the strip after `service`). A worker that
    /// failed, or ended without an answer, leaves its message; one still
    /// starting keeps the strip starting.
    #[test]
    fn service_takes_what_the_shell_worker_sent() {
        let ctx = egui::Context::default();
        for (case, expected) in [
            ("failed", "Could not find an absolute PowerShell."),
            ("lost", "Could not start the shell."),
            ("starting", "starting"),
        ] {
            let (tx, rx) = mpsc::channel();
            let mut terminal = Some(Terminal::Starting(StartingShell { rx }));
            match case {
                "failed" => tx.send(Err(TerminalError::NoPowerShell)).expect("send"),
                "lost" => drop(tx),
                _ => {}
            }
            service(&ctx, &mut terminal);
            let shown = match &terminal {
                Some(Terminal::Exited(error)) => error.to_string(),
                Some(Terminal::Starting(_)) => "starting".to_owned(),
                Some(Terminal::Live(_)) | None => "neither".to_owned(),
            };
            assert_eq!(shown, expected, "{case}");
        }
    }

    /// An exited strip keeps its message until "Start shell again" is
    /// clicked. Here the new start fails at once: the folder does not exist.
    #[test]
    fn an_exited_strip_starts_again_only_when_asked() {
        use egui_kittest::kittest::Queryable;

        let missing = std::env::temp_dir().join("cthulhu-missing-cwd-does-not-exist");
        let mut harness = egui_kittest::Harness::builder()
            .with_size(Vec2::new(640.0, 200.0))
            .with_step_dt(1.0 / 60.0)
            .build_ui_state(
                move |ui, terminal: &mut Option<Terminal>| {
                    let palette = super::super::theme::DEFAULT_THEME.palette;
                    show(ui, terminal, &missing, Id::unique("exited strip"), &palette);
                },
                Some(Terminal::Exited(TerminalError::ShellExited)),
            );
        let message = |harness: &egui_kittest::Harness<'_, Option<Terminal>>| match harness.state()
        {
            Some(Terminal::Exited(error)) => error.to_string(),
            _ => String::new(),
        };
        harness.run();
        assert_eq!(message(&harness), "The shell exited.");
        harness.get_by_label("Start shell again").click_accesskit();
        harness.run();
        let restarted = message(&harness);
        assert!(restarted.starts_with("Cannot enter "), "{restarted}");
    }

    /// The grid is the whole cells that fit the strip.
    #[test]
    fn the_grid_is_the_whole_cells_that_fit_the_strip() {
        let mut harness = egui_kittest::Harness::builder().build_ui_state(
            |ui, grid: &mut (usize, usize)| {
                let (_, cell_w, cell_h) = cell_size(ui);
                let size = Vec2::new(3.5 * cell_w, 3.5 * cell_h);
                let fitted = metrics(ui, Rect::from_min_size(Pos2::ZERO, size));
                *grid = (fitted.cols, fitted.rows);
            },
            (0, 0),
        );
        harness.step();
        assert_eq!(*harness.state(), (3, 3));
    }

    /// The Settings preview runs a real shell, on a screen as wide as its box
    /// and taller, so a long prompt is not scrolled away, draws its prompt,
    /// and asks for the prompt's rows, each as tall as a cell.
    #[cfg(unix)]
    #[test]
    fn the_preview_draws_the_prompt_of_a_tall_shell() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let cwd = dir.path().to_owned();
        // The user's prompt may use glyphs the test fonts lack.
        let mut harness = egui_kittest::Harness::builder()
            .with_size(Vec2::new(640.0, 120.0))
            .with_step_dt(1.0 / 60.0)
            .allow_missing_glyphs()
            .build_ui_state(
                move |ui, (terminal, asked): &mut (Option<Terminal>, [f32; 2])| {
                    let palette = super::super::theme::DEFAULT_THEME.palette;
                    show_preview(ui, terminal, &cwd, &palette);
                    *asked = [preview_height(ui, terminal.as_ref()), cell_size(ui).2];
                },
                (None, [0.0; 2]),
            );
        let started = std::time::Instant::now();
        let prompt = |harness: &egui_kittest::Harness<'_, (Option<Terminal>, [f32; 2])>| {
            let texts = crate::ui::test_support::painted_texts(harness);
            texts
                .iter()
                .any(|(_, galley)| galley.text() != "Starting shell…")
        };
        while !prompt(&harness) {
            assert!(started.elapsed() < Duration::from_secs(5), "no prompt");
            harness.step();
            thread::sleep(Duration::from_millis(10));
        }
        let (Some(Terminal::Live(session)), [height, cell_h]) = harness.state() else {
            panic!("the preview has no live shell");
        };
        let term = session.term.lock();
        assert_eq!(term.screen_lines(), PREVIEW_SCREEN_ROWS);
        assert!(term.columns() > 1, "{} columns", term.columns());
        assert_eq!(*height, prompt_span(&term).len() as f32 * cell_h);
    }

    /// (case, screen columns, bytes, prompt rows). A blank row ends the
    /// prompt above the cursor; a colored or inverse space does not, nor does
    /// a space with a combining mark, but the spacer a wrapped wide character
    /// leaves is blank. A block taller than the preview keeps the rows
    /// nearest the cursor. A cursor below the screen counts as on its last
    /// row.
    #[test]
    fn prompt_span_is_the_block_that_ends_at_the_cursor() {
        #[rustfmt::skip]
        let cases: [(&str, usize, &[u8], Range<usize>); 9] = [
            ("one-line prompt", 40, b"$ ", 0..1),
            ("blank line above", 40, b"\r\n~/repo on main\r\n> ", 1..3),
            ("colored space", 40, b"\x1b[41m \x1b[0m\r\n>", 0..2),
            ("inverse space", 40, b"\x1b[7m \x1b[0m\r\n>", 0..2),
            ("ten rows", 8, b"x\r\nx\r\nx\r\nx\r\nx\r\nx\r\nx\r\nx\r\nx\r\nx", 2..10),
            ("output, blank, prompt", 40, b"hello\r\n\r\n$ ", 2..3),
            ("wrapped wide char", 8, b"\x1b[41m\x1b[8G\xe4\xb8\xad", 1..2),
            ("combining mark on a space", 40, b" \xcc\x81\r\n$ ", 0..2),
            ("nine rows", 8, b"x\r\nx\r\nx\r\nx\r\nx\r\nx\r\nx\r\nx\r\nx", 1..9),
        ];
        for (case, columns, bytes, expected) in cases {
            let grid = GridSize {
                columns,
                screen_lines: 16,
            };
            let mut term = Term::new(
                term_config(),
                &grid,
                alacritty_terminal::event::VoidListener,
            );
            <Processor>::new().advance(&mut term, bytes);
            assert_eq!(prompt_span(&term), expected, "{case}");
        }
        assert_eq!(prompt_rows(&[true, true], 5, 8), 0..2, "cursor below");
    }
}
