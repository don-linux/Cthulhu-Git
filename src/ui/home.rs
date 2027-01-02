//! First screen. A wide window puts the mark, the version and the actions on
//! the left, and the recent repositories in a fixed-size grid on the right.
//! A narrow window stacks them and scrolls as one page. Recents stay newest
//! first, which is how settings already stores them. Git facts for a card
//! arrive from the app; this screen does not run git.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use cthulhu_git::git::{Divergence, RepoGlance};
use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, Frame, Label, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
};

use super::hover;
use super::icons::{self, Icon};
use super::intro::Intro;
use super::theme;
use super::widgets;
use super::{Action, FOLDER_BUSY};

/// Inner width at which the mark and the recents sit side by side. Narrower
/// than this, the list would be too thin to read a path.
const SPLIT_AT: f32 = 780.0;
/// Outer width of the brand column, including its padding.
const BRAND_PANEL: f32 = 420.0;
/// Side of the application icon on this screen. The source is 256 px.
const LOGO_SIDE: f32 = 128.0;
/// Centered column when the window is too narrow to split.
const NARROW_COLUMN: f32 = 420.0;
/// Exact card size. A minimum would still let the first card grow into the
/// space the scroll area has left.
const CARD_SIZE: Vec2 = Vec2::new(300.0, 168.0);
const CARD_GAP: f32 = 12.0;
/// How far left of its place a card starts when the startup animation ends.
const CARD_SLIDE: f32 = 48.0;
/// Interface icons are drawn at 18px. See `icons::ICON_SIZE`.
const BRANCH_ICON: f32 = 18.0;
const PENDING: &str = "…";
const UNREADABLE: &str = "Can't read this repository";

/// Git facts for one recent repository. A path missing from
/// [`HomeState::glances`] has not been reported yet.
pub enum Glance {
    Ready(RepoGlance),
    Unreadable,
}

pub struct HomeState<'a> {
    pub recent: &'a [PathBuf],
    pub glances: &'a HashMap<PathBuf, Glance>,
    /// A repository is loading or the folder dialog is open.
    pub busy: bool,
    pub opening: Option<&'a Path>,
    pub error: Option<&'a str>,
    /// Why git could not be run. Said once here; the cards show no facts.
    pub no_git: Option<&'a str>,
    /// Why the settings were not read at startup, so nothing is saved.
    pub settings_unread: Option<&'a str>,
    /// The startup animation, which draws the logo until it lands here.
    pub intro: Option<&'a Intro>,
}

impl HomeState<'_> {
    /// How much of a part of this screen has appeared, from 0 to 1. The parts
    /// follow the logo in by `order`.
    fn arrival(&self, order: usize) -> f32 {
        self.intro.map_or(1.0, |intro| intro.arrival(order))
    }
}

enum Facts<'a> {
    Pending,
    Unreadable,
    /// Git could not be run, which Home says once above the cards.
    Unknown,
    Ready(&'a RepoGlance),
}

pub fn show(ui: &mut Ui, state: &HomeState<'_>) -> Option<Action> {
    // Panels are siblings: a side panel and the central panel have to be added
    // on this parent, with the central panel last, or egui cannot lay them out.
    if ui.available_width() >= SPLIT_AT {
        show_wide(ui, state)
    } else {
        egui::CentralPanel::default()
            .show(ui, |ui| show_narrow(ui, state))
            .inner
    }
}

fn show_wide(ui: &mut Ui, state: &HomeState<'_>) -> Option<Action> {
    let palette = theme::current(ui.ctx()).palette;
    let mut action = egui::Panel::left("home-brand")
        .exact_size(BRAND_PANEL)
        .resizable(false)
        .frame(
            Frame::new()
                .inner_margin(Margin::symmetric(28, 12))
                .fill(palette.background),
        )
        .show(ui, |ui| show_brand(ui, state))
        .inner;
    egui::CentralPanel::default()
        .frame(
            Frame::new()
                .inner_margin(Margin::symmetric(24, 28))
                .fill(palette.background),
        )
        .show(ui, |ui| {
            show_recents(ui, state, &mut action, true);
        });
    action
}

fn show_narrow(ui: &mut Ui, state: &HomeState<'_>) -> Option<Action> {
    let mut action = None;
    ScrollArea::vertical()
        .id_salt("home-narrow")
        .auto_shrink(false)
        .show(ui, |ui| {
            widgets::centered_column(ui, NARROW_COLUMN, |ui| {
                ui.add_space(36.0);
                brand_block(ui, state, &mut action);
                ui.add_space(28.0);
                show_recents(ui, state, &mut action, false);
                ui.add_space(24.0);
            });
            widgets::reveal_focus(ui);
        });
    action
}

/// Vertically centers the mark. The block's height is remembered from the
/// previous frame; the first frame sits high and asks for another paint.
fn show_brand(ui: &mut Ui, state: &HomeState<'_>) -> Option<Action> {
    let height_id = egui::Id::unique("home-brand-height");
    let known = ui
        .ctx()
        .data(|data| data.get_temp::<f32>(height_id))
        .unwrap_or(0.0);
    let available = ui.available_height();
    let mut action = None;
    if available.is_finite() && known > available {
        ScrollArea::vertical()
            .id_salt("home-brand-scroll")
            .auto_shrink(false)
            .show(ui, |ui| {
                remember_brand(ui, state, &mut action, height_id);
            });
        return action;
    }
    if available.is_finite() && known > 0.0 {
        ui.add_space((available - known) * 0.5);
    }
    remember_brand(ui, state, &mut action, height_id);
    action
}

fn remember_brand(
    ui: &mut Ui,
    state: &HomeState<'_>,
    action: &mut Option<Action>,
    height_id: egui::Id,
) {
    let height = ui
        .scope(|ui| brand_block(ui, state, action))
        .response
        .rect
        .height();
    let previous = ui.ctx().data(|data| data.get_temp::<f32>(height_id));
    ui.ctx()
        .data_mut(|data| data.insert_temp(height_id, height));
    if previous.is_none_or(|previous| (previous - height).abs() > 0.5) {
        ui.ctx().request_repaint();
    }
}

fn brand_block(ui: &mut Ui, state: &HomeState<'_>, action: &mut Option<Action>) {
    let palette = theme::current(ui.ctx()).palette;
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        if let Some(intro) = state.intro {
            ui.set_opacity(0.0);
            let place = icons::app_logo(ui, LOGO_SIDE).rect;
            intro.paint(ui.ctx(), Some(place));
        } else {
            icons::app_logo(ui, LOGO_SIDE);
        }
        ui.add_space(10.0);
        ui.set_opacity(state.arrival(0));
        ui.label(
            RichText::new("Cthulhu Git")
                .size(32.0)
                .strong()
                .color(palette.text),
        );
        ui.set_opacity(state.arrival(1));
        ui.label(RichText::new(env!("CARGO_PKG_VERSION")).color(palette.text_muted));
        ui.add_space(2.0);
        ui.label(RichText::new("Open a Git repository to get started.").color(palette.text_muted));
        ui.add_space(18.0);
        ui.set_opacity(state.arrival(2));
        if widgets::primary_button(ui, "Open repository…", !state.busy).clicked() {
            *action = Some(Action::Browse);
        }
        ui.add_space(2.0);
        if widgets::secondary_button(ui, "Settings", Icon::Settings).clicked() {
            *action = Some(Action::OpenSettings);
        }
        ui.add_space(6.0);
        status_line(ui, state);
    });
    ui.set_opacity(state.arrival(2));
    // A repository that did not open because git cannot run says the same.
    let error = state.error.filter(|error| state.no_git != Some(*error));
    for message in [state.settings_unread, state.no_git, error]
        .into_iter()
        .flatten()
    {
        ui.add_space(8.0);
        widgets::error_banner(ui, message);
    }
}

fn show_recents(ui: &mut Ui, state: &HomeState<'_>, action: &mut Option<Action>, scroll: bool) {
    let palette = theme::current(ui.ctx()).palette;
    ui.set_opacity(state.arrival(1));
    ui.label(
        RichText::new("Recent repositories")
            .strong()
            .color(palette.text_muted),
    );
    ui.add_space(8.0);
    if scroll {
        ScrollArea::vertical()
            .id_salt("home-recents")
            .auto_shrink(false)
            .show(ui, |ui| {
                recent_cards(ui, state, &palette, action);
                widgets::reveal_focus(ui);
            });
    } else {
        recent_cards(ui, state, &palette, action);
    }
}

fn recent_cards(
    ui: &mut Ui,
    state: &HomeState<'_>,
    palette: &theme::Palette,
    action: &mut Option<Action>,
) {
    if state.recent.is_empty() {
        ui.label(
            RichText::new("Repositories you open will appear here.").color(palette.text_muted),
        );
        return;
    }
    // Top-aligned wrap. Centering on the cross axis would stretch the first
    // card to whatever height the scroll area still has free.
    ui.with_layout(
        Layout::left_to_right(Align::Min).with_main_wrap(true),
        |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(CARD_GAP);
            for (order, path) in state.recent.iter().enumerate() {
                let facts = if state.no_git.is_some() {
                    Facts::Unknown
                } else {
                    facts(state.glances, path)
                };
                let arrival = state.arrival(order + 1);
                ui.set_opacity(arrival);
                if let Some(picked) = recent_card(ui, path, &facts, !state.busy, arrival) {
                    *action = Some(picked);
                }
            }
        },
    );
}

fn facts<'a>(glances: &'a HashMap<PathBuf, Glance>, path: &Path) -> Facts<'a> {
    match glances.get(path) {
        Some(Glance::Ready(glance)) => Facts::Ready(glance),
        Some(Glance::Unreadable) => Facts::Unreadable,
        None => Facts::Pending,
    }
}

/// Opening the card, or taking it off the recents with its corner button.
fn recent_card(
    ui: &mut Ui,
    path: &Path,
    facts: &Facts<'_>,
    enabled: bool,
    arrival: f32,
) -> Option<Action> {
    let path_text = path.display().to_string();
    let palette = theme::current(ui.ctx()).palette;
    // Reserve the card on the wrapping layout itself. A nested scope is placed
    // after the fact and never moves a card that does not fit down to the next row.
    let (_, rect) = ui.allocate_space(CARD_SIZE);
    let rect = rect.translate(Vec2::new(CARD_SLIDE * (arrival - 1.0), 0.0));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let mut response = ui.interact(rect, ui.scope_id().with(&path_text), sense);
    // Not on a card that is still coming in.
    if arrival >= 1.0 {
        response = response.on_hover_text(&path_text);
    }
    if enabled && ui.rect_contains_pointer(rect) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, path_text.clone()));
    let hovered = enabled && ui.rect_contains_pointer(rect);
    paint_card(ui, rect, hovered, enabled, &palette);
    widgets::focus_ring(ui, &response);
    let inner = card_inner(rect);
    let mut body = ui.new_child(
        UiBuilder::new()
            .id_salt(&path_text)
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
    );
    body.set_clip_rect(body.clip_rect().intersect(inner));
    if !enabled {
        body.disable();
    }
    card_body(&mut body, path, facts, hovered);
    // Added after the card's own sense, so a click on it is not an open. A
    // folder that is gone stays listed until the user takes it off: an
    // unplugged disk is not a deleted repository.
    let side = icons::icon_button_width(ui);
    let corner = Rect::from_min_size(
        egui::pos2(rect.right() - side - 6.0, rect.top() + 6.0),
        Vec2::splat(side),
    );
    let mut corner_ui = ui.new_child(
        UiBuilder::new()
            .id_salt(("forget", &path_text))
            .max_rect(corner),
    );
    let forget = icons::icon_button_blocked(
        &mut corner_ui,
        Icon::X,
        palette.text_muted,
        "Remove from recents",
        (!enabled).then_some(FOLDER_BUSY),
    );
    if forget.clicked() {
        Some(Action::ForgetRecent(path.to_path_buf()))
    } else if response.clicked() {
        Some(Action::Open(path.to_path_buf()))
    } else {
        None
    }
}

fn card_inner(rect: Rect) -> Rect {
    rect.shrink2(Vec2::new(14.0, 12.0))
}

fn paint_card(ui: &Ui, rect: Rect, hovered: bool, enabled: bool, palette: &theme::Palette) {
    let mut painter = ui.painter().clone();
    if !enabled {
        painter.multiply_opacity(ui.visuals().disabled_alpha());
    }
    painter.rect(
        rect,
        CornerRadius::same(widgets::CORNER_RADIUS),
        if hovered {
            palette.surface_hover
        } else {
            palette.surface
        },
        Stroke::new(
            1.0,
            if hovered {
                palette.accent
            } else {
                palette.border
            },
        ),
        StrokeKind::Inside,
    );
}

fn card_body(ui: &mut Ui, path: &Path, facts: &Facts<'_>, hovered: bool) {
    let palette = theme::current(ui.ctx()).palette;
    ui.spacing_mut().item_spacing.y = 2.0;
    // The corner button sits at the end of the name's line.
    ui.scope(|ui| {
        ui.set_max_width(ui.available_width() - icons::icon_button_width(ui));
        card_line(
            ui,
            RichText::new(display_name(path))
                .strong()
                .color(palette.text),
        );
    });
    card_line(
        ui,
        RichText::new(path.display().to_string())
            .small()
            .color(palette.text_muted),
    );
    ui.add_space(6.0);
    match facts {
        Facts::Pending => {
            branch_line(ui, PENDING, palette.text_muted);
            card_line(ui, muted_small(PENDING, palette.text_muted));
            card_line(ui, RichText::new(PENDING).color(palette.text_muted));
            card_line(ui, muted_small(PENDING, palette.text_muted));
        }
        Facts::Unreadable | Facts::Unknown => {
            let first = if matches!(facts, Facts::Unreadable) {
                UNREADABLE
            } else {
                " "
            };
            card_line(ui, RichText::new(first).color(palette.error));
            card_line(ui, muted_small(" ", palette.text_muted));
            card_line(ui, RichText::new(" "));
            card_line(ui, muted_small(" ", palette.text_muted));
        }
        Facts::Ready(glance) => {
            let branch = if hovered {
                palette.text
            } else {
                palette.text_muted
            };
            branch_line(
                ui,
                &super::shown_name::shown(&glance.head.to_string()),
                branch,
            );
            match glance.upstream {
                Some(divergence) => {
                    card_line(
                        ui,
                        muted_small(&upstream_line(divergence), palette.text_muted),
                    );
                }
                None => card_line(ui, muted_small(" ", palette.text_muted)),
            }
            if let Some(line) = &glance.latest {
                if line.subject.is_empty() {
                    card_line(ui, RichText::new(" "));
                } else {
                    card_line(ui, RichText::new(&line.subject).color(palette.text));
                }
                let when = hover::date_text(None, &line.when);
                card_line(ui, muted_small(&when, palette.text_muted));
            } else {
                card_line(ui, RichText::new(" "));
                card_line(ui, muted_small(" ", palette.text_muted));
            }
        }
    }
}

fn branch_line(ui: &mut Ui, text: &str, color: Color32) {
    // A fixed row. `ui.horizontal` centers on the cross axis and would grow
    // into whatever height this card still has free.
    let (_, rect) = ui.allocate_space(Vec2::new(ui.available_width(), 22.0));
    let icon_rect = Rect::from_center_size(
        egui::pos2(rect.min.x + BRANCH_ICON * 0.5, rect.center().y),
        Vec2::splat(BRANCH_ICON),
    );
    icons::paint_icon(ui.painter(), ui.ctx(), icon_rect, Icon::GitBranch, color);
    let text_rect = Rect::from_min_max(
        egui::pos2(rect.min.x + BRANCH_ICON + 6.0, rect.min.y),
        rect.max,
    );
    let mut text_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(text_rect)
            .layout(Layout::left_to_right(Align::Min)),
    );
    text_ui.set_clip_rect(text_rect);
    text_ui.add(truncated_label(RichText::new(text).color(color)));
}

fn card_line(ui: &mut Ui, text: RichText) {
    ui.add(truncated_label(text));
}

fn truncated_label(text: RichText) -> Label {
    Label::new(text)
        .selectable(false)
        .sense(Sense::hover())
        .truncate()
}

fn muted_small(text: &str, color: Color32) -> RichText {
    RichText::new(text).small().color(color)
}

/// Where a branch stands against its upstream, as the cards and the branch
/// list say it.
pub(super) fn upstream_line(divergence: Divergence) -> String {
    match (divergence.ahead, divergence.behind) {
        (0, 0) => "in sync".to_owned(),
        (ahead, 0) => format!("{ahead} ahead"),
        (0, behind) => format!("{behind} behind"),
        (ahead, behind) => format!("{ahead} ahead, {behind} behind"),
    }
}

/// Always takes the same height, so the page does not jump while loading.
fn status_line(ui: &mut Ui, state: &HomeState<'_>) {
    let palette = theme::current(ui.ctx()).palette;
    let text = match state.opening {
        Some(path) => format!("Opening {}…", display_name(path)),
        None if state.busy => "Waiting for the folder dialog…".to_owned(),
        None => {
            ui.add_space(ui.spacing().interact_size.y);
            return;
        }
    };
    let galley = egui::WidgetText::from(RichText::new(text).color(palette.text_muted)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        ui.available_width(),
        egui::TextStyle::Body,
    );
    let spinner = ui.spacing().interact_size.y;
    let width = spinner + ui.spacing().item_spacing.x + galley.size().x;
    ui.horizontal(|ui| {
        ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
        let spinner = ui.add(egui::Spinner::new().size(spinner));
        let label = ui.label(galley);
        // A screen reader reads what the spinner waits for, not a bare "progress".
        let _ = spinner.labelled_by(label.id);
    });
}

fn display_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::rc::Rc;

    use cthulhu_git::git::{CommitGlance, Divergence, Head, RepoGlance};
    use eframe::egui::{self, accesskit::Role};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use crate::ui::Action;
    use crate::ui::home::{self, Glance, HomeState};
    use crate::ui::test_support::{
        PIXELS_PER_POINT, WINDOW_SIZE, assert_text, button_dump, buttons_labeled, click_labeled,
        describe_action, label_rect, visible_text,
    };
    use crate::ui::theme;

    #[test]
    fn the_home_screen_shows_the_version_browses_and_opens_settings() {
        let recent = Rc::new(vec![PathBuf::from("/repos/rlyeh")]);
        let recent_ui = Rc::clone(&recent);
        let busy = Rc::new(RefCell::new(false));
        let busy_ui = Rc::clone(&busy);
        let actions: Rc<RefCell<Option<Action>>> = Rc::new(RefCell::new(None));
        let actions_ui = Rc::clone(&actions);
        let mut harness = Harness::builder()
            .with_size(egui::Vec2::new(1100.0, 720.0))
            .with_pixels_per_point(PIXELS_PER_POINT)
            .build_ui(move |ui| {
                theme::apply(ui.ctx(), theme::DEFAULT_THEME);
                let glances = HashMap::new();
                let produced = home::show(
                    ui,
                    &HomeState {
                        recent: recent_ui.as_slice(),
                        glances: &glances,
                        busy: *busy_ui.borrow(),
                        opening: None,
                        error: None,
                        no_git: None,
                        settings_unread: None,
                        intro: None,
                    },
                );
                *actions_ui.borrow_mut() = produced;
            });

        // The brand column centers itself from the previous frame's height.
        harness.step();
        assert_text(&harness, env!("CARGO_PKG_VERSION"));
        assert_text(&harness, "Recent repositories");
        assert_text(&harness, "rlyeh");

        click_labeled(&harness, "Open repository…");
        harness.step();
        assert_eq!(home_action(&actions), "Browse");

        click_labeled(&harness, "Settings");
        harness.step();
        assert_eq!(home_action(&actions), "OpenSettings");

        {
            let row = harness
                .query_all_by_label_contains("/repos/rlyeh")
                .next()
                .expect("recent path");
            row.click();
        }
        harness.step();
        assert_eq!(home_action(&actions), "Open(/repos/rlyeh)");

        // The corner button takes the card off the recents, and does not open it.
        click_labeled(&harness, "Remove from recents");
        harness.step();
        assert_eq!(home_action(&actions), "ForgetRecent(/repos/rlyeh)");

        assert!(
            harness.query_by_role(Role::ProgressIndicator).is_none(),
            "an idle Home waits for something\n{}",
            visible_text(&harness)
        );
        *busy.borrow_mut() = true;
        harness.step();
        assert_eq!(
            harness
                .get_by_role(Role::ProgressIndicator)
                .accesskit_node()
                .label()
                .as_deref(),
            Some("Waiting for the folder dialog…"),
            "the busy spinner has no name"
        );
        for label in ["Open repository…", "Remove from recents"] {
            let buttons = buttons_labeled(&harness, label);
            assert_eq!(buttons.len(), 1, "{label}\n{}", button_dump(&harness));
            assert!(buttons[0].accesskit_node().is_disabled(), "{label}");
        }
        {
            let settings = buttons_labeled(&harness, "Settings");
            assert_eq!(
                settings.len(),
                1,
                "settings button\n{}",
                button_dump(&harness)
            );
            assert!(!settings[0].accesskit_node().is_disabled());
        }

        click_labeled(&harness, "Open repository…");
        harness.step();
        assert!(
            actions.borrow().is_none(),
            "busy open click emitted {}",
            home_action(&actions)
        );

        click_labeled(&harness, "Settings");
        harness.step();
        assert_eq!(home_action(&actions), "OpenSettings");
    }

    #[test]
    fn recent_cards_keep_the_same_size() {
        let long = PathBuf::from("/repos").join("N".repeat(400));
        let short = PathBuf::from("/repos/rlyeh");
        let wide = egui::Vec2::new(1200.0, 800.0);
        let pair = card_rects(wide, &[long.clone(), short.clone()]);
        let solo = card_rects(wide, &[short]);
        let narrow = card_rects(WINDOW_SIZE, &[long]);
        assert_eq!(pair.len(), 2, "two recents");
        assert_eq!(solo.len(), 1, "one recent");
        for rect in pair.iter().chain(&solo).chain(&narrow) {
            let size = rect.size();
            assert!(
                (size.x - 300.0).abs() <= 1.0 && (size.y - 168.0).abs() <= 1.0,
                "card is {size:?}, expected 300×168"
            );
        }
        // Narrow Home scrolls vertically, so only the sides must stay in view.
        assert!(
            narrow[0].left() >= 0.0 && narrow[0].right() <= WINDOW_SIZE.x,
            "a long name at the minimum window puts its card at {:?}",
            narrow[0]
        );
        let size = pair[0].size();
        assert!(
            (pair[1].size() - size).length() <= 1.0 && (solo[0].size() - size).length() <= 1.0,
            "cards differ: {:?} {:?} {:?}",
            pair[0].size(),
            pair[1].size(),
            solo[0].size()
        );
        assert!(
            pair[1].min.x + 1.0 >= pair[0].max.x && (pair[1].min.y - pair[0].min.y).abs() <= 1.0,
            "second card is not beside the first: {:?} {:?}",
            pair[0],
            pair[1]
        );

        let wrapped = card_rects(
            wide,
            &[
                PathBuf::from("/repos/rlyeh"),
                PathBuf::from("/repos/innsmouth"),
                PathBuf::from("/repos/kadath"),
            ],
        );
        assert_eq!(wrapped.len(), 3, "three recents");
        assert!(
            (wrapped[0].min.y - wrapped[1].min.y).abs() <= 1.0,
            "first row should share a top: {wrapped:?}"
        );
        assert!(
            wrapped[2].min.y + 1.0 >= wrapped[0].max.y,
            "third card did not wrap onto the next row: {wrapped:?}"
        );
        assert!(
            (wrapped[2].size() - wrapped[0].size()).length() <= 1.0,
            "wrapped card changed size: {:?} vs {:?}",
            wrapped[2].size(),
            wrapped[0].size()
        );
    }

    #[test]
    fn a_card_shows_the_branch_the_commit_and_the_upstream() {
        let ready = PathBuf::from("/repos/rlyeh");
        let missing = PathBuf::from("/repos/innsmouth");
        let pending = PathBuf::from("/repos/kadath");
        let mut glances = HashMap::new();
        glances.insert(
            ready.clone(),
            Glance::Ready(RepoGlance {
                head: Head::Branch("main".to_owned()),
                latest: Some(CommitGlance {
                    subject: "Awaken".to_owned(),
                    when: "2026-11-10 01:23".to_owned(),
                }),
                upstream: Some(Divergence {
                    ahead: 2,
                    behind: 1,
                }),
            }),
        );
        glances.insert(missing.clone(), Glance::Unreadable);
        let harness = idle_home(
            egui::Vec2::new(1200.0, 800.0),
            vec![ready, missing, pending],
            glances,
        );

        assert_text(&harness, "rlyeh");
        assert_text(&harness, "innsmouth");
        assert_text(&harness, "kadath");
        assert_text(&harness, "main");
        assert_text(&harness, "Awaken");
        assert_text(&harness, "2026-11-10 01:23");
        assert_text(&harness, "2 ahead, 1 behind");
        assert_text(&harness, "Can't read this repository");
        let ready_card = buttons_labeled(&harness, "/repos/rlyeh")
            .into_iter()
            .next()
            .expect("ready card")
            .rect();
        for label in ["main", "Awaken", "2026-11-10 01:23", "2 ahead, 1 behind"] {
            let line = label_rect(&harness, label);
            assert!(
                ready_card.contains_rect(line),
                "{label} {line:?} is outside {ready_card:?}"
            );
        }
        let missing_card = buttons_labeled(&harness, "/repos/innsmouth")
            .into_iter()
            .next()
            .expect("unreadable card")
            .rect();
        let unread = label_rect(&harness, "Can't read this repository");
        assert!(
            missing_card.contains_rect(unread),
            "unreadable line {unread:?} is outside {missing_card:?}"
        );
        assert_eq!(
            count_exact(&harness, "…"),
            4,
            "pending card\n{}",
            visible_text(&harness)
        );
    }

    /// The brand sits in the middle of its column: a taller window moves it
    /// down by half the extra height. It settles and then asks for no more
    /// frames, and a banner that appears re-centers it without any input.
    #[test]
    fn the_brand_stays_centered_in_its_column() {
        const WIDTH: f32 = 1100.0;
        let settled_title = |height: f32, setup: Setup| {
            let mut harness = home_with(egui::vec2(WIDTH, height), Vec::new(), setup);
            harness.run();
            label_rect(&harness, "Cthulhu Git").top()
        };
        let short = settled_title(720.0, Setup::default());
        let tall = settled_title(920.0, Setup::default());
        assert!(
            (tall - short - 100.0).abs() <= 1.0,
            "200 more points moved the brand from {short:.1} to {tall:.1}"
        );

        let banner = Setup {
            banners: [None, None, Some("Git was not found.")],
            ..Setup::default()
        };
        let centered = settled_title(720.0, banner.clone());
        let setup = Rc::new(RefCell::new(Setup::default()));
        let mut harness = home_shared(egui::vec2(WIDTH, 720.0), Vec::new(), Rc::clone(&setup));
        harness.run();
        *setup.borrow_mut() = banner;
        harness.run();
        let moved = label_rect(&harness, "Cthulhu Git").top();
        assert!(
            (moved - centered).abs() <= 1.0,
            "after a banner appeared the brand rests at {moved:.1}, not {centered:.1}"
        );
    }

    /// A window too short for the brand and its banners scrolls the brand's
    /// column: it starts at its top and the wheel reaches the last banner.
    /// Each banner keeps a scroll area of its own: a shared one is an ID
    /// clash, which egui paints with a 🔥 no test font has.
    #[test]
    fn a_short_window_scrolls_the_brand_to_its_last_banner() {
        const SIZE: egui::Vec2 = egui::Vec2::new(1100.0, 400.0);
        const LAST: &str = "Could not open /repos/rlyeh.";
        let setup = Setup {
            banners: [
                Some("Settings could not be read."),
                Some("Git was not found."),
                Some(LAST),
            ],
            ..Setup::default()
        };
        let mut harness = home_with(SIZE, Vec::new(), setup);
        harness.run();
        let title = label_rect(&harness, "Cthulhu Git");
        assert!(
            title.top() >= 0.0,
            "the brand starts above the window at {title:?}"
        );
        let banner = label_rect(&harness, LAST);
        assert!(
            banner.bottom() > SIZE.y,
            "the brand fits at {banner:?}: nothing to scroll"
        );
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(title.center()));
        harness.input_mut().events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            source: egui::MouseWheelSource::Unknown,
            delta: egui::vec2(0.0, -2000.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::default(),
        });
        harness.run();
        let banner = label_rect(&harness, LAST);
        assert!(
            banner.top() >= 0.0 && banner.bottom() <= SIZE.y,
            "the wheel left the last banner at {banner:?}"
        );
    }

    /// The hand shows over a card only while a click on it opens it. While
    /// the folder dialog is up its lines read as disabled.
    #[test]
    fn only_a_card_that_opens_shows_the_hand() {
        // (case, the dialog is up, the pointer is on the card, the hand shows)
        const CASES: [(&str, bool, bool, bool); 3] = [
            ("on an idle card", false, true, true),
            ("beside an idle card", false, false, false),
            ("on a card while the dialog is up", true, true, false),
        ];
        for (case, busy, on_card, hand) in CASES {
            let setup = Setup {
                busy,
                ..Setup::default()
            };
            let path = PathBuf::from("/repos/rlyeh");
            let mut harness = home_with(egui::vec2(1100.0, 720.0), vec![path], setup);
            // The dialog's spinner never stops asking for frames.
            harness.run_steps(4);
            let card = buttons_labeled(&harness, "/repos/rlyeh")
                .into_iter()
                .next()
                .unwrap_or_else(|| panic!("{case:?}: no card\n{}", button_dump(&harness)))
                .rect();
            let at = if on_card {
                card.center()
            } else {
                card.center() + egui::vec2(0.0, card.height())
            };
            harness
                .input_mut()
                .events
                .push(egui::Event::PointerMoved(at));
            harness.run_steps(2);
            let cursor = harness.output().platform_output.cursor_icon;
            assert_eq!(
                cursor == egui::CursorIcon::PointingHand,
                hand,
                "{case:?}: the cursor is {cursor:?}"
            );
            let name = harness
                .query_all_by_role(Role::Label)
                .find(|node| node.value().as_deref() == Some("rlyeh"))
                .unwrap_or_else(|| panic!("{case:?}: no name\n{}", visible_text(&harness)));
            assert_eq!(
                name.accesskit_node().is_disabled(),
                busy,
                "{case:?}: the card's name reads as disabled"
            );
        }
    }

    /// A card's name ends before its remove button, which sits inside the
    /// card, and a short name is drawn whole.
    #[test]
    fn a_card_name_stops_before_its_remove_button() {
        let long = PathBuf::from("/repos").join("N".repeat(400));
        let short = PathBuf::from("/repos/rlyeh");
        let harness = idle_home(
            egui::Vec2::new(1200.0, 800.0),
            vec![long.clone(), short.clone()],
            HashMap::new(),
        );
        let removes: Vec<_> = buttons_labeled(&harness, "Remove from recents")
            .into_iter()
            .map(|button| button.rect())
            .collect();
        for path in [&long, &short] {
            let name = home::display_name(path);
            let case = &name[..name.len().min(12)];
            let card = buttons_labeled(&harness, &path.display().to_string())
                .into_iter()
                .next()
                .unwrap_or_else(|| panic!("{case:?}: no card\n{}", button_dump(&harness)))
                .rect();
            let inside: Vec<_> = removes
                .iter()
                .filter(|remove| card.contains_rect(**remove))
                .collect();
            assert_eq!(
                inside.len(),
                1,
                "{case:?}: remove buttons inside the card at {card:?}: {removes:?}"
            );
            let shown = label_rect(&harness, &name);
            assert!(
                shown.right() <= inside[0].left(),
                "{case:?}: the name at {shown:?} runs under the remove button at {:?}",
                inside[0]
            );
        }
        let painted = painted_elided(&harness, "rlyeh");
        assert_eq!(painted, [false], "the short name is cut or missing");
    }

    /// Whether each painted text that reads `exact` was cut to fit.
    fn painted_elided(harness: &Harness<'_>, exact: &str) -> Vec<bool> {
        fn walk(shape: &egui::Shape, exact: &str, found: &mut Vec<bool>) {
            match shape {
                egui::Shape::Text(text) if text.galley.text() == exact => {
                    found.push(text.galley.elided);
                }
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        walk(shape, exact, found);
                    }
                }
                _ => {}
            }
        }
        let mut found = Vec::new();
        for clipped in &harness.output().shapes {
            walk(&clipped.shape, exact, &mut found);
        }
        found
    }

    /// What a test Home shows besides its recents.
    #[derive(Clone, Default)]
    struct Setup {
        busy: bool,
        /// The settings, git and error banners, in the order Home shows them.
        banners: [Option<&'static str>; 3],
    }

    fn home_with(size: egui::Vec2, recent: Vec<PathBuf>, setup: Setup) -> Harness<'static> {
        home_shared(size, recent, Rc::new(RefCell::new(setup)))
    }

    /// Home reading `setup` each frame, so a test can change it between frames.
    fn home_shared(
        size: egui::Vec2,
        recent: Vec<PathBuf>,
        setup: Rc<RefCell<Setup>>,
    ) -> Harness<'static> {
        // The brand settles over a few frames: it remembers its height, and
        // the banners' scroll areas size themselves.
        Harness::builder()
            .with_size(size)
            .with_pixels_per_point(PIXELS_PER_POINT)
            .with_max_steps(12)
            .build_ui(move |ui| {
                theme::apply(ui.ctx(), theme::DEFAULT_THEME);
                let setup = setup.borrow();
                let [settings_unread, no_git, error] = setup.banners;
                let _ = home::show(
                    ui,
                    &HomeState {
                        recent: &recent,
                        glances: &HashMap::new(),
                        busy: setup.busy,
                        opening: None,
                        error,
                        no_git,
                        settings_unread,
                        intro: None,
                    },
                );
            })
    }

    /// Home listing `recent`, with nothing busy and nothing wrong.
    pub(crate) fn idle_home(
        size: egui::Vec2,
        recent: Vec<PathBuf>,
        glances: HashMap<PathBuf, Glance>,
    ) -> Harness<'static> {
        Harness::builder()
            .with_size(size)
            .with_pixels_per_point(PIXELS_PER_POINT)
            .build_ui(move |ui| {
                theme::apply(ui.ctx(), theme::DEFAULT_THEME);
                let _ = home::show(
                    ui,
                    &HomeState {
                        recent: &recent,
                        glances: &glances,
                        busy: false,
                        opening: None,
                        error: None,
                        no_git: None,
                        settings_unread: None,
                        intro: None,
                    },
                );
            })
    }

    fn card_rects(window: egui::Vec2, recent: &[PathBuf]) -> Vec<egui::Rect> {
        let harness = idle_home(window, recent.to_vec(), HashMap::new());
        recent
            .iter()
            .map(|path| {
                let label = path.display().to_string();
                buttons_labeled(&harness, &label)
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| panic!("missing card {label}\n{}", button_dump(&harness)))
                    .rect()
            })
            .collect()
    }

    fn count_exact<State>(harness: &Harness<'_, State>, exact: &str) -> usize {
        harness
            .query_all_by_role(Role::Label)
            .filter(|node| node.value().as_deref() == Some(exact))
            .count()
    }

    fn home_action(actions: &RefCell<Option<Action>>) -> String {
        actions
            .borrow()
            .as_ref()
            .map_or_else(|| "None".to_owned(), describe_action)
    }
}
