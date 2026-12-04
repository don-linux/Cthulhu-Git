//! The pointer and the keyboard turned into bytes for the shell: mouse
//! reports, wheel scrolling, selection, copy and paste, and the key
//! encodings xterm programs expect.

use std::borrow::Cow;

use alacritty_terminal::grid::Scroll;
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::{TermMode, viewport_to_point};
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, Ui, Vec2};

use super::{Metrics, ShellSession};

/// What the keyboard and the pointer leave for later frames.
#[derive(Default)]
pub(super) struct InputState {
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

/// The buttons a program hears of, in the order of their codes.
const BUTTONS: [PointerButton; 3] = [
    PointerButton::Primary,
    PointerButton::Middle,
    PointerButton::Secondary,
];

/// Tells a program that asked (`?1004h`, as tmux and vim do) when the
/// terminal gains or loses the keyboard. egui's `has_focus` already counts the
/// window's focus.
pub(super) fn report_focus(session: &mut ShellSession, focused: bool) {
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

pub(super) fn handle_pointer(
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

pub(super) fn handle_keys(ui: &mut Ui, session: &mut ShellSession) {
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

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::time::{Duration, Instant};

    #[cfg(unix)]
    use alacritty_terminal::index::Line;
    #[cfg(unix)]
    use alacritty_terminal::vte::ansi::Processor;
    #[cfg(unix)]
    use egui::PointerButton::{Middle, Primary, Secondary};
    #[cfg(unix)]
    use egui_kittest::Harness;
    #[cfg(unix)]
    use egui_kittest::kittest::Queryable;

    use super::*;
    #[cfg(unix)]
    use crate::ui::terminal::Terminal;
    use crate::ui::terminal::tests::grid_metrics;
    #[cfg(unix)]
    use crate::ui::terminal::tests::{Strip, click, live_strip, press};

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
        harness.state().session().write(setup.as_bytes().to_vec());
        sent_until(&harness, "ready-42");
        harness
    }

    /// The screen up to `end`, once it is there, from its first character
    /// that is not blank.
    #[cfg(unix)]
    fn sent_until(harness: &Harness<'_, Strip>, end: &str) -> String {
        let started = Instant::now();
        loop {
            let text: String = {
                let term = harness.state().session().term.lock();
                term.grid().display_iter().map(|cell| cell.c).collect()
            };
            if let Some(at) = text.find(end) {
                return text[..at].trim_start().to_owned();
            }
            assert!(started.elapsed() < Duration::from_secs(5), "{text}");
            std::thread::sleep(Duration::from_millis(10));
        }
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

    /// Runs `rows` on one shell.
    #[cfg(unix)]
    fn check_sent(rows: &[Row<'_>]) {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let mut harness = echo_strip(dir.path());
        for (case, modes, act, expected) in rows {
            assert_eq!(sent(&mut harness, modes, act), *expected, "{case}");
        }
    }

    /// Events in one frame, which ends with the last modifiers they set.
    #[cfg(unix)]
    fn frame(harness: &mut Harness<'_, Strip>, events: &[Event]) {
        harness.input_mut().events.extend_from_slice(events);
        harness.step();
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
            // egui runs that frame twice; the ask must outlive the second pass.
            ("Ctrl+Shift+V", b"", &|h| {
                h.state_mut().twice = true;
                frame(h, &[held(CTRL | SHIFT), down(Key::V, CTRL | SHIFT)]);
                h.state_mut().twice = false;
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
            // With Alt the key is the shell's, selection or not.
            ("Ctrl+Alt+Shift+C", b"", &|h| {
                select_hello(h);
                frame(h, &[held(CTRL | ALT | SHIFT), down(Key::C, CTRL | ALT | SHIFT)]);
                assert_eq!(copied(h), None, "Ctrl+Alt+Shift+C copies nothing");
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

    /// The terminal takes the keyboard's events from egui and leaves it the
    /// rest. On macOS it leaves Cmd's shortcuts too, which the app handles.
    #[test]
    fn the_terminal_takes_the_keyboard_and_leaves_the_rest() {
        let command = key_event(Key::Q, Modifiers::COMMAND, true);
        for (event, taken) in [
            (command, !cfg!(target_os = "macos")),
            (Event::PointerGone, false),
        ] {
            assert_eq!(consumes(&event), taken, "{event:?}");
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
    }
}
