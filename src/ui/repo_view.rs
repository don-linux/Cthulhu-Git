//! Repository screen. A top bar with the branch and detail toggles and the
//! repository name, a sidebar of local branches (a right click on one opens
//! its menu), the commit history in the middle ([`super::history`]), the
//! chosen commit on the right (the latest, until a hash or message is clicked)
//! with the terminal beneath it, and a bottom bar with Home, a folder shortcut
//! and Settings, the current branch (a menu that checks out another local
//! branch), fetch, pull and, when something changed, commit, and the terminal
//! toggle at the right end. The full terminal takes the place of the history
//! and of the chosen commit.

use cthulhu_git::git::{
    self, Branch, CommitDetail, CommitFile, CommitStats, Deletion, Divergence, GraphBranch, Head,
    Person, Upstream,
};
use cthulhu_git::github::{GitHubRepo, RepoContext};
use cthulhu_git::settings::{HistoryColumns, Settings};
use eframe::egui::{
    self, Align, Button, Color32, CursorIcon, Frame, Label, Layout, Margin, Pos2, Rect, Response,
    RichText, ScrollArea, Sense, Stroke, Ui, Vec2, WidgetText, containers::menu::MenuButton,
};

use super::avatars::{self, AvatarService};
use super::changes;
use super::commit;
use super::history;
use super::home;
use super::hover::{self, CachedCommit, CommitPlace};
use super::icons::{self, Icon};
use super::shortcuts::Command;
use super::terminal::{self, Terminal};
use super::theme::{self, Palette};
use super::widgets;
use super::{Action, FOLDER_BUSY, ListedBranch, OpenedRepo, SyncKind};

const LANE_DOT: f32 = 8.0;
/// Each sidebar's default share of the window, so the history keeps a fair
/// part of a small window and a large one does not waste the sides.
const SIDEBAR_DEFAULT_SHARE: f32 = 0.22;
const SIDEBAR_MIN_WIDTH: f32 = 220.0;
const SIDEBAR_MAX_WIDTH: f32 = 560.0;
/// What the sidebars leave the history, margins included. About what one of
/// them leaves in the smallest window.
const HISTORY_MIN_WIDTH: f32 = 280.0;
const BRANCHES_SIDEBAR: &str = "repo-branches-sidebar";
const DETAIL_SIDEBAR: &str = "repo-detail-sidebar";
const DETAIL_AVATAR: f32 = 28.0;
/// Widest the counts of a commit's changes and the button under them get. In a
/// wide sidebar a count at the far edge would be hard to match to its name.
const CHANGES_MAX_WIDTH: f32 = 240.0;
const VIEW_CHANGES_HEIGHT: f32 = 34.0;

/// What the repository screen reads besides the repository itself.
pub struct ViewState<'a> {
    pub error: Option<&'a str>,
    pub branches_open: bool,
    pub detail_open: bool,
    pub terminal_open: bool,
    pub syncing: Option<SyncKind>,
    pub columns: HistoryColumns,
    /// This repository's history graph is still being read.
    pub history_loading: bool,
    /// A folder dialog or a repository open is already in progress.
    pub busy: bool,
}

pub fn show(
    ui: &mut Ui,
    repo: &mut OpenedRepo,
    state: &ViewState<'_>,
    avatars: &mut AvatarService,
) -> Vec<Action> {
    let palette = theme::current(ui.ctx()).palette;
    let mut actions = Vec::new();
    // The toggle buttons and dragging a sidebar edge past its minimum width
    // both flip these; the app saves the change, unless `Sidebars` keeps it.
    let branches_were_open = state.branches_open;
    let detail_was_open = state.detail_open;
    let terminal_was_open = state.terminal_open;
    let mut sidebars = Sidebars::new(ui, repo, state);
    let (mut branches_open, mut detail_open) = sidebars.shown();
    let mut terminal_open = state.terminal_open;
    let syncing = state.syncing;
    // Why the branch menus, fetch, pull and commit all wait.
    let blocked = match syncing {
        Some(SyncKind::Fetch) => Some("Fetching…"),
        Some(SyncKind::Pull) => Some("Pulling…"),
        Some(SyncKind::Checkout) => Some("Switching…"),
        Some(SyncKind::DeleteBranch) => Some("Deleting the branch…"),
        Some(SyncKind::Commit) => Some("Committing…"),
        Some(SyncKind::Restore) => Some("Putting back the staged files…"),
        // The folder being opened replaces this repository when it lands, and a
        // command started now would run on.
        None => state.busy.then_some(FOLDER_BUSY),
    };
    let sidebar_default =
        (ui.available_width() * SIDEBAR_DEFAULT_SHARE).clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
    // Replies from the shell have to land even while the strip is hidden.
    let mut left_terminal = terminal::service(ui.ctx(), &mut repo.terminal);

    // Top and bottom bars come first so they span the whole window width.
    egui::Panel::top("repo-top-bar")
        .frame(widgets::bar_frame(&palette))
        .show(ui, |ui| {
            top_bar(ui, repo, &palette, &mut branches_open, &mut detail_open);
        });

    egui::Panel::bottom("repo-bottom-bar")
        .frame(widgets::bar_frame(&palette))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                actions.extend(widgets::home_and_folder(ui, syncing, state.busy));
                if icons::icon_button(ui, Icon::Settings, palette.text, "Settings").clicked() {
                    actions.push(Action::OpenSettings);
                }
                ui.separator();
                let (branch_label, branch_color) = branch_text(&repo.info.head, &palette);
                let offer = sync_offer(&repo.info.head, &repo.branches);
                // The strip lives in the detail sidebar: hiding that hides it too.
                let terminal_shown = repo.full_terminal || (terminal_open && detail_open);
                let (terminal_tint, terminal_hover) = if terminal_shown {
                    (palette.accent, "Hide terminal")
                } else {
                    (palette.text_muted, "Show terminal")
                };
                // The name truncates before fetch and pull, so a long branch
                // cannot push those buttons off the bar. The terminal stays
                // at the right end, and the spare width sits between them.
                let terminal_toggle = ui
                    .with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let toggle =
                            icons::icon_button(ui, Icon::Terminal, terminal_tint, terminal_hover);
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let commit = commit_offer(&repo.work);
                            // Cancel takes the place of the button that
                            // started the command: the smallest window has
                            // no room for one more.
                            let fetching = syncing == Some(SyncKind::Fetch);
                            let pulling = syncing == Some(SyncKind::Pull);
                            let word = |runs, idle| if runs { "Cancel" } else { idle };
                            let buttons = [word(fetching, "Fetch"), word(pulling, "Pull")]
                                .into_iter()
                                .chain(commit.is_some().then_some("Commit"));
                            let gap = ui.spacing().item_spacing.x;
                            // One gap follows the name's own.
                            let reserve = buttons
                                .map(|name| icons::icon_text_button_width(ui, name) + gap)
                                .sum::<f32>()
                                - gap;
                            let max_name = (ui.available_width() - reserve).max(0.0);
                            ui.scope(|ui| {
                                ui.set_max_width(max_name);
                                if let Some(name) =
                                    branch_menu(ui, repo, branch_label, branch_color, blocked)
                                {
                                    actions.push(Action::Checkout(name));
                                }
                            });
                            if fetching {
                                actions.extend(cancel_button(ui, &palette, "Stop the fetch"));
                            } else if sync_labeled(
                                ui,
                                &palette,
                                Icon::CloudDownload,
                                "Fetch",
                                blocked.is_none() && offer.fetch_branch.is_some(),
                                blocked.unwrap_or(offer.fetch_hover),
                            ) && let Some(branch) = offer.fetch_branch.clone()
                            {
                                actions.push(Action::Fetch(branch));
                            }
                            if pulling {
                                actions.extend(cancel_button(ui, &palette, "Stop the pull"));
                            } else if sync_labeled(
                                ui,
                                &palette,
                                Icon::ArrowDownToLine,
                                "Pull",
                                blocked.is_none() && offer.pull,
                                blocked.unwrap_or(offer.pull_hover),
                            ) {
                                actions.push(Action::Pull);
                            }
                            if let Some((enabled, hover)) = &commit
                                && sync_labeled(
                                    ui,
                                    &palette,
                                    Icon::GitCommit,
                                    "Commit",
                                    blocked.is_none() && *enabled,
                                    blocked.unwrap_or(hover),
                                )
                            {
                                repo.work.open();
                            }
                        });
                        toggle
                    })
                    .inner;
                if terminal_toggle.clicked() {
                    terminal_open = !terminal_shown;
                    repo.full_terminal = false;
                    // Showing the strip opens the sidebar it lives in.
                    if terminal_open {
                        detail_open = true;
                    }
                }
            });
        });

    sidebars.follow(repo.full_terminal, &mut branches_open, &mut detail_open);
    let side = side_frame(&palette);
    let width = ui.available_width();
    let room = width - HISTORY_MIN_WIDTH;
    // Each of two sidebars is sure of half the room, and takes what the other
    // leaves of its own half.
    let beside = if detail_open && !repo.full_terminal {
        sidebar_width(ui, DETAIL_SIDEBAR, sidebar_default)
            .min((room - sidebar_width(ui, BRANCHES_SIDEBAR, sidebar_default)).max(room / 2.0))
    } else {
        0.0
    };
    show_sidebar(
        ui,
        BRANCHES_SIDEBAR,
        sidebar_default,
        room - beside,
        side,
        &mut branches_open,
        |ui| actions.extend(branches_panel(ui, repo, &palette, blocked)),
    );

    // Left out instead of collapsed: sliding away, it would resize the shell
    // on every frame.
    if !repo.full_terminal {
        show_sidebar(
            ui,
            DETAIL_SIDEBAR,
            sidebar_default,
            ui.available_width() - HISTORY_MIN_WIDTH,
            side,
            &mut detail_open,
            |ui| left_terminal |= detail_column(ui, repo, &palette, terminal_open, avatars),
        );
    }

    egui::CentralPanel::default()
        .frame(side_frame(&palette))
        .show(ui, |ui| {
            if let Some(error) = state.error {
                widgets::error_banner(ui, error);
                ui.add_space(12.0);
            }
            if repo.full_terminal {
                left_terminal |= terminal_panel(ui, repo, &palette);
                return;
            }
            let history = history::show(
                ui,
                repo,
                &palette,
                state.columns,
                avatars,
                state.history_loading,
            );
            if let Some(columns) = history.columns {
                actions.push(Action::SetHistoryColumns(columns));
            }
            // Choosing a commit opens the sidebar. A commit that is already
            // chosen does not, so closing the panel by hand stays closed.
            if history.reveal_detail && !detail_open {
                detail_open = true;
            }
        });

    sidebars.follow(repo.full_terminal, &mut branches_open, &mut detail_open);
    let (save_branches, save_detail) = sidebars.finish(ui.ctx());
    if save_branches != branches_were_open {
        actions.push(Action::ToggleBranchesSidebar);
    }
    if save_detail != detail_was_open && (!terminal_open || terminal_was_open) {
        actions.push(Action::ToggleDetailSidebar);
    }
    close_changes_for_other_commit(ui.ctx(), repo);
    if let Some(mut changes) = repo.changes.take() {
        let close = changes::show(
            ui.ctx(),
            &mut changes,
            &mut repo.diffs,
            &repo.info.root,
            &palette,
        );
        if !close {
            repo.changes = Some(changes);
        }
    }

    actions.extend(commit::show(ui.ctx(), repo, syncing, &palette));
    actions.extend(ask_to_delete(ui.ctx(), &mut repo.deletion, &palette));

    if terminal_open != terminal_was_open {
        actions.push(Action::ToggleTerminal);
    }
    // A button that hides the terminal is drawn before it, so a terminal that
    // had the keyboard is not drawn to see it go.
    if !repo.full_terminal && (!terminal_open || !detail_open) {
        left_terminal |= terminal::surrender_focus(ui.ctx(), &mut repo.terminal, repo.view_id);
    }
    // A command typed in the shell may have switched branch or committed.
    if left_terminal {
        actions.push(Action::Reload);
    }
    widgets::paint_notice(ui.ctx());
    actions
}

/// The sidebar on screen while both are open and the window has room for one.
/// Not saved: a wider window shows both again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Lone {
    /// The commit details come first: the terminal lives there.
    #[default]
    Detail,
    Branches,
    Neither,
}

impl Lone {
    fn id(view_id: egui::Id) -> egui::Id {
        view_id.with("lone-sidebar")
    }

    /// `None` in a window with room for both.
    fn load(ctx: &egui::Context, view_id: egui::Id) -> Option<Self> {
        ctx.data(|data| data.get_temp(Self::id(view_id)))
    }

    fn store(self, ctx: &egui::Context, view_id: egui::Id) {
        ctx.data_mut(|data| data.insert_temp(Self::id(view_id), self));
    }

    fn toggled(self, sidebar: Self) -> Self {
        if self == sidebar {
            Self::Neither
        } else {
            sidebar
        }
    }
}

/// Which sidebars are saved open and which are on screen, as (branches,
/// details). They differ only in a window with room for one.
struct Sidebars {
    view_id: egui::Id,
    saved: (bool, bool),
    lone: Option<Lone>,
    full_terminal: bool,
}

impl Sidebars {
    fn new(ui: &Ui, repo: &OpenedRepo, state: &ViewState<'_>) -> Self {
        let narrow = ui.available_width() < 2.0 * SIDEBAR_MIN_WIDTH + HISTORY_MIN_WIDTH;
        Self {
            view_id: repo.view_id,
            saved: (state.branches_open, state.detail_open),
            lone: narrow.then(|| Lone::load(ui.ctx(), repo.view_id).unwrap_or_default()),
            full_terminal: repo.full_terminal,
        }
    }

    fn shared(&self) -> Option<Lone> {
        self.lone.filter(|_| self.saved == (true, true))
    }

    /// The full terminal covers the details, so there they count as closed:
    /// whatever asks for them opens them.
    fn shown(&self) -> (bool, bool) {
        match self.shared() {
            Some(lone) => (
                lone == Lone::Branches,
                lone == Lone::Detail && !self.full_terminal,
            ),
            None => self.saved,
        }
    }

    /// Takes what the user did to the sidebars on screen. While both are saved
    /// open and one fits, that changes which one shows and saves nothing.
    fn follow(&mut self, full_terminal: bool, branches: &mut bool, detail: &mut bool) {
        let (had_branches, had_detail) = self.shown();
        self.full_terminal = full_terminal;
        if let Some(lone) = self.shared() {
            let next = if *detail && !had_detail {
                Lone::Detail
            } else if *branches != had_branches {
                lone.toggled(Lone::Branches)
            } else if had_detail && !*detail {
                Lone::Neither
            } else {
                lone
            };
            self.lone = Some(next);
        } else {
            if self.lone.is_some() {
                if *detail && !had_detail {
                    self.lone = Some(Lone::Detail);
                } else if *branches && !had_branches {
                    self.lone = Some(Lone::Branches);
                }
            }
            self.saved = (*branches, *detail);
        }
        (*branches, *detail) = self.shown();
    }

    /// The sidebars to save open.
    fn finish(self, ctx: &egui::Context) -> (bool, bool) {
        match self.lone {
            Some(lone) => lone.store(ctx, self.view_id),
            None => ctx.data_mut(|data| data.remove::<Lone>(Lone::id(self.view_id))),
        }
        self.saved
    }
}

/// Does what a shortcut of the sidebars asks in a window with room for one,
/// as their buttons do. `true` when nothing is left to save.
pub fn lone_shortcut(
    ctx: &egui::Context,
    repo: &mut OpenedRepo,
    command: Command,
    settings: &Settings,
) -> bool {
    let Some(lone) = Lone::load(ctx, repo.view_id) else {
        return false;
    };
    let shared = !settings.history_sidebar_hidden && !settings.detail_sidebar_hidden;
    let (next, done) = match command {
        Command::ToggleBranches if shared => (lone.toggled(Lone::Branches), true),
        Command::ToggleBranches if settings.history_sidebar_hidden => (Lone::Branches, false),
        Command::ToggleDetail if shared => {
            let next = if std::mem::take(&mut repo.full_terminal) {
                Lone::Detail
            } else {
                lone.toggled(Lone::Detail)
            };
            (next, true)
        }
        Command::ToggleDetail => (Lone::Detail, false),
        Command::ToggleTerminal => {
            let hidden = shared && lone != Lone::Detail && !repo.full_terminal;
            if hidden && !settings.terminal_hidden {
                repo.focus_terminal = true;
                (Lone::Detail, true)
            } else {
                (Lone::Detail, false)
            }
        }
        _ => return false,
    };
    next.store(ctx, repo.view_id);
    done
}

/// The key egui keeps a panel's width under.
fn sidebar_id(ui: &Ui, name: &str) -> egui::Id {
    ui.scope_id().with_salt(egui::IdSalt::new(name))
}

/// The width a sidebar was given, or its default.
fn sidebar_width(ui: &Ui, name: &str, default: f32) -> f32 {
    egui::PanelState::load(ui.ctx(), sidebar_id(ui, name))
        .map_or(default, |saved| saved.size().x)
        .clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
}

/// A sidebar no wider than `room`. egui saves the width it draws, so one held
/// narrower than it was given gets its own back for a wider window.
fn show_sidebar(
    ui: &mut Ui,
    name: &str,
    default: f32,
    room: f32,
    frame: Frame,
    open: &mut bool,
    add: impl FnOnce(&mut Ui),
) {
    let id = sidebar_id(ui, name);
    let saved = egui::PanelState::load(ui.ctx(), id);
    let widest = room.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
    let panel = if name == BRANCHES_SIDEBAR {
        egui::Panel::left(name)
    } else {
        egui::Panel::right(name)
    };
    panel
        .resizable(true)
        .default_size(default)
        .size_range(SIDEBAR_MIN_WIDTH..=widest)
        .frame(frame)
        .show_collapsible(ui, open, add);
    if let Some(saved) = saved
        && saved.size().x > widest
        && egui::PanelState::load(ui.ctx(), id).is_some_and(|now| now.size().x > widest - 1.0)
    {
        ui.data_mut(|data| data.insert_persisted(id, saved));
    }
}

/// Whether the Commit button can be clicked, and its hover text. `None` when
/// nothing changed: there is no button.
fn commit_offer(work: &commit::WorkTree) -> Option<(bool, String)> {
    work.offer().map(|offer| match offer {
        Ok(1) => (true, "1 changed file".to_owned()),
        Ok(files) => (true, format!("{files} changed files")),
        Err(failure) => (false, failure.to_owned()),
    })
}

/// True on the frame the terminal beneath the detail loses the keyboard.
fn detail_column(
    ui: &mut Ui,
    repo: &mut OpenedRepo,
    palette: &Palette,
    terminal_open: bool,
    avatars: &mut AvatarService,
) -> bool {
    if !terminal_open {
        detail_panel(ui, repo, palette, avatars);
        return false;
    }

    let available = ui.available_height();
    let (detail_h, splitter_h, terminal_h) = terminal::split_height(ui, repo.view_id, available);
    ui.allocate_ui(Vec2::new(ui.available_width(), detail_h), |ui| {
        ui.set_min_height(detail_h);
        detail_panel(ui, repo, palette, avatars);
    });
    // Out of the Tab order: it only follows the pointer.
    let splitter = ui.allocate_response(Vec2::new(ui.available_width(), splitter_h), Sense::DRAG);
    splitter.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Splitter, true, "Resize the terminal")
    });
    if splitter.hovered() || splitter.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    let y = splitter.rect.center().y;
    ui.painter()
        .hline(splitter.rect.x_range(), y, Stroke::new(1.0, palette.border));
    if splitter.dragged() {
        terminal::drag_split(ui, repo.view_id, available, splitter.drag_delta().y);
    }
    ui.allocate_ui(Vec2::new(ui.available_width(), terminal_h), |ui| {
        ui.set_min_height(terminal_h);
        terminal_panel(ui, repo, palette)
    })
    .inner
}

/// The repository's shell in the space left, the same one in the strip and in
/// full. True on the frame it loses the keyboard.
fn terminal_panel(ui: &mut Ui, repo: &mut OpenedRepo, palette: &Palette) -> bool {
    let left = terminal::show(
        ui,
        &mut repo.terminal,
        &repo.info.root,
        repo.view_id,
        palette,
        true,
    );
    // A shell that is still starting has nothing to hold the focus.
    if repo.focus_terminal && matches!(repo.terminal, Some(Terminal::Live(_))) {
        repo.focus_terminal = false;
        ui.memory_mut(|memory| memory.request_focus(terminal::focus_id(repo.view_id)));
    }
    left
}

fn side_frame(palette: &Palette) -> Frame {
    Frame::new()
        .fill(palette.background)
        .inner_margin(Margin::same(12))
}

/// The branch toggle on the left, the detail toggle on the right, and the name
/// centered on the window. The name is truncated before it would reach either
/// toggle.
fn top_bar(
    ui: &mut Ui,
    repo: &mut OpenedRepo,
    palette: &Palette,
    branches_open: &mut bool,
    detail_open: &mut bool,
) {
    ui.horizontal(|ui| {
        let (branches_tint, branches_hover) = if *branches_open {
            (palette.accent, "Hide branches")
        } else {
            (palette.text_muted, "Show branches")
        };
        let branches_toggle =
            icons::icon_button(ui, Icon::PanelLeft, branches_tint, branches_hover);
        if branches_toggle.clicked() {
            *branches_open = !*branches_open;
        }

        let detail_shown = *detail_open && !repo.full_terminal;
        let (detail_tint, detail_hover) = if detail_shown {
            (palette.accent, "Hide commit details")
        } else {
            (palette.text_muted, "Show commit details")
        };
        let detail_toggle = ui
            .with_layout(Layout::right_to_left(Align::Center), |ui| {
                icons::icon_button(ui, Icon::PanelRight, detail_tint, detail_hover)
            })
            .inner;
        if detail_toggle.clicked() {
            *detail_open = !detail_shown;
            repo.full_terminal = false;
        }

        let row = ui.max_rect();
        let spacing = ui.spacing().item_spacing.x;
        let left_reserved = branches_toggle.rect.right() - row.left() + spacing;
        let right_reserved = row.right() - detail_toggle.rect.left() + spacing;
        let reserved = left_reserved.max(right_reserved);
        let name_rect = Rect::from_center_size(
            Pos2::new(row.center().x, branches_toggle.rect.center().y),
            Vec2::new(
                (row.width() - 2.0 * reserved).max(0.0),
                branches_toggle.rect.height(),
            ),
        );
        ui.put(
            name_rect,
            Label::new(
                RichText::new(&repo.info.name)
                    .size(15.0)
                    .strong()
                    .color(palette.text),
            )
            .truncate(),
        )
        .on_hover_text(repo.info.root.display().to_string());
    });
}

/// `blocked` says why no branch can be switched to or deleted now.
fn branches_panel(
    ui: &mut Ui,
    repo: &mut OpenedRepo,
    palette: &Palette,
    blocked: Option<&str>,
) -> Option<Action> {
    ui.horizontal(|ui| {
        // A single branch has its own box.
        if repo.branches.len() > 1 {
            every_branch_box(ui, &mut repo.branches);
        }
        ui.add(
            Label::new(
                RichText::new(format!("Branches ({})", repo.branches.len()))
                    .strong()
                    .color(palette.text),
            )
            .truncate(),
        );
    });
    ui.add_space(6.0);

    if repo.branches.is_empty() {
        ui.label(RichText::new("No branches.").color(palette.text_muted));
        return None;
    }

    let mut action = None;
    let tips = super::selected_tips(&repo.branches, repo.detached_oid.as_deref());
    ScrollArea::vertical()
        .id_salt(repo.view_id.with("branches"))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for listed in &mut repo.branches {
                let lane = tips
                    .iter()
                    .find(|tip| tip.name == listed.branch.name)
                    .map(|tip| tip.color);
                let count = match &listed.branch.oid {
                    None => Some(0),
                    Some(oid) => repo.counts.get(oid).copied().flatten(),
                };
                let row = branch_row(ui, listed, lane, count, palette);
                row.container_context_menu(|ui| {
                    if let Some(chosen) = branch_actions(ui, &listed.branch, palette, blocked) {
                        // As in `pick_branch`: a key does not close the menu.
                        ui.close();
                        action = Some(chosen);
                    }
                });
            }
            widgets::reveal_focus(ui);
        });
    action
}

/// The menu of a branch in the sidebar.
fn branch_actions(
    ui: &mut Ui,
    branch: &Branch,
    palette: &Palette,
    blocked: Option<&str>,
) -> Option<Action> {
    let item = |ui: &mut Ui, label: RichText, blocked: Option<&str>| {
        ui.add_enabled(blocked.is_none(), Button::new(label))
            .on_disabled_hover_text(blocked.unwrap_or_default())
            .clicked()
    };
    let current = |why| blocked.or(branch.current.then_some(why));
    let mut action = None;
    if item(
        ui,
        RichText::new("Switch to this branch"),
        current("This is the current branch."),
    ) {
        action = Some(Action::Checkout(branch.name.clone()));
    }
    if item(ui, RichText::new("Copy name"), None) {
        widgets::copy_branch_name(ui.ctx(), &branch.name);
        ui.close();
    }
    if item(
        ui,
        RichText::new("Delete branch…").color(palette.error),
        current("The current branch cannot be deleted. Switch to another one first."),
    ) {
        action = Some(Action::DeleteBranch {
            name: branch.name.clone(),
            agreed: None,
        });
    }
    action
}

/// Room for the question on three lines, in the widest bundled face.
const ASK_SIZE: Vec2 = Vec2::new(440.0, 120.0);

/// Asks before a branch is deleted. `Some` once the user agrees.
fn ask_to_delete(
    ctx: &egui::Context,
    asked: &mut Option<Deletion>,
    palette: &Palette,
) -> Option<Action> {
    let deletion = asked.as_ref()?;
    let (loss, answer) = loss(deletion.lost);
    let (mut agreed, mut cancelled) = (false, false);
    let response = widgets::modal(ctx, "delete-branch", palette, ASK_SIZE, |ui| {
        let title = RichText::new(format!("Delete {}?", deletion.name));
        ui.add(Label::new(title.strong().size(18.0).color(palette.text)).truncate());
        ui.label(RichText::new(loss).color(palette.text));
        ui.with_layout(Layout::bottom_up(Align::Max), |ui| {
            ui.horizontal(|ui| {
                cancelled = ui.button("Cancel").clicked();
                let delete = RichText::new(answer).color(palette.error);
                agreed = ui.button(delete).clicked();
            });
        });
    });
    let action = agreed.then(|| Action::DeleteBranch {
        name: deletion.name.clone(),
        agreed: Some(deletion.clone()),
    });
    if agreed || cancelled || response.should_close() {
        *asked = None;
    }
    action
}

/// What a deletion costs, and the words that agree to it.
fn loss(commits: u64) -> (String, &'static str) {
    let (has, them) = match commits {
        0 => {
            let safe = "All of its commits are also somewhere else: none is lost.";
            return (safe.to_owned(), "Delete");
        }
        1 => ("1 commit is".to_owned(), "it"),
        _ => (format!("{commits} commits are"), "them"),
    };
    let lost = format!(
        "{has} on no other branch, here or on a remote, and on no tag. Deleting the branch loses {them}."
    );
    (lost, "Delete anyway")
}

/// Checks every branch, or unchecks all but the main one, so the graph still
/// has a history to show. With no main branch, the current one stays.
fn every_branch_box(ui: &mut Ui, branches: &mut [ListedBranch]) {
    let main = git::main_branch(branches.iter().map(|listed| listed.branch.name.as_str()));
    let kept = branches
        .iter()
        .position(|listed| main.map_or(listed.branch.current, |main| listed.branch.name == main));
    let mut others = branches
        .iter()
        .enumerate()
        .filter(|(index, _)| Some(*index) != kept);
    let checked = if branches.iter().all(|listed| listed.checked) {
        Some(true)
    } else if others.any(|(_, listed)| listed.checked) {
        None
    } else {
        Some(false)
    };
    let check = checked != Some(true);
    let hint = match kept {
        _ if check => "Check every branch".to_owned(),
        Some(kept) => format!("Uncheck every branch but {}", branches[kept].branch.name),
        None => "Uncheck every branch".to_owned(),
    };
    if widgets::mixed_checkbox(ui, checked, true, "Every branch")
        .on_hover_text(hint)
        .clicked()
    {
        for (index, listed) in branches.iter_mut().enumerate() {
            listed.checked = check || Some(index) == kept;
        }
    }
}

/// `count` is `None` for a branch whose commits have not been counted.
/// Returns the whole row, as wide as the sidebar.
fn branch_row(
    ui: &mut Ui,
    listed: &mut ListedBranch,
    lane: Option<usize>,
    count: Option<u64>,
    palette: &Palette,
) -> Response {
    let width = ui.available_width();
    ui.push_id(&listed.branch.name, |ui| {
        ui.set_width(width);
        let name_left = ui.horizontal(|ui| {
            let checkbox = ui.add(egui::Checkbox::without_text(&mut listed.checked));
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(LANE_DOT), Sense::hover());
            if let Some(color) = lane {
                ui.painter().circle_filled(
                    dot.center(),
                    LANE_DOT / 2.0,
                    palette.graph_color(color),
                );
            }
            let mut name = RichText::new(&listed.branch.name).color(palette.text);
            if listed.branch.current {
                name = name.strong();
            }
            // Out of the Tab order: the checkbox does the same.
            let response = ui
                .add(
                    Label::new(name)
                        .truncate()
                        .selectable(false)
                        .sense(Sense::CLICK),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            let _ = checkbox.labelled_by(response.id);
            if response.clicked() {
                listed.checked = !listed.checked;
            }
            response.rect.left()
        });

        // The counts start under the name. The checkbox's width comes from
        // egui's style, so measure where the name landed.
        ui.horizontal(|ui| {
            ui.add_space((name_left.inner - ui.cursor().left()).max(0.0));
            ui.add(
                Label::new(
                    RichText::new(branch_metrics(count, &listed.branch.upstream))
                        .small()
                        .color(palette.text_muted),
                )
                .truncate(),
            );
        });
        // Part of the row, so a right click there finds the branch too. egui
        // puts its own spacing after it.
        ui.add_space(8.0 - ui.spacing().item_spacing.y);
    })
    .response
}

fn branch_metrics(count: Option<u64>, upstream: &Upstream) -> String {
    let commits = match count {
        None => String::new(),
        Some(1) => "1 commit · ".to_owned(),
        Some(count) => format!("{count} commits · "),
    };
    match upstream {
        Upstream::None => format!("{commits}no upstream"),
        Upstream::Gone { name, .. } if name.is_empty() => format!("{commits}upstream gone"),
        Upstream::Gone { name, .. } => format!("{commits}{name} · upstream gone"),
        Upstream::Tracking {
            name,
            ahead,
            behind,
            ..
        } => {
            let relation = home::upstream_line(Divergence {
                ahead: *ahead,
                behind: *behind,
            });
            if name.is_empty() {
                format!("{commits}{relation}")
            } else {
                format!("{commits}{name} · {relation}")
            }
        }
    }
}

fn detail_panel(
    ui: &mut Ui,
    repo: &mut OpenedRepo,
    palette: &Palette,
    avatars: &mut AvatarService,
) {
    let selected = history::selected_commit(ui.ctx(), repo.view_id);
    let title = if selected.is_some() {
        "Selected commit"
    } else {
        "Latest commit"
    };
    ui.add(Label::new(RichText::new(title).strong().color(palette.text)).truncate());
    ui.add_space(6.0);

    let Some(oid) = shown_oid(selected.as_deref(), repo.latest.as_ref()) else {
        ui.label(RichText::new("No commits yet.").color(palette.text_muted));
        return;
    };
    repo.hover.request(oid);
    let place = repo.pushed.place(oid, &repo.github);

    // Each commit scrolls on its own, so another one starts at its top.
    let open_changes = ScrollArea::vertical()
        .id_salt(repo.view_id.with(("detail", oid)))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let open = commit_body(repo, selected.as_deref()).is_some_and(|body| {
                let github = repo.github.first().map(|remote| &remote.repo);
                paint_commit(ui, github, place.as_ref(), palette, avatars, &body)
            });
            widgets::reveal_focus(ui);
            open
        })
        .inner;
    if open_changes
        && let Some(CachedCommit::Ready(hover)) = repo.hover.cached(oid)
        && !hover.files.is_empty()
    {
        repo.changes = Some(changes::Changes::new(oid.to_owned(), hover.files.clone()));
    }
}

/// The commit the sidebar shows: the one chosen from its hash or message, or
/// else the latest one.
fn shown_oid<'a>(selected: Option<&'a str>, latest: Option<&'a CommitDetail>) -> Option<&'a str> {
    selected.or(latest.map(|commit| commit.oid.as_str()))
}

/// Drops the diff modal when the sidebar moves to a different commit.
fn close_changes_for_other_commit(ctx: &egui::Context, repo: &mut OpenedRepo) {
    let selected = history::selected_commit(ctx, repo.view_id);
    let shown = shown_oid(selected.as_deref(), repo.latest.as_ref());
    if repo
        .changes
        .as_ref()
        .is_some_and(|changes| Some(changes.oid.as_str()) != shown)
    {
        repo.changes = None;
    }
}

/// What the sidebar shows of the commit [`shown_oid`] names.
///
/// The latest commit's date and message are already known; the hover read
/// adds the relative time, the tags, the short stat and the files for View
/// changes, or says why it failed. A chosen commit paints from its row
/// immediately, and its date stays on "Loading…" until `git show` returns.
fn commit_body<'a>(repo: &'a OpenedRepo, selected: Option<&'a str>) -> Option<CommitBody<'a>> {
    let oid = shown_oid(selected, repo.latest.as_ref())?;
    let latest = repo.latest.as_ref().filter(|_| selected.is_none());
    let row = repo.graph.rows.iter().find(|row| row.oid == oid);
    let (ready, failed) = match repo.hover.cached(oid) {
        Some(CachedCommit::Ready(hover)) => (Some(hover), None),
        Some(CachedCommit::Failed(message)) => (None, Some(message)),
        None => (None, None),
    };
    let (author, co_authors, message, date, notice) = if let Some(commit) = latest {
        let date = DetailDate::Known {
            absolute: &commit.authored_at,
            unix: ready.map(|hover| hover.authored_unix),
        };
        (
            Some(&commit.author),
            commit.co_authors.as_slice(),
            Some(commit.message.as_str()),
            date,
            failed,
        )
    } else {
        let date = if let Some(hover) = ready {
            DetailDate::Known {
                absolute: &hover.authored_at,
                unix: Some(hover.authored_unix),
            }
        } else if let Some(message) = failed {
            DetailDate::Failed(message)
        } else {
            DetailDate::Pending
        };
        let author = ready
            .map(|hover| &hover.author)
            .or_else(|| row.map(|row| &row.author));
        let co_authors = ready
            .map(|hover| hover.co_authors.as_slice())
            .or_else(|| row.map(|row| row.co_authors.as_slice()))
            .unwrap_or(&[]);
        let message = ready
            .map(|hover| hover.message.as_str())
            .or_else(|| row.map(|row| row.summary.as_str()));
        (author, co_authors, message, date, None)
    };
    Some(CommitBody {
        oid,
        author,
        co_authors,
        message,
        date,
        notice,
        branches: row.map_or(&[][..], |row| row.branches.as_slice()),
        tags: ready.map_or(&[][..], |hover| hover.tags.as_slice()),
        files: ready.map_or(&[][..], |hover| hover.files.as_slice()),
        stats: ready.and_then(|hover| hover.stats),
    })
}

struct CommitBody<'a> {
    oid: &'a str,
    author: Option<&'a Person>,
    co_authors: &'a [Person],
    message: Option<&'a str>,
    date: DetailDate<'a>,
    /// Hover failed after the date was already known, so the date stays.
    notice: Option<&'a str>,
    branches: &'a [GraphBranch],
    tags: &'a [String],
    files: &'a [CommitFile],
    stats: Option<CommitStats>,
}

enum DetailDate<'a> {
    Known {
        absolute: &'a str,
        unix: Option<i64>,
    },
    Pending,
    Failed(&'a str),
}

/// `true` when View changes was clicked. `place` is `None` while it is not
/// known whether the commit was pushed.
fn paint_commit(
    ui: &mut Ui,
    github: Option<&GitHubRepo>,
    place: Option<&CommitPlace>,
    palette: &Palette,
    avatars: &mut AvatarService,
    body: &CommitBody<'_>,
) -> bool {
    let context = github.map(|github| RepoContext {
        repo: github.clone(),
        head: body.oid.to_owned(),
    });
    hash_block(ui, palette, body.oid, place);
    if let Some(author) = body.author {
        ui.label(RichText::new("Author").small().color(palette.text_muted));
        ui.add_space(2.0);
        person_line(
            ui,
            palette,
            avatars,
            author,
            context.as_ref(),
            Some(body.oid),
        );
        ui.add_space(10.0);
        if !body.co_authors.is_empty() {
            ui.label(
                RichText::new("Co-authors")
                    .small()
                    .color(palette.text_muted),
            );
            ui.add_space(2.0);
            for person in body.co_authors {
                person_line(ui, palette, avatars, person, context.as_ref(), None);
            }
            ui.add_space(10.0);
        }
    }
    ui.label(RichText::new("Date").small().color(palette.text_muted));
    ui.add_space(2.0);
    match body.date {
        DetailDate::Known { absolute, unix } => {
            let text = hover::date_text(unix, absolute);
            hover::date_line(ui, RichText::new(text).color(palette.text), palette);
        }
        DetailDate::Pending => {
            let loading = RichText::new("Loading…").color(palette.text_muted);
            hover::date_line(ui, loading, palette);
        }
        DetailDate::Failed(message) => {
            sidebar_text(ui, RichText::new(message).color(palette.error));
        }
    }
    if let Some(notice) = body.notice {
        ui.add_space(2.0);
        sidebar_text(ui, RichText::new(notice).color(palette.error));
    }
    ui.add_space(10.0);
    ui.label(RichText::new("Message").small().color(palette.text_muted));
    ui.add_space(2.0);
    match body.message {
        Some("") => {
            ui.label(RichText::new("No message.").color(palette.text_muted));
        }
        Some(message) => hover::message_with_links(ui, message, github, palette),
        None => {
            ui.label(RichText::new("Loading…").color(palette.text_muted));
        }
    }
    if !body.branches.is_empty() {
        ui.add_space(10.0);
        hover::branch_chips(ui, body.branches, palette);
    }
    if !body.tags.is_empty() {
        ui.add_space(10.0);
        hover::tag_chips(ui, body.tags, palette);
    }
    let Some(stats) = body.stats else {
        return false;
    };
    ui.add_space(10.0);
    widgets::centered_column(ui, CHANGES_MAX_WIDTH, |ui| {
        ui.vertical_centered(|ui| {
            change_counts(ui, stats, palette);
            if body.files.is_empty() {
                return false;
            }
            ui.add_space(16.0);
            view_changes_button(ui, palette).clicked()
        })
        .inner
    })
}

/// How much the commit changed, with a row for each count.
fn change_counts(ui: &mut Ui, stats: CommitStats, palette: &Palette) {
    ui.label(RichText::new("Changes").small().color(palette.text_muted));
    ui.add_space(2.0);
    for (name, count, sign, color) in [
        ("Files changed", stats.files, "", palette.text),
        ("Insertions", stats.insertions, "+", palette.diff_added),
        ("Deletions", stats.deletions, "-", palette.diff_removed),
    ] {
        let count = if count == 0 {
            RichText::new("0").color(palette.text_muted)
        } else {
            RichText::new(format!("{sign}{count}")).color(color)
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).color(palette.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(count));
        });
    }
}

/// As wide as the counts above it.
fn view_changes_button(ui: &mut Ui, palette: &Palette) -> Response {
    let size = Vec2::new(ui.available_width(), VIEW_CHANGES_HEIGHT);
    let icon = icons::tinted(ui, Icon::FileText, palette.accent);
    let label = RichText::new("View changes").color(palette.text);
    let button = Button::image_and_text(icon, label)
        .corner_radius(widgets::CORNER_RADIUS)
        .min_size(size);
    ui.add(button).on_hover_cursor(CursorIcon::PointingHand)
}

fn hash_block(ui: &mut Ui, palette: &Palette, oid: &str, place: Option<&CommitPlace>) {
    ui.label(RichText::new("Hash").small().color(palette.text_muted));
    ui.add_space(2.0);
    let hash = place_sidebar_text(ui, RichText::new(oid).monospace().color(palette.hash), true)
        .on_hover_text("Copy the full commit hash")
        .on_hover_cursor(CursorIcon::PointingHand);
    if hash.clicked() {
        widgets::copy_commit_hash(ui.ctx(), oid);
    }
    if let Some(place) = place {
        ui.add_space(4.0);
        match place {
            CommitPlace::GitHub(url) => open_on_github(ui, palette, url),
            CommitPlace::Local => in_local_git(ui, palette),
        }
    }
    ui.add_space(10.0);
}

/// Git mark where a pushed commit has the GitHub one, with nothing to open.
fn in_local_git(ui: &mut Ui, palette: &Palette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ui.spacing().icon_spacing;
        let mark = icons::icon(ui, Icon::Git, palette.text_muted);
        let text = RichText::new("In local Git").color(palette.text_muted);
        // Selectable text would take the pointer for itself, like a link.
        let label = ui.add(Label::new(text).selectable(false));
        (mark | label).on_hover_text("On no GitHub branch as of the last fetch or push");
    });
}

/// GitHub mark beside the commit link. The mark opens the same page, and stays
/// out of the Tab order.
fn open_on_github(ui: &mut Ui, palette: &Palette, url: &str) {
    ui.horizontal(|ui| {
        let gap = ui.spacing().icon_spacing;
        ui.spacing_mut().item_spacing.x = gap;
        let mark = ui
            .add(icons::tinted(ui, Icon::GitHub, palette.text).sense(Sense::CLICK))
            .on_hover_cursor(CursorIcon::PointingHand);
        mark.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "GitHub"));
        ui.hyperlink_to("Open on GitHub", url);
        let new_tab = mark.clicked_with_open_in_background();
        if new_tab || mark.clicked() {
            ui.open_url(egui::OpenUrl {
                url: url.to_owned(),
                new_tab,
            });
        }
    });
}

/// Avatar, then the name and the address. The address is a mail link when it
/// is a plain `local@domain`.
fn person_line(
    ui: &mut Ui,
    palette: &Palette,
    avatars: &mut AvatarService,
    person: &Person,
    context: Option<&RepoContext>,
    authored: Option<&str>,
) {
    let texture = avatars.texture(ui.ctx(), person, context, authored);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(DETAIL_AVATAR), Sense::hover());
        avatars::paint_avatar(
            ui.painter(),
            rect.center(),
            DETAIL_AVATAR,
            person,
            texture.as_ref(),
            palette,
            None,
        );
        ui.vertical(|ui| {
            if !person.name.trim().is_empty() {
                sidebar_text(ui, RichText::new(&person.name).color(palette.text));
            }
            hover::email_link(ui, &person.email, palette);
        });
    });
}

fn sidebar_text(ui: &mut Ui, text: impl Into<WidgetText>) {
    let _ = place_sidebar_text(ui, text, false);
}

/// Draws `text` inside the width this sidebar was given.
///
/// A commit hash and a name with an address are single tokens. Letting either extend
/// grows the sidebar up to the remaining window and leaves the history column
/// with no room. Breaking inside the token keeps the whole string visible.
///
/// `clickable` makes the line a click target and turns text selection off, so
/// the click is the action.
fn place_sidebar_text(ui: &mut Ui, text: impl Into<WidgetText>, clickable: bool) -> egui::Response {
    let mut label = Label::new(hover::fitting_galley(ui, text));
    if clickable {
        label = label.selectable(false).sense(Sense::click());
    }
    ui.add(label)
}

struct SyncOffer {
    /// The local branch whose upstream Fetch updates.
    fetch_branch: Option<String>,
    pull: bool,
    fetch_hover: &'static str,
    pull_hover: &'static str,
}

fn unavailable(fetch_hover: &'static str, pull_hover: &'static str) -> SyncOffer {
    SyncOffer {
        fetch_branch: None,
        pull: false,
        fetch_hover,
        pull_hover,
    }
}

/// Fetch when the current branch's upstream is a remote-tracking ref. Pull
/// while the upstream is still there, remote or local.
fn sync_offer(head: &Head, branches: &[ListedBranch]) -> SyncOffer {
    let (Head::Branch(name) | Head::Unborn(name)) = head else {
        return unavailable(
            "Detached HEAD has no branch to fetch.",
            "Pull needs a branch with an upstream.",
        );
    };
    let Some(listed) = branches.iter().find(|listed| listed.branch.name == *name) else {
        return unavailable(
            "This branch has no upstream.",
            "Pull needs a branch with an upstream.",
        );
    };
    let fetch = |remote: bool| {
        if remote {
            (Some(name.clone()), "Fetch current branch")
        } else {
            (
                None,
                "The upstream is a local branch; there is nothing to fetch.",
            )
        }
    };
    match &listed.branch.upstream {
        Upstream::Tracking { remote, .. } => {
            let (fetch_branch, fetch_hover) = fetch(*remote);
            SyncOffer {
                fetch_branch,
                pull: true,
                fetch_hover,
                pull_hover: "Pull current branch (fast-forward only)",
            }
        }
        Upstream::Gone { remote, .. } => {
            let (fetch_branch, fetch_hover) = fetch(*remote);
            SyncOffer {
                fetch_branch,
                pull: false,
                fetch_hover,
                pull_hover: "The upstream branch is gone.",
            }
        }
        Upstream::None => unavailable(
            "This branch has no upstream.",
            "Pull needs a branch with an upstream.",
        ),
    }
}

/// Stops the command whose button was here. The second click of a double
/// click on that button does not.
fn cancel_button(ui: &mut Ui, palette: &Palette, hover: &str) -> Option<Action> {
    let clicked = sync_labeled(ui, palette, Icon::X, "Cancel", true, hover);
    let again = ui.input(|input| {
        input
            .pointer
            .button_double_clicked(egui::PointerButton::Primary)
    });
    (clicked && !again).then_some(Action::CancelSync)
}

/// Icon and word, one click. Dimmed, and not clickable, when the action cannot run.
fn sync_labeled(
    ui: &mut Ui,
    palette: &Palette,
    icon: Icon,
    word: &str,
    enabled: bool,
    hover: &str,
) -> bool {
    let color = if enabled {
        palette.text
    } else {
        palette.text_muted
    };
    icons::icon_text_button(ui, icon, word, color, hover, enabled).clicked()
}

/// Icon and branch name. Click opens the local branches; choosing another one
/// checks it out. The current row is marked and does not emit a checkout.
/// `blocked` says why the menu does not open, while a sync runs or a folder
/// opens.
fn branch_menu(
    ui: &mut Ui,
    repo: &OpenedRepo,
    label: RichText,
    color: Color32,
    blocked: Option<&str>,
) -> Option<String> {
    let enabled = blocked.is_none();
    let button = Button::image_and_text(icons::tinted(ui, Icon::GitBranch, color), label)
        .frame_when_inactive(false)
        .truncate();
    let (response, picked) = if enabled {
        let (response, inner) = MenuButton::from_button(button).ui(ui, |ui| pick_branch(ui, repo));
        (response, inner.and_then(|inner| inner.inner))
    } else {
        (ui.add_enabled(false, button), None)
    };
    let hover = blocked.unwrap_or("Switch branch");
    let response = response.on_hover_text(hover).on_disabled_hover_text(hover);
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand);
    }
    picked
}

fn pick_branch(ui: &mut Ui, repo: &OpenedRepo) -> Option<String> {
    if repo.branches.is_empty() {
        ui.label("No branches.");
        return None;
    }
    ui.set_min_width(160.0);
    let mut chosen = None;
    // egui's menus do not scroll. This menu is the only way to switch branch,
    // and without a scroll area the branches past the window's edge could not
    // be picked.
    let max_height = ui.ctx().content_rect().height() * 0.6;
    ScrollArea::vertical()
        .max_height(max_height)
        .show(ui, |ui| {
            for listed in &repo.branches {
                let current = listed.branch.current;
                if ui.selectable_label(current, &listed.branch.name).clicked() {
                    // egui closes the menu for a click of the pointer, not for
                    // one from the keyboard.
                    ui.close();
                    if !current {
                        chosen = Some(listed.branch.name.clone());
                    }
                }
            }
            widgets::reveal_focus(ui);
        });
    chosen
}

/// The branch name, and the color its icon shares with it.
fn branch_text(head: &Head, palette: &Palette) -> (RichText, Color32) {
    let text = RichText::new(head.to_string());
    match head {
        Head::Branch(_) => (text.strong().color(palette.text), palette.text),
        Head::Unborn(_) => (text.italics().color(palette.text_muted), palette.text_muted),
        Head::Detached { .. } => (text.color(palette.warning), palette.warning),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_describe_count_and_upstream() {
        assert_eq!(
            branch_metrics(Some(0), &Upstream::None),
            "0 commits · no upstream"
        );
        assert_eq!(branch_metrics(None, &Upstream::None), "no upstream");
        assert_eq!(
            branch_metrics(Some(1), &Upstream::None),
            "1 commit · no upstream"
        );
        assert_eq!(
            branch_metrics(
                Some(12),
                &Upstream::Tracking {
                    name: "origin/main".to_owned(),
                    remote: true,
                    ahead: 2,
                    behind: 1,
                }
            ),
            "12 commits · origin/main · 2 ahead, 1 behind"
        );
        assert_eq!(
            branch_metrics(
                Some(4),
                &Upstream::Tracking {
                    name: "origin/main".to_owned(),
                    remote: true,
                    ahead: 0,
                    behind: 0,
                }
            ),
            "4 commits · origin/main · in sync"
        );
        assert_eq!(
            branch_metrics(
                Some(3),
                &Upstream::Tracking {
                    name: "origin/main".to_owned(),
                    remote: true,
                    ahead: 2,
                    behind: 0,
                }
            ),
            "3 commits · origin/main · 2 ahead"
        );
        assert_eq!(
            branch_metrics(
                Some(3),
                &Upstream::Gone {
                    name: "origin/main".to_owned(),
                    remote: true,
                }
            ),
            "3 commits · origin/main · upstream gone"
        );
        assert_eq!(
            branch_metrics(
                Some(3),
                &Upstream::Gone {
                    name: String::new(),
                    remote: false,
                }
            ),
            "3 commits · upstream gone"
        );
    }

    fn listed(upstream: Upstream) -> ListedBranch {
        ListedBranch {
            branch: Branch {
                name: "main".to_owned(),
                oid: None,
                committer_time: None,
                upstream,
                current: true,
            },
            checked: true,
        }
    }

    #[test]
    fn sync_offer_fetches_a_remote_upstream_and_pulls_while_it_exists() {
        const FETCH: &str = "Fetch current branch";
        const LOCAL: &str = "The upstream is a local branch; there is nothing to fetch.";
        const PULL: &str = "Pull current branch (fast-forward only)";
        const GONE: &str = "The upstream branch is gone.";
        let tracking = |remote| Upstream::Tracking {
            name: "origin/main".to_owned(),
            remote,
            ahead: 0,
            behind: 1,
        };
        let gone = |remote| Upstream::Gone {
            name: "origin/main".to_owned(),
            remote,
        };
        for (upstream, fetch, pull, fetch_hover, pull_hover) in [
            (tracking(true), Some("main"), true, FETCH, PULL),
            (gone(true), Some("main"), false, FETCH, GONE),
            (tracking(false), None, true, LOCAL, PULL),
            (gone(false), None, false, LOCAL, GONE),
        ] {
            let offer = sync_offer(
                &Head::Branch("main".to_owned()),
                &[listed(upstream.clone())],
            );
            assert_eq!(
                (
                    offer.fetch_branch.as_deref(),
                    offer.pull,
                    offer.fetch_hover,
                    offer.pull_hover
                ),
                (fetch, pull, fetch_hover, pull_hover),
                "{upstream:?}"
            );
        }
    }

    #[test]
    fn sync_offer_disables_both_without_an_upstream_or_a_branch() {
        let none = sync_offer(&Head::Branch("main".to_owned()), &[listed(Upstream::None)]);
        assert!(none.fetch_branch.is_none());
        assert!(!none.pull);

        let detached = sync_offer(
            &Head::Detached {
                short_oid: "abc".to_owned(),
            },
            &[],
        );
        assert!(detached.fetch_branch.is_none());
        assert!(!detached.pull);
        assert_eq!(
            detached.fetch_hover,
            "Detached HEAD has no branch to fetch."
        );
    }
}
