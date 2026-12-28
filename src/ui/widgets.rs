//! Small building blocks shared by the screens. Colors come from the active
//! theme's palette only.

use std::time::Duration;

use eframe::egui::{
    self, Align2, Button, Checkbox, Color32, Context, CursorIcon, Frame, Id, Margin, Modal,
    ModalResponse, Order, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    Vec2, WidgetInfo,
    accesskit::{Role, Toggled},
};

use super::icons::{self, Icon};
use super::theme::{self, Palette};
use super::{Action, FOLDER_BUSY, SyncKind};

pub const CORNER_RADIUS: u8 = 6;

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

/// Home and the folder button, on the repository bar and on Settings.
///
/// Both leave the repository, so both wait while a sync runs against it:
/// dropping the screen would leave git running and let a second sync start
/// on the same repository. The folder also waits for a dialog or an open.
pub fn home_and_folder(ui: &mut Ui, syncing: Option<SyncKind>, busy: bool) -> Option<Action> {
    let palette = theme::current(ui.ctx()).palette;
    let tint = |blocked: Option<&str>| {
        if blocked.is_some() {
            palette.text_muted
        } else {
            palette.text
        }
    };
    let mut action = None;
    let home_blocked = syncing.map(SyncKind::wait);
    if icons::icon_button_blocked(
        ui,
        Icon::House,
        tint(home_blocked),
        "Open another repository",
        home_blocked,
    )
    .clicked()
    {
        action = Some(Action::Home);
    }
    let folder_blocked = home_blocked.or(busy.then_some(FOLDER_BUSY));
    if icons::icon_button_blocked(
        ui,
        Icon::Folder,
        tint(folder_blocked),
        "Open a folder",
        folder_blocked,
    )
    .clicked()
    {
        action = Some(Action::Browse);
    }
    action
}

pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let palette = theme::current(ui.ctx()).palette;
    let button = Button::new(
        RichText::new(text)
            .size(16.0)
            .color(palette.on_accent)
            .strong(),
    )
    .fill(palette.accent)
    .corner_radius(CORNER_RADIUS)
    .min_size(ACTION_BUTTON);
    ui.add_enabled(enabled, button)
        .on_hover_cursor(CursorIcon::PointingHand)
}

/// A surface button with a border. Same size as [`primary_button`]. The theme's
/// hover colors show through because the fill is not forced to the accent.
/// `icon` sits in front of `text`.
pub fn secondary_button(ui: &mut Ui, text: &str, icon: Icon) -> Response {
    let tint = theme::current(ui.ctx()).palette.text;
    let label = RichText::new(text).size(16.0).color(tint);
    let button = Button::image_and_text(icons::tinted(ui, icon, tint), label)
        .corner_radius(CORNER_RADIUS)
        .min_size(ACTION_BUTTON);
    ui.add(button).on_hover_cursor(CursorIcon::PointingHand)
}

/// A box with no text beside it, checked in part when `checked` is `None`. A
/// screen reader reads `name`.
pub fn mixed_checkbox(ui: &mut Ui, checked: Option<bool>, enabled: bool, name: &str) -> Response {
    let mut on = checked == Some(true);
    let response = ui.add_enabled(
        enabled,
        Checkbox::without_text(&mut on).indeterminate(checked.is_none()),
    );
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, on, name));
    if checked.is_none() {
        // `WidgetInfo` knows only checked and unchecked.
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_toggled(Toggled::Mixed);
        });
    }
    response
}

/// Scrolls the control that Tab just focused into view. egui does this for a
/// `TextEdit` only, so Tab could move the focus below a scroll area's edge.
/// Call it last inside a scroll area's contents. A control already in view,
/// one focused by a click, or one outside this scroll area does not move.
pub fn reveal_focus(ui: &Ui) {
    let Some(id) = ui.memory(egui::Memory::focused) else {
        return;
    };
    // The contents reach past the visible part, under the bars around it. A
    // control of this scroll area is clipped to that part, or hidden; a bar's
    // control is seen outside it.
    if let Some(response) = ui.ctx().read_response(id)
        && response.gained_focus()
        && ui.min_rect().intersects(response.rect)
        && (!response.interact_rect.is_positive()
            || ui.clip_rect().contains_rect(response.interact_rect))
    {
        response.scroll_to_me(None);
    }
}

/// Outlines a control painted by hand while it has the keyboard focus, with
/// the stroke egui gives its own.
pub fn focus_ring(ui: &Ui, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect,
            CORNER_RADIUS,
            ui.visuals().widgets.active.bg_stroke,
            StrokeKind::Inside,
        );
    }
}

/// A clickable row: the active fill when `selected`, the hover fill under
/// the pointer. `add` lays out its contents at the row's full width. A
/// screen reader reads `name`, and whether the row is selected.
pub fn selectable_row(
    ui: &mut Ui,
    palette: &Palette,
    id_salt: impl egui::AsIdSalt,
    name: &str,
    selected: bool,
    margin: Margin,
    add: impl FnOnce(&mut Ui),
) -> Response {
    let response = ui
        .scope_builder(
            UiBuilder::new().id_salt(id_salt).sense(Sense::click()),
            |ui| {
                let hovered = ui.response().hovered();
                let fill = if selected {
                    palette.surface_active
                } else if hovered {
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
                        add(ui);
                    });
            },
        )
        .response;
    focus_ring(ui, &response);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::accesskit::Role::Button,
            ui.is_enabled(),
            selected,
            name,
        )
    });
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Behind a modal, over the rest of the window.
const MODAL_BACKDROP_ALPHA: u8 = 160;

/// A modal nearly as large as the window, for a list of files and what
/// changed in one.
pub fn file_modal(
    ctx: &Context,
    id: impl std::hash::Hash + std::fmt::Debug,
    palette: &Palette,
    add: impl FnOnce(&mut Ui),
) -> ModalResponse<()> {
    modal(ctx, id, palette, Vec2::new(1200.0, 800.0), add)
}

/// A modal in the middle of the window: `largest`, or what the window has room
/// for.
pub fn modal(
    ctx: &Context,
    id: impl std::hash::Hash + std::fmt::Debug,
    palette: &Palette,
    largest: Vec2,
    add: impl FnOnce(&mut Ui),
) -> ModalResponse<()> {
    // egui moves a modal that is larger than the window but never shrinks it,
    // so the floors stay below the app's 520×400 minimum window.
    let available = ctx.content_rect();
    let size = Vec2::new(
        (available.width() - 80.0).clamp(280.0, largest.x),
        (available.height() - 80.0).max(200.0).min(largest.y),
    );
    Modal::new(Id::unique(id))
        .frame(Frame::NONE)
        .backdrop_color(Color32::from_black_alpha(MODAL_BACKDROP_ALPHA))
        .show(ctx, |ui| {
            Frame::popup(ui.style())
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CORNER_RADIUS)
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.set_min_size(size);
                    ui.set_max_size(size);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    add(ui);
                });
        })
}

/// The chrome of the bars along the repository and the settings page.
pub fn bar_frame(palette: &Palette) -> Frame {
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(Margin::symmetric(12, 6))
}

/// Tallest an error box grows before its text scrolls.
const ERROR_BANNER_MAX_HEIGHT: f32 = 160.0;

/// A failure, in a box that stays until the next command. git lists every
/// file a pull or a switch would overwrite, so the text scrolls inside the box
/// instead of pushing the screen below it out of the window.
pub fn error_banner(ui: &mut Ui, message: &str) {
    let palette = theme::current(ui.ctx()).palette;
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.error))
        .corner_radius(CORNER_RADIUS)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Home stacks up to three banners in one column, and each one
            // scrolls on its own.
            ScrollArea::vertical()
                .id_salt(("error-banner", message))
                .max_height(ERROR_BANNER_MAX_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.label(RichText::new(message).color(palette.error));
                });
        });
}

/// How long a notice stays up. A later one starts the wait over.
const COPIED_SECS: f64 = 2.0;
/// Longer, and in larger letters: it has the hash that brings the branch back.
const DELETED_SECS: f64 = 4.0;
const DELETED_SIZE: f32 = 18.0;
/// Clears the bottom bar (about 32px) and leaves a gap above its buttons.
const NOTICE_LIFT: f32 = 48.0;

#[derive(Clone)]
struct Notice {
    text: RichText,
    until: f64,
}

fn notice_id() -> Id {
    Id::unique("cthulhu-notice")
}

/// Posts a notice for [`paint_notice`].
fn show_notice(ctx: &Context, text: RichText, secs: f64) {
    let until = ctx.input(|input| input.time) + secs;
    ctx.data_mut(|data| {
        data.insert_temp(notice_id(), Notice { text, until });
    });
    ctx.request_repaint();
}

fn show_copied(ctx: &Context, what: &str) {
    show_notice(ctx, RichText::new(format!("Copied {what}")), COPIED_SECS);
}

/// Says which branch was deleted, and where it was.
pub(super) fn show_deleted(ctx: &Context, text: String) {
    show_notice(ctx, RichText::new(text).size(DELETED_SIZE), DELETED_SECS);
}

/// Puts the full hash on the clipboard and says so.
pub(super) fn copy_commit_hash(ctx: &Context, oid: &str) {
    ctx.copy_text(oid.to_owned());
    show_copied(ctx, cthulhu_git::git::short_oid(oid));
}

pub(super) fn copy_branch_name(ctx: &Context, name: &str) {
    ctx.copy_text(name.to_owned());
    show_copied(ctx, name);
}

/// Draws the notice from [`show_notice`], centered just above the bottom
/// bar. The area does not take clicks, so a commit underneath can still be chosen.
pub(super) fn paint_notice(ctx: &Context) {
    let id = notice_id();
    let Some(notice) = ctx.data(|data| data.get_temp::<Notice>(id)) else {
        return;
    };
    let now = ctx.input(|input| input.time);
    if now >= notice.until {
        ctx.data_mut(|data| data.remove::<Notice>(id));
        return;
    }
    ctx.request_repaint_after(Duration::from_secs_f64(notice.until - now));
    let palette = theme::current(ctx).palette;
    egui::Area::new(id.with("popup"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -NOTICE_LIFT))
        .interactable(false)
        .fade_in(false)
        .show(ctx, |ui| {
            Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CORNER_RADIUS)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.label(notice.text.color(palette.text));
                });
        });
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use cthulhu_git::git::{CommitFile, Head, Person};
    use eframe::egui;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{self, NodeT, Queryable};

    use crate::ui::home::tests::idle_home;
    use crate::ui::test_support::{
        PIXELS_PER_POINT, WINDOW_SIZE, buttons_labeled, changes_modal, listed_branch,
        open_typefaces, repo_at, seed_latest_hover, settings_at_rest, show_repo, store_hover,
    };

    use super::{
        COPIED_SECS, DELETED_SECS, centered_column, copy_commit_hash, paint_notice, show_deleted,
    };

    /// A notice shows inside the window for its seconds, then goes. It asks for
    /// a frame by its end, so it goes even when nothing else moves.
    #[test]
    fn a_notice_shows_in_the_window_for_its_seconds_then_goes() {
        const OID: &str = "0123456789abcdef0123456789abcdef01234567";
        const STEP: f32 = 0.25;
        type Post = fn(&egui::Context, &str);
        // As long as git lets a branch name be.
        let deleted = format!("Deleted {} (was 0123456789ab)", "deep/".repeat(48));
        // (what it says, how it is posted, its seconds)
        let cases: [(&str, Post, f64); 2] = [
            (
                "Copied 0123456789ab",
                |ctx, _| copy_commit_hash(ctx, OID),
                COPIED_SECS,
            ),
            (
                &deleted,
                |ctx, text| show_deleted(ctx, text.to_owned()),
                DELETED_SECS,
            ),
        ];
        for (notice, post, secs) in cases {
            let mut harness = Harness::builder()
                .with_step_dt(STEP)
                .build_ui(|ui| paint_notice(ui.ctx()));
            post(&harness.ctx, notice);
            let until = harness.ctx.input(|input| input.time) + secs;
            let last = (secs / f64::from(STEP)).round() as u32;
            // egui lays a new area out unseen on its first frame.
            harness.step();
            for frame in 2..=last {
                harness.step();
                let after = f64::from(frame) * f64::from(STEP);
                let when = format!("{notice:?}, {after:.2} s after it was posted");
                let shown = harness.query_by_label(notice).map(|node| node.rect());
                assert_eq!(shown.is_some(), frame < last, "{when}");
                let Some(rect) = shown else {
                    continue;
                };
                let window = harness.ctx.content_rect();
                assert!(
                    window.contains_rect(rect),
                    "{when}: {rect:?} is outside {window:?}"
                );
                let left = until - harness.ctx.input(|input| input.time);
                let next = harness.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
                assert!(
                    next.as_secs_f64() <= left + 1e-6,
                    "{when}: the next frame in {next:?}, the notice ends in {left} s"
                );
            }
        }
    }

    /// The column takes its width, or all the room when there is less, and has
    /// as much room on its left as on its right.
    #[test]
    fn a_centered_column_has_the_same_room_on_each_side() {
        // (case, room, widest column)
        let cases = [("more room", 600.0, 200.0), ("less room", 150.0, 200.0)];
        for (case, room, widest) in cases {
            let mut harness = Harness::builder()
                .with_size(egui::Vec2::new(room, 100.0))
                .build_ui_state(
                    move |ui, rects: &mut (egui::Rect, egui::Rect)| {
                        let outer = ui.available_rect_before_wrap();
                        let column =
                            centered_column(ui, widest, |ui| ui.available_rect_before_wrap());
                        *rects = (outer, column);
                    },
                    (egui::Rect::NOTHING, egui::Rect::NOTHING),
                );
            harness.step();
            let (outer, column) = *harness.state();
            let width = widest.min(outer.width());
            let left = column.left() - outer.left();
            let right = outer.right() - column.right();
            assert!(
                (column.width() - width).abs() < 1.0 && (left - right).abs() < 1.0,
                "{case:?}: {column:?} in {outer:?}"
            );
        }
    }

    /// egui outlines its own buttons under the keyboard. A Home card and a row
    /// are painted by hand, and get the same outline.
    #[test]
    fn a_card_and_a_row_show_the_keyboard_focus() {
        let home = idle_home(
            WINDOW_SIZE,
            vec![PathBuf::from("/repos/rlyeh")],
            HashMap::new(),
        );
        // (control, the screen it is on)
        let cases = [("/repos/rlyeh", home), ("History", settings_at_rest())];
        for (name, mut harness) in cases {
            let outlined = |harness: &Harness<'_, ()>| {
                let stroke = harness.ctx.global_style().visuals.widgets.active.bg_stroke;
                let rect = buttons_labeled(harness, name)[0].rect();
                harness
                    .output()
                    .shapes
                    .iter()
                    .any(|clipped| match &clipped.shape {
                        egui::Shape::Rect(shape) => {
                            shape.stroke == stroke && shape.rect.expand(1.0).contains_rect(rect)
                        }
                        _ => false,
                    })
            };
            harness.step();
            assert!(!outlined(&harness), "{name:?}: outlined without the focus");
            buttons_labeled(&harness, name)[0].focus();
            harness.step();
            harness.step();
            assert!(outlined(&harness), "{name:?}: nothing shows the focus");
        }
    }

    /// Where each node is drawn, by its id in the accessibility tree.
    fn node_rects(harness: &Harness<'_, ()>) -> HashMap<egui::accesskit::NodeId, egui::Rect> {
        harness
            .query_all(kittest::by().predicate(|node| node.bounding_box().is_some()))
            .map(|node| (node.accesskit_node().locate().0, node.rect()))
            .collect()
    }

    /// egui scrolls a focused text field into view, and nothing else. Tab
    /// through every control: each one, once focused, is inside the window and
    /// not cut by its list's edge, and one focused where it stands scrolls
    /// nothing else.
    #[test]
    fn tab_keeps_the_focused_control_in_the_window() {
        let files: Vec<_> = (1..=60)
            .map(|index| CommitFile {
                path: format!("src/file_{index}.rs"),
                previous: None,
                insertions: Some(1),
                deletions: Some(1),
            })
            .collect();
        // A focused message line scrolls itself into view; a mail link does not.
        let mob: Vec<_> = (1..=8)
            .map(|index| Person::new(format!("Mob Member {index}"), "mob@example.invalid"))
            .collect();

        let mut typefaces = settings_at_rest();
        open_typefaces(&mut typefaces);

        // The smallest window stacks Home in one column; a wide one puts the
        // recents beside the mark, in a list of their own.
        let home = |size: egui::Vec2| {
            let recent = (1..=12)
                .map(|index| PathBuf::from(format!("/repos/rlyeh-{index}")))
                .collect();
            idle_home(size, recent, HashMap::new())
        };

        // Short enough for both sidebars to scroll.
        let repository = |width: f32| {
            let mut branches = vec![listed_branch("main", true)];
            branches
                .extend((1..60).map(|index| listed_branch(&format!("topic-{index:02}"), false)));
            let mut repo = repo_at("tab", Head::Branch("main".to_owned()), branches);
            if let Some(latest) = &mut repo.latest {
                latest.co_authors.clone_from(&mob);
            }
            seed_latest_hover(&mut repo);
            let latest = repo.latest.clone().expect("latest commit");
            store_hover(
                &mut repo,
                cthulhu_git::git::CommitHover {
                    oid: latest.oid,
                    author: latest.author,
                    co_authors: mob.clone(),
                    authored_unix: 1_700_000_000,
                    authored_at: latest.authored_at,
                    message: "release".to_owned(),
                    files: files.clone(),
                    stats: None,
                    tags: Vec::new(),
                },
            );
            Harness::builder()
                .with_size(egui::Vec2::new(width, 400.0))
                .with_pixels_per_point(PIXELS_PER_POINT)
                .build_ui(move |ui| {
                    let _ = show_repo(ui, &mut repo, true, true, false);
                })
        };
        // Wide enough for every history column.
        let wide_repository = repository(1600.0);
        // The history scrolls sideways, with column dividers out of view.
        let narrow_repository = repository(900.0);

        let modal = changes_modal(files);

        // The branch menu lists more than its 60% of the window's height.
        let mut menu_branches = vec![listed_branch("main", true)];
        menu_branches
            .extend((1..60).map(|index| listed_branch(&format!("topic-{index:02}"), false)));
        let mut menu_repo = repo_at("menu", Head::Branch("main".to_owned()), menu_branches);
        let mut menu = Harness::builder()
            .with_size(egui::Vec2::new(1600.0, 400.0))
            .with_pixels_per_point(PIXELS_PER_POINT)
            .build_ui(move |ui| {
                let _ = show_repo(ui, &mut menu_repo, false, false, false);
            });
        menu.step();
        let branch_button = menu
            .query_all_by_role_and_label(egui::accesskit::Role::Button, "main")
            .max_by(|one, other| one.rect().center().y.total_cmp(&other.rect().center().y))
            .expect("the branch button");
        branch_button.click();
        menu.step();
        menu.step();
        assert!(
            menu.query_all_by_label("topic-59").next().is_some(),
            "the branch menu did not open"
        );

        let cases = [
            ("the list of typefaces", typefaces),
            ("Home with 12 recents", home(WINDOW_SIZE)),
            (
                "a wide Home with 12 recents",
                home(egui::Vec2::new(1100.0, 400.0)),
            ),
            ("60 branches and a commit by 8 people", wide_repository),
            ("a history too narrow for its columns", narrow_repository),
            ("a commit of 60 files", modal),
            ("the branch menu with 60 branches", menu),
        ];
        for (case, mut harness) in cases {
            harness.step();
            let window = harness.ctx.content_rect();
            let below =
                harness
                    .query_all(kittest::by().predicate(|node| {
                        node.data().supports_action(egui::accesskit::Action::Focus)
                    }))
                    .filter(|node| !window.contains_rect(node.rect()))
                    .count();
            assert!(below > 0, "{case}: every control starts in view");
            let mut seen = Vec::new();
            for press in 1..=200 {
                let before = node_rects(&harness);
                harness.key_press(egui::Key::Tab);
                harness.step();
                harness.step();
                let id = harness
                    .ctx
                    .memory(egui::Memory::focused)
                    .unwrap_or_else(|| panic!("{case}: Tab {press} focused nothing"));
                if seen.contains(&id) {
                    break;
                }
                seen.push(id);
                // A control focused where it stands scrolls nothing else: no
                // node is carried off at its own size.
                let after = node_rects(&harness);
                let focused = harness
                    .query_all(kittest::by().predicate(|_| true))
                    .find(egui_kittest::Node::is_focused)
                    .map(|node| node.accesskit_node().locate().0);
                if let Some(focused) = focused
                    && before.contains_key(&focused)
                    && before.get(&focused) == after.get(&focused)
                {
                    let moved = before
                        .iter()
                        .filter(|(node, rect)| {
                            after
                                .get(node)
                                .is_some_and(|now| now.min != rect.min && now.size() == rect.size())
                        })
                        .count();
                    assert_eq!(
                        moved, 0,
                        "{case}: Tab {press} focused a control in place and scrolled {moved} others"
                    );
                }
                // In the window, and not cut by the top or bottom edge of its
                // list. The scroll is animated: give it half a second of frames.
                let shown = |harness: &Harness<'_, ()>| {
                    harness.ctx.read_response(id).is_some_and(|response| {
                        let (whole, seen) = (response.rect, response.interact_rect);
                        window.contains_rect(whole)
                            && seen.min.y <= whole.min.y + 0.5
                            && seen.max.y >= whole.max.y - 0.5
                    })
                };
                for _ in 0..30 {
                    if shown(&harness) {
                        break;
                    }
                    harness.step();
                }
                assert!(
                    shown(&harness),
                    "{case}: Tab {press} focused a control showing {:?}, outside {window:?} or cut by its list's edge",
                    harness
                        .ctx
                        .read_response(id)
                        .map(|response| response.interact_rect)
                );
            }
        }
    }
}
