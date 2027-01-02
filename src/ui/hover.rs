//! The card shown while the pointer rests on a commit's author, modeled on
//! VS Code's Source Control Graph hover: author, date, co-authors, the full
//! message, branches, tags, the short stat, the hash and, once the commit was
//! pushed, a link to GitHub.
//!
//! The details come from one `git show` per commit, run on a worker thread
//! the first time the card or the detail sidebar asks for that commit.
//! [`Reads`] keeps the newest answers and asks again for one that failed,
//! after [`RETRY_FAILED`] or a sync that worked. Where a commit was pushed,
//! and the changes of a file in View changes and in Commit, use the same
//! cache.

use std::borrow::Borrow;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::task::{Stopped, Task};

use cthulhu_git::git::{
    self, CommitHover, CommitStats, Git, GitError, GraphBranch, GraphRow, Person,
};
use cthulhu_git::github::{GitHubRemote, GitHubRepo, RepoContext};
use eframe::egui::{
    self, Color32, Context, CursorIcon, FontSelection, Label, RichText, Sense, TextStyle,
    TextWrapMode, Ui, Vec2, WidgetText,
};

use super::avatars::{self, AvatarService};
use super::history::CHIP_ICON;
use super::icons::{self, Icon};
use super::theme::Palette;
use super::widgets;

const CARD_WIDTH: f32 = 440.0;
const AUTHOR_AVATAR: f32 = 40.0;
const CO_AUTHOR_AVATAR: f32 = 22.0;
/// Reads a cache keeps unless it says otherwise, so it cannot grow without
/// bound. Going back to a commit, or to a file of one, does not ask git again.
const MAX_ENTRIES: usize = 256;
/// A failed read is asked again once this has passed: the cause, such as a
/// git that was busy or an object not fetched yet, may be gone.
const RETRY_FAILED: Duration = Duration::from_secs(5);

pub(super) enum State<V> {
    Ready(Box<V>),
    /// The message, and when the read failed: it is asked again after
    /// [`RETRY_FAILED`], or after a sync that worked.
    Failed(String, Instant),
}

/// What [`Reads::cached`] found for one key.
pub(super) enum Cached<'a, V> {
    Ready(V),
    Failed(&'a str),
}

pub(super) type CachedCommit<'a> = Cached<'a, &'a CommitHover>;

/// What an answer holds in memory, for a cache whose answers can be large.
/// Without a budget only their number is bounded.
pub trait Weight {
    /// Bytes all the answers of one cache may hold together.
    const BUDGET: usize = usize::MAX;

    /// About how many bytes this one holds.
    fn weight(&self) -> usize {
        0
    }
}

impl Weight for CommitHover {}
impl Weight for Option<GitHubRepo> {}

/// Reads already done, the one git read in flight, and the newest asked for
/// while it runs. `W` is what a request carries besides its key.
pub struct Reads<K, V, W, const LIMIT: usize = MAX_ENTRIES> {
    entries: HashMap<K, State<V>>,
    order: Vec<K>,
    inflight: Option<(K, Task<Result<V, GitError>>)>,
    /// Asked for while another read was running. Only the newest is kept.
    wanted: Option<(K, W)>,
    /// Read before the last [`Reads::refresh`]: asked again when wanted, and
    /// shown until the new answer lands.
    stale: HashSet<K>,
    /// The key last asked for, in a cache with a budget.
    shown: Option<K>,
}

impl<K, V, W, const LIMIT: usize> Default for Reads<K, V, W, LIMIT> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            order: Vec::new(),
            inflight: None,
            wanted: None,
            stale: HashSet::new(),
            shown: None,
        }
    }
}

impl<K: Clone + Eq + Hash, V: PartialEq + Weight, W, const LIMIT: usize> Reads<K, V, W, LIMIT> {
    /// Collects a finished read and starts the next one with `start`.
    /// `stopped` is the message for a worker that ended without an answer.
    pub(super) fn advance(
        &mut self,
        stopped: &str,
        start: impl FnOnce(&K, W) -> Task<Result<V, GitError>>,
    ) {
        if let Some((key, task)) = &self.inflight
            && let Some(result) = task.poll()
        {
            let state = match result {
                Ok(Ok(value)) => State::Ready(Box::new(value)),
                Ok(Err(error)) => State::Failed(error.to_string(), Instant::now()),
                Err(Stopped) => State::Failed(stopped.to_owned(), Instant::now()),
            };
            let key = key.clone();
            self.inflight = None;
            self.stale.remove(&key);
            // The same answer again: the one on screen stays, with the place
            // the reader scrolled to.
            if !matches!((&state, self.entries.get(&key)),
                (State::Ready(new), Some(State::Ready(shown))) if new == shown)
            {
                self.insert(key, state);
            }
        }
        // On every frame: an answer can grow after it lands.
        if let Some(shown) = self.shown.clone() {
            self.touch(&shown);
        }
        self.shed();
        if self.inflight.is_none()
            && let Some((key, carried)) = self.wanted.take()
        {
            let task = start(&key, carried);
            self.inflight = Some((key, task));
        }
    }

    pub(super) fn insert(&mut self, key: K, state: State<V>) {
        if !self.entries.contains_key(&key) {
            self.order.push(key.clone());
        }
        self.entries.insert(key, state);
        while self.order.len() > LIMIT {
            let old = self.order.remove(0);
            self.entries.remove(&old);
        }
    }

    /// Drops the reads asked for longest ago until the rest weigh at most
    /// [`Weight::BUDGET`] together. The newest stays whatever it weighs:
    /// dropped, it would be read again at once.
    fn shed(&mut self) {
        if V::BUDGET == usize::MAX {
            return;
        }
        let weight = |entries: &HashMap<K, State<V>>, key: &K| match entries.get(key) {
            Some(State::Ready(value)) => value.weight(),
            _ => 0,
        };
        let mut total: usize = self
            .order
            .iter()
            .map(|key| weight(&self.entries, key))
            .sum();
        while total > V::BUDGET && self.order.len() > 1 {
            let old = self.order.remove(0);
            total -= weight(&self.entries, &old);
            self.entries.remove(&old);
            self.stale.remove(&old);
        }
    }

    /// Starts a read unless `key` is in flight or already stored, other than
    /// a failure older than [`RETRY_FAILED`].
    ///
    /// Asking again moves the key to the recent end of the order. The screen
    /// asks for what it shows every frame, so that is not the entry the cap
    /// drops.
    pub(super) fn want(&mut self, key: K, carried: W) {
        if V::BUDGET != usize::MAX && self.shown.as_ref() != Some(&key) {
            self.shown = Some(key.clone());
        }
        if !self.stale.contains(&key)
            && self.entries.get(&key).is_some_and(
                |state| !matches!(state, State::Failed(_, at) if at.elapsed() >= RETRY_FAILED),
            )
        {
            self.touch(&key);
            return;
        }
        let busy_with_it = self
            .inflight
            .as_ref()
            .is_some_and(|(inflight, _)| *inflight == key);
        if busy_with_it {
            return;
        }
        self.wanted = Some((key, carried));
    }

    /// Drops every failed read, so the next request asks git again. A sync
    /// that worked may have fixed what they failed on.
    pub(super) fn forget_failures(&mut self) {
        self.entries
            .retain(|_, state| !matches!(state, State::Failed(..)));
        self.order.retain(|key| self.entries.contains_key(key));
    }

    /// Asks again for what was read, each key when it is next wanted. The read
    /// in flight may have started before the change, so its answer is dropped.
    pub(super) fn refresh(&mut self) {
        self.inflight = None;
        self.entries
            .retain(|_, state| matches!(state, State::Ready(_)));
        self.order.retain(|key| self.entries.contains_key(key));
        self.stale = self.entries.keys().cloned().collect();
    }

    fn touch(&mut self, key: &K) {
        if let Some(index) = self.order.iter().position(|stored| stored == key) {
            let stored = self.order.remove(index);
            self.order.push(stored);
        }
    }

    /// The answer for `key`. `None` until its first read ends.
    pub(super) fn cached<Q>(&self, key: &Q) -> Option<Cached<'_, &V>>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.entries.get(key).map(|state| match state {
            State::Ready(value) => Cached::Ready(value.as_ref()),
            State::Failed(message, _) => Cached::Failed(message),
        })
    }

    /// Like [`cached`](Self::cached), for an answer that also keeps where the
    /// reader is in it.
    pub(super) fn cached_mut(&mut self, key: &K) -> Option<Cached<'_, &mut V>> {
        self.entries.get_mut(key).map(|state| match state {
            State::Ready(value) => Cached::Ready(value.as_mut()),
            State::Failed(message, _) => Cached::Failed(message),
        })
    }
}

/// Details already read, and the one `git show` in flight.
pub type HoverCache = Reads<String, CommitHover, ()>;

impl HoverCache {
    pub fn poll(&mut self, ctx: &Context, root: &Path) {
        self.advance("The commit details stopped unexpectedly.", |oid, ()| {
            let root: PathBuf = root.to_path_buf();
            let oid = oid.clone();
            Task::spawn(ctx, move || {
                Git::discover().and_then(|git| git::commit_hover(&git, &root, &oid))
            })
        });
    }

    pub(super) fn request(&mut self, oid: &str) {
        self.want(oid.to_owned(), ());
    }
}

/// Where git found a commit.
pub(super) enum CommitPlace {
    /// Pushed. Its page on GitHub.
    GitHub(String),
    /// On no remote-tracking branch of a GitHub remote.
    Local,
}

/// The GitHub repository each commit was pushed to. `None` when no
/// remote-tracking branch reaches it: a link would open a page that is not
/// there.
///
/// Apart from [`HoverCache`], because `git show` fails in a partial clone for
/// a file that was never downloaded, and that commit is on GitHub.
pub type PushedCache = Reads<String, Option<GitHubRepo>, ()>;

impl PushedCache {
    /// `remotes` in the order they are asked: the first that has the commit
    /// is the one linked.
    pub fn poll(&mut self, ctx: &Context, root: &Path, remotes: &[GitHubRemote]) {
        self.advance("The remote lookup stopped unexpectedly.", |oid, ()| {
            let root: PathBuf = root.to_path_buf();
            let oid = oid.clone();
            let remotes = remotes.to_vec();
            Task::spawn(ctx, move || {
                let git = Git::discover()?;
                for remote in remotes {
                    if git::is_on_remote(&git, &root, &oid, &remote.name)? {
                        return Ok(Some(remote.repo));
                    }
                }
                Ok(None)
            })
        });
    }

    /// `None` while git has not said, which also covers a read that failed and
    /// a repository with no GitHub remote to look in.
    pub(super) fn place(&mut self, oid: &str, remotes: &[GitHubRemote]) -> Option<CommitPlace> {
        if remotes.is_empty() {
            return None;
        }
        self.want(oid.to_owned(), ());
        match self.cached(oid)? {
            Cached::Ready(Some(repo)) => Some(CommitPlace::GitHub(repo.commit_url(oid))),
            Cached::Ready(None) => Some(CommitPlace::Local),
            Cached::Failed(_) => None,
        }
    }
}

/// What the card needs besides the row.
pub struct CardContext<'a> {
    pub palette: &'a Palette,
    pub remotes: &'a [GitHubRemote],
    pub repo: Option<&'a RepoContext>,
}

/// Opens the author card while the pointer rests on `response` or on the card.
///
/// An egui tooltip closes when something scrolls, and this card scrolls. This
/// popup takes clicks, so the hash can be copied, and it stays up when the
/// pointer moves from the author cell onto the hash. It closes when the wheel
/// takes its row from under the pointer: a card carried there with the row
/// would take the wheel from the table.
pub fn show_card(
    response: &egui::Response,
    row: &GraphRow,
    cache: &mut HoverCache,
    pushed: &mut PushedCache,
    avatars: &mut AvatarService,
    context: &CardContext<'_>,
) {
    let rect_id = response.id.with("author-card-rect");
    let ctx = &response.ctx;
    let last_rect = ctx.data(|data| data.get_temp::<egui::Rect>(rect_id));
    let pointer = ctx.input(|input| input.pointer.hover_pos());
    let within = |rect: egui::Rect| pointer.is_some_and(|pos| rect.contains(pos));
    let open = if response.hovered() {
        // egui goes by where the row was last frame, before the wheel moved it.
        within(response.rect)
    } else {
        // The gap between the author cell and the card is not part of either
        // rect. A few points of slack let the pointer cross it, unless the
        // wheel is moving the card over the pointer.
        let scrolling = ctx.input(|input| input.smooth_scroll_delta() != Vec2::ZERO);
        let slack = if scrolling { 0.0 } else { 8.0 };
        last_rect.is_some_and(|rect| within(rect.expand(slack)))
    };
    if !open {
        if last_rect.is_some() {
            ctx.data_mut(|data| data.remove::<egui::Rect>(rect_id));
        }
        return;
    }

    let width = ctx.global_style().spacing.tooltip_width;
    let shown = egui::Popup::from_response(response)
        .kind(egui::PopupKind::Tooltip)
        .gap(4.0)
        .width(width)
        .sense(Sense::hover())
        .interactable(true)
        .show(|ui| {
            ui.style_mut().interaction.selectable_labels = false;
            card(ui, row, cache, pushed, avatars, context);
        });
    if let Some(shown) = shown {
        ctx.data_mut(|data| data.insert_temp(rect_id, shown.response.rect));
    }
}

fn card(
    ui: &mut Ui,
    row: &GraphRow,
    cache: &mut HoverCache,
    pushed: &mut PushedCache,
    avatars: &mut AvatarService,
    context: &CardContext<'_>,
) {
    cache.request(&row.oid);
    let palette = context.palette;
    let github = context.remotes.first().map(|remote| &remote.repo);
    ui.set_max_width(CARD_WIDTH);
    ui.spacing_mut().item_spacing.y = 6.0;
    let (detail, failed) = match cache.cached(&row.oid) {
        Some(Cached::Ready(hover)) => (Some(hover), None),
        Some(Cached::Failed(message)) => (None, Some(message)),
        None => (None, None),
    };
    let author = detail.map_or(&row.author, |hover| &hover.author);
    let co_authors = detail.map_or(row.co_authors.as_slice(), |hover| &hover.co_authors);

    // A squash merge's message, a mob's co-authors or a release's tags can be
    // taller than the window. That part scrolls, and the hash and the GitHub
    // link stay below it, where the pointer can reach them.
    let max_height = ui.ctx().content_rect().height() * 0.6;
    egui::ScrollArea::vertical()
        .max_height(max_height)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                avatar(ui, avatars, author, AUTHOR_AVATAR, context, Some(&row.oid));
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(RichText::new(&author.name).strong().color(palette.text));
                        email_link(ui, &author.email, palette);
                    });
                    if let Some(hover) = detail {
                        let when = date_text(Some(hover.authored_unix), &hover.authored_at);
                        date_line(ui, RichText::new(when).color(palette.text_muted), palette);
                    } else if let Some(message) = failed {
                        ui.label(RichText::new(message).color(palette.error));
                    } else {
                        let loading = RichText::new("Loading…").color(palette.text_muted);
                        date_line(ui, loading, palette);
                    }
                });
            });

            for person in co_authors {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space((AUTHOR_AVATAR - CO_AUTHOR_AVATAR) / 2.0);
                    avatar(ui, avatars, person, CO_AUTHOR_AVATAR, context, None);
                    ui.label(RichText::new(&person.name).strong().color(palette.text));
                    email_link(ui, &person.email, palette);
                    ui.label(
                        RichText::new("Co-author")
                            .italics()
                            .color(palette.text_muted),
                    );
                });
            }

            ui.separator();
            let message = detail.map_or(row.summary.as_str(), |hover| hover.message.as_str());
            message_with_links(ui, message, github, palette);

            if !row.branches.is_empty() {
                ui.separator();
                branch_chips(ui, &row.branches, palette);
            }

            if let Some(tags) = detail.map(|hover| hover.tags.as_slice())
                && !tags.is_empty()
            {
                ui.separator();
                tag_chips(ui, tags, palette);
            }

            if let Some(stats) = detail.and_then(|hover| hover.stats) {
                ui.separator();
                commit_stats_line(ui, stats, palette);
            }
        });

    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let hash = ui
            .add(
                Label::new(
                    // `small()` replaces the text style, so the family is set
                    // after it: small size, monospace face.
                    RichText::new(&row.oid)
                        .small()
                        .family(egui::FontFamily::Monospace)
                        .color(palette.hash),
                )
                .sense(Sense::click())
                .selectable(false),
            )
            .on_hover_text("Copy the full commit hash")
            .on_hover_cursor(CursorIcon::PointingHand);
        if hash.clicked() {
            widgets::copy_commit_hash(ui.ctx(), &row.oid);
        }
        if let Some(CommitPlace::GitHub(url)) = pushed.place(&row.oid, context.remotes) {
            ui.hyperlink_to("Open on GitHub", url);
        }
    });
}

fn avatar(
    ui: &mut Ui,
    avatars: &mut AvatarService,
    person: &Person,
    diameter: f32,
    context: &CardContext<'_>,
    authored: Option<&str>,
) {
    let texture = avatars.texture(ui.ctx(), person, context.repo, authored);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    avatars::paint_avatar(
        ui.painter(),
        rect.center(),
        diameter,
        person,
        texture.as_ref(),
        context.palette,
        None,
    );
}

/// `<email>` as a mail link when it is a plain address, as text otherwise.
///
/// A long address breaks inside the token so it cannot widen the sidebar.
pub(super) fn email_link(ui: &mut Ui, email: &str, palette: &Palette) {
    if email.is_empty() {
        return;
    }
    let text = format!("<{email}>");
    match mailto_url(email) {
        Some(url) => fitting_link(ui, RichText::new(text).color(palette.accent), &url),
        None => fitting_label(ui, RichText::new(text).color(palette.text_muted)),
    }
}

/// `text` on as many rows as it takes inside `ui`'s width.
pub(super) fn fitting_label(ui: &mut Ui, text: RichText) {
    let galley = fitting_galley(ui, text);
    ui.add(Label::new(galley));
}

fn fitting_link(ui: &mut Ui, text: RichText, url: &str) {
    let galley = fitting_galley(ui, text);
    ui.hyperlink_to(galley, url);
}

/// `text` laid out inside `ui`'s width. A row ends between two words, and
/// inside one only when that word alone is longer than the row.
pub(super) fn fitting_galley(
    ui: &mut Ui,
    text: impl Into<WidgetText>,
) -> std::sync::Arc<egui::Galley> {
    let width = ui.available_width().max(0.0);
    let mut job = std::sync::Arc::unwrap_or_clone(text.into().into_layout_job(
        ui.style(),
        FontSelection::Default,
        ui.text_valign(),
    ));
    job.wrap.max_width = width;
    job.wrap.max_rows = usize::MAX;
    job.wrap.overflow_character = None;
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// Branch names that point at one commit, in the graph's colors.
pub(super) fn branch_chips(ui: &mut Ui, branches: &[GraphBranch], palette: &Palette) {
    ui.horizontal_wrapped(|ui| {
        for branch in branches {
            let name = RichText::new(&branch.name);
            let name = if branch.current { name.strong() } else { name };
            let color = palette.graph_color(branch.color);
            let fill = palette.graph_chip(branch.color, branch.current);
            chip(ui, Icon::GitBranch, name, color, fill);
        }
    });
}

/// Tag names that point at one commit, in the warning color.
pub(super) fn tag_chips(ui: &mut Ui, tags: &[String], palette: &Palette) {
    ui.horizontal_wrapped(|ui| {
        for tag in tags {
            let (color, fill) = (palette.warning, palette.tag_chip());
            chip(ui, Icon::Tag, RichText::new(tag), color, fill);
        }
    });
}

/// An icon and a name over `fill`, in a row that wraps. A chip wider than what
/// is left of the row starts the next one: egui would squeeze it in there and
/// break its name.
fn chip(ui: &mut Ui, icon: Icon, name: RichText, color: Color32, fill: Color32) {
    let name = name.color(color);
    let whole = WidgetText::from(name.clone())
        .into_galley(
            ui,
            Some(TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Body,
        )
        .size();
    let margin = egui::Margin::symmetric(6, 2);
    let gap = ui.spacing().icon_spacing;
    let left = ui.available_size_before_wrap().x;
    if left < ui.available_width() && left < margin.sum().x + CHIP_ICON + gap + whole.x {
        ui.end_row();
    }
    egui::Frame::new()
        .fill(fill)
        .corner_radius(4)
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                // As tall as a line, to stay beside the first one of a long name.
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(CHIP_ICON, whole.y), Sense::hover());
                icons::paint_icon(ui.painter(), ui.ctx(), rect, icon, color);
                fitting_label(ui, name);
            });
        });
}

/// `N files changed, N insertions(+), N deletions(-)`.
pub(super) fn commit_stats_line(ui: &mut Ui, stats: CommitStats, palette: &Palette) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let files = if stats.files == 1 {
            "1 file changed".to_owned()
        } else {
            format!("{} files changed", stats.files)
        };
        ui.label(RichText::new(files).color(palette.text));
        if stats.insertions > 0 {
            ui.label(RichText::new(", ").color(palette.text_muted));
            ui.label(
                RichText::new(plural(stats.insertions, "insertion", "(+)"))
                    .color(palette.diff_added),
            );
        }
        if stats.deletions > 0 {
            ui.label(RichText::new(", ").color(palette.text_muted));
            ui.label(
                RichText::new(plural(stats.deletions, "deletion", "(-)"))
                    .color(palette.diff_removed),
            );
        }
    });
}

/// A commit's address is whatever its author typed. Only `local@domain`
/// made of letters, digits and `. _ + -` becomes a link, so an address like
/// `a@b.com?bcc=…` cannot add headers or a body to the message it opens.
pub(crate) fn mailto_url(email: &str) -> Option<String> {
    let (local, domain) = email.split_once('@')?;
    let plain = |part: &str| {
        !part.is_empty()
            && part.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'+' | b'-')
            })
    };
    (plain(local) && plain(domain) && domain.contains('.') && !domain.contains(".."))
        .then(|| format!("mailto:{local}@{domain}"))
}

fn plural(count: u64, word: &str, sign: &str) -> String {
    if count == 1 {
        format!("1 {word}{sign}")
    } else {
        format!("{count} {word}s{sign}")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Segment<'a> {
    Text(&'a str),
    Issue {
        label: &'a str,
        owner: Option<&'a str>,
        repo: Option<&'a str>,
        number: u64,
    },
}

/// Splits text at issue references, with VS Code's rule:
/// `(owner/repo)?(#|GH-)[1-9][0-9]*` ending at a word boundary.
pub(crate) fn issue_segments(text: &str) -> Vec<Segment<'_>> {
    let bytes = text.as_bytes();
    let is_name = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-');
    let mut segments = Vec::new();
    let mut plain_from = 0;
    let mut index = 0;
    while index < bytes.len() {
        let marker = if bytes[index] == b'#' {
            1
        } else if bytes[index..].starts_with(b"GH-") {
            3
        } else {
            index += 1;
            continue;
        };
        let digits_from = index + marker;
        let mut digits_to = digits_from;
        while digits_to < bytes.len() && bytes[digits_to].is_ascii_digit() {
            digits_to += 1;
        }
        let boundary = digits_to == bytes.len()
            || !bytes[digits_to].is_ascii_alphanumeric() && bytes[digits_to] != b'_';
        let valid = digits_to > digits_from && bytes[digits_from] != b'0' && boundary;
        let Some(number) = valid
            .then(|| text[digits_from..digits_to].parse::<u64>().ok())
            .flatten()
        else {
            index += 1;
            continue;
        };
        // Optional `owner/repo` right before the marker.
        let mut start = index;
        let (mut owner, mut repo) = (None, None);
        let mut repo_from = index;
        while repo_from > plain_from && is_name(bytes[repo_from - 1]) {
            repo_from -= 1;
        }
        if repo_from < index && repo_from > plain_from && bytes[repo_from - 1] == b'/' {
            let mut owner_from = repo_from - 1;
            while owner_from > plain_from && is_name(bytes[owner_from - 1]) {
                owner_from -= 1;
            }
            if owner_from < repo_from - 1 {
                owner = Some(&text[owner_from..repo_from - 1]);
                repo = Some(&text[repo_from..index]);
                start = owner_from;
            }
        }
        if start > plain_from {
            segments.push(Segment::Text(&text[plain_from..start]));
        }
        segments.push(Segment::Issue {
            label: &text[start..digits_to],
            owner,
            repo,
            number,
        });
        plain_from = digits_to;
        index = digits_to;
    }
    if plain_from < text.len() {
        segments.push(Segment::Text(&text[plain_from..]));
    }
    segments
}

pub(super) fn message_with_links(
    ui: &mut Ui,
    message: &str,
    github: Option<&GitHubRepo>,
    palette: &Palette,
) {
    let mut lines = message.lines();
    if let Some(subject) = lines.next() {
        line_with_links(ui, subject, github, palette, true);
    }
    let body: Vec<&str> = lines.collect();
    let body_start = body.iter().position(|line| !line.trim().is_empty());
    if let Some(start) = body_start {
        for line in &body[start..] {
            if line.trim().is_empty() {
                ui.add_space(2.0);
            } else {
                line_with_links(ui, line, github, palette, false);
            }
        }
    }
}

fn line_with_links(
    ui: &mut Ui,
    line: &str,
    github: Option<&GitHubRepo>,
    palette: &Palette,
    strong: bool,
) {
    let text = |content: &str| {
        let rich = RichText::new(content).color(palette.text);
        if strong { rich.strong() } else { rich }
    };
    let Some(github) = github else {
        fitting_label(ui, text(line));
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for segment in issue_segments(line) {
            match segment {
                // Not `fitting_label`: egui goes on with the row a link left
                // half full only when it lays the text out itself.
                Segment::Text(content) => {
                    ui.label(text(content));
                }
                Segment::Issue {
                    label,
                    owner,
                    repo,
                    number,
                } => {
                    let url = match (owner, repo) {
                        (Some(owner), Some(name)) => GitHubRepo {
                            owner: owner.to_owned(),
                            name: name.to_owned(),
                        }
                        .issue_url(number),
                        _ => github.issue_url(number),
                    };
                    ui.hyperlink_to(RichText::new(label).color(palette.accent), url);
                }
            }
        }
    });
}

/// A commit's date, after how long ago that was when `unix` says it. git gives
/// an empty one when it cannot read the date in the commit.
pub(super) fn date_text(unix: Option<i64>, absolute: &str) -> String {
    match unix {
        _ if absolute.is_empty() => "Unknown date".to_owned(),
        Some(unix) => {
            let when = relative_time(super::now_unix().cast_signed(), unix);
            format!("{when} · {absolute}")
        }
        None => absolute.to_owned(),
    }
}

/// `text`, a commit's date or that git is still reading it, after a calendar.
pub(super) fn date_line(ui: &mut Ui, text: RichText, palette: &Palette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ui.spacing().icon_spacing;
        icons::icon(ui, Icon::Calendar, palette.text_muted);
        fitting_label(ui, text);
    });
}

/// "just now", "5 minutes ago", "3 days ago", "2 years ago". A time in the
/// future (clock skew) reads as "just now".
pub(crate) fn relative_time(now: i64, then: i64) -> String {
    let seconds = now.saturating_sub(then).max(0);
    let units = [
        (365 * 24 * 60 * 60, "year"),
        (30 * 24 * 60 * 60, "month"),
        (7 * 24 * 60 * 60, "week"),
        (24 * 60 * 60, "day"),
        (60 * 60, "hour"),
        (60, "minute"),
    ];
    for (size, unit) in units {
        let count = seconds / size;
        // Months are 30 days, so twelve of them fall five days short of a
        // year; "12 months ago" would read as a slip.
        if unit == "month" && count >= 12 {
            return "1 year ago".to_owned();
        }
        if count >= 1 {
            return if count == 1 {
                format!("1 {unit} ago")
            } else {
                format!("{count} {unit}s ago")
            };
        }
    }
    "just now".to_owned()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use egui_kittest::kittest::Queryable;

    use super::*;

    /// The URLs the last frame asked the platform to open.
    fn opened_urls<'h, State>(harness: &'h egui_kittest::Harness<'_, State>) -> Vec<&'h str> {
        harness
            .output()
            .platform_output
            .commands
            .iter()
            .filter_map(|command| match command {
                egui::output::OutputCommand::OpenUrl(open) => Some(open.url.as_str()),
                _ => None,
            })
            .collect()
    }

    /// egui squeezes a frame into what is left of a row, and the name in it
    /// comes out in pieces, a few letters on each line.
    #[test]
    fn a_chip_breaks_its_name_only_when_no_row_can_hold_it() {
        /// The width of the commit's details at their narrowest.
        const WIDTH: f32 = 200.0;
        let many: Vec<String> = (1..=12).map(|index| format!("pkg-{index}@1.0.0")).collect();
        // (case, names, whether each one fits in a row)
        let cases = [
            ("one short name", vec!["main".to_owned()], true),
            ("a dozen tags of a release", many, true),
            (
                "a name that fits only in a row of its own",
                vec!["v0.0.13".to_owned(), "release-candidate".to_owned()],
                true,
            ),
            (
                "a name wider than the row",
                vec!["feature/a-name-nobody-would-want-to-type-twice".to_owned()],
                false,
            ),
        ];
        let palette = &crate::ui::theme::DEFAULT_THEME.palette;
        for (case, names, fits) in &cases {
            let branches: Vec<_> = names
                .iter()
                .map(|name| GraphBranch {
                    name: name.clone(),
                    color: 0,
                    current: false,
                })
                .collect();
            for kind in ["branches", "tags"] {
                let harness = egui_kittest::Harness::builder().build_ui(|ui| {
                    ui.set_max_width(WIDTH);
                    ui.label("one line");
                    if kind == "tags" {
                        tag_chips(ui, names, palette);
                    } else {
                        branch_chips(ui, &branches, palette);
                    }
                });
                let line = harness.get_by_label("one line").rect();
                for name in names {
                    let drawn = harness.get_by_label(name).rect();
                    assert_eq!(
                        drawn.height() < line.height() * 1.5,
                        *fits,
                        "{case:?}, {kind}: {name} at {drawn:?}"
                    );
                    assert!(
                        drawn.right() <= line.left() + WIDTH,
                        "{case:?}, {kind}: {name} at {drawn:?} leaves the row"
                    );
                }
            }
        }
    }

    /// (Unix seconds, date git printed, text)
    #[test]
    fn a_date_git_cannot_read_is_said_to_be_unknown() {
        let now = crate::ui::now_unix().cast_signed();
        for case @ (unix, absolute, text) in [
            (Some(now), "2026-01-01 00:00", "just now · 2026-01-01 00:00"),
            (None, "2026-01-01 00:00", "2026-01-01 00:00"),
            (Some(0), "", "Unknown date"),
            (None, "", "Unknown date"),
        ] {
            assert_eq!(date_text(unix, absolute), text, "{case:?}");
        }
    }

    #[test]
    fn relative_times_read_naturally() {
        const DAY: i64 = 86_400;
        // (case, seconds before now, text)
        const CASES: [(&str, i64, &str); 14] = [
            ("the same second", 0, "just now"),
            ("a time in the future", -500, "just now"),
            ("under a minute", 59, "just now"),
            ("one minute", 60, "1 minute ago"),
            ("five minutes", 5 * 60, "5 minutes ago"),
            ("three hours", 3 * 3600, "3 hours ago"),
            ("one day", DAY, "1 day ago"),
            ("fifteen days", 15 * DAY, "2 weeks ago"),
            ("seventy days", 70 * DAY, "2 months ago"),
            ("the last day of eleven months", 359 * DAY, "11 months ago"),
            ("twelve 30-day months", 360 * DAY, "1 year ago"),
            ("a day short of a year", 364 * DAY, "1 year ago"),
            ("a year", 365 * DAY, "1 year ago"),
            ("eight hundred days", 800 * DAY, "2 years ago"),
        ];
        let now = 1_800_000_000;
        for (case, ago, text) in CASES {
            assert_eq!(relative_time(now, now - ago), text, "{case:?}");
        }
    }

    #[test]
    fn issue_references_follow_the_vs_code_rule() {
        let issue = |label, owner, repo, number| Segment::Issue {
            label,
            owner,
            repo,
            number,
        };
        // (text, its segments). Every row has text around or between its
        // references, so an empty `Text` would show as an extra segment.
        let rows = [
            (
                "Fix #12 and GH-7, see octo/repo#3.",
                vec![
                    Segment::Text("Fix "),
                    issue("#12", None, None, 12),
                    Segment::Text(" and "),
                    issue("GH-7", None, None, 7),
                    Segment::Text(", see "),
                    issue("octo/repo#3", Some("octo"), Some("repo"), 3),
                    Segment::Text("."),
                ],
            ),
            (
                "#99999999999999999999999",
                vec![Segment::Text("#99999999999999999999999")],
            ),
            (
                "ünïcode #5 ✓",
                vec![
                    Segment::Text("ünïcode "),
                    issue("#5", None, None, 5),
                    Segment::Text(" ✓"),
                ],
            ),
            // Only the last two names before the marker are a repository.
            (
                "a/b/c#1",
                vec![Segment::Text("a/"), issue("b/c#1", Some("b"), Some("c"), 1)],
            ),
            (
                "see octo/repoGH-3",
                vec![
                    Segment::Text("see "),
                    issue("octo/repoGH-3", Some("octo"), Some("repo"), 3),
                ],
            ),
            // An empty repository name is no repository, and an empty
            // owner no owner.
            (
                "a/#4",
                vec![Segment::Text("a/"), issue("#4", None, None, 4)],
            ),
            (
                "see /rlyeh#5",
                vec![Segment::Text("see /rlyeh"), issue("#5", None, None, 5)],
            ),
            (
                "#4 #5",
                vec![
                    issue("#4", None, None, 4),
                    Segment::Text(" "),
                    issue("#5", None, None, 5),
                ],
            ),
        ];
        for (text, segments) in rows {
            assert_eq!(issue_segments(text), segments, "{text:?}");
        }
        for plain in ["#0", "#012", "#12abc", "#12_3", "issue #", "C#", "##", ""] {
            assert!(
                issue_segments(plain)
                    .iter()
                    .all(|segment| matches!(segment, Segment::Text(_))),
                "{plain}"
            );
        }
    }

    /// A name is whatever the commit says. A long one wraps with the address
    /// after it instead of pushing the row out of the card.
    #[test]
    fn a_co_authors_row_stays_inside_the_card() {
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        for name in [
            "Grace Hopper".to_owned(),
            "Grace ".repeat(40),
            "G".repeat(80),
        ] {
            let row = GraphRow {
                oid: "0".repeat(40),
                summary: "field notes".to_owned(),
                author: Person::new("Ada", "ada@example.invalid"),
                co_authors: vec![Person::new(&name, "grace@example.invalid")],
                branches: Vec::new(),
                made_on: None,
                merged: Vec::new(),
                commit_lane: 0,
                commit_color: 0,
                commit_line: 0,
                traces: Vec::new(),
            };
            let mut cache = HoverCache::default();
            let mut avatars = AvatarService::disabled();
            let mut pushed = PushedCache::default();
            let context = CardContext {
                palette: &palette,
                remotes: &[],
                repo: None,
            };
            let window =
                egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(CARD_WIDTH + 16.0, 300.0));
            let harness = egui_kittest::Harness::builder()
                .with_size(window.size())
                .build_ui(|ui| card(ui, &row, &mut cache, &mut pushed, &mut avatars, &context));
            for label in [name.as_str(), "<grace@example.invalid>", "Co-author"] {
                let rect = harness.get_by_label(label).rect();
                assert!(
                    window.contains_rect(rect),
                    "{name:?}: {label:?} at {rect:?} is outside the card"
                );
            }
        }
    }

    /// A row of a message ends between two words, or inside one that is longer
    /// than the row. The text after a link goes on beside it.
    #[test]
    fn a_message_breaks_between_words() {
        const PROSE: &str = "They come before the shell's own keys, or the terminal could not be \
                             closed with the key that opened it.";
        const LINKED: &str = "Commit from the bar (#74) without leaving the history, and keep the \
                              message when git refuses it.";
        let long = format!("See {}", "abyss".repeat(40));
        let github = GitHubRepo {
            owner: "ada".to_owned(),
            name: "notes".to_owned(),
        };
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        // (message, a remote to link to, whether a word is longer than the row)
        for case @ (message, remote, long_word) in [
            (PROSE, None, false),
            (PROSE, Some(&github), false),
            (LINKED, None, false),
            (LINKED, Some(&github), false),
            (long.as_str(), None, true),
            (long.as_str(), Some(&github), true),
        ] {
            let window = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(220.0, 600.0));
            let harness = egui_kittest::Harness::builder()
                .with_size(window.size())
                .build_ui(|ui| message_with_links(ui, message, remote, &palette));
            let mut rows = 0;
            let mut cut = false;
            for clipped in &harness.output().shapes {
                let egui::Shape::Text(text) = &clipped.shape else {
                    continue;
                };
                assert!(
                    window.contains_rect(text.visual_bounding_rect()),
                    "{case:?}: {:?} leaves the window",
                    text.galley.text()
                );
                rows += text.galley.rows.len();
                if let Some((_, full)) = text.galley.rows.split_last() {
                    cut |= full
                        .iter()
                        .any(|row| !row.text().is_empty() && !row.text().ends_with(' '));
                }
            }
            assert!(rows > 2, "{case:?}: the message fits without a break");
            assert_eq!(cut, long_word, "{case:?}: a word cut in two");
            if remote.is_some() && message == LINKED {
                let link = harness.get_by_label("#74").rect();
                let after = harness.get_by_label_contains(") without").rect();
                assert!(
                    link.y_range().contains(after.top() + 1.0),
                    "{case:?}: the text after the link starts at {after:?}, not beside {link:?}"
                );
            }
        }
    }

    /// `owner/repo#3` opens that repository's issue, and `#4` this one's.
    #[test]
    fn issue_links_open_the_repository_they_name() {
        let github = GitHubRepo {
            owner: "ada".to_owned(),
            name: "notes".to_owned(),
        };
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        let mut harness = egui_kittest::Harness::builder().build_ui(|ui| {
            message_with_links(ui, "see octo/repo#3 and #4", Some(&github), &palette);
        });
        for (label, url) in [
            ("octo/repo#3", "https://github.com/octo/repo/issues/3"),
            ("#4", "https://github.com/ada/notes/issues/4"),
        ] {
            harness.get_by_label(label).click();
            harness.step();
            let opened = opened_urls(&harness);
            assert_eq!(opened, [url], "{label}");
        }
    }

    /// A plain address opens mail. Any other address is shown as text that
    /// opens nothing, and a missing one shows nothing.
    #[test]
    fn a_plain_address_opens_mail_and_any_other_stays_text() {
        const CASES: [(&str, Option<&str>); 3] = [
            (
                "ada.voss@miskatonic.test",
                Some("mailto:ada.voss@miskatonic.test"),
            ),
            ("a@b.com?bcc=attacker@evil.test&body=see", None),
            ("", None),
        ];
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        for (email, url) in CASES {
            let mut harness = egui_kittest::Harness::builder().build_ui(move |ui| {
                email_link(ui, email, &palette);
            });
            let shown = format!("<{email}>");
            if email.is_empty() {
                assert!(
                    harness.query_by_label_contains("<").is_none(),
                    "{email:?}: a missing address drew something"
                );
                continue;
            }
            harness.get_by_label(&shown).click();
            harness.step();
            let opened = opened_urls(&harness);
            assert_eq!(opened, Vec::from_iter(url), "{email:?}");
        }
    }

    /// A side of the change with nothing in it is left out of the line.
    #[test]
    fn the_stats_line_leaves_out_an_empty_side() {
        const CASES: [((u64, u64, u64), &str); 3] = [
            ((1, 2, 0), "1 file changed, 2 insertions(+)"),
            ((3, 0, 1), "3 files changed, 1 deletion(-)"),
            ((2, 0, 0), "2 files changed"),
        ];
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        for ((files, insertions, deletions), line) in CASES {
            let stats = CommitStats {
                files,
                insertions,
                deletions,
            };
            let harness = egui_kittest::Harness::builder().build_ui(move |ui| {
                commit_stats_line(ui, stats, &palette);
            });
            let shown: String = harness
                .query_all_by_role(egui::accesskit::Role::Label)
                .filter_map(|node| node.value())
                .collect();
            assert_eq!(shown, line, "{stats:?}");
        }
    }

    #[test]
    fn only_plain_addresses_become_mail_links() {
        assert_eq!(
            mailto_url("ada.voss+git@miskatonic.test").as_deref(),
            Some("mailto:ada.voss+git@miskatonic.test")
        );
        for refused in [
            "a@b.com?bcc=attacker@evil.test&body=see",
            "a@b.com%0Abcc:evil@x.test",
            "a b@c.test",
            "a@b",
            "@b.test",
            "a@",
            "a@@b.test",
            "a@b..test",
            "\"quoted\"@b.test",
            "a@b.test\n",
            "ñ@b.test",
            "javascript:alert(1)//@b.test",
        ] {
            assert_eq!(mailto_url(refused), None, "{refused}");
        }
    }

    /// The screen asks every frame for what it shows, so that stays however
    /// old it is. The read asked for longest ago leaves.
    #[test]
    fn the_cache_forgets_the_read_asked_for_longest_ago() {
        let mut reads: Reads<usize, (), ()> = Reads::default();
        for key in 0..=MAX_ENTRIES {
            let (answer, receiver) = mpsc::channel();
            answer.send(Ok(())).expect("send");
            reads.want(key, ());
            reads.advance("stopped", |_, ()| Task::from_receiver(receiver));
            reads.advance("stopped", |_, ()| unreachable!("nothing is wanted"));
            reads.want(0, ());
        }
        assert_eq!(reads.entries.len(), MAX_ENTRIES);
        assert!(reads.cached(&0).is_some(), "the read on screen was dropped");
        assert!(reads.cached(&1).is_none(), "the oldest read is still kept");
    }

    impl Weight for () {}
    impl Weight for i32 {}

    /// An answer that weighs this much, in a cache that holds 60.
    #[derive(PartialEq)]
    struct Weighed(usize);

    impl Weight for Weighed {
        const BUDGET: usize = 60;

        fn weight(&self) -> usize {
            self.0
        }
    }

    /// Past their budget the reads asked for longest ago leave, and the one on
    /// screen stays even when it alone is over.
    #[test]
    fn the_cache_forgets_old_reads_past_their_weight() {
        // Reads 1, 2 and 3 weigh 10, 20 and 30. (case, asked for before the
        // one shown, shown, what the one shown grows to, stale, the ones kept)
        type Case = (&'static str, u8, u8, usize, bool, &'static [u8]);
        const CASES: [Case; 7] = [
            ("exactly at it", 1, 3, 30, false, &[1, 2, 3]),
            ("a little over", 2, 3, 31, false, &[2, 3]),
            ("well over", 2, 3, 45, false, &[3]),
            ("an old one asked for again", 1, 3, 45, false, &[1, 3]),
            ("the oldest on screen", 2, 1, 15, false, &[1, 2]),
            ("the oldest on screen, stale", 2, 1, 15, true, &[1, 2]),
            ("the one shown alone is over", 2, 1, 500, false, &[1]),
        ];
        for case @ (_, before, shown, grown, stale, kept) in CASES {
            let mut reads: Reads<u8, Weighed, ()> = Reads::default();
            for key in 1..=3 {
                reads.insert(key, State::Ready(Box::new(Weighed(usize::from(key) * 10))));
            }
            reads.want(before, ());
            reads.advance("stopped", |_, ()| unreachable!("nothing is wanted"));
            if stale {
                reads.refresh();
            }
            if let Some(Cached::Ready(answer)) = reads.cached_mut(&shown) {
                answer.0 = grown;
            }
            let (_answer, receiver) = mpsc::channel();
            reads.want(shown, ());
            reads.advance("stopped", |_, ()| Task::from_receiver(receiver));
            let left: Vec<u8> = (1..=3).filter(|key| reads.cached(key).is_some()).collect();
            assert_eq!(left, kept, "{case:?}");
            assert_eq!(reads.order.len(), kept.len(), "{case:?}");
        }
    }

    /// A failed read is asked again after a sync that worked, or once
    /// [`RETRY_FAILED`] has passed. Nothing else is dropped.
    #[test]
    fn a_failed_read_is_asked_again_after_a_good_sync_or_a_while() {
        let now = Instant::now();
        let long_ago = now
            .checked_sub(RETRY_FAILED + Duration::from_secs(1))
            .expect("the clock is past the retry delay");
        let failed = |at| State::Failed(String::new(), at);
        // (stored state, a good sync first, asked again)
        let cases = [
            (failed(now), false, false),
            (failed(long_ago), false, true),
            (failed(now), true, true),
        ];
        for (index, (state, synced, asked)) in cases.into_iter().enumerate() {
            let mut cache = HoverCache::default();
            let oid = "a".repeat(40);
            cache.insert(oid.clone(), state);
            if synced {
                cache.forget_failures();
            }
            cache.request(&oid);
            assert_eq!(cache.wanted.is_some(), asked, "case {index}");
            assert_eq!(cache.order.len(), cache.entries.len(), "case {index}");
        }
    }

    /// After a refresh every key is asked again, and one already read stays in
    /// view until its new answer lands. An answer asked for before it is
    /// dropped.
    #[test]
    fn a_refresh_asks_again_and_shows_the_old_answer_meanwhile() {
        // (case, stored state, shown after the refresh). `None` is a first
        // read still in flight.
        let cases = [
            ("read", Some(State::Ready(Box::new(1))), true),
            (
                "failed",
                Some(State::Failed(String::new(), Instant::now())),
                false,
            ),
            ("in flight", None, false),
        ];
        for (case, state, shown) in cases {
            let mut reads: Reads<u8, i32, ()> = Reads::default();
            let (old_answer, receiver) = mpsc::channel();
            if let Some(state) = state {
                reads.insert(7, state);
            } else {
                reads.inflight = Some((7, Task::from_receiver(receiver)));
            }
            reads.refresh();
            let _ = old_answer.send(Ok(1));

            let (new_answer, receiver) = mpsc::channel();
            reads.want(7, ());
            reads.advance("stopped", |_, ()| Task::from_receiver(receiver));
            assert_eq!(
                matches!(reads.cached(&7), Some(Cached::Ready(1))),
                shown,
                "{case:?}: while it is read again"
            );
            reads.want(7, ());
            assert!(reads.wanted.is_none(), "{case:?}: asked twice at once");
            new_answer.send(Ok(2)).expect("send");
            reads.advance("stopped", |_, ()| unreachable!("nothing is wanted"));
            assert!(
                matches!(reads.cached(&7), Some(Cached::Ready(2))),
                "{case:?}"
            );
            reads.want(7, ());
            assert!(
                reads.wanted.is_none(),
                "{case:?}: a fresh answer is asked again"
            );
        }
    }

    #[test]
    fn only_the_newest_request_waits_while_one_is_running() {
        let mut cache = HoverCache::default();
        let (sender, receiver) = mpsc::channel();
        cache.inflight = Some(("a".repeat(40), Task::from_receiver(receiver)));
        let _keep = sender;
        cache.request(&"a".repeat(40));
        assert_eq!(cache.wanted, None);
        cache.request(&"b".repeat(40));
        cache.request(&"c".repeat(40));
        assert_eq!(cache.wanted, Some(("c".repeat(40), ())));
    }
}
