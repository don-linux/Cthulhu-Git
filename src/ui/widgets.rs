//! Small building blocks shared by the screens. Colors come from the active
//! theme's palette only.

use std::time::Duration;

use eframe::egui::{
    self, Align2, AsIdSalt, Button, Color32, Context, CursorIcon, Frame, Id, InnerResponse, Label,
    Margin, Order, Response, RichText, Role, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo,
};

use super::Action;
use super::icons::{self, Icon};
use super::theme;

pub const CORNER_RADIUS: u8 = 6;
/// The corner of a branch or tag chip, smaller than a card's.
pub const CHIP_RADIUS: u8 = 4;

/// Shared by [`primary_button`] and [`secondary_button`] so a pair lines up.
const ACTION_BUTTON: Vec2 = Vec2::new(240.0, 40.0);

/// Lays out `add_contents` in a column at most `max_width` wide, centered
/// horizontally in the available space.
pub fn centered_column<R>(
    ui: &mut Ui,
    max_width: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    let width = ui.available_width().min(max_width);
    let side = (ui.available_width() - width) / 2.0;
    ui.horizontal_top(|ui| {
        ui.add_space(side);
        ui.vertical(|ui| {
            ui.set_width(width);
            add_contents(ui)
        })
        .inner
    })
    .inner
}

pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let palette = theme::current(ui.ctx()).palette;
    let button = Button::new(RichText::new(text).size(16.0).color(palette.on_accent))
        .fill(palette.accent)
        .corner_radius(CORNER_RADIUS)
        .min_size(ACTION_BUTTON);
    ui.add_enabled(enabled, button)
        .on_hover_cursor(CursorIcon::PointingHand)
}

/// A surface button with a border, `icon` in front of `text`. Same size as
/// [`primary_button`]. The theme's hover colors show through because the
/// fill is not forced to the accent.
pub fn secondary_button(ui: &mut Ui, text: &str, icon: Icon) -> Response {
    let tint = theme::current(ui.ctx()).palette.text;
    let label = RichText::new(text).size(16.0).color(tint);
    let button = Button::image_and_text(icons::tinted(ui, icon, tint), label)
        .corner_radius(CORNER_RADIUS)
        .min_size(ACTION_BUTTON);
    ui.add(button).on_hover_cursor(CursorIcon::PointingHand)
}

/// A row that is one click target, like egui's `selectable_label`: filled
/// while selected or hovered, with `margin` around what `add` draws. `add`
/// returns the label that names the row, and accessibility reads the row as
/// a button with that name and its selected state.
pub fn selectable_row(
    ui: &mut Ui,
    id_salt: impl AsIdSalt,
    selected: bool,
    margin: Margin,
    add: impl FnOnce(&mut Ui) -> Response,
) -> Response {
    let palette = theme::current(ui.ctx()).palette;
    let InnerResponse {
        inner: name,
        response,
    } = ui.scope_builder(
        UiBuilder::new().id_salt(id_salt).sense(Sense::click()),
        |ui| {
            let fill = if selected {
                palette.surface_active
            } else if ui.response().hovered() {
                palette.surface_hover
            } else {
                Color32::TRANSPARENT
            };
            Frame::new()
                .fill(fill)
                .corner_radius(CORNER_RADIUS)
                .inner_margin(margin)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    add(ui)
                })
                .inner
        },
    );
    response.widget_info(|| WidgetInfo {
        selected: Some(selected),
        ..WidgetInfo::new(Role::Button)
    });
    response
        .labelled_by(name.id)
        .on_hover_cursor(CursorIcon::PointingHand)
}

/// How a branch stands against its upstream, on Home cards and in the
/// branches sidebar. Not a `Display` impl: mutation testing skips those.
pub fn upstream_relation(ahead: u64, behind: u64) -> String {
    match (ahead, behind) {
        (0, 0) => "in sync".to_owned(),
        (ahead, 0) => format!("{ahead} ahead"),
        (0, behind) => format!("{behind} behind"),
        (ahead, behind) => format!("{ahead} ahead, {behind} behind"),
    }
}

/// The surface, border and corners of a card: a settings section, the
/// clipboard toast, the changes dialog. Each sets its own margin.
pub fn card_frame(palette: &theme::Palette) -> Frame {
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CORNER_RADIUS)
}

/// The top and bottom bars of the repository and settings screens.
pub fn bar_frame(palette: &theme::Palette) -> Frame {
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(Margin::symmetric(12, 6))
}

/// Home and the folder dialog, as both bars offer them. The folder is
/// dimmed and off while an open or another dialog is running.
pub fn home_and_folder(ui: &mut Ui, busy: bool, actions: &mut Vec<Action>) {
    let palette = theme::current(ui.ctx()).palette;
    if icons::icon_button(ui, Icon::House, palette.text, "Open another repository").clicked() {
        actions.push(Action::Home);
    }
    if icons::icon_button_enabled(ui, Icon::Folder, palette.text, "Open a folder", !busy).clicked()
    {
        actions.push(Action::Browse);
    }
}

pub fn error_banner(ui: &mut Ui, message: &str) {
    let palette = theme::current(ui.ctx()).palette;
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.error))
        .corner_radius(CORNER_RADIUS)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(message).color(palette.error));
        });
}

/// A read with nothing to show yet: its error in the error color, or
/// "Loading…" while it runs.
pub(super) fn unfinished_read(ui: &mut Ui, error: Option<&str>, palette: &theme::Palette) {
    ui.label(match error {
        Some(message) => RichText::new(message).color(palette.error),
        None => RichText::new("Loading…").weak(),
    });
}

/// How long the "copied" notice stays up. A later copy starts the wait over.
const CLIPBOARD_TOAST_SECS: f64 = 2.0;
/// Clears the bottom bar (about 32px) and leaves a gap above its buttons.
const CLIPBOARD_TOAST_LIFT: f32 = 48.0;

#[derive(Clone)]
struct ClipboardToast {
    notice: String,
    until: f64,
}

fn clipboard_toast_id() -> Id {
    Id::unique("cthulhu-clipboard-toast")
}

/// `label` showing the commit `oid`, which a click copies. The click is the
/// action, so the text is not selectable.
pub(super) fn copyable_hash(ui: &mut Ui, label: Label, oid: &str) {
    let hash = ui
        .add(label.selectable(false).sense(Sense::click()))
        .on_hover_text("Copy the full commit hash")
        .on_hover_cursor(CursorIcon::PointingHand);
    if hash.clicked() {
        copy_commit_hash(ui.ctx(), oid);
    }
}

/// Puts the full hash on the clipboard and posts a short notice for
/// [`show_clipboard_toast`].
pub(super) fn copy_commit_hash(ctx: &Context, oid: &str) {
    ctx.copy_text(oid.to_owned());
    let notice = format!("Copied {}", cthulhu_git::git::short_oid(oid));
    let until = ctx.input(|input| input.time) + CLIPBOARD_TOAST_SECS;
    ctx.data_mut(|data| {
        data.insert_temp(clipboard_toast_id(), ClipboardToast { notice, until });
    });
    ctx.request_repaint();
}

/// Draws the notice from [`copy_commit_hash`], centered just above the bottom
/// bar. The area does not take clicks, so a commit underneath can still be chosen.
pub(super) fn show_clipboard_toast(ctx: &Context) {
    let id = clipboard_toast_id();
    let Some(toast) = ctx.data(|data| data.get_temp::<ClipboardToast>(id)) else {
        return;
    };
    let now = ctx.input(|input| input.time);
    if now >= toast.until {
        ctx.data_mut(|data| data.remove::<ClipboardToast>(id));
        return;
    }
    ctx.request_repaint_after(Duration::from_secs_f64(toast.until - now));
    let palette = theme::current(ctx).palette;
    egui::Area::new(id.with("popup"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -CLIPBOARD_TOAST_LIFT))
        .interactable(false)
        .fade_in(false)
        .show(ctx, |ui| {
            card_frame(&palette)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.label(&toast.notice);
                });
        });
}
