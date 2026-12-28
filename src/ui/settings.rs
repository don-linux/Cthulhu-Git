//! Settings screen. It replaces the whole window, including the repository
//! bottom bar. Back, Home and the folder button sit at the left of the top
//! bar, and the title at the right. Pages are listed on the left; the chosen
//! page is a centered column on the right. Both columns scroll.
//!
//! Appearance turns the startup animation on or off and chooses the interface
//! typeface. Terminal chooses the typeface of the terminal only. Each page
//! shows the face in use on a button; the list, of the faces compiled into the
//! app, opens over the window.
//!
//! With a repository open, the Terminal page draws the shell prompt in the
//! chosen font. That shell ignores pointer and keyboard, and it is not the
//! repository terminal.
//!
//! The History page turns author avatars on or off. The Shortcuts page changes
//! the keys of [`SHORTCUTS`]. The GitHub Auth page holds the optional read-only
//! token.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;

use cthulhu_git::github::{ApiStatus, RateLimit, TOKEN_TEMPLATE_URL};
use cthulhu_git::settings::{HistoryColumns, sanitize_font_name};
use eframe::egui::{
    self, Align, Align2, Button, Color32, CursorIcon, FontId, Frame, Id, Key, KeyboardShortcut,
    Label, Layout, Margin, Rect, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit,
    Ui, UiBuilder, Vec2, WidgetInfo, accesskit::HasPopup,
};

use super::fonts::{self, Face};
use super::github_auth::{GitHubAuth, Notice, Stored, token_field_id};
use super::icons::{self, Icon};
use super::shortcuts::{self, SHORTCUTS, Shortcut};
use super::terminal::{self, Terminal};
use super::theme::{self, Palette};
use super::widgets;
use super::{Action, SyncKind};

const NAV_WIDTH: f32 = 260.0;
const PAGE_WIDTH: f32 = 780.0;
/// The list of typefaces, where the window has the room.
const PICKER_SIZE: Vec2 = Vec2::new(560.0, 480.0);
const SPECIMEN_MARGIN: Margin = Margin::symmetric(12, 10);
/// Space above and below the prompt, inside the preview border.
const PREVIEW_PAD: f32 = 8.0;
const PAGE_TOP: f32 = 40.0;
/// Added under the last block. The column already keeps `COLUMN_SPACING` in the cursor.
const PAGE_END: f32 = 32.0;
/// Line and control spacing inside a page. Replaces egui's 3px default on this screen.
const COLUMN_SPACING: f32 = 8.0;
/// Extra gap before a section or the About card, on top of `COLUMN_SPACING`.
const BETWEEN_CARDS: f32 = 12.0;
const TITLE_SIZE: f32 = 24.0;
const SUBTITLE_SIZE: f32 = 16.0;
const SECTION_SIZE: f32 = 18.0;
const BODY_SIZE: f32 = 16.0;
const HELP_SIZE: f32 = 15.0;
const NAV_LABEL_SIZE: f32 = 16.0;
const BAR_TITLE_SIZE: f32 = 18.0;
const BUTTON_MIN: Vec2 = Vec2::new(0.0, 36.0);
/// Wide enough for three keys, so the buttons of the shortcuts line up. More
/// keys take a second line.
const SHORTCUT_BUTTON: Vec2 = Vec2::new(170.0, 36.0);
/// Room for a refusal on two lines, in the widest bundled face.
const SHORTCUT_SIZE: Vec2 = Vec2::new(420.0, 256.0);
/// The keyboard drawn in that dialog, or the keys pressed.
const KEYS_HEIGHT: f32 = 100.0;
const NAV_ITEM_GAP: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Appearance,
    Terminal,
    History,
    Shortcuts,
    GitHubAuth,
    About,
}

const PAGES: [(Page, &str, Icon); 6] = [
    (Page::Appearance, "Appearance", Icon::Sliders),
    (Page::Terminal, "Terminal", Icon::Terminal),
    (Page::History, "History", Icon::CircleUser),
    (Page::Shortcuts, "Shortcuts", Icon::Zap),
    (Page::GitHubAuth, "GitHub Auth", Icon::GitHub),
    (Page::About, "About", Icon::Info),
];

/// What the pages keep while Settings is open. Closing it drops them.
#[derive(Default)]
pub struct PageState {
    /// The shell the Terminal page draws in the chosen font.
    pub preview: Option<Terminal>,
    picker: Picker,
    changing: Option<Changing>,
}

/// The shortcut whose new keys are asked for.
struct Changing {
    shortcut: &'static Shortcut,
    /// The last keys pressed. They are not its own until they are saved.
    pressed: Option<KeyboardShortcut>,
}

/// What the pages read, other than the chosen fonts and the token.
pub struct SettingsView {
    pub author_avatars: bool,
    pub startup_animation: bool,
    /// The shortcuts the user changed, as the settings file has them.
    pub shortcuts: BTreeMap<String, String>,
    pub api_status: ApiStatus,
    /// A folder dialog or a repository open is already in progress.
    pub busy: bool,
    /// A sync running against the repository underneath.
    pub syncing: Option<SyncKind>,
    /// Why the settings file was not read at startup. Every page says it,
    /// since nothing changed here is saved, and a token cannot be flagged for
    /// the next launch.
    pub settings_unread: Option<String>,
    /// The window's last error. A change made here can be the one that could
    /// not be saved.
    pub error: Option<String>,
    pub about: AboutInfo,
}

/// Identity shown on the About page. Tests pass fixed strings; the app fills
/// them from the build and from `git --version`.
pub struct AboutInfo {
    pub version: String,
    pub version_date: String,
    pub commit: String,
    pub license: String,
    pub description: String,
    pub repository: String,
    pub git_version: String,
}

impl AboutInfo {
    pub fn current(git_version: &str) -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            version_date: env!("CTHULHU_GIT_COMMIT_DATE").to_owned(),
            commit: env!("CTHULHU_GIT_COMMIT").to_owned(),
            license: env!("CARGO_PKG_LICENSE").to_owned(),
            description: env!("CARGO_PKG_DESCRIPTION").to_owned(),
            repository: env!("CARGO_PKG_REPOSITORY").to_owned(),
            git_version: git_version.to_owned(),
        }
    }

    /// One block for a bug report. The repository URL is included as stored.
    pub fn copy_text(&self) -> String {
        format!(
            "Cthulhu Git {version}\nVersion date: {date}\nCommit: {commit}\nLicense: {license}\nGit: {git}\n{repository}",
            version = self.version,
            date = self.version_date,
            commit = self.commit,
            license = self.license,
            git = self.git_version,
            repository = self.repository,
        )
    }

    fn releases_url(&self) -> String {
        format!("{}/releases", self.repository.trim_end_matches('/'))
    }
}

pub fn show(
    ui: &mut Ui,
    ui_font: Option<&str>,
    terminal_font: Option<&str>,
    state: &mut PageState,
    cwd: Option<&Path>,
    view_state: &SettingsView,
    github: &mut GitHubAuth,
) -> Vec<Action> {
    let palette = theme::current(ui.ctx()).palette;
    let mut actions = Vec::new();
    let mut page = ui
        .ctx()
        .data(|data| data.get_temp(page_id()))
        .unwrap_or(Page::Appearance);

    egui::Panel::top("settings-top-bar")
        .frame(widgets::bar_frame(&palette))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if icons::icon_button(ui, Icon::ArrowLeft, palette.text, "Back").clicked() {
                    actions.push(Action::CloseSettings);
                }
                actions.extend(widgets::home_and_folder(
                    ui,
                    view_state.syncing,
                    view_state.busy,
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new("Settings")
                            .size(BAR_TITLE_SIZE)
                            .strong()
                            .color(palette.text),
                    );
                });
            });
        });

    egui::Panel::left("settings-nav")
        .exact_size(NAV_WIDTH)
        .resizable(false)
        .frame(nav_frame(&palette))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt("settings-nav")
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = NAV_ITEM_GAP;
                    for (target, label, icon) in PAGES {
                        if nav_button(ui, label, icon, page == target).clicked() {
                            page = target;
                        }
                    }
                });
        });

    egui::CentralPanel::default().show(ui, |ui| {
        ScrollArea::vertical()
            .id_salt("settings-page")
            .auto_shrink(false)
            .show(ui, |ui| {
                page_column(ui, |ui| {
                    for message in [&view_state.settings_unread, &view_state.error]
                        .into_iter()
                        .flatten()
                    {
                        ui.add_space(PAGE_TOP);
                        widgets::error_banner(ui, message);
                    }
                    match page {
                        Page::Appearance => {
                            appearance_page(
                                ui,
                                &palette,
                                ui_font,
                                view_state.startup_animation,
                                &mut state.picker,
                                &mut actions,
                            );
                        }
                        Page::Terminal => {
                            terminal_page(
                                ui,
                                &palette,
                                terminal_font,
                                &mut state.picker,
                                &mut actions,
                            );
                            if let Some(cwd) = cwd {
                                section(ui, |ui| {
                                    centered_text(
                                        ui,
                                        RichText::new("Terminal Live Preview")
                                            .size(SUBTITLE_SIZE)
                                            .color(palette.text_muted),
                                    );
                                    shell_preview(ui, &palette, &mut state.preview, cwd);
                                });
                            }
                        }
                        Page::History => {
                            history_page(ui, &palette, view_state.author_avatars, &mut actions);
                        }
                        Page::Shortcuts => {
                            shortcuts_page(
                                ui,
                                &palette,
                                &view_state.shortcuts,
                                &mut state.changing,
                                &mut actions,
                            );
                        }
                        Page::GitHubAuth => {
                            github_page(
                                ui,
                                &palette,
                                github,
                                &view_state.api_status,
                                view_state.settings_unread.is_none(),
                            );
                        }
                        Page::About => about_page(ui, &palette, &view_state.about),
                    }
                });
                widgets::reveal_focus(ui);
            });
    });

    ui.ctx().data_mut(|data| {
        data.insert_temp(page_id(), page);
    });
    actions
}

fn appearance_page(
    ui: &mut Ui,
    palette: &Palette,
    saved: Option<&str>,
    animation_on: bool,
    picker: &mut Picker,
    actions: &mut Vec<Action>,
) {
    page_header(
        ui,
        palette,
        "Appearance",
        "The startup animation and the typeface of the interface.",
    );
    section(ui, |ui| {
        if let Some(on) = switch(ui, palette, "Show the startup animation", animation_on) {
            actions.push(Action::SetStartupAnimation(on));
        }
        help(
            ui,
            palette,
            "The logo draws itself each time the app opens. A click or a key skips it. Off goes \
             straight to your repository, or to the home screen.",
        );
    });
    section(ui, |ui| {
        section_title(ui, palette, INTERFACE.title);
        if let Some(text) = stale_font(saved, fonts::UI_FACES) {
            help(
                ui,
                palette,
                &format!("\"{text}\" is not bundled. The interface is using Ubuntu Sans."),
            );
        }
        actions.extend(typeface(ui, palette, &INTERFACE, saved, picker));
        help(ui, palette, "Commit hashes keep the built-in monospace.");
    });
}

fn terminal_page(
    ui: &mut Ui,
    palette: &Palette,
    saved: Option<&str>,
    picker: &mut Picker,
    actions: &mut Vec<Action>,
) {
    page_header(
        ui,
        palette,
        "Terminal Font",
        "Typeface for the terminal only. OpenMono Nerd is the default.",
    );
    section(ui, |ui| {
        if let Some(text) = stale_terminal(saved) {
            help(
                ui,
                palette,
                &format!("\"{text}\" is not bundled. The terminal is using OpenMono Nerd."),
            );
        }
        actions.extend(typeface(ui, palette, &TERMINAL, saved, picker));
        help(
            ui,
            palette,
            "Prompt icons are in OpenMono Nerd and Meslo LGS NF. The other faces do not include them.",
        );
    });
}

/// The saved string when it names nothing in `faces`.
///
/// The label is the sanitized id. A newline or a name that sanitizes to
/// nothing is not shown.
fn stale_font(saved: Option<&str>, faces: &[Face]) -> Option<String> {
    sanitize_font_name(saved?).filter(|name| fonts::face_by_id(faces, name).is_none())
}

/// Like [`stale_font`] for the terminal. `builtin` is a real choice.
fn stale_terminal(saved: Option<&str>) -> Option<String> {
    stale_font(saved, fonts::TERMINAL_FACES).filter(|name| !fonts::is_builtin_terminal(name))
}

/// A typeface the user chooses: its button on the page and the list it opens.
struct Typeface {
    title: &'static str,
    sample: &'static str,
    /// Listed before `faces`.
    builtin: Option<Choice>,
    faces: &'static [Face],
    default_id: &'static str,
    /// The id in use for a saved one.
    resolve: fn(Option<&str>) -> &'static str,
    store: fn(Option<String>) -> Action,
}

const INTERFACE: Typeface = Typeface {
    title: "Interface typeface",
    sample: "The quick brown fox jumps over the lazy dog.",
    builtin: None,
    faces: fonts::UI_FACES,
    default_id: fonts::DEFAULT_UI_ID,
    resolve: fonts::resolve_ui,
    store: Action::SetUiFont,
};

const TERMINAL: Typeface = Typeface {
    title: "Terminal typeface",
    sample: "main  21de8d4a3b7c  Rise from the sea",
    builtin: Some(Choice {
        id: fonts::BUILTIN_TERMINAL_ID,
        name: "Hack",
        note: "Monospace",
    }),
    faces: fonts::TERMINAL_FACES,
    default_id: fonts::DEFAULT_TERMINAL_ID,
    resolve: |saved| fonts::resolve_terminal(saved).unwrap_or(fonts::BUILTIN_TERMINAL_ID),
    store: Action::SetTerminalFont,
};

impl Typeface {
    fn choices(&self) -> impl Iterator<Item = Choice> {
        let faces = self.faces.iter().map(|face| Choice {
            id: face.id,
            name: face.name,
            note: face.note,
        });
        self.builtin.into_iter().chain(faces)
    }
}

#[derive(Clone, Copy)]
struct Choice {
    id: &'static str,
    name: &'static str,
    note: &'static str,
}

/// The list of typefaces over the page.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Picker {
    #[default]
    Closed,
    /// Open, with the face in use still to be scrolled into view.
    Opening,
    Open,
}

/// The face in use, as a button that opens the list of all of them.
fn typeface(
    ui: &mut Ui,
    palette: &Palette,
    kind: &Typeface,
    saved: Option<&str>,
    picker: &mut Picker,
) -> Option<Action> {
    let current = (kind.resolve)(saved);
    if let Some(choice) = kind.choices().find(|choice| choice.id == current) {
        let name = format!("{}: {}", kind.title, choice.name);
        let button = widgets::selectable_row(
            ui,
            palette,
            kind.title,
            &name,
            false,
            SPECIMEN_MARGIN,
            |ui| specimen(ui, palette, choice, kind.sample, Some("Change…")),
        );
        // It opens a list: it is not a row that can be the chosen one.
        ui.ctx().accesskit_node_builder(button.id, |node| {
            node.clear_toggled();
            node.set_has_popup(HasPopup::Dialog);
        });
        if !button.has_focus() {
            ui.painter().rect_stroke(
                button.rect,
                widgets::CORNER_RADIUS,
                Stroke::new(1.0, palette.border),
                StrokeKind::Inside,
            );
        }
        if button.clicked() {
            *picker = Picker::Opening;
        }
    }
    if *picker == Picker::Closed {
        return None;
    }
    let picked = typeface_modal(ui.ctx(), palette, kind, current, picker)?;
    let next = (picked != kind.default_id).then_some(picked);
    let stored = saved.and_then(sanitize_font_name);
    (stored.as_deref() != next).then(|| (kind.store)(next.map(str::to_owned)))
}

/// Every face of `kind`, each drawn in itself. Returns the id of the one
/// clicked, which closes the list.
fn typeface_modal(
    ctx: &egui::Context,
    palette: &Palette,
    kind: &Typeface,
    current: &str,
    picker: &mut Picker,
) -> Option<&'static str> {
    let mut picked = None;
    let mut closed = false;
    let response = widgets::modal(ctx, kind.title, palette, PICKER_SIZE, |ui| {
        ui.horizontal(|ui| {
            section_title(ui, palette, kind.title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                closed = icons::icon_button(ui, Icon::X, palette.text, "Close").clicked();
            });
        });
        help(ui, palette, "Every face here is bundled with the app.");
        ScrollArea::vertical()
            .id_salt("typefaces")
            .auto_shrink(false)
            .animated(false)
            .show(ui, |ui| {
                for choice in kind.choices() {
                    let selected = choice.id == current;
                    let row = widgets::selectable_row(
                        ui,
                        palette,
                        choice.id,
                        choice.name,
                        selected,
                        SPECIMEN_MARGIN,
                        |ui| specimen(ui, palette, choice, kind.sample, None),
                    );
                    // egui measures a new modal on a pass of its own, unseen.
                    if selected && *picker == Picker::Opening && !ui.is_sizing_pass() {
                        row.scroll_to_me(Some(Align::Center));
                        *picker = Picker::Open;
                    }
                    if row.clicked() {
                        picked = Some(choice.id);
                    }
                }
                widgets::reveal_focus(ui);
            });
    });
    if response.should_close() || closed || picked.is_some() {
        *picker = Picker::Closed;
    }
    picked
}

/// A face's name and a sample, both drawn in it. `hint` sits at the right end.
fn specimen(ui: &mut Ui, palette: &Palette, choice: Choice, sample: &str, hint: Option<&str>) {
    let line = |ui: &mut Ui, text: RichText| {
        ui.add(Label::new(text).selectable(false));
    };
    let title_font = fonts::preview_font(ui, choice.id, BODY_SIZE);
    let sample_font = fonts::preview_font(ui, choice.id, HELP_SIZE);
    ui.horizontal(|ui| {
        let title = RichText::new(choice.name).font(title_font);
        line(ui, title.color(palette.text));
        let note = RichText::new(choice.note).size(HELP_SIZE);
        line(ui, note.color(palette.text_muted));
        if let Some(hint) = hint {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = RichText::new(hint).size(HELP_SIZE);
                line(ui, hint.color(palette.accent));
            });
        }
    });
    let sample = RichText::new(sample).font(sample_font);
    line(ui, sample.color(palette.text_muted));
}

fn about_page(ui: &mut Ui, palette: &Palette, about: &AboutInfo) {
    ui.add_space(PAGE_TOP);
    centered_text(
        ui,
        RichText::new("Cthulhu Git")
            .size(TITLE_SIZE)
            .strong()
            .color(palette.text),
    );
    about_logo(ui);
    centered_text(
        ui,
        RichText::new(&about.description)
            .size(SUBTITLE_SIZE)
            .color(palette.text_muted),
    );
    card(ui, palette, |ui| {
        about_row(ui, palette, "Version", &about.version, false);
        about_row(ui, palette, "Version date", &about.version_date, false);
        about_row(ui, palette, "Commit", &about.commit, true);
        about_row(ui, palette, "License", &about.license, false);
        ui.vertical(|ui| {
            about_label(ui, palette, "Git");
            ui.horizontal(|ui| {
                icons::icon(ui, Icon::Git, palette.text);
                let version = RichText::new(&about.git_version)
                    .size(BODY_SIZE)
                    .color(palette.text);
                // A row does not wrap on its own, and this can be git's error.
                ui.add(egui::Label::new(version).wrap());
            });
        });
        ui.horizontal(|ui| {
            icons::icon(ui, Icon::GitHub, palette.text);
            link(ui, palette, &about.repository, &about.repository);
        });
        let releases = about.releases_url();
        ui.horizontal(|ui| {
            icons::icon(ui, Icon::GitHub, palette.text);
            link(ui, palette, &releases, &releases);
        });
        // `horizontal` keeps this row at the button's height. A bare right-to-left
        // layout would claim the rest of the page and stretch the card.
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let copy = text_button(ui, "Copy version info", true);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(ui.available_width());
                    help(ui, palette, "© 2026 Don Linux");
                });
                if copy.clicked() {
                    ui.ctx().copy_text(about.copy_text());
                }
            });
        });
    });
}

/// Side of the application icon under the About title. The source is 256 px.
const ABOUT_LOGO: f32 = 128.0;

fn about_logo(ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        icons::app_logo(ui, ABOUT_LOGO);
    });
}

/// The name over an About value, which goes right under it.
fn about_label(ui: &mut Ui, palette: &Palette, label: &str) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(
        RichText::new(label)
            .size(HELP_SIZE)
            .color(palette.text_muted),
    );
}

fn about_row(ui: &mut Ui, palette: &Palette, label: &str, value: &str, monospace: bool) {
    ui.vertical(|ui| {
        about_label(ui, palette, label);
        let mut text = RichText::new(value).size(BODY_SIZE).color(if monospace {
            palette.hash
        } else {
            palette.text
        });
        if monospace {
            text = text.monospace();
        }
        ui.label(text);
    });
}

/// A setting that is on or off. Returns the new value when it was clicked.
fn switch(ui: &mut Ui, palette: &Palette, label: &str, mut on: bool) -> Option<bool> {
    let label = RichText::new(label).size(BODY_SIZE).color(palette.text);
    ui.checkbox(&mut on, label).changed().then_some(on)
}

fn history_page(ui: &mut Ui, palette: &Palette, avatars_on: bool, actions: &mut Vec<Action>) {
    page_header(
        ui,
        palette,
        "Commit History",
        "Author pictures and the width of the history columns.",
    );
    section(ui, |ui| {
        if let Some(on) = switch(ui, palette, "Show author avatars", avatars_on) {
            actions.push(Action::SetAuthorAvatars(on));
        }
        help(
            ui,
            palette,
            "Pictures come from GitHub (no-reply addresses, and the GitHub API for repositories \
             hosted there) and from Gravatar, which receives a SHA-256 hash of the address, never \
             the address itself. They are kept for a week in the user cache folder. Off draws \
             initials and sends nothing.",
        );
    });
    section(ui, |ui| {
        section_title(ui, palette, "Columns");
        help(
            ui,
            palette,
            "Drag a divider in the history header to resize that column only. Double-click a \
             divider to restore that column. Widths follow the window and the open sidebars.",
        );
        if text_button(ui, "Reset all column widths", true).clicked() {
            actions.push(Action::SetHistoryColumns(HistoryColumns::default()));
        }
    });
}

fn shortcuts_page(
    ui: &mut Ui,
    palette: &Palette,
    saved: &BTreeMap<String, String>,
    changing: &mut Option<Changing>,
    actions: &mut Vec<Action>,
) {
    page_header(
        ui,
        palette,
        "Keyboard Shortcuts",
        "They work anywhere in the window.",
    );
    section(ui, |ui| {
        help(ui, palette, "Click one to change its keys.");
        for shortcut in &SHORTCUTS {
            if shortcut_row(ui, palette, shortcut, saved) {
                *changing = Some(Changing {
                    shortcut,
                    pressed: None,
                });
            }
        }
    });
    section(ui, |ui| {
        help(
            ui,
            palette,
            "They work in the terminal too: the shell does not get these keys.",
        );
        if text_button(ui, "Reset all shortcuts", !saved.is_empty()).clicked() {
            actions.push(Action::ResetShortcuts);
        }
    });
    actions.extend(shortcut_modal(ui.ctx(), palette, saved, changing));
}

/// What a shortcut does, and its keys on the button that changes them. Returns
/// whether it was clicked.
fn shortcut_row(
    ui: &mut Ui,
    palette: &Palette,
    shortcut: &Shortcut,
    saved: &BTreeMap<String, String>,
) -> bool {
    let keys = shortcuts::shown(shortcut.keys(saved));
    let button = ui
        .horizontal(|ui| {
            // The button is placed first so the name takes whatever width remains.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let button = Button::new(RichText::new(&keys).size(BODY_SIZE))
                    .min_size(SHORTCUT_BUTTON)
                    .wrap();
                let button = ui.scope(|ui| {
                    ui.set_max_width(SHORTCUT_BUTTON.x);
                    ui.add(button)
                });
                let button = button.inner.on_hover_cursor(CursorIcon::PointingHand);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(ui.available_width());
                    let name = RichText::new(shortcut.label).size(BODY_SIZE);
                    ui.add(Label::new(name.color(palette.text)).wrap());
                });
                button
            })
            .inner
        })
        .inner;
    ui.ctx().accesskit_node_builder(button.id, |node| {
        node.set_label(format!("{}: {keys}", shortcut.label));
        node.set_has_popup(HasPopup::Dialog);
    });
    button.clicked()
}

/// Asks for the new keys of a shortcut and shows the ones pressed, which
/// nothing uses until they are saved.
fn shortcut_modal(
    ctx: &egui::Context,
    palette: &Palette,
    saved: &BTreeMap<String, String>,
    changing: &mut Option<Changing>,
) -> Option<Action> {
    let Changing { shortcut, pressed } = changing.as_mut()?;
    // Before the dialog draws: its buttons would take the keys.
    let captured = shortcuts::capture(ctx);
    *pressed = captured.or(*pressed);
    let keys = pressed.filter(|keys| *keys != shortcuts::DISABLE);
    let refused = keys.and_then(|keys| shortcut.refusal(keys, saved));
    let ready = pressed.is_some() && refused.is_none();
    let (mut save, mut cancel) = (false, false);
    let response = widgets::modal(ctx, "shortcut", palette, SHORTCUT_SIZE, |ui| {
        section_title(ui, palette, shortcut.label);
        body(ui, palette, "Press the new keys.");
        let (area, drawing) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), KEYS_HEIGHT), Sense::hover());
        if pressed.is_some() {
            let shown = shortcuts::shown(keys);
            paint_keys(ui, palette, area, &shown);
            drawing.widget_info(|| WidgetInfo::labeled(Role::Label, true, &shown));
        } else {
            paint_keyboard(ui, palette, area);
        }
        match &refused {
            Some(why) => colored(ui, why, palette.warning),
            None if ready => help(ui, palette, "Press Enter to save, or other keys instead."),
            None => help(
                ui,
                palette,
                "Press Escape to cancel, or Backspace to disable the shortcut.",
            ),
        }
        ui.with_layout(Layout::bottom_up(Align::Max), |ui| {
            ui.horizontal(|ui| {
                let button = text_button(ui, "Save", ready);
                if captured.is_some() && ready {
                    button.request_focus();
                }
                save = button.clicked();
                cancel = text_button(ui, "Cancel", true).clicked();
            });
        });
    });
    let action = save.then(|| Action::SetShortcut(shortcut.id, shortcut.stored(keys)));
    if save || cancel || response.should_close() {
        *changing = None;
    }
    action
}

/// A keyboard with keys being pressed, while none has been.
fn paint_keyboard(ui: &Ui, palette: &Palette, area: Rect) {
    const KEY: Vec2 = Vec2::new(26.0, 14.0);
    const STEP: Vec2 = Vec2::new(32.0, 19.0);
    /// What each row is moved to the right of the one above.
    const SLANT: f32 = 10.0;
    const COLUMNS: [f32; 7] = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    const PRESSED: [f32; 3] = [1.0, 3.0, 6.0];
    const ARROW: f32 = 18.0;
    let size = Vec2::new(
        6.0 * STEP.x + 2.0 * SLANT + KEY.x,
        ARROW + 6.0 + 2.0 * STEP.y + KEY.y,
    );
    let origin = Align2::CENTER_CENTER.align_size_within_rect(size, area).min;
    let keys = origin + Vec2::new(0.0, ARROW + 6.0);
    for row in [0.0, 1.0, 2.0] {
        for column in COLUMNS {
            let pressed = row == 0.0 && PRESSED.contains(&column);
            let at = keys + Vec2::new(column * STEP.x + row * SLANT, row * STEP.y);
            let fill = if pressed {
                palette.accent
            } else {
                palette.text_muted
            };
            ui.painter()
                .rect_filled(Rect::from_min_size(at, KEY), 3.0, fill);
            if pressed {
                let above = at + Vec2::new(KEY.x / 2.0, -ARROW - 4.0);
                let stroke = Stroke::new(2.0, palette.accent);
                ui.painter().arrow(above, Vec2::new(0.0, ARROW), stroke);
            }
        }
    }
}

/// Each of the keys of `shown` on a cap of its own.
fn paint_keys(ui: &Ui, palette: &Palette, area: Rect, shown: &str) {
    const CAP_HEIGHT: f32 = 40.0;
    const CAP_PAD: f32 = 14.0;
    const GAP: f32 = 8.0;
    let caps: Vec<_> = shown
        .split(" + ")
        .map(|name| {
            let font = FontId::proportional(SECTION_SIZE);
            let text = ui
                .painter()
                .layout_no_wrap(name.to_owned(), font, palette.text);
            let width = (text.size().x + 2.0 * CAP_PAD).max(CAP_HEIGHT);
            (text, Vec2::new(width, CAP_HEIGHT))
        })
        .collect();
    let gaps = GAP * caps.len().saturating_sub(1) as f32;
    let width = caps.iter().map(|(_, size)| size.x).sum::<f32>() + gaps;
    let size = Vec2::new(width, CAP_HEIGHT);
    let mut at = Align2::CENTER_CENTER.align_size_within_rect(size, area).min;
    for (text, size) in caps {
        let cap = Rect::from_min_size(at, size);
        ui.painter().rect(
            cap,
            widgets::CORNER_RADIUS,
            palette.surface_active,
            Stroke::new(1.0, palette.border),
            StrokeKind::Inside,
        );
        let corner = Align2::CENTER_CENTER.align_size_within_rect(text.size(), cap);
        ui.painter().galley(corner.min, text, palette.text);
        at.x += size.x + GAP;
    }
}

/// Read-only uses the token has today, and what it could add later with the
/// extra read permission each one needs.
const POSSIBLE_LATER: [(&str, &str); 5] = [
    (
        "Pull requests on each branch label: number, title, state and reviews",
        "Pull requests: read",
    ),
    (
        "CI status for each commit, beside its hash",
        "Commit statuses: read, Checks: read",
    ),
    (
        "Titles of the issues and pull requests a message mentions, in the hover",
        "Issues: read, Pull requests: read",
    ),
    ("Releases and tags with their notes", "Contents: read"),
    (
        "Who approved or merged a pull request",
        "Pull requests: read",
    ),
];

/// The green account line. Hidden once GitHub has rejected the token, so
/// "Connected as" does not stay above the rejection.
fn account_line(
    login: Option<&str>,
    checked: Option<RateLimit>,
    api: &ApiStatus,
    now: u64,
) -> Option<String> {
    let login = login.filter(|_| !api.token_rejected)?;
    let left = requests_left(checked, api.rate, now).map_or_default(|(remaining, limit)| {
        format!(" · {remaining}/{limit} requests left this hour")
    });
    Some(format!("Connected as {login}{left}"))
}

/// What the newer of two answers says: the one of the check, or the one of
/// the last avatar lookup. GitHub counts down until the hour ends, so it is
/// the one whose hour ends later, or the lower count. Once that hour is over
/// every request is back.
fn requests_left(
    checked: Option<RateLimit>,
    lookup: Option<RateLimit>,
    now: u64,
) -> Option<(u32, u32)> {
    let (reset_at, Reverse(remaining), limit) = [checked, lookup]
        .into_iter()
        .flatten()
        .filter_map(|rate| Some((rate.reset_at, Reverse(rate.remaining?), rate.limit?)))
        .max()?;
    let over = reset_at.is_some_and(|reset_at| reset_at <= now);
    Some((if over { limit } else { remaining }, limit))
}

/// Whole minutes until the API is asked again, rounded up so the notice
/// never says 0 while the pause lasts. `None` once it is over.
fn pause_minutes(until: u64, now: u64) -> Option<u64> {
    (until > now).then(|| (until - now).div_ceil(60))
}

fn github_page(
    ui: &mut Ui,
    palette: &Palette,
    github: &mut GitHubAuth,
    api: &ApiStatus,
    settings_writable: bool,
) {
    page_header(
        ui,
        palette,
        "GitHub Auth",
        "Optional. Without a token, public repositories still show avatars.",
    );
    section(ui, |ui| {
        body(
            ui,
            palette,
            "A GitHub token lets Cthulhu Git read the authors and avatars of your private \
             repositories, and raises GitHub's limit from 60 to 5,000 requests an hour. It is only \
             used to read: Cthulhu Git never writes to GitHub with it.",
        );
    });
    section(ui, |ui| {
        section_title(ui, palette, "1. Create a read-only token");
        link(
            ui,
            palette,
            "Open GitHub's token form, already set to read-only",
            TOKEN_TEMPLATE_URL,
        );
        help(
            ui,
            palette,
            "The form asks for Contents: read-only and Metadata: read-only. For an organization's \
             private repositories, choose that organization as the Resource owner.",
        );
    });

    let busy = github.busy();
    section(ui, |ui| {
        section_title(ui, palette, "2. Paste it here");
        ui.horizontal(|ui| {
            // The button is placed first so the field takes whatever width remains.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let save = text_button(ui, "Save", !busy && !github.draft.trim().is_empty());
                let field = ui
                    .add_enabled(
                        !busy,
                        TextEdit::singleline(&mut github.draft)
                            .id(token_field_id())
                            .password(true)
                            .hint_text("github_pat_…")
                            .font(field_font())
                            .desired_width(ui.available_width()),
                    )
                    .accessible_name("GitHub token");
                let enter = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                if (save.clicked() || enter) && !github.draft.trim().is_empty() {
                    github.save_draft(ui.ctx(), settings_writable);
                }
            });
        });
        ui.horizontal(|ui| {
            if text_button(ui, "Import from GitHub CLI", !busy)
                .on_hover_text("Runs gh auth token and fills the field. Nothing is saved yet.")
                .clicked()
            {
                github.import_gh(ui.ctx());
            }
            if github.has_env_token()
                && text_button(ui, "Use GH_TOKEN", !busy)
                    .on_hover_text("Fills the field from GH_TOKEN or GITHUB_TOKEN.")
                    .clicked()
            {
                github.use_env();
            }
        });
    });

    section(ui, |ui| {
        section_title(ui, palette, "Status");
        let stored = match github.stored() {
            Stored::None => "No token. Public repositories only.",
            Stored::Unread => "A token is saved, but the keychain has not given it yet.",
            Stored::Keychain => "Token saved in the system keychain.",
            Stored::Session { .. } => "Token used for this session only; it is not saved.",
        };
        body(ui, palette, stored);
        let now = super::now_unix();
        if let Some(line) = account_line(github.user(), github.rate(), api, now) {
            colored(ui, &line, palette.diff_added);
        }
        if api.token_rejected {
            colored(
                ui,
                "GitHub rejected the token; requests continue without it.",
                palette.warning,
            );
        }
        if let Some(minutes) = api.paused_until.and_then(|until| pause_minutes(until, now)) {
            colored(
                ui,
                &format!(
                    "GitHub's rate limit was reached. The API is asked again in {minutes} min."
                ),
                palette.warning,
            );
        }
        match github.notice() {
            Some(Notice::Info(text)) => help(ui, palette, text),
            Some(Notice::Error(text)) => colored(ui, text, palette.error),
            None => {}
        }
        if busy {
            ui.spinner();
        }
        ui.horizontal(|ui| {
            // Without the token in hand, Verify asks the keychain again.
            let unread = !github.has_token() && github.stored() == Stored::Unread;
            let asks = if unread {
                "Asks the keychain for the token again."
            } else {
                "Asks GitHub who the token belongs to."
            };
            if text_button(ui, "Verify", !busy && (unread || github.has_token()))
                .on_hover_text(asks)
                .clicked()
            {
                github.verify(ui.ctx());
            }
            // Without the token in hand too: a delete that failed, or a
            // keychain that did not answer, leaves one to remove.
            let removable = github.stored() != Stored::None;
            if text_button(ui, "Remove token", !busy && removable).clicked() {
                github.remove(ui.ctx());
            }
        });
        help(
            ui,
            palette,
            "Stored in Keychain on macOS, Credential Manager on Windows, or the Secret Service \
             (GNOME Keyring, KWallet) on Linux. Never in settings.json. It is sent only to \
             api.github.com, never to avatar hosts.",
        );
    });

    section(ui, |ui| {
        section_title(ui, palette, "Possible later with this token");
        for (feature, permission) in POSSIBLE_LATER {
            ui.horizontal_wrapped(|ui| {
                // Aspekta, one of the interface fonts, has no bullet.
                ui.label(
                    RichText::new(format!("– {feature}"))
                        .size(BODY_SIZE)
                        .color(palette.text),
                );
                ui.label(
                    RichText::new(format!("({permission})"))
                        .size(HELP_SIZE)
                        .color(palette.text_muted),
                );
            });
        }
        help(
            ui,
            palette,
            "Writing to GitHub (pushing over HTTPS, opening pull requests) would need a different \
             token with write access, and is not part of this page.",
        );
    });
}

/// The prompt block, clipped out of a wide shell. The PTY is many rows tall
/// so a multi-line prompt is not scrolled away; the box grows to the block
/// that ends at the cursor. The shell measures the terminal font each frame,
/// so a new family shows up here without touching the repository session.
/// Pointer and keyboard are ignored.
fn shell_preview(ui: &mut Ui, palette: &Palette, preview: &mut Option<Terminal>, cwd: &Path) {
    let row = terminal_row_height(ui);
    let lines = terminal::preview_line_count(preview.as_ref()) as f32;
    let size = Vec2::new(ui.available_width(), row * lines + PREVIEW_PAD * 2.0);
    let drawn = ui.allocate_ui(size, |ui| {
        ui.set_min_size(size);
        let outer = ui.max_rect();
        ui.painter().rect_filled(outer, 0.0, palette.background);
        let content = outer.shrink2(Vec2::new(0.0, PREVIEW_PAD));
        ui.scope_builder(UiBuilder::new().max_rect(content), |ui| {
            ui.shrink_clip_rect(content);
            terminal::show(ui, preview, cwd, preview_view_id(), palette, false);
        });
        // Clicks land here, including the padding, and do nothing.
        let _ = ui.interact(outer, preview_hit_id(), Sense::CLICK | Sense::DRAG);
    });
    ui.painter().rect_stroke(
        drawn.response.rect,
        0.0,
        Stroke::new(1.0, palette.border),
        egui::StrokeKind::Inside,
    );
}

fn terminal_row_height(ui: &Ui) -> f32 {
    let font = fonts::terminal_font_id(ui);
    ui.ctx().fonts_mut(|fonts| fonts.row_height(&font).max(1.0))
}

fn preview_hit_id() -> Id {
    preview_view_id().with("hit")
}

fn preview_view_id() -> Id {
    Id::unique("settings-font-preview")
}

fn nav_button(ui: &mut Ui, label: &str, icon: Icon, selected: bool) -> egui::Response {
    let palette = theme::current(ui.ctx()).palette;
    widgets::selectable_row(
        ui,
        &palette,
        label,
        label,
        selected,
        Margin::symmetric(14, 12),
        |ui| {
            ui.horizontal(|ui| {
                let tint = if selected {
                    palette.accent
                } else {
                    palette.text
                };
                icons::icon(ui, icon, tint);
                ui.add(
                    egui::Label::new(
                        RichText::new(label)
                            .size(NAV_LABEL_SIZE)
                            .color(palette.text),
                    )
                    .selectable(false)
                    .truncate(),
                );
            });
        },
    )
}

fn page_id() -> Id {
    Id::unique("settings-page")
}

fn nav_frame(palette: &Palette) -> Frame {
    Frame::new()
        .fill(palette.surface)
        .inner_margin(Margin::symmetric(10, 12))
}

fn page_column(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    widgets::centered_column(ui, PAGE_WIDTH, |ui| {
        ui.spacing_mut().item_spacing.y = COLUMN_SPACING;
        add(ui);
        ui.add_space(PAGE_END);
    });
}

fn page_header(ui: &mut Ui, palette: &Palette, title: &str, subtitle: &str) {
    ui.add_space(PAGE_TOP);
    centered_text(
        ui,
        RichText::new(title)
            .size(TITLE_SIZE)
            .strong()
            .color(palette.text),
    );
    centered_text(
        ui,
        RichText::new(subtitle)
            .size(SUBTITLE_SIZE)
            .color(palette.text_muted),
    );
}

/// Centers each line in the column, including a subtitle that wraps.
fn centered_text(ui: &mut Ui, text: RichText) {
    ui.vertical_centered(|ui| {
        ui.add(Label::new(text).halign(Align::Center).selectable(false));
    });
}

fn section_title(ui: &mut Ui, palette: &Palette, title: &str) {
    ui.label(
        RichText::new(title)
            .size(SECTION_SIZE)
            .strong()
            .color(palette.text),
    );
}

fn body(ui: &mut Ui, palette: &Palette, text: &str) {
    colored(ui, text, palette.text);
}

fn help(ui: &mut Ui, palette: &Palette, text: &str) {
    ui.label(
        RichText::new(text)
            .size(HELP_SIZE)
            .color(palette.text_muted),
    );
}

fn colored(ui: &mut Ui, text: &str, color: Color32) {
    ui.label(RichText::new(text).size(BODY_SIZE).color(color));
}

fn link(ui: &mut Ui, palette: &Palette, label: &str, url: &str) {
    ui.hyperlink_to(
        RichText::new(label).size(BODY_SIZE).color(palette.accent),
        url,
    );
}

fn text_button(ui: &mut Ui, label: &str, enabled: bool) -> egui::Response {
    ui.add_enabled(
        enabled,
        Button::new(RichText::new(label).size(BODY_SIZE)).min_size(BUTTON_MIN),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

fn field_font() -> FontId {
    FontId::proportional(BODY_SIZE)
}

/// A block of the page with the gap of a card, and no fill or border.
fn section(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(BETWEEN_CARDS);
    ui.vertical(|ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = COLUMN_SPACING;
        add(ui);
    });
}

fn card(ui: &mut Ui, palette: &Palette, add: impl FnOnce(&mut Ui)) {
    ui.add_space(BETWEEN_CARDS);
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(widgets::CORNER_RADIUS)
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = COLUMN_SPACING;
            add(ui);
        });
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use egui_kittest::kittest::NodeT;

    use crate::ui::SyncKind;
    use crate::ui::test_support::{
        WINDOW_SIZE, assert_exact, button_covering, button_dump, describe_actions, drive_settings,
        hover_tooltip, top_bar_buttons,
    };

    use super::{
        ApiStatus, RateLimit, account_line, fonts, pause_minutes, stale_font, stale_terminal,
    };

    /// The line names the account while the token works, with the requests
    /// left by the newer answer: the check's or the last avatar lookup's.
    #[test]
    fn the_account_line_follows_the_token_and_the_newest_count() {
        const NOW: u64 = 1_800_000_000;
        let rate = |remaining, reset_at| {
            Some(RateLimit {
                limit: Some(5000),
                remaining: Some(remaining),
                reset_at: Some(reset_at),
            })
        };
        let (this_hour, last_hour) = (NOW + 900, NOW - 900);
        let left = |count: u32| format!("Connected as ada · {count}/5000 requests left this hour");
        // (case, login, the check's answer, the last lookup's, rejected, line)
        let cases = [
            ("no account", None, rate(4999, this_hour), None, false, None),
            (
                "rejected",
                Some("ada"),
                rate(4999, this_hour),
                None,
                true,
                None,
            ),
            (
                "no count",
                Some("ada"),
                None,
                None,
                false,
                Some("Connected as ada".to_owned()),
            ),
            (
                "only the check",
                Some("ada"),
                rate(4999, this_hour),
                None,
                false,
                Some(left(4999)),
            ),
            (
                "a lookup after it",
                Some("ada"),
                rate(4999, this_hour),
                rate(4210, this_hour),
                false,
                Some(left(4210)),
            ),
            (
                "a check after it",
                Some("ada"),
                rate(4100, this_hour),
                rate(4210, this_hour),
                false,
                Some(left(4100)),
            ),
            (
                "a lookup in the hour before",
                Some("ada"),
                rate(4999, this_hour),
                rate(12, last_hour),
                false,
                Some(left(4999)),
            ),
            (
                "the hour is over",
                Some("ada"),
                rate(12, last_hour),
                None,
                false,
                Some(left(5000)),
            ),
        ];
        for (case, login, checked, lookup, token_rejected, line) in cases {
            let api = ApiStatus {
                rate: lookup,
                token_rejected,
                paused_until: None,
            };
            assert_eq!(account_line(login, checked, &api, NOW), line, "{case:?}");
        }
    }

    #[test]
    fn the_rate_limit_notice_rounds_the_pause_up_and_ends_with_it() {
        const NOW: u64 = 1_800_000_000;
        for (case, until, minutes) in [
            ("90 s left", NOW + 90, Some(2)),
            ("5 min left", NOW + 300, Some(5)),
            ("ended a minute ago", NOW - 60, None),
            ("ends now", NOW, None),
        ] {
            assert_eq!(pause_minutes(until, NOW), minutes, "{case:?}");
        }
    }

    #[test]
    fn font_warning_does_not_interpolate_unsanitized_text() {
        let bidi = "\u{202E}JetBrains Mono";
        let warning = stale_font(Some(bidi), fonts::UI_FACES).expect("warning");
        assert_eq!(warning, "JetBrains Mono");
        assert!(!warning.contains('\u{202E}'));

        let huge = "x".repeat(100_000);
        let warning = stale_font(Some(&huge), fonts::UI_FACES).expect("warning");
        assert_eq!(warning, "x".repeat(128));
        assert!(!warning.contains(&huge));

        assert!(stale_font(Some("obel\nmono"), fonts::UI_FACES).is_none());
        assert!(stale_terminal(Some("fira\ncode")).is_none());
        let terminal = stale_terminal(Some("\u{202E}Fira Code")).expect("warning");
        assert_eq!(terminal, "Fira Code");
        assert!(!terminal.contains('\u{202E}'));
    }

    /// The box grows to the prompt: both rows of a two-line prompt show, with
    /// the same room above and below. On a touch screen a drag on the preview
    /// does not scroll the page, as a drag beside it does.
    #[cfg(unix)]
    #[test]
    fn the_shell_preview_fits_the_prompt_block_and_keeps_the_pointer() {
        use eframe::egui::{self, PointerButton::Primary};
        use egui_kittest::Harness;

        use super::{Terminal, shell_preview, terminal, theme};
        use crate::ui::test_support::press;

        struct Page {
            preview: Option<Terminal>,
            cwd: std::path::PathBuf,
            boxed: egui::Rect,
        }
        let dir = tempfile::TempDir::new().expect("temp dir");
        let page = Page {
            preview: None,
            cwd: dir.path().to_owned(),
            boxed: egui::Rect::NOTHING,
        };
        let mut harness = Harness::builder()
            .with_size(egui::Vec2::new(640.0, 400.0))
            .build_ui_state(
                |ui, page: &mut Page| {
                    theme::apply(ui.ctx(), theme::DEFAULT_THEME);
                    let palette = theme::current(ui.ctx()).palette;
                    // Output, the blank row Starship prints, then the prompt.
                    if page.preview.is_none() {
                        page.preview = Some(terminal::begin_test_shell(
                            ui,
                            &page.cwd,
                            "output\n\none\ntwo two two> ",
                        ));
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        page.boxed = ui
                            .scope(|ui| shell_preview(ui, &palette, &mut page.preview, &page.cwd))
                            .response
                            .rect;
                        // Taller than the window, so the page scrolls.
                        ui.add_space(2000.0);
                    });
                },
                page,
            );
        // A bound for a hung shell, not a speed check.
        for _ in 0..500 {
            if terminal::preview_line_count(harness.state().preview.as_ref()) == 2 {
                break;
            }
            harness.step();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // The box takes the line count of the frame before. Once it fits, the
        // preview stops asking for frames.
        harness.run_steps(2);
        harness.run();
        let check = |harness: &Harness<'_, Page>, case: &str| {
            let boxed = harness.state().boxed;
            let mut painted = String::new();
            let mut rows = egui::Rect::NOTHING;
            for clipped in &harness.output().shapes {
                let egui::Shape::Text(text) = &clipped.shape else {
                    continue;
                };
                let glyph = text.galley.rect.translate(text.pos.to_vec2());
                if text.galley.text().trim().is_empty() || !clipped.clip_rect.intersects(glyph) {
                    continue;
                }
                assert!(
                    clipped.clip_rect.contains_rect(glyph),
                    "{case}: {:?} at {glyph:?} is cut off by {:?} in the box {boxed:?}",
                    text.galley.text(),
                    clipped.clip_rect
                );
                painted.push_str(text.galley.text());
                rows = rows.union(glyph);
            }
            assert_eq!(
                painted, "onetwotwotwo>",
                "{case}: the prompt in the box {boxed:?}"
            );
            let above = rows.top() - boxed.top();
            let below = boxed.bottom() - rows.bottom();
            assert!(
                above > 0.0 && (above - below).abs() < 1.0,
                "{case}: room above {above}, below {below}: rows {rows:?} in the box {boxed:?}"
            );
        };
        check(&harness, "on one line");
        // Too narrow for the last line: it wraps, and the box grows to hold it.
        harness.set_size(egui::Vec2::new(90.0, 400.0));
        harness.run();
        check(&harness, "wrapped");
        let boxed = harness.state().boxed;

        // egui scrolls a page by dragging it only once it has seen a touch.
        for phase in [egui::TouchPhase::Start, egui::TouchPhase::End] {
            harness.event(egui::Event::Touch {
                device_id: egui::TouchDeviceId(1),
                id: egui::TouchId(1),
                phase,
                pos: boxed.center(),
                force: None,
            });
        }
        harness.step();
        // (case, where the drag starts, the page scrolls)
        let cases = [
            ("on the preview", boxed.center(), false),
            (
                "below it",
                boxed.center_bottom() + egui::vec2(0.0, 100.0),
                true,
            ),
        ];
        for (case, from, scrolls) in cases {
            let before = harness.state().boxed.top();
            harness.hover_at(from);
            harness.step();
            press(&mut harness, from, Primary, true);
            let mut to = from;
            for _ in 0..4 {
                to -= egui::vec2(0.0, 20.0);
                harness.hover_at(to);
                harness.step();
            }
            press(&mut harness, to, Primary, false);
            harness.step();
            let moved = before - harness.state().boxed.top();
            assert_eq!(moved > 0.0, scrolls, "{case:?}: the page moved {moved}");
        }
    }

    #[test]
    fn the_settings_folder_button_sits_right_of_home_and_browses() {
        let busy = Rc::new(RefCell::new(false));
        let syncing = Rc::new(RefCell::new(None));
        let (mut harness, actions) = drive_settings(&busy, &syncing);
        let row = top_bar_buttons(&harness);
        assert!(
            row.len() >= 3,
            "settings top row has {} buttons\n{}",
            row.len(),
            button_dump(&harness)
        );
        assert_eq!(hover_tooltip(&mut harness, row[0]), "Back");
        assert_eq!(
            hover_tooltip(&mut harness, row[1]),
            "Open another repository"
        );
        assert_eq!(hover_tooltip(&mut harness, row[2]), "Open a folder");
        let row = top_bar_buttons(&harness);
        assert!(
            row[1].right() <= row[2].left() + 1.0,
            "folder is not immediately right of home: {:?} then {:?}",
            row[1],
            row[2]
        );
        assert!(row[2].width() > 1.0, "folder width {:.2}", row[2].width());
        assert!(
            row[2].right() <= WINDOW_SIZE.x + 1.0,
            "folder right {:.2}",
            row[2].right()
        );
        button_covering(&harness, row[2]).click();
        harness.step();
        assert_exact(&actions.borrow(), &["Browse"]);

        *busy.borrow_mut() = true;
        harness.step();
        let row = top_bar_buttons(&harness);
        assert_eq!(
            hover_tooltip(&mut harness, row[2]),
            "A folder is already being opened."
        );
        {
            let row = top_bar_buttons(&harness);
            let folder = button_covering(&harness, row[2]);
            assert!(folder.accesskit_node().is_disabled());
            folder.click();
        }
        harness.step();
        assert!(
            actions.borrow().is_empty(),
            "busy settings folder click emitted {}",
            describe_actions(&actions.borrow())
        );
        let row = top_bar_buttons(&harness);
        assert!(
            button_covering(&harness, row[2])
                .accesskit_node()
                .is_disabled()
        );

        // A sync on the repository underneath keeps Home and the folder from
        // leaving it.
        *busy.borrow_mut() = false;
        *syncing.borrow_mut() = Some(SyncKind::Pull);
        harness.step();
        let row = top_bar_buttons(&harness);
        for index in [1, 2] {
            assert_eq!(
                hover_tooltip(&mut harness, row[index]),
                "Wait for the pull to finish.",
                "settings button {index}"
            );
            button_covering(&harness, row[index]).click();
            harness.step();
            assert!(
                actions.borrow().is_empty(),
                "settings button {index} left the repository during a pull: {}",
                describe_actions(&actions.borrow())
            );
        }
    }
}
