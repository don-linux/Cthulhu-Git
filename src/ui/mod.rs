//! The window: a home screen, a repository view, and a settings screen.
//!
//! On launch, a folder passed on the command line opens first, then the last
//! repository from the settings, otherwise the home screen shows. Every open
//! runs on a worker; at launch the window waits a moment for it, so a quick
//! open is the first frame. The history graph follows on another worker.
//! Settings are described in `docs/SETTINGS.md`, themes in `docs/THEMES.md`,
//! bundled faces in `docs/FONTS.md`.

#[cfg(test)]
mod app_tests;
mod avatars;
mod changes;
mod folder_picker;
mod fonts;
mod github_auth;
mod history;
#[cfg(test)]
mod history_tests;
mod home;
mod hover;
mod icons;
#[cfg(test)]
mod network_tests;
mod repo_view;
#[cfg(test)]
mod repo_view_tests;
mod settings;
mod task;
mod terminal;
#[cfg(test)]
mod test_support;
pub mod theme;
mod widgets;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cthulhu_git::git::{
    self, Branch, CommitDetail, Git, GitError, GraphCandidate, GraphTip, Head, HistoryGraph,
    RepoInfo,
};
use cthulhu_git::github::{self as gh, GitHubRepo};
use cthulhu_git::settings::{HistoryColumns, Settings, SettingsError};
use eframe::egui;

use avatars::AvatarService;
use folder_picker::FolderPicker;
use github_auth::GitHubAuth;

/// Newest commits read for the branch graph; the view says when there are more.
const HISTORY_LIMIT: usize = 1000;

/// How long launch waits for the first open while eframe keeps the window
/// hidden. A quick open is installed by then, so the first frame is the
/// repository, not Home. Counting the commits of many branches in a long
/// history takes seconds, and a window hidden that long looks like a launch
/// that failed: it shows Home opening the folder instead.
const STARTUP_OPEN_WAIT: Duration = Duration::from_secs(1);

pub struct OpenedRepo {
    pub info: RepoInfo,
    pub graph: HistoryGraph,
    /// Tips the displayed graph was built from.
    pub graph_selection: Vec<GraphTip>,
    /// Last selection asked of git. After a failure it stays, so the next
    /// frame does not ask again until the checkboxes change.
    pub graph_requested: Vec<GraphTip>,
    /// Why the last history load failed, until one succeeds. A success
    /// clears the banner only while it still says this.
    pub history_failure: Option<String>,
    /// Why the repository could not be read again, until it can.
    pub read_failure: Option<String>,
    /// Full hash when HEAD is detached. That commit stays in the graph.
    pub detached_oid: Option<String>,
    pub branches: Vec<ListedBranch>,
    pub latest: Option<CommitDetail>,
    /// New on every open, so the history starts scrolled to the top each time.
    pub view_id: egui::Id,
    /// Shell for this repository. `None` until the terminal strip is shown.
    pub terminal: Option<terminal::Terminal>,
    /// The GitHub repository behind `upstream`, `origin` or the first GitHub
    /// remote, for avatars and links.
    pub github: Option<GitHubRepo>,
    /// Commit details read for the history hover.
    pub hover: hover::HoverCache,
    /// Patches for the changes modal. Kept across opens of the same file.
    pub diffs: changes::DiffCache,
    /// The file list and diff, when View changes is open.
    pub changes: Option<changes::Changes>,
}

/// A local branch and whether it is drawn in the history graph.
pub struct ListedBranch {
    pub branch: Branch,
    pub checked: bool,
}

/// Run again on the file's settings when the save it came with failed.
type SettingsChange = Box<dyn Fn(&mut Settings)>;

/// What a screen asks the app to do after drawing itself.
pub enum Action {
    Browse,
    Open(PathBuf),
    /// Take a repository off the Home recents.
    ForgetRecent(PathBuf),
    Home,
    OpenSettings,
    CloseSettings,
    ToggleBranchesSidebar,
    ToggleDetailSidebar,
    ToggleTerminal,
    SetUiFont(Option<String>),
    SetTerminalFont(Option<String>),
    /// The local branch whose upstream is fetched.
    Fetch(String),
    Pull,
    /// Local branch to check out. The name is the short ref, unchanged.
    Checkout(String),
    /// Read the repository again without running a command: the user left the
    /// terminal, where a command may have changed it.
    Reload,
    SetHistoryColumns(HistoryColumns),
    SetAuthorAvatars(bool),
}

/// Why the folder button is disabled while a dialog or an open is running.
const FOLDER_BUSY: &str = "A folder is already being opened.";

/// A fetch, pull, or branch switch running against the open repository.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SyncKind {
    Fetch,
    Pull,
    Checkout,
}

impl SyncKind {
    /// Why a control that would leave the repository is disabled meanwhile.
    fn wait(self) -> &'static str {
        match self {
            Self::Fetch => "Wait for the fetch to finish.",
            Self::Pull => "Wait for the pull to finish.",
            Self::Checkout => "Wait for the branch switch to finish.",
        }
    }
}

enum Screen {
    Home,
    Repo(Box<OpenedRepo>),
}

type OpenResult = Result<Refreshed, GitError>;

struct Opening {
    path: PathBuf,
    receiver: Receiver<OpenResult>,
}

/// Why a worker gave the window no answer it can use.
#[derive(Debug, thiserror::Error)]
enum JobError {
    #[error(transparent)]
    Git(#[from] GitError),
    /// The worker ended without an answer. The text names the worker.
    #[error("{0}")]
    Stopped(&'static str),
}

/// One home-screen scan. Dropping it disconnects the worker, which stops
/// after the git command it is already in.
struct GlanceScan {
    /// One `Err` instead of any glance when git could not be run.
    receiver: Receiver<Result<GlanceMsg, GitError>>,
}

struct GlanceMsg {
    path: PathBuf,
    glance: home::Glance,
}

pub struct CthulhuApp {
    settings: Settings,
    /// `None` when the OS reports no home folder; settings are then not saved.
    settings_path: Option<PathBuf>,
    /// Why the settings file was not read at startup. A missing file still
    /// counts as read. While this is set nothing is written, so the next
    /// action cannot replace the user's file with defaults, and Home and
    /// Settings say so on a line that nothing clears.
    settings_unread: Option<String>,
    /// Changes whose save failed, each with the message it left on the banner.
    unsaved: Vec<(SettingsChange, String)>,
    screen: Screen,
    opening: Option<Opening>,
    picker: Option<FolderPicker>,
    error: Option<String>,
    opened_count: u64,
    /// Covers the current screen. A repository underneath stays open.
    settings_open: bool,
    fonts: fonts::FontService,
    /// Shell drawn on the Terminal settings page. Separate from the repository
    /// terminal so the preview size does not resize that session. Dropped when
    /// settings closes; not saved.
    font_preview: Option<terminal::Terminal>,
    graph_load: Option<GraphLoad>,
    sync_job: Option<SyncJob>,
    avatars: AvatarService,
    github: GitHubAuth,
    /// `git --version` for the About page, or why it could not be read.
    /// `None` until Settings has asked. A failure is asked again the next
    /// time Settings opens: the user may have fixed git meanwhile.
    git_version: Option<Result<String, JobError>>,
    git_probe: Option<Receiver<Result<String, GitError>>>,
    /// Branch and latest commit for the recent list. Missing means the scan
    /// has not reported that path yet.
    glances: HashMap<PathBuf, home::Glance>,
    /// Paths the current or previous home scan was started with, in order.
    glance_paths: Vec<PathBuf>,
    glance_scan: Option<GlanceScan>,
    /// Why the Home scan could not run git. Home says it once; the cards
    /// then show no facts rather than each one "Can't read".
    glance_git_error: Option<String>,
    /// The previous frame was Home. Returning to it scans again.
    was_home: bool,
}

/// Downloaded avatars, beside the settings in the per-user cache folder.
fn avatar_cache_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "don-linux", "cthulhu-git")
        .map(|dirs| dirs.cache_dir().join("avatars"))
}

/// Seconds since the Unix epoch, or 0 on a clock set before it.
fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

impl CthulhuApp {
    /// `settings_path` is `Settings::default_path()` in the app. `None` (no
    /// home folder) runs on the defaults and never saves.
    pub fn new(
        ctx: &egui::Context,
        command_line: Option<PathBuf>,
        settings_path: Option<PathBuf>,
    ) -> Self {
        let (settings, settings_unread) =
            loaded_settings(settings_path.as_deref().map(Settings::load_from));
        theme::apply(ctx, theme::resolve(settings.theme.as_deref()));
        let mut fonts = fonts::FontService::default();
        fonts.sync(
            ctx,
            settings.ui_font.as_deref(),
            settings.terminal_font.as_deref(),
        );

        // The last repository is a root saved earlier; a folder on the command
        // line may be anywhere inside one.
        let startup = match command_line {
            Some(path) => Some((path, false)),
            None => settings.last_repository.clone().map(|root| (root, true)),
        };
        // Tests never reach the network.
        let avatars = if cfg!(test) {
            AvatarService::disabled()
        } else {
            AvatarService::new(avatar_cache_dir(), settings.author_avatars)
        };
        let mut github = GitHubAuth::new(
            Arc::new(gh::UreqTransport::default()),
            |name| std::env::var_os(name),
            gh::Keychain::new(gh::SystemKeychain),
        );
        // Only a user who saved a token ever reaches the keychain.
        if settings.github_token_in_keyring {
            github.load(ctx);
        }
        let mut app = Self {
            settings,
            settings_path,
            settings_unread,
            unsaved: Vec::new(),
            screen: Screen::Home,
            opening: None,
            picker: None,
            error: None,
            opened_count: 0,
            settings_open: false,
            fonts,
            font_preview: None,
            graph_load: None,
            sync_job: None,
            avatars,
            github,
            git_version: None,
            git_probe: None,
            glances: HashMap::new(),
            glance_paths: Vec::new(),
            glance_scan: None,
            glance_git_error: None,
            was_home: false,
        };
        if let Some((path, saved)) = startup {
            app.open(ctx, path, saved);
            app.poll_opening(ctx, STARTUP_OPEN_WAIT);
        }
        app
    }

    /// One `git --version` when Settings opens. A later visit reuses an answer;
    /// a failure is asked again (`Action::OpenSettings` clears it).
    fn ensure_git_version(&mut self, ctx: &egui::Context) {
        if self.git_version.is_some() || self.git_probe.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let answer = Git::discover().map(|git| git.version.to_string());
            let _ = sender.send(answer);
            ctx.request_repaint();
        });
        self.git_probe = Some(receiver);
    }

    fn poll_git_version(&mut self) {
        let Some(probe) = &self.git_probe else {
            return;
        };
        let answer = match probe.try_recv() {
            Ok(answer) => answer.map_err(JobError::from),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err(JobError::Stopped("The Git check stopped unexpectedly."))
            }
        };
        self.git_version = Some(answer);
        self.git_probe = None;
    }

    /// Starts a scan when Home appears or the recent list changes. Repos are
    /// read one after another on one thread, and each result repaints.
    fn sync_glances(&mut self, ctx: &egui::Context) {
        self.poll_glances();
        let on_home = matches!(self.screen, Screen::Home);
        let entered = on_home && !self.was_home;
        self.was_home = on_home;
        if !on_home {
            return;
        }
        if !entered && self.settings.recent_repositories == self.glance_paths {
            return;
        }
        self.start_glance(ctx);
    }

    fn start_glance(&mut self, ctx: &egui::Context) {
        let paths = self.settings.recent_repositories.clone();
        self.glances.clear();
        self.glance_git_error = None;
        self.glance_paths.clone_from(&paths);
        // Drop the previous receiver before the new thread starts, so the old
        // worker notices and does not keep reading after the list changed.
        self.glance_scan = None;
        if paths.is_empty() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || scan_glances(paths, sender, ctx));
        self.glance_scan = Some(GlanceScan { receiver });
    }

    fn poll_glances(&mut self) {
        let Some(scan) = &self.glance_scan else {
            return;
        };
        let mut incoming = Vec::new();
        let mut disconnected = false;
        loop {
            match scan.receiver.try_recv() {
                Ok(msg) => incoming.push(msg),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if disconnected {
            self.glance_scan = None;
        }
        // `start_glance` drops the receiver of a list it replaces, so every
        // message is about `glance_paths`.
        for msg in incoming {
            match msg {
                Ok(msg) => {
                    self.glances.insert(msg.path, msg.glance);
                }
                Err(error) => self.glance_git_error = Some(error.to_string()),
            }
        }
    }

    fn poll_github(&mut self, ctx: &egui::Context) {
        for change in self.github.poll(ctx) {
            self.apply_github_change(change);
        }
    }

    fn apply_github_change(&mut self, change: github_auth::Change) {
        match change {
            github_auth::Change::Token(token) => self.avatars.set_token(token),
            github_auth::Change::InKeychain(stored) => {
                if self.settings.github_token_in_keyring != stored {
                    self.update_settings(move |settings| {
                        settings.github_token_in_keyring = stored;
                    });
                }
            }
        }
    }

    /// Chrome runs on a worker thread: blocking the UI thread would freeze the
    /// window. The history graph is a second worker, started once this open
    /// has installed the repository. Until then the repository on screen, if
    /// any, keeps its own load: the open may fail. `saved` is passed on to
    /// [`load`].
    fn open(&mut self, ctx: &egui::Context, path: PathBuf, saved: bool) {
        // Settings has a folder button too. The repository, or why it did not
        // open, is what the user looks for next, not the settings it covers.
        self.close_settings();
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        let worker_path = path.clone();
        thread::spawn(move || {
            let _ = sender.send(load(&worker_path, saved));
            ctx.request_repaint();
        });
        self.opening = Some(Opening { path, receiver });
    }

    fn close_settings(&mut self) {
        self.settings_open = false;
        self.font_preview = None;
    }

    /// Installs the open's result if it arrives within `wait`.
    fn poll_opening(&mut self, ctx: &egui::Context, wait: Duration) {
        let Some(opening) = &self.opening else {
            return;
        };
        let result = match opening.receiver.recv_timeout(wait) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => return,
            Err(RecvTimeoutError::Disconnected) => {
                // A worker that died says nothing about the folder: it stays
                // the last repository.
                self.opening = None;
                self.note_error("Opening stopped unexpectedly. Try again.");
                return;
            }
        };
        let Some(opening) = self.opening.take() else {
            return;
        };
        if self.finish_open(&opening.path, result) {
            self.start_open_graph(ctx);
        }
    }

    /// Installs the repository. A failed open shows its error on the screen
    /// it was started from: Home at launch, or the repository still open, so
    /// a folder that is not a repository does not cost the user that one.
    ///
    /// The history graph is not part of this result. A later log failure stays
    /// on the repository screen and keeps `last_repository`.
    fn finish_open(&mut self, path: &Path, result: OpenResult) -> bool {
        match result {
            Ok(refreshed) => {
                // The history of the repository it replaces is not waited for.
                self.graph_load = None;
                let root = refreshed.info.root.clone();
                self.update_settings(move |settings| settings.remember_repository(&root));
                self.opened_count += 1;
                self.screen = Screen::Repo(Box::new(OpenedRepo {
                    info: refreshed.info,
                    // Empty until the history worker reports. Filling
                    // `graph_selection` would make `sync_graph` treat this
                    // blank graph as the answer, and filling `graph_requested`
                    // would latch a failure before the load starts.
                    graph: HistoryGraph::default(),
                    graph_selection: Vec::new(),
                    graph_requested: Vec::new(),
                    history_failure: None,
                    read_failure: None,
                    detached_oid: refreshed.detached_oid,
                    branches: refreshed
                        .branches
                        .into_iter()
                        .map(|branch| ListedBranch {
                            checked: checked_when_opened(&branch),
                            branch,
                        })
                        .collect(),
                    latest: refreshed.latest,
                    view_id: egui::Id::unique(("repo-view", self.opened_count)),
                    terminal: None,
                    github: refreshed.github,
                    hover: hover::HoverCache::default(),
                    diffs: changes::DiffCache::default(),
                    changes: None,
                }));
                self.clear_error();
                true
            }
            Err(error) => {
                self.note_error(&error.to_string());
                // Only a folder that is gone, or no longer holds a repository,
                // is forgotten. Git missing, slow or failing on it says nothing
                // about the folder, and neither does a `.git` it cannot read or
                // use: the next launch should try it again.
                let gone = match error {
                    GitError::NotADirectory(_) => true,
                    GitError::NotARepository(_) => !git::still_holds_a_repository(path),
                    _ => false,
                };
                if gone && self.settings.last_repository.as_deref() == Some(path) {
                    let path = path.to_owned();
                    self.update_settings(move |settings| {
                        if settings.last_repository.as_ref() == Some(&path) {
                            settings.forget_last_repository();
                        }
                    });
                }
                false
            }
        }
    }

    /// One history worker for the repository just installed, when it has commits.
    ///
    /// No tips means an unborn repository, so the center stays "No commits yet."
    fn start_open_graph(&mut self, ctx: &egui::Context) {
        let tips = {
            let Screen::Repo(repo) = &self.screen else {
                return;
            };
            selected_tips(&repo.branches, repo.detached_oid.as_deref())
        };
        if tips.is_empty() {
            return;
        }
        self.start_graph_load(ctx, tips);
    }

    fn poll_picker(&mut self, ctx: &egui::Context) {
        let Some(choice) = self.picker.as_ref().and_then(FolderPicker::poll) else {
            return;
        };
        self.picker = None;
        if let Some(path) = choice {
            self.open(ctx, path, false);
        }
    }

    /// Applies `change` to the settings file as it is now and adopts the result.
    ///
    /// Another window may have saved since this one read the file. Writing
    /// this window's own copy would bring back what the other one changed.
    /// A file that cannot be read is not written. A failed load at startup
    /// (`settings_unread`) never writes. A failed save keeps the app running:
    /// the message joins any current error, and the change goes in with the
    /// next save that works, since that one starts from the file again.
    fn update_settings(&mut self, change: impl Fn(&mut Settings) + 'static) {
        let path = self.settings_path.as_ref();
        let Some(path) = path.filter(|_| self.settings_unread.is_none()) else {
            change(&mut self.settings);
            return;
        };
        let saved = Settings::load_from(path).and_then(|mut current| {
            for (earlier, _) in &self.unsaved {
                earlier(&mut current);
            }
            change(&mut current);
            current.save_to(path)?;
            Ok(current)
        });
        match saved {
            Ok(current) => {
                self.settings = current;
                // Another window may have turned avatars off in the file.
                self.avatars.set_enabled(self.settings.author_avatars);
                for (_, message) in std::mem::take(&mut self.unsaved) {
                    self.drop_error(&message);
                }
            }
            Err(error) => {
                change(&mut self.settings);
                let message = error.to_string();
                self.note_error(&message);
                self.unsaved.push((Box::new(change), message));
            }
        }
    }

    fn go_home(&mut self) {
        self.close_settings();
        self.screen = Screen::Home;
        self.clear_error();
    }

    /// Clears the banner for what the user does next, but keeps what is still
    /// true: a change not saved yet, and why the repository on screen could
    /// not be read.
    fn clear_error(&mut self) {
        self.error = None;
        let mut lasting: Vec<String> = self.unsaved.iter().map(|(_, said)| said.clone()).collect();
        if let Screen::Repo(repo) = &self.screen {
            lasting.extend(
                repo.read_failure
                    .iter()
                    .chain(&repo.history_failure)
                    .cloned(),
            );
        }
        for message in lasting {
            self.note_error(&message);
        }
    }

    /// Swaps what the last try of a read left on the banner for what this one
    /// says. The rest stays: it may be the only place that names the commits a
    /// switch left behind.
    fn replace_error(&mut self, stale: Option<&str>, message: Option<&str>) {
        if let Some(stale) = stale {
            self.drop_error(stale);
        }
        if let Some(message) = message {
            self.note_error(message);
        }
    }

    /// Takes `message` off the banner, and leaves what else it says.
    fn drop_error(&mut self, message: &str) {
        let Some(error) = self.error.take() else {
            return;
        };
        let rest = format!("\n{error}\n").replacen(&format!("\n{message}\n"), "\n", 1);
        let rest = rest.trim_matches('\n');
        self.error = (!rest.is_empty()).then(|| rest.to_owned());
    }

    /// Adds `message` to the banner, unless it already says it: every
    /// change retries the save, and the same failure would pile up.
    fn note_error(&mut self, message: &str) {
        self.error = Some(match self.error.take() {
            Some(previous) if format!("\n{previous}\n").contains(&format!("\n{message}\n")) => {
                previous
            }
            Some(previous) => format!("{previous}\n{message}"),
            None => message.to_owned(),
        });
    }

    /// One folder dialog at a time, and none while a repository opens. A
    /// refused click leaves the error on screen. `open_dialog` gets the
    /// folder the dialog starts in.
    fn browse(&mut self, open_dialog: impl FnOnce(Option<&Path>) -> FolderPicker) {
        if self.picker.is_some() || self.opening.is_some() {
            return;
        }
        self.clear_error();
        self.picker = Some(open_dialog(self.browse_start()));
    }

    /// The folder dialog starts next to the most recent repository.
    fn browse_start(&self) -> Option<&Path> {
        self.settings
            .recent_repositories
            .first()
            .and_then(|recent| recent.parent())
    }
}

/// Settings kept after startup, and why a later save may not write them.
///
/// `None` is "no home folder". `Err` is a file that could not be read or
/// parsed: the window says why and keeps the defaults in memory, and the
/// file is left as it is.
fn loaded_settings(loaded: Option<Result<Settings, SettingsError>>) -> (Settings, Option<String>) {
    match loaded {
        Some(Ok(settings)) => (settings, None),
        Some(Err(error)) => (Settings::default(), Some(error.to_string())),
        None => (
            Settings::default(),
            Some("No home folder was found, so settings will not be saved.".to_owned()),
        ),
    }
}

impl eframe::App for CthulhuApp {
    fn on_exit(&mut self) {
        let repo = match &mut self.screen {
            Screen::Repo(repo) => repo.terminal.take(),
            Screen::Home => None,
        };
        let preview = self.font_preview.take();
        terminal::close_all(repo.into_iter().chain(preview), Duration::from_secs(2));
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.poll_opening(ui.ctx(), Duration::ZERO);
        self.poll_graph();
        self.poll_sync(ui.ctx());
        self.poll_picker(ui.ctx());
        self.poll_github(ui.ctx());
        self.avatars.poll(ui.ctx());
        self.fonts.sync(
            ui.ctx(),
            self.settings.ui_font.as_deref(),
            self.settings.terminal_font.as_deref(),
        );
        if self.settings_open {
            self.ensure_git_version(ui.ctx());
        }
        self.poll_git_version();
        self.sync_glances(ui.ctx());

        let syncing = self.sync_for_open_repo();
        let history_loading = self.history_loading();
        let actions = if self.settings_open {
            // The repository stays underneath. Keep the shell alive and take
            // keystrokes away from the hidden terminal.
            if let Screen::Repo(repo) = &mut self.screen {
                let ended = terminal::service(ui.ctx(), &mut repo.terminal);
                let left = terminal::surrender_focus(ui.ctx(), &mut repo.terminal, repo.view_id);
                if ended || left {
                    self.start_sync(ui.ctx(), SyncCommand::Reload);
                }
            }
            let cwd = match &self.screen {
                Screen::Repo(repo) => Some(repo.info.root.clone()),
                Screen::Home => None,
            };
            terminal::service(ui.ctx(), &mut self.font_preview);
            // Settings asked above, so no answer yet means it is on its way.
            let git_label = match &self.git_version {
                Some(Ok(answer)) => answer.clone(),
                Some(Err(error)) => error.to_string(),
                None => "Checking…".to_owned(),
            };
            let view = settings::SettingsView {
                author_avatars: self.settings.author_avatars,
                api_status: self.avatars.api_status(),
                busy: self.opening.is_some() || self.picker.is_some(),
                syncing,
                settings_unread: self.settings_unread.clone(),
                error: self.error.clone(),
                about: settings::AboutInfo::current(&git_label),
            };
            settings::show(
                ui,
                self.settings.ui_font.as_deref(),
                self.settings.terminal_font.as_deref(),
                &mut self.font_preview,
                cwd.as_deref(),
                &view,
                &mut self.github,
            )
        } else {
            match &mut self.screen {
                Screen::Home => home::show(
                    ui,
                    &home::HomeState {
                        recent: &self.settings.recent_repositories,
                        glances: &self.glances,
                        busy: self.opening.is_some() || self.picker.is_some(),
                        opening: self.opening.as_ref().map(|opening| opening.path.as_path()),
                        error: self.error.as_deref(),
                        no_git: self.glance_git_error.as_deref(),
                        settings_unread: self.settings_unread.as_deref(),
                    },
                )
                .into_iter()
                .collect(),
                Screen::Repo(repo) => repo_view::show(
                    ui,
                    repo,
                    &repo_view::ViewState {
                        error: self.error.as_deref(),
                        branches_open: !self.settings.history_sidebar_hidden,
                        detail_open: !self.settings.detail_sidebar_hidden,
                        terminal_open: !self.settings.terminal_hidden,
                        syncing,
                        columns: self.settings.history_columns,
                        history_loading,
                        busy: self.opening.is_some() || self.picker.is_some(),
                    },
                    &mut self.avatars,
                ),
            }
        };

        for action in actions {
            match action {
                Action::Browse => {
                    self.browse(|start| FolderPicker::open(ui.ctx(), frame, start));
                }
                Action::Open(path) => {
                    self.clear_error();
                    // A card names a root that opened before.
                    self.open(ui.ctx(), path, true);
                }
                Action::ForgetRecent(path) => {
                    self.update_settings(move |settings| settings.forget_recent(&path));
                }
                Action::Home => self.go_home(),
                Action::OpenSettings => {
                    self.settings_open = true;
                    if matches!(self.git_version, Some(Err(_))) {
                        self.git_version = None;
                    }
                }
                Action::CloseSettings => self.close_settings(),
                Action::ToggleBranchesSidebar => {
                    let hidden = !self.settings.history_sidebar_hidden;
                    self.update_settings(move |settings| settings.history_sidebar_hidden = hidden);
                }
                Action::ToggleDetailSidebar => {
                    let hidden = !self.settings.detail_sidebar_hidden;
                    self.update_settings(move |settings| settings.detail_sidebar_hidden = hidden);
                }
                Action::ToggleTerminal => {
                    let hidden = !self.settings.terminal_hidden;
                    self.update_settings(move |settings| {
                        settings.terminal_hidden = hidden;
                        if !hidden {
                            settings.detail_sidebar_hidden = false;
                        }
                    });
                }
                Action::SetUiFont(name) => {
                    self.update_settings(move |settings| settings.set_ui_font(name.clone()));
                }
                Action::SetTerminalFont(name) => {
                    self.update_settings(move |settings| settings.set_terminal_font(name.clone()));
                }
                Action::Fetch(branch) => {
                    self.start_sync(ui.ctx(), SyncCommand::Fetch(branch));
                }
                Action::Pull => {
                    self.start_sync(ui.ctx(), SyncCommand::Pull);
                }
                Action::Checkout(name) => {
                    self.start_sync(ui.ctx(), SyncCommand::Checkout(name));
                }
                Action::Reload => {
                    self.start_sync(ui.ctx(), SyncCommand::Reload);
                }
                Action::SetHistoryColumns(columns) => {
                    let columns = columns.normalized();
                    if self.settings.history_columns != columns {
                        self.update_settings(move |settings| settings.history_columns = columns);
                    }
                }
                Action::SetAuthorAvatars(on) => {
                    self.avatars.set_enabled(on);
                    self.update_settings(move |settings| settings.author_avatars = on);
                }
            }
        }
        self.sync_graph(ui.ctx());
    }
}

struct Refreshed {
    info: RepoInfo,
    branches: Vec<Branch>,
    latest: Option<CommitDetail>,
    detached_oid: Option<String>,
    github: Option<GitHubRepo>,
}

/// One repository at a time. A dropped receiver stops the loop; the git
/// command already running is left to finish under its own time limit.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the worker thread owns the sender and the egui context until the scan ends"
)]
fn scan_glances(
    paths: Vec<PathBuf>,
    sender: Sender<Result<GlanceMsg, GitError>>,
    ctx: egui::Context,
) {
    let git = match Git::discover() {
        Ok(git) => git,
        Err(error) => {
            let _ = sender.send(Err(error));
            ctx.request_repaint();
            return;
        }
    };
    for path in paths {
        let glance = match git::glance(&git, &path) {
            Ok(ready) => home::Glance::Ready(ready),
            Err(_) => home::Glance::Unreadable,
        };
        if sender.send(Ok(GlanceMsg { path, glance })).is_err() {
            break;
        }
        ctx.request_repaint();
    }
}

/// Repository chrome. The history graph is not built here, so a log failure
/// does not reject the open or forget the repository.
/// A `saved` path is a root that opened before, and must still be one (see
/// [`git::inspect_root`]). Any other may be a folder inside the repository.
fn load(path: &Path, saved: bool) -> OpenResult {
    let git = Git::discover()?;
    let info = if saved {
        git::inspect_root(&git, path)?
    } else {
        git::inspect(&git, path)?
    };
    read_repo(&git, info)
}

/// Branches and the latest commit of the repository `info` found, without
/// rebuilding the graph.
fn read_repo(git: &Git, info: git::RepoInfo) -> OpenResult {
    let branches = git::branches(git, &info.root, &info.head)?;
    let latest = git::latest_commit(git, &info.root, &info.head)?;
    let detached_oid = match &info.head {
        Head::Detached { .. } => Some(git::head_commit_oid(git, &info.root)?),
        Head::Branch(_) | Head::Unborn(_) => None,
    };
    // Remotes only enable avatars and links, so an unreadable config is not an error.
    let github = git::remotes(git, &info.root)
        .ok()
        .and_then(|remotes| gh::github_repo(&remotes));
    Ok(Refreshed {
        info,
        branches,
        latest,
        detached_oid,
        github,
    })
}

enum SyncCommand {
    Fetch(String),
    Pull,
    Checkout(String),
    Reload,
}

impl SyncCommand {
    /// What the bar shows while it runs. A reload shows nothing.
    fn kind(&self) -> Option<SyncKind> {
        match self {
            Self::Fetch(_) => Some(SyncKind::Fetch),
            Self::Pull => Some(SyncKind::Pull),
            Self::Checkout(_) => Some(SyncKind::Checkout),
            Self::Reload => None,
        }
    }
}

struct SyncJob {
    view_id: egui::Id,
    /// `None` for a reload, which keeps the controls enabled and which a
    /// command replaces: the command reads the repository again anyway.
    kind: Option<SyncKind>,
    receiver: Receiver<SyncOutcome>,
    /// A reload was asked for while this job ran. The shell may have changed
    /// the repository after the job read it, so one more starts when it lands.
    reread: bool,
}

/// The command's own result and the repository as it is afterwards.
///
/// A failed command can still have changed the repository: a pull fetches
/// before it refuses, and a failing `post-checkout` hook runs after HEAD has
/// moved. So the repository is read again either way.
struct SyncOutcome {
    /// `Ok` carries what git warned about while succeeding.
    command: Result<Option<String>, JobError>,
    /// `None` when git could not be run or the worker stopped.
    refreshed: Option<Result<Refreshed, GitError>>,
}

fn run_sync(root: &Path, command: &SyncCommand) -> SyncOutcome {
    let git = match Git::discover() {
        Ok(git) => git,
        Err(error) => {
            return SyncOutcome {
                command: Err(error.into()),
                refreshed: None,
            };
        }
    };
    let result = match &command {
        SyncCommand::Fetch(branch) => git::fetch(&git, root, branch).map(|()| None),
        SyncCommand::Pull => git::pull_ff_only(&git, root).map(|()| None),
        SyncCommand::Checkout(name) => {
            git::switch_branch(&git, root, name).map(|stderr| left_behind(&stderr))
        }
        SyncCommand::Reload => Ok(None),
    };
    SyncOutcome {
        command: result.map_err(JobError::from),
        refreshed: Some(git::inspect_root(&git, root).and_then(|info| read_repo(&git, info))),
    }
}

/// Git's whole report when a switch left commits that no branch reaches.
/// Those commits drop out of the graph, and the hash in this text is the only
/// way back to them short of the reflog.
fn left_behind(stderr: &str) -> Option<String> {
    stderr
        .lines()
        .any(|line| line.starts_with("Warning: you are leaving "))
        .then(|| stderr.trim_end().to_owned())
}

/// The branch that is checked the first time a repository opens.
///
/// Every other branch starts off, so the graph is one line until the user
/// marks more. A branch that appears later, after fetch or pull, stays off too.
fn checked_when_opened(branch: &Branch) -> bool {
    branch.current
}

/// Keeps the sidebar checkboxes. A branch that was not in the list yet stays
/// unchecked, so a fetch does not pull it into the graph.
fn apply_refresh(repo: &mut OpenedRepo, refreshed: Refreshed) {
    let previous = std::mem::take(&mut repo.branches);
    repo.info = refreshed.info;
    repo.latest = refreshed.latest;
    repo.detached_oid = refreshed.detached_oid;
    repo.github = refreshed.github;
    repo.branches = refreshed
        .branches
        .into_iter()
        .map(|branch| {
            let checked = previous
                .iter()
                .find(|listed| listed.branch.name == branch.name)
                .is_some_and(|listed| listed.checked);
            ListedBranch { branch, checked }
        })
        .collect();
}

/// Checked branches that have commits, in sidebar order, plus detached HEAD.
///
/// Colors and the principal lane come from [`git::graph_tips`], which the
/// branch list uses as well.
fn selected_tips(branches: &[ListedBranch], detached_oid: Option<&str>) -> Vec<GraphTip> {
    let candidates: Vec<GraphCandidate<'_>> = branches
        .iter()
        .map(|listed| GraphCandidate {
            name: listed.branch.name.as_str(),
            oid: listed.branch.oid.as_deref(),
            current: listed.branch.current,
            committer_time: listed.branch.committer_time,
            checked: listed.checked,
        })
        .collect();
    git::graph_tips(&candidates, detached_oid)
}

/// The history read for the repository on screen. Opening another one or going
/// Home drops it; unchecking its branches does not (see `sync_graph`).
struct GraphLoad {
    selection: Vec<GraphTip>,
    receiver: Receiver<Result<HistoryGraph, GitError>>,
}

impl CthulhuApp {
    /// A load still running after the last branch was unchecked has nothing to
    /// show.
    fn history_loading(&self) -> bool {
        let Screen::Repo(repo) = &self.screen else {
            return false;
        };
        self.graph_load.is_some()
            && !selected_tips(&repo.branches, repo.detached_oid.as_deref()).is_empty()
    }

    fn sync_for_open_repo(&self) -> Option<SyncKind> {
        let Screen::Repo(repo) = &self.screen else {
            return None;
        };
        self.sync_job
            .as_ref()
            .and_then(|job| (job.view_id == repo.view_id).then_some(job.kind)?)
    }

    fn start_sync(&mut self, ctx: &egui::Context, command: SyncCommand) {
        let Screen::Repo(repo) = &self.screen else {
            return;
        };
        let kind = command.kind();
        // One job per repository. A running reload gives way to a command. A
        // reload waits for whatever runs: leaving the terminal again and again
        // does not pile up reads.
        if let Some(job) = &mut self.sync_job
            && job.view_id == repo.view_id
        {
            if kind.is_none() {
                job.reread = true;
                return;
            }
            if job.kind.is_some() {
                return;
            }
        }
        let view_id = repo.view_id;
        let root = repo.info.root.clone();
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = run_sync(&root, &command);
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        // A reload is not something the user asked for: the banner stays.
        if kind.is_some() {
            self.clear_error();
        }
        self.sync_job = Some(SyncJob {
            view_id,
            kind,
            receiver,
            reread: false,
        });
    }

    /// Applies a finished sync. A result for a repository that is no longer
    /// on screen is dropped.
    ///
    /// The repository read afterwards is applied even when the command failed.
    /// The banner gets the command's error, or the warning git gave while
    /// succeeding, and then why the read failed, which the next read that
    /// works takes off.
    fn poll_sync(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.sync_job else {
            return;
        };
        let outcome = match job.receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => SyncOutcome {
                command: Err(JobError::Stopped(
                    "The Git command stopped unexpectedly. Try again.",
                )),
                refreshed: None,
            },
        };
        let Some(job) = self.sync_job.take() else {
            return;
        };
        let Screen::Repo(repo) = &mut self.screen else {
            return;
        };
        if repo.view_id != job.view_id {
            return;
        }
        let read_again = outcome.refreshed.is_some();
        let read_error = match outcome.refreshed {
            Some(Ok(refreshed)) => {
                let head_before = repo.info.head.clone();
                apply_refresh(repo, refreshed);
                // A switch that moved HEAD, here or in the terminal, shows the
                // branch it landed on, whatever the command itself reported.
                if repo.info.head != head_before {
                    for listed in &mut repo.branches {
                        if listed.branch.current {
                            listed.checked = true;
                        }
                    }
                }
                None
            }
            Some(Err(error)) => Some(error.to_string()),
            None => None,
        };
        // A commit may have a new tag, and what a hover, a diff or the history
        // failed on, such as an object not fetched yet, may be fixed now. A
        // patch that was read does not change.
        if outcome.command.is_ok() {
            repo.hover.refresh();
            repo.diffs.forget_failures();
            if repo.history_failure.is_some() {
                repo.graph_requested.clear();
            }
        }
        let said = match outcome.command {
            Err(error) => Some(error.to_string()),
            Ok(warning) => warning,
        };
        // A reload is nothing but the read. A command that never got to read
        // the repository again leaves what the last read said.
        let (said, unread) = match job.kind {
            Some(_) if !read_again => (said, repo.read_failure.clone()),
            Some(_) => (said, read_error),
            None => (None, said.or(read_error)),
        };
        let stale = std::mem::replace(&mut repo.read_failure, unread.clone());
        self.replace_error(stale.as_deref(), said.as_deref());
        self.replace_error(None, unread.as_deref());
        if job.reread {
            self.start_sync(ctx, SyncCommand::Reload);
        }
    }

    fn poll_graph(&mut self) {
        if !matches!(self.screen, Screen::Repo(_)) {
            self.graph_load = None;
            return;
        }

        let result = {
            let Some(load) = &self.graph_load else {
                return;
            };
            match load.receiver.try_recv() {
                Ok(result) => result.map_err(JobError::from),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Err(JobError::Stopped(
                    "The history graph stopped unexpectedly. Try again.",
                )),
            }
        };
        let Some(load) = self.graph_load.take() else {
            return;
        };

        if let Screen::Repo(repo) = &mut self.screen
            && selected_tips(&repo.branches, repo.detached_oid.as_deref()) == load.selection
        {
            match result {
                Ok(graph) => {
                    repo.graph = graph;
                    repo.graph_selection = load.selection;
                    self.settle_graph();
                }
                Err(error) => {
                    let message = error.to_string();
                    repo.graph_requested = load.selection;
                    let stale = repo.history_failure.replace(message.clone());
                    self.replace_error(stale.as_deref(), Some(&message));
                }
            }
        }
    }

    /// The graph on screen answers what is checked. A failure of another
    /// selection leaves the banner, and that selection can be asked again.
    fn settle_graph(&mut self) {
        let Screen::Repo(repo) = &mut self.screen else {
            return;
        };
        repo.graph_requested.clone_from(&repo.graph_selection);
        let stale = repo.history_failure.take();
        self.replace_error(stale.as_deref(), None);
    }

    fn sync_graph(&mut self, ctx: &egui::Context) {
        enum Next {
            Ignore,
            /// The graph on screen is the one wanted.
            Settle,
            Clear,
            Start(Vec<GraphTip>),
        }

        let Screen::Repo(repo) = &self.screen else {
            return;
        };
        let desired = selected_tips(&repo.branches, repo.detached_oid.as_deref());
        let next = if desired == repo.graph_selection {
            if repo.history_failure.is_none() {
                Next::Ignore
            } else {
                Next::Settle
            }
        } else if desired.is_empty() {
            Next::Clear
        } else if self.graph_load.is_some() || desired == repo.graph_requested {
            // One `git log` at a time: a large repository would pile them up
            // as the checkboxes change. The load in flight finishes first;
            // `poll_graph` drops it if the selection moved on, and the next
            // frame starts the one wanted then.
            Next::Ignore
        } else {
            Next::Start(desired)
        };

        match next {
            Next::Ignore => {}
            // A load in flight is kept: dropping it would let a branch checked
            // again start a second `git log` beside it. `poll_graph` drops its
            // result unless that selection is back by then.
            Next::Clear => {
                if let Screen::Repo(repo) = &mut self.screen {
                    repo.graph = HistoryGraph::default();
                    repo.graph_selection.clear();
                }
                self.settle_graph();
            }
            Next::Settle => self.settle_graph(),
            Next::Start(tips) => self.start_graph_load(ctx, tips),
        }
    }

    fn start_graph_load(&mut self, ctx: &egui::Context, tips: Vec<GraphTip>) {
        let Screen::Repo(repo) = &self.screen else {
            return;
        };
        let root = repo.info.root.clone();
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        let requested = tips.clone();
        thread::spawn(move || {
            let result = reload_graph(&root, &requested);
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        self.graph_load = Some(GraphLoad {
            selection: tips,
            receiver,
        });
    }
}

fn reload_graph(root: &Path, tips: &[GraphTip]) -> Result<HistoryGraph, GitError> {
    let git = Git::discover()?;
    git::branch_graph(&git, root, tips, HISTORY_LIMIT)
}

#[cfg(test)]
mod selection_tests {
    use super::{ListedBranch, checked_when_opened, selected_tips};
    use cthulhu_git::git::{Branch, Upstream};

    fn branch(name: &str, current: bool) -> Branch {
        Branch {
            name: name.to_owned(),
            oid: Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned()),
            committer_time: Some(10),
            commit_count: 1,
            upstream: Upstream::None,
            current,
        }
    }

    fn listed(name: &str, current: bool, checked: bool) -> ListedBranch {
        ListedBranch {
            branch: branch(name, current),
            checked,
        }
    }

    #[test]
    fn opening_checks_only_the_current_branch() {
        assert!(checked_when_opened(&branch("feature", true)));
        assert!(!checked_when_opened(&branch("main", false)));
    }

    #[test]
    fn checking_main_makes_it_the_principal_lane() {
        let mut branches = vec![listed("feature", true, true), listed("main", false, false)];
        let alone = selected_tips(&branches, None);
        assert_eq!(alone.len(), 1);
        assert!(alone[0].principal);
        assert!(alone[0].current);
        assert_eq!(alone[0].name, "feature");

        branches[1].checked = true;
        let both = selected_tips(&branches, None);
        assert_eq!(both.len(), 2);
        assert!(
            both.iter()
                .any(|tip| tip.name == "main" && tip.principal && tip.color == 0 && !tip.current)
        );
        assert!(
            both.iter()
                .any(|tip| tip.name == "feature" && !tip.principal && tip.current)
        );
    }
}

#[cfg(test)]
mod settings_load_tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::Duration;

    use cthulhu_git::git::{Branch, GitError, Head, HistoryGraph, Person, RepoInfo, Upstream};
    use cthulhu_git::github::{HttpError, HttpResponse, Transport};
    use cthulhu_git::settings::Settings;
    use eframe::egui;
    use tempfile::TempDir;

    use super::avatars::AvatarService;
    use super::{
        CthulhuApp, FolderPicker, GraphLoad, JobError, OpenResult, OpenedRepo, Opening, Refreshed,
        Screen, SyncCommand, SyncJob, SyncKind, SyncOutcome, apply_refresh, loaded_settings,
        selected_tips, test_support,
    };

    fn app_for_save(
        settings: Settings,
        settings_path: Option<PathBuf>,
        settings_unread: Option<String>,
    ) -> CthulhuApp {
        CthulhuApp {
            settings,
            settings_path,
            settings_unread,
            unsaved: Vec::new(),
            screen: Screen::Home,
            opening: None,
            picker: None,
            error: None,
            opened_count: 0,
            settings_open: false,
            fonts: super::fonts::FontService::default(),
            font_preview: None,
            graph_load: None,
            sync_job: None,
            avatars: AvatarService::disabled(),
            github: super::github_auth::tests::offline(),
            git_version: None,
            git_probe: None,
            glances: std::collections::HashMap::new(),
            glance_paths: Vec::new(),
            glance_scan: None,
            glance_git_error: None,
            was_home: false,
        }
    }

    /// An app saving to `settings.json` in a new folder, first written as `initial`.
    fn app_saving(initial: Settings) -> (TempDir, PathBuf, CthulhuApp) {
        let dir = TempDir::new().expect("temp dir");
        let path = dir.path().join("settings.json");
        initial.save_to(&path).expect("seed");
        let app = app_for_save(initial, Some(path.clone()), None);
        (dir, path, app)
    }

    /// Makes `path` fail `Settings::load_from` and restores it on drop.
    ///
    /// Mode bits are restored only on Unix. Other platforms leave the field
    /// unread: the load is pointed at a directory instead of a chmod'd file.
    struct Unreadable<'a> {
        #[cfg_attr(not(unix), expect(dead_code, reason = "mode restore is Unix-only"))]
        path: &'a Path,
    }

    impl<'a> Unreadable<'a> {
        fn block(path: &'a Path) -> Self {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut permissions = fs::metadata(path).expect("metadata").permissions();
                permissions.set_mode(0o0);
                fs::set_permissions(path, permissions).expect("chmod");
            }
            Self { path }
        }
    }

    impl Drop for Unreadable<'_> {
        fn drop(&mut self) {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut permissions = fs::metadata(self.path).expect("metadata").permissions();
                permissions.set_mode(0o644);
                fs::set_permissions(self.path, permissions).expect("restore mode");
            }
        }
    }

    #[test]
    fn failed_load_never_overwrites_settings_file() {
        let dir = TempDir::new().expect("temp dir");
        let path = dir.path().join("settings.json");
        let original = b"{\n  \"github_token_in_keyring\": true,\n  \"theme\": \"abyss\"\n}\n";
        fs::write(&path, original).expect("write");

        let load_path = blocked_load_path(&path, dir.path());
        let guard = Unreadable::block(&path);
        let loaded = Settings::load_from(&load_path);
        let (settings, unread) = loaded_settings(Some(loaded));
        assert!(unread.is_some());

        let mut app = app_for_save(settings, Some(path.clone()), unread);
        app.update_settings(|settings| settings.theme = Some("ink".to_owned()));
        drop(guard);

        assert_eq!(fs::read(&path).expect("read"), original);
        assert_eq!(app.error, None, "a save was tried");
        assert_eq!(
            app.settings.theme.as_deref(),
            Some("ink"),
            "the change must still apply to this session"
        );

        // A file that fails later is named once, however many saves fail,
        // below what the banner already said.
        let folder = dir.path().join("folder");
        fs::create_dir(&folder).expect("dir");
        let earlier = "The last folder was not a repository.";
        for case @ (_, before) in [
            ("an empty banner", None),
            ("an earlier error", Some(earlier)),
        ] {
            let mut app = app_for_save(Settings::default(), Some(folder.clone()), None);
            app.error = before.map(str::to_owned);
            for _ in 0..2 {
                app.update_settings(|settings| settings.theme = Some("ink".to_owned()));
            }
            let error = app.error.unwrap_or_default();
            let lines: Vec<&str> = error.lines().collect();
            assert_eq!(
                lines.len(),
                1 + usize::from(before.is_some()),
                "{case:?}: {error}"
            );
            assert!(
                lines[lines.len() - 1].contains("folder"),
                "{case:?}: {error}"
            );
            if let Some(before) = before {
                assert_eq!(lines[0], before, "{case:?}");
            }
        }
    }

    /// A change that could not be saved is not undone by the next one that is,
    /// and the banner stops saying it was not saved.
    #[test]
    fn a_change_that_was_not_saved_goes_in_with_the_next_save() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let path = dir.path().join("settings.json");
        let earlier = "The last folder was not a repository.";
        let mut app = app_for_save(Settings::default(), Some(path.clone()), None);
        app.error = Some(earlier.to_owned());
        // A folder in its place: the file can be neither read nor written.
        fs::create_dir(&path).expect("folder in place of the file");
        app.update_settings(|settings| settings.author_avatars = false);
        app.update_settings(|settings| settings.terminal_hidden = false);
        assert!(!app.settings.author_avatars, "the change was not applied");
        assert_ne!(
            app.error.as_deref(),
            Some(earlier),
            "the failure is not shown"
        );

        fs::remove_dir(&path).expect("remove the folder");
        app.update_settings(|settings| settings.theme = Some("ink".to_owned()));
        for (place, settings) in [
            ("file", &Settings::load_from(&path).expect("reload")),
            ("window", &app.settings),
        ] {
            assert!(
                !settings.author_avatars,
                "{place}: the first change was undone"
            );
            assert!(
                !settings.terminal_hidden,
                "{place}: the second change was undone"
            );
            assert_eq!(settings.theme.as_deref(), Some("ink"), "{place}");
        }
        assert_eq!(app.error.as_deref(), Some(earlier));

        // Written once: another window's later choice is not taken back.
        let mut other = Settings::load_from(&path).expect("other window");
        other.author_avatars = true;
        other.save_to(&path).expect("other saves");
        app.update_settings(|settings| settings.theme = None);
        assert!(
            app.settings.author_avatars,
            "an old change was applied again"
        );
    }

    /// Reports every URL asked for, and refuses it.
    struct Asked(Mutex<mpsc::Sender<String>>);

    impl Transport for Asked {
        fn get_once(&self, url: &str, _: &[(&str, String)]) -> Result<HttpResponse, HttpError> {
            let _ = self.0.lock().unwrap().send(url.to_owned());
            Err(HttpError::NotAllowed)
        }
    }

    #[test]
    fn a_save_keeps_what_another_window_wrote() {
        let (dir, path, mut app) = app_saving(Settings {
            author_avatars: true,
            ..Settings::default()
        });
        let (sender, asked) = mpsc::channel();
        app.avatars =
            AvatarService::with_transport(Arc::new(Asked(Mutex::new(sender))), None, true);

        let mut other = Settings::load_from(&path).expect("other reads");
        other.author_avatars = false;
        other.remember_repository(dir.path());
        other.save_to(&path).expect("other saves");

        app.update_settings(|settings| settings.set_ui_font(Some("inter".to_owned())));
        let saved = Settings::load_from(&path).expect("reload");
        assert_eq!(saved.ui_font.as_deref(), Some("inter"));
        assert!(!saved.author_avatars);
        assert_eq!(saved.last_repository.as_deref(), Some(dir.path()));
        assert!(!app.settings.author_avatars);
        let ada = Person::new("Ada", "ada@miskatonic.test");
        app.avatars
            .texture(&egui::Context::default(), &ada, None, None);
        assert_eq!(
            asked.recv_timeout(Duration::from_millis(500)).ok(),
            None,
            "avatars are still fetched after the other window turned them off"
        );
    }

    /// The flag is what sends the next launch to the keychain: a removed
    /// token clears it in the file, and a saved one sets it. The keychain
    /// answers on a worker; the app's own frames collect the answer.
    #[test]
    fn the_keychain_flag_follows_the_token_into_the_settings_file() {
        let ctx = egui::Context::default();
        // A load that finds no token clears the flag, as a remove does.
        for (case, before, after) in [
            ("removed", true, false),
            ("saved", false, true),
            ("loaded from an empty keychain", true, false),
        ] {
            let (_dir, path, mut app) = app_saving(Settings {
                github_token_in_keyring: before,
                ..Settings::default()
            });
            match case {
                "saved" => {
                    app.github.draft = "ghp_abcdefghijklmnopqrstuvwxyz".to_owned();
                    app.github.save_draft(&ctx, true);
                }
                "removed" => app.github.remove(&ctx),
                _ => app.github.load(&ctx),
            }
            for _ in 0..500 {
                if !app.github.busy() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
                app.poll_github(&ctx);
            }
            let saved = Settings::load_from(&path).expect("reload");
            let notice = app.github.notice();
            assert_eq!(saved.github_token_in_keyring, after, "{case:?}: {notice:?}");
            let text = std::fs::read_to_string(&path).expect("read the settings file");
            assert!(
                !text.contains("ghp_abcdefghijklmnopqrstuvwxyz"),
                "{case:?}: the token reached settings.json"
            );
        }
    }

    /// Settings asks `git --version` once. Neither an answer nor a question
    /// still on its way is asked again. A failure waits for Settings to open
    /// again (`Action::OpenSettings`).
    #[test]
    fn settings_asks_git_for_its_version_once() {
        let ctx = egui::Context::default();
        // (case, answer in, question on its way, asks git)
        for (case, answer, waiting, asks) in [
            ("first visit", None, false, true),
            (
                "answered",
                Some(Ok("git version 2.43.0".to_owned())),
                false,
                false,
            ),
            (
                "failed",
                Some(Err(JobError::Stopped("no git"))),
                false,
                false,
            ),
            ("asking", None, true, false),
        ] {
            let mut app = app_for_save(Settings::default(), None, None);
            app.git_version = answer;
            let (sender, receiver) = mpsc::channel();
            if waiting {
                app.git_probe = Some(receiver);
            }
            app.ensure_git_version(&ctx);
            // A new question drops the receiver of the one on its way.
            let asked =
                app.git_probe.is_some() && (!waiting || sender.send(Ok(String::new())).is_err());
            assert_eq!(asked, asks, "{case:?}");
        }
    }

    /// The folder dialog starts beside the most recent repository. A click
    /// while a dialog is open or a repository is opening opens nothing and
    /// leaves the error on screen.
    #[test]
    fn browse_opens_one_dialog_beside_the_last_repository() {
        /// `None`: no dialog. `Some(start)`: a dialog that starts in `start`.
        type Dialog<'a> = Option<Option<&'a Path>>;
        let ctx = egui::Context::default();
        let recent = [PathBuf::from("/a/b/repo"), PathBuf::from("/c/d/other")];
        // (case, recent repositories, dialog open, repository opening, the dialog)
        let rows: [(&str, &[PathBuf], bool, bool, Dialog<'_>); 4] = [
            ("idle", &recent, false, false, Some(Some(Path::new("/a/b")))),
            ("no recent repository", &[], false, false, Some(None)),
            ("a dialog is open", &recent, true, false, None),
            ("a repository is opening", &recent, false, true, None),
        ];
        for (case, recent, dialog, opening, start) in rows {
            let settings = Settings {
                recent_repositories: recent.to_vec(),
                ..Settings::default()
            };
            let mut app = app_for_save(settings, None, None);
            app.error = Some("The last folder was not a repository.".to_owned());
            if dialog {
                app.picker = Some(FolderPicker::wait(&ctx, std::future::ready(None)));
            }
            if opening {
                app.opening = Some(Opening {
                    path: recent[0].clone(),
                    receiver: mpsc::channel::<OpenResult>().1,
                });
            }
            let mut asked = None;
            app.browse(|from| {
                asked = Some(from.map(Path::to_path_buf));
                FolderPicker::wait(&ctx, std::future::ready(None))
            });
            assert_eq!(
                asked,
                start.map(|from| from.map(Path::to_path_buf)),
                "{case:?}: dialog opened, and where"
            );
            assert_eq!(app.error.is_none(), start.is_some(), "{case:?}: the error");
            assert_eq!(app.picker.is_some(), start.is_some() || dialog, "{case:?}");
        }
    }

    #[test]
    fn a_failed_load_says_why_settings_will_not_be_saved() {
        let dir = TempDir::new().expect("temp dir");
        let missing = dir.path().join("missing.json");
        let (_, unread) = loaded_settings(Some(Settings::load_from(&missing)));
        assert!(unread.is_none());

        let blocked = dir.path().join("not-a-file");
        fs::create_dir(&blocked).expect("dir");
        let (settings, unread) = loaded_settings(Some(Settings::load_from(&blocked)));
        assert_eq!(settings, Settings::default());
        let unread = unread.expect("the reason");
        assert!(unread.contains("Could not read settings from"), "{unread}");

        let (_, unread) = loaded_settings(None);
        let unread = unread.expect("the reason");
        assert!(unread.contains("settings will not be saved"), "{unread}");
    }

    /// The folder picked in the dialog opens; a cancelled dialog opens nothing.
    #[test]
    fn the_folder_picked_in_the_dialog_opens() {
        let ctx = egui::Context::default();
        let picked = PathBuf::from("/nonexistent/picked-in-the-dialog");
        for (case, answer) in [("picked", Some(picked)), ("cancelled", None)] {
            let mut app = app_for_save(Settings::default(), None, None);
            let handle = answer.clone().map(rfd::FileHandle::from);
            app.picker = Some(FolderPicker::wait(&ctx, std::future::ready(handle)));
            for _ in 0..200 {
                app.poll_picker(&ctx);
                if app.picker.is_none() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(app.picker.is_none(), "{case:?}: the answer was never taken");
            assert_eq!(
                app.opening.as_ref().map(|opening| opening.path.clone()),
                answer,
                "{case:?}"
            );
        }
    }

    fn refreshed(name: &str, branches: &[(&str, bool)]) -> Refreshed {
        Refreshed {
            info: RepoInfo {
                root: PathBuf::from("/repos").join(name),
                name: name.to_owned(),
                head: Head::Branch(branches[0].0.to_owned()),
            },
            branches: branches
                .iter()
                .map(|&(name, current)| Branch {
                    name: name.to_owned(),
                    oid: Some("0123456789abcdef0123456789abcdef01234567".to_owned()),
                    committer_time: Some(1_700_000_000),
                    commit_count: 1,
                    upstream: Upstream::None,
                    current,
                })
                .collect(),
            latest: None,
            detached_oid: None,
            github: None,
        }
    }

    fn repo_on_screen(app: &CthulhuApp) -> &OpenedRepo {
        match &app.screen {
            Screen::Repo(repo) => repo,
            Screen::Home => panic!("no repository on screen"),
        }
    }

    /// A reload still running when another repository opens answers for the
    /// one it read, so the one on screen keeps its own branches.
    #[test]
    fn a_sync_result_lands_only_on_the_repository_that_ran_it() {
        // (case, a second repository opens before the reload answers)
        for case @ (_, another_opens) in [("same repository", false), ("another opened", true)] {
            let mut app = app_for_save(Settings::default(), None, None);
            app.finish_open(
                Path::new("/repos/first"),
                Ok(refreshed("first", &[("main", true)])),
            );
            let (sender, receiver) = mpsc::channel();
            app.sync_job = Some(SyncJob {
                view_id: repo_on_screen(&app).view_id,
                kind: None,
                receiver,
                reread: false,
            });
            if another_opens {
                let second = refreshed("second", &[("trunk", true)]);
                app.finish_open(Path::new("/repos/second"), Ok(second));
            }
            let reread = refreshed("first", &[("main", true), ("feature", false)]);
            sender
                .send(SyncOutcome {
                    command: Ok(None),
                    refreshed: Some(Ok(reread)),
                })
                .expect("send");
            app.poll_sync(&egui::Context::default());
            let repo = repo_on_screen(&app);
            let names: Vec<&str> = repo
                .branches
                .iter()
                .map(|listed| listed.branch.name.as_str())
                .collect();
            let expected: &[&str] = if another_opens {
                &["trunk"]
            } else {
                &["main", "feature"]
            };
            assert_eq!(names, expected, "{case:?}");
        }
    }

    /// Every job reads the repository again and keeps the checkboxes the user
    /// set. A read that fails says why beside what the banner and the command
    /// said, until one works.
    #[test]
    fn a_failed_read_says_why_until_one_works() {
        const EARLIER: &str = "an earlier failure";
        const WARNING: &str = "Warning: you are leaving 1 commit behind";
        const STOPPED: &str = "The Git command stopped unexpectedly.";
        let branches = [("main", true), ("feature", false)];
        let reads = || Some(Ok(refreshed("reread", &branches)));
        let root = || PathBuf::from("/repos/reread");
        let gone = || Some(Err(GitError::NotADirectory(root())));
        let other = || Some(Err(GitError::NotARepository(root())));
        let gone_says = GitError::NotADirectory(root()).to_string();
        let other_says = GitError::NotARepository(root()).to_string();
        let (fetch, switch) = (Some(SyncKind::Fetch), Some(SyncKind::Checkout));
        // (step, the job's kind, what git said, the read after it, banner)
        let steps = [
            ("a reload", None, Ok(None), reads(), vec![EARLIER]),
            (
                "a reload fails",
                None,
                Ok(None),
                gone(),
                vec![EARLIER, &gone_says],
            ),
            (
                "and fails for another reason",
                None,
                Ok(None),
                other(),
                vec![EARLIER, &other_says],
            ),
            (
                "its worker stops",
                None,
                Err(JobError::Stopped(STOPPED)),
                None,
                vec![EARLIER, STOPPED],
            ),
            ("a reload works", None, Ok(None), reads(), vec![EARLIER]),
            (
                "the read after a fetch fails",
                fetch,
                Ok(None),
                gone(),
                vec![EARLIER, &gone_says],
            ),
            (
                "and the one after a switch that warned",
                switch,
                Ok(Some(WARNING.to_owned())),
                other(),
                vec![EARLIER, WARNING, &other_says],
            ),
            (
                "a fetch whose worker stops before it reads",
                fetch,
                Err(JobError::Stopped(STOPPED)),
                None,
                vec![EARLIER, WARNING, STOPPED, &other_says],
            ),
            (
                "a reload works again",
                None,
                Ok(None),
                reads(),
                vec![EARLIER, WARNING, STOPPED],
            ),
        ];
        let mut app = app_for_save(Settings::default(), None, None);
        let opened = refreshed("reread", &branches);
        app.finish_open(&root(), Ok(opened));
        app.error = Some(EARLIER.to_owned());
        for (step, kind, command, refreshed, banner) in steps {
            let (sender, receiver) = mpsc::channel();
            app.sync_job = Some(SyncJob {
                view_id: repo_on_screen(&app).view_id,
                kind,
                receiver,
                reread: false,
            });
            sender
                .send(SyncOutcome { command, refreshed })
                .expect("send");
            app.poll_sync(&egui::Context::default());
            assert_eq!(app.error, Some(banner.join("\n")), "{step}");
            let checked: Vec<(&str, bool)> = repo_on_screen(&app)
                .branches
                .iter()
                .map(|listed| (listed.branch.name.as_str(), listed.checked))
                .collect();
            assert_eq!(checked, branches, "{step}");
        }
    }

    /// Starting a command, opening a folder or going Home clears the banner,
    /// but not what is still true.
    #[test]
    fn the_banner_keeps_what_is_still_true() {
        type Step = fn(&mut CthulhuApp, &egui::Context);
        const UNSAVED: &str = "Could not save the settings.";
        let ctx = egui::Context::default();
        let mut app = app_for_save(Settings::default(), None, None);
        let opened = refreshed("kept", &[("main", true)]);
        app.finish_open(Path::new("/repos/kept"), Ok(opened));
        app.unsaved
            .push((Box::new(|_: &mut Settings| {}), UNSAVED.to_owned()));
        let Screen::Repo(repo) = &mut app.screen else {
            panic!("no repository on screen");
        };
        repo.read_failure = Some("unread".to_owned());
        repo.history_failure = Some("no history".to_owned());
        let repository = [UNSAVED, "unread", "no history"].join("\n");
        let missing = GitError::NotADirectory(PathBuf::from("/repos/missing"));
        // Opening a card clears the banner first; then the open fails.
        // (step, banner after it)
        let steps: [(&str, Step, String); 5] = [
            (
                "a command",
                |app, ctx| app.start_sync(ctx, SyncCommand::Checkout("main".to_owned())),
                repository.clone(),
            ),
            (
                "the folder dialog",
                |app, ctx| app.browse(|_| FolderPicker::wait(ctx, std::future::pending())),
                repository.clone(),
            ),
            (
                "an open that fails",
                |app, _| {
                    app.clear_error();
                    let path = PathBuf::from("/repos/missing");
                    app.finish_open(&path, Err(GitError::NotADirectory(path.clone())));
                },
                format!("{repository}\n{missing}"),
            ),
            (
                "an open whose worker died",
                |app, ctx| {
                    app.clear_error();
                    app.opening = Some(Opening {
                        path: PathBuf::from("/repos/died"),
                        receiver: mpsc::channel().1,
                    });
                    app.poll_opening(ctx, Duration::ZERO);
                },
                format!("{repository}\nOpening stopped unexpectedly. Try again."),
            ),
            ("Home", |app, _| app.go_home(), UNSAVED.to_owned()),
        ];
        for (step, act, banner) in steps {
            app.picker = None;
            app.error = Some("a fetch failed".to_owned());
            act(&mut app, &ctx);
            assert_eq!(app.error.as_deref(), Some(banner.as_str()), "{step}");
        }
    }

    /// Unchecking every branch leaves the load in flight running, and the
    /// center says at once that no branch is selected.
    #[test]
    fn a_history_is_opening_only_while_a_branch_is_checked() {
        let ctx = egui::Context::default();
        for checked in [true, false] {
            let mut app = app_for_save(Settings::default(), None, None);
            let opened = refreshed("slow", &[("main", true)]);
            app.finish_open(Path::new("/repos/slow"), Ok(opened));
            let (_still_reading, receiver) = mpsc::channel();
            app.graph_load = Some(GraphLoad {
                selection: selected_tips(&repo_on_screen(&app).branches, None),
                receiver,
            });
            let Screen::Repo(repo) = &mut app.screen else {
                panic!("no repository on screen");
            };
            repo.branches[0].checked = checked;
            app.sync_graph(&ctx);
            assert!(app.graph_load.is_some(), "checked {checked}: dropped");
            assert_eq!(app.history_loading(), checked, "checked {checked}");
        }
    }

    /// What is typed in the terminal while a job runs may come after the job
    /// read the repository, so leaving the terminal reads it once more.
    #[test]
    fn leaving_the_terminal_while_a_job_runs_reads_again_after_it() {
        let ctx = egui::Context::default();
        for (case, kind) in [("a fetch", Some(SyncKind::Fetch)), ("a reload", None)] {
            let mut app = app_for_save(Settings::default(), None, None);
            let opened = refreshed("busy", &[("main", true)]);
            app.finish_open(Path::new("/repos/busy"), Ok(opened));
            let (sender, receiver) = mpsc::channel();
            app.sync_job = Some(SyncJob {
                view_id: repo_on_screen(&app).view_id,
                kind,
                receiver,
                reread: false,
            });
            app.start_sync(&ctx, SyncCommand::Reload);
            let job = app.sync_job.as_ref().expect("the job still runs");
            assert!(job.kind == kind, "{case}: the reload took its place");
            sender
                .send(SyncOutcome {
                    command: Ok(None),
                    refreshed: None,
                })
                .expect("send");
            app.poll_sync(&ctx);
            let next = app.sync_job.as_ref().map(|job| job.kind.is_none());
            assert_eq!(next, Some(true), "{case}: not read again");
        }
    }

    /// The history of a large repository may still be loading when another one
    /// opens. The new one's is read as soon as it has a commit.
    #[test]
    fn opening_a_repository_does_not_wait_for_the_history_of_the_last() {
        let ctx = egui::Context::default();
        let mut app = app_for_save(Settings::default(), None, None);
        let first = refreshed("first", &[("main", true)]);
        app.finish_open(Path::new("/repos/first"), Ok(first));
        let (_still_reading, receiver) = mpsc::channel();
        app.graph_load = Some(GraphLoad {
            selection: selected_tips(&repo_on_screen(&app).branches, None),
            receiver,
        });
        let mut unborn = refreshed("second", &[("trunk", true)]);
        unborn.branches.clear();
        app.finish_open(Path::new("/repos/second"), Ok(unborn));
        app.start_open_graph(&ctx);
        app.sync_graph(&ctx);
        assert!(app.graph_load.is_none(), "there is no history to read yet");

        let Screen::Repo(repo) = &mut app.screen else {
            panic!("no repository on screen");
        };
        apply_refresh(repo, refreshed("second", &[("trunk", true)]));
        repo.branches[0].checked = true;
        let tips = selected_tips(&repo.branches, None);
        app.sync_graph(&ctx);
        let asked = app.graph_load.map(|load| load.selection);
        assert_eq!(asked, Some(tips));
    }

    /// The frame that installs an opened repository already draws its history
    /// opening. `sync_graph` would start the same load only at the end of
    /// that frame, after the center said "No commits yet."
    #[test]
    fn an_opened_repository_shows_its_history_opening_at_once() {
        let ctx = egui::Context::default();
        // (case, whether the repository has a commit, whether its history is
        // opening as the frame goes on)
        let cases = [("with commits", true, true), ("unborn", false, false)];
        for (case, born, opening) in cases {
            let mut app = app_for_save(Settings::default(), None, None);
            let mut fresh = refreshed("fresh", &[("main", true)]);
            if !born {
                fresh.branches.clear();
            }
            let (sender, receiver) = mpsc::channel();
            sender
                .send(Ok(fresh))
                .expect("the window holds the receiver");
            app.opening = Some(Opening {
                path: PathBuf::from("/repos/fresh"),
                receiver,
            });
            app.poll_opening(&ctx, Duration::ZERO);
            assert!(matches!(app.screen, Screen::Repo(_)), "{case:?}");
            assert_eq!(app.history_loading(), opening, "{case:?}");
        }
    }

    /// A fetch or a reload may bring what the history failed on, so a history
    /// that failed is read again after one that worked, and only then.
    #[test]
    fn a_failed_history_is_read_again_after_a_sync_that_worked() {
        let ctx = egui::Context::default();
        let failed = || Err(JobError::Stopped("Fetch failed."));
        for (worked, command) in [(true, Ok(None)), (false, failed())] {
            let mut app = app_for_save(Settings::default(), None, None);
            let mut repo = test_support::opened("failed", &[test_support::commit("one")], false);
            let tips = std::mem::take(&mut repo.graph_selection);
            repo.history_failure = Some("fatal: the history could not be read".to_owned());
            let (sender, receiver) = mpsc::channel();
            app.sync_job = Some(SyncJob {
                view_id: repo.view_id,
                kind: None,
                receiver,
                reread: false,
            });
            app.screen = Screen::Repo(Box::new(repo));
            sender
                .send(SyncOutcome {
                    command,
                    refreshed: None,
                })
                .expect("send");
            app.poll_sync(&ctx);
            app.sync_graph(&ctx);
            let asked = app.graph_load.map(|load| load.selection);
            assert_eq!(asked, worked.then_some(tips), "the sync worked: {worked}");
        }
    }

    /// The bar waits for the command of the repository on screen, not for
    /// one another repository started, nor for a reload.
    #[test]
    fn the_bar_waits_only_for_this_repositorys_command() {
        // (case, the job's kind, the job is this repository's, what the bar waits for)
        let cases = [
            (
                "this repository's fetch",
                Some(SyncKind::Fetch),
                true,
                Some(SyncKind::Fetch),
            ),
            (
                "another repository's fetch",
                Some(SyncKind::Fetch),
                false,
                None,
            ),
            ("a reload", None, true, None),
        ];
        for (case, kind, own, waits) in cases {
            let mut app = app_for_save(Settings::default(), None, None);
            app.finish_open(
                Path::new("/repos/bar"),
                Ok(refreshed("bar", &[("main", true)])),
            );
            let view_id = if own {
                repo_on_screen(&app).view_id
            } else {
                egui::Id::unique("another repository")
            };
            app.sync_job = Some(SyncJob {
                view_id,
                kind,
                receiver: mpsc::channel().1,
                reread: false,
            });
            // `SyncKind` has no `Debug`: the case names the row.
            assert!(app.sync_for_open_repo() == waits, "{case:?}");
        }
    }

    /// A history that fails says so beside what the banner said, such as the
    /// commits a switch left behind, and takes back only that once it loads.
    #[test]
    fn a_history_adds_its_failure_to_the_banner_until_it_loads() {
        const EARLIER: &str = "Warning: you are leaving 1 commit behind";
        let root = || PathBuf::from("/repos/reloaded");
        let (first, second) = (
            GitError::NotADirectory(root()),
            GitError::NotARepository(root()),
        );
        let says = |error: &GitError| format!("{EARLIER}\n{error}");
        let (first_says, second_says) = (says(&first), says(&second));
        // (what each load in turn gives, banner after it)
        let steps = [
            (Err(first), first_says),
            (Err(second), second_says),
            (Ok(HistoryGraph::default()), EARLIER.to_owned()),
        ];
        let mut app = app_for_save(Settings::default(), None, None);
        let repo = test_support::opened("reloaded", &[test_support::commit("one")], false);
        app.screen = Screen::Repo(Box::new(repo));
        app.error = Some(EARLIER.to_owned());
        for (step, (read, banner)) in steps.into_iter().enumerate() {
            let loaded = read.is_ok();
            let (sender, receiver) = mpsc::channel();
            sender.send(read).expect("send");
            app.graph_load = Some(GraphLoad {
                selection: selected_tips(&repo_on_screen(&app).branches, None),
                receiver,
            });
            app.poll_graph();
            assert_eq!(app.error.as_deref(), Some(&*banner), "load {step}");
            let failed = repo_on_screen(&app).history_failure.is_some();
            assert_eq!(failed, !loaded, "load {step}");
        }
    }

    /// A history that failed is forgotten once what is checked is on screen
    /// again, or nothing is, and checking its branch again reads it again. The
    /// first load of a repository leaves no selection behind when it fails.
    #[test]
    fn going_back_from_a_failed_history_clears_it_and_asks_again() {
        const FAILURE: &str = "fatal: the history could not be read";
        let ctx = egui::Context::default();
        // (case, branches on screen, branches still checked, banner before,
        // banner after)
        let cases = [
            ("the first load", 0, 0, FAILURE, None),
            ("every branch", 1, 0, FAILURE, None),
            ("the branch that failed", 1, 1, FAILURE, None),
            (
                "another message",
                1,
                1,
                "Fetch failed.",
                Some("Fetch failed."),
            ),
        ];
        for case @ (_, shown, kept, before, after) in cases {
            let mut app = app_for_save(Settings::default(), None, None);
            let commits = [test_support::commit("two"), test_support::commit("one")];
            let mut repo = test_support::opened("failed", &commits, false);
            let mut topic = test_support::opened("topic", &commits[1..], false).branches;
            "topic".clone_into(&mut topic[0].branch.name);
            topic[0].branch.current = false;
            repo.branches.append(&mut topic);
            let check = |repo: &mut OpenedRepo, count: usize| {
                for (index, listed) in repo.branches.iter_mut().enumerate() {
                    listed.checked = index < count;
                }
                selected_tips(&repo.branches, None)
            };
            repo.graph_selection = check(&mut repo, shown);
            let failed = check(&mut repo, 2);
            repo.graph_requested = failed.clone();
            repo.history_failure = Some(FAILURE.to_owned());
            check(&mut repo, kept);
            app.screen = Screen::Repo(Box::new(repo));
            app.error = Some(before.to_owned());

            app.sync_graph(&ctx);
            assert_eq!(repo_on_screen(&app).history_failure, None, "{case:?}");
            assert_eq!(app.error.as_deref(), after, "{case:?}");
            assert!(app.graph_load.is_none(), "{case:?}: read without need");

            let Screen::Repo(repo) = &mut app.screen else {
                panic!("{case:?}: the repository closed");
            };
            assert_eq!(check(repo, 2), failed, "{case:?}");
            app.sync_graph(&ctx);
            let asked = app.graph_load.map(|load| load.selection);
            assert_eq!(asked, Some(failed), "{case:?}: not read again");
        }
    }

    /// On Unix the settings file itself is unreadable. Elsewhere a directory
    /// is not JSON, and the save still targets the original file.
    #[cfg(unix)]
    fn blocked_load_path(file: &Path, _dir: &Path) -> PathBuf {
        file.to_path_buf()
    }

    #[cfg(not(unix))]
    fn blocked_load_path(_file: &Path, dir: &Path) -> PathBuf {
        dir.to_path_buf()
    }
}
