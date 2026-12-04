//! The window: a home screen, a repository view, and a settings screen.
//!
//! On launch, a folder passed on the command line opens first, then the last
//! repository from the settings, otherwise the home screen shows. The
//! repository chrome is ready before the window appears; the history graph
//! follows on the worker. A later open stays on a worker because the window
//! is visible then. Settings are described in `docs/SETTINGS.md`, themes in
//! `docs/THEMES.md`, bundled faces in `docs/FONTS.md`.

#[cfg(test)]
mod adversarial_tests;
mod async_cache;
mod avatars;
mod changes;
mod clock;
mod folder_picker;
mod fonts;
mod github_auth;
mod history;
#[cfg(test)]
mod history_tests;
mod home;
mod hover;
mod icons;
mod repo_view;
mod settings;
mod task;
mod terminal;
#[cfg(test)]
mod test_support;
mod text;
mod theme;
mod widgets;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use cthulhu_git::git::{
    self, Branch, CommitDetail, Git, GitError, GraphCandidate, GraphTip, HistoryGraph, RepoInfo,
};
use cthulhu_git::github::{self as gh, GitHubRepo};
use cthulhu_git::settings::{HistoryColumns, Settings};
use eframe::egui;

use avatars::AvatarService;
use github_auth::GitHubAuth;
use task::{Stopped, Task, take_finished};

/// Newest commits read for the branch graph; the view says when there are more.
const HISTORY_LIMIT: usize = 1000;

/// The smallest inner size of the window. The window tests draw at it.
pub const MIN_WINDOW: egui::Vec2 = egui::Vec2::new(520.0, 400.0);

pub struct OpenedRepo {
    /// The git that opened the repository. Every later read and write uses it.
    pub git: Git,
    pub info: RepoInfo,
    pub graph: HistoryGraph,
    /// Tips the displayed graph was built from.
    pub graph_selection: Vec<GraphTip>,
    /// Last selection asked of git. After a failure it stays, so the next
    /// frame does not ask again until the checkboxes change.
    pub graph_requested: Vec<GraphTip>,
    pub branches: Vec<ListedBranch>,
    pub latest: Option<CommitDetail>,
    /// The commit the detail sidebar shows instead of the latest one, picked
    /// from its hash or message in the history.
    pub selected_commit: Option<String>,
    /// The branch whose lane glows, picked from its tag in the history.
    pub lit_branch: Option<String>,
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

/// What a screen asks the app to do after drawing itself.
#[derive(Debug, PartialEq)]
pub enum Action {
    Browse,
    Open(PathBuf),
    Home,
    OpenSettings,
    CloseSettings,
    SetPanels(repo_view::Panels),
    SetUiFont(Option<String>),
    SetTerminalFont(Option<String>),
    /// The local branch whose upstream is fetched.
    Fetch(String),
    Pull,
    /// Local branch to check out. The name is the short ref, unchanged.
    Checkout(String),
    SetHistoryColumns(HistoryColumns),
    SetAuthorAvatars(bool),
}

/// A fetch, pull, or branch switch running against the open repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncKind {
    Fetch,
    Pull,
    Checkout,
}

/// The work a screen starts belongs to it, so leaving the screen drops that
/// work and a late result cannot land on another screen.
enum Screen {
    Home(HomeScan),
    Repo {
        repo: Box<OpenedRepo>,
        graph_load: Option<GraphLoad>,
        sync: Option<SyncJob>,
    },
}

struct Opening {
    path: PathBuf,
    task: Task<Result<Refreshed, GitError>>,
}

/// Branch and latest commit of each recent repository, read one after
/// another on one thread. Dropping the scan disconnects that thread, which
/// stops once the repository it is reading is done.
#[derive(Default)]
struct HomeScan {
    /// Missing means the scan has not reported that path yet.
    glances: HashMap<PathBuf, home::Glance>,
    receiver: Option<Receiver<(PathBuf, home::Glance)>>,
}

impl HomeScan {
    fn start(ctx: &egui::Context, find_git: &Arc<GitFinder>, paths: Vec<PathBuf>) -> Self {
        if paths.is_empty() {
            return Self::default();
        }
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        let find_git = Arc::clone(find_git);
        // Without a thread the cards keep their placeholder: nothing to read.
        let _ = thread::Builder::new()
            .name("home scan".to_owned())
            .spawn(move || scan_glances(&find_git, paths, &sender, &ctx));
        Self {
            glances: HashMap::new(),
            receiver: Some(receiver),
        }
    }

    fn poll(&mut self) {
        if let Some(receiver) = &self.receiver {
            self.glances.extend(receiver.try_iter());
        }
    }
}

pub struct CthulhuApp {
    settings: Settings,
    /// Where `update_settings` writes. `None` without a home folder, or when the
    /// file could not be read: writing then would replace the user's file
    /// with defaults.
    save_path: Option<PathBuf>,
    screen: Screen,
    opening: Option<Opening>,
    /// The folder dialog: the chosen folder, or `None` when it was cancelled.
    picker: Option<Task<Option<PathBuf>>>,
    error: Option<String>,
    opened_count: u64,
    /// Open settings cover the current screen; a repository underneath stays
    /// open. The chosen page is kept for the session in egui's memory.
    settings_screen: Option<SettingsScreen>,
    fonts: fonts::FontService,
    avatars: AvatarService,
    github: GitHubAuth,
    find_git: Arc<GitFinder>,
    /// `git --version` for the About page, once the probe started by the
    /// first visit to Settings has answered.
    git_version: Option<String>,
    git_probe: Option<Task<Result<String, GitError>>>,
}

#[derive(Default)]
struct SettingsScreen {
    /// Shell drawn on the Terminal page. Separate from the repository
    /// terminal so the preview size does not resize that session. Not saved.
    preview: Option<terminal::Terminal>,
}

/// What the app takes from the machine when it starts. [`Startup::system`] is
/// the user's; tests point it at their own files.
pub struct Startup {
    /// A folder named on the command line. It wins over the last repository.
    pub command_line: Option<PathBuf>,
    /// Where settings are read and saved. `None` when there is no home folder.
    pub settings_path: Option<PathBuf>,
    /// Builds the avatar service once the settings say whether avatars are on.
    pub avatars: fn(enabled: bool) -> AvatarService,
    /// Finds git for opens, the recent list and the About page.
    /// [`Git::discover`] reads `CTHULHU_GIT` and `PATH`.
    pub find_git: fn() -> Result<Git, GitError>,
    /// Builds the GitHub Auth state once the settings say whether they can be
    /// written.
    pub github: fn(persist: bool) -> GitHubAuth,
}

/// Why a git job left the screen nothing to show. Its text is the error
/// banner.
#[derive(Debug, thiserror::Error)]
enum JobError {
    #[error(transparent)]
    Git(GitError),
    /// The worker ended without an answer; the text names the job.
    #[error("{0}")]
    Stopped(&'static str),
}

/// The git found first, kept so each open does not search and probe again.
/// A git that a command could not start (moved or uninstalled) is looked
/// for again on the next find.
struct GitFinder {
    find: fn() -> Result<Git, GitError>,
    found: Mutex<Option<Git>>,
}

impl GitFinder {
    fn new(find: fn() -> Result<Git, GitError>) -> Self {
        Self {
            find,
            found: Mutex::new(None),
        }
    }

    /// The lock is not held while searching, so the UI thread never waits
    /// for a search running on a worker.
    fn git(&self) -> Result<Git, GitError> {
        if let Some(git) = lock(&self.found).clone() {
            return Ok(git);
        }
        let git = (self.find)()?;
        *lock(&self.found) = Some(git.clone());
        Ok(git)
    }

    fn forget_if_gone(&self, error: &GitError) {
        if matches!(error, GitError::Spawn(_)) {
            *lock(&self.found) = None;
        }
    }

    /// `error` as the screen shows it, after forgetting a git that is gone.
    fn fail(&self, error: GitError) -> JobError {
        self.forget_if_gone(&error);
        JobError::Git(error)
    }

    /// A finished git job as the screen shows it, with `stopped` as the
    /// error when the worker died without an answer.
    fn outcome<T>(
        &self,
        done: Result<Result<T, GitError>, Stopped>,
        stopped: &'static str,
    ) -> Result<T, JobError> {
        match done {
            Ok(result) => result.map_err(|error| self.fail(error)),
            Err(Stopped) => Err(JobError::Stopped(stopped)),
        }
    }
}

impl Startup {
    /// The user's settings file and avatars from the network.
    pub fn system(command_line: Option<PathBuf>) -> Self {
        Self {
            command_line,
            settings_path: Settings::default_path(),
            // Downloaded avatars go to the per-user cache folder; the
            // settings are in the config folder.
            avatars: |enabled| {
                let cache = cthulhu_git::settings::project_dirs()
                    .map(|dirs| dirs.cache_dir().join("avatars"));
                AvatarService::new(cache, enabled)
            },
            find_git: Git::discover,
            github: |persist| {
                let transport = Arc::new(gh::UreqTransport::default());
                GitHubAuth::new(
                    transport,
                    gh::system_keychain,
                    |name| std::env::var_os(name),
                    persist,
                )
            },
        }
    }
}

impl CthulhuApp {
    pub fn new(ctx: &egui::Context, startup: Startup) -> Self {
        let Startup {
            command_line,
            settings_path,
            avatars,
            find_git,
            github,
        } = startup;
        let (settings, save_path, error) = load_settings(settings_path);
        theme::apply(ctx, theme::resolve(settings.theme.as_deref()));
        let mut fonts = fonts::FontService::default();
        fonts.sync(
            ctx,
            settings.ui_font.as_deref(),
            settings.terminal_font.as_deref(),
        );

        let first_open = command_line.or_else(|| settings.last_repository.clone());
        let avatars = avatars(settings.author_avatars);
        let mut github = github(save_path.is_some());
        // Only a user who saved a token ever reaches the keychain.
        if settings.github_token_in_keyring {
            github.load(ctx);
        }
        let mut app = Self {
            settings,
            save_path,
            screen: Screen::Home(HomeScan::default()),
            opening: None,
            picker: None,
            error,
            opened_count: 0,
            settings_screen: None,
            fonts,
            avatars,
            github,
            find_git: Arc::new(GitFinder::new(find_git)),
            git_version: None,
            git_probe: None,
        };
        if let Some(path) = first_open {
            // The window stays hidden until its first frame is painted, so
            // opening here makes that frame the repository or the home
            // screen with the error, never a home screen that then flips.
            let result = app
                .find_git
                .git()
                .and_then(|git| reload_repo(git, &path))
                .map_err(|error| app.find_git.fail(error));
            app.finish_open(ctx, &path, result);
        }
        // Home, with no first open or a failed one, scans from the start.
        if let Screen::Home(scan) = &mut app.screen {
            *scan = HomeScan::start(ctx, &app.find_git, app.settings.recent_repositories.clone());
        }
        app
    }

    /// One `git --version` the first time Settings opens. Later visits reuse it.
    fn ensure_git_version(&mut self, ctx: &egui::Context) {
        if self.git_version.is_some() || self.git_probe.is_some() {
            return;
        }
        let find_git = Arc::clone(&self.find_git);
        self.git_probe = Some(Task::spawn(ctx, move || {
            find_git.git().map(|git| git.version.to_string())
        }));
    }

    fn poll_git_version(&mut self) {
        let Some((_, done)) = take_finished(&mut self.git_probe, |task| task) else {
            return;
        };
        self.git_version = Some(match done {
            Ok(Ok(version)) => version,
            Ok(Err(_)) | Err(Stopped) => "Not found".to_owned(),
        });
    }

    /// Home, with a scan of the recent list. Home already on screen keeps
    /// the scan it has.
    fn go_home(&mut self, ctx: &egui::Context) {
        if !matches!(self.screen, Screen::Home(_)) {
            let recent = self.settings.recent_repositories.clone();
            self.screen = Screen::Home(HomeScan::start(ctx, &self.find_git, recent));
        }
    }

    fn poll_github(&mut self, ctx: &egui::Context) {
        for change in self.github.poll(ctx) {
            match change {
                github_auth::Change::Token(token) => self.avatars.set_token(ctx, token),
                github_auth::Change::InKeychain(stored) => {
                    if self.settings.github_token_in_keyring != stored {
                        self.update_settings(|settings| {
                            settings.github_token_in_keyring = stored;
                        });
                    }
                }
            }
        }
    }

    /// On a worker: the window is visible now, and waiting would freeze it.
    fn open(&mut self, ctx: &egui::Context, path: PathBuf) {
        let find_git = Arc::clone(&self.find_git);
        let worker_path = path.clone();
        let task = Task::spawn(ctx, move || {
            find_git
                .git()
                .and_then(|git| reload_repo(git, &worker_path))
        });
        self.opening = Some(Opening { path, task });
    }

    fn poll_opening(&mut self, ctx: &egui::Context) {
        let Some((opening, done)) = take_finished(&mut self.opening, |job| &job.task) else {
            return;
        };
        let result = self
            .find_git
            .outcome(done, "Opening stopped unexpectedly. Try again.");
        self.finish_open(ctx, &opening.path, result);
    }

    /// Installs the repository and starts reading its history graph, or goes
    /// Home when opening failed.
    fn finish_open(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        result: Result<Refreshed, JobError>,
    ) {
        match result {
            Ok(refreshed) => {
                self.error = None;
                self.update_settings(|settings| settings.remember_repository(&refreshed.info.root));
                self.opened_count += 1;
                let repo = Box::new(OpenedRepo {
                    git: refreshed.git,
                    info: refreshed.info,
                    // Empty until the history worker reports. Filling
                    // `graph_selection` would make `sync_graph` treat this
                    // blank graph as the answer, and filling `graph_requested`
                    // would latch a failure before the load starts.
                    graph: HistoryGraph::default(),
                    graph_selection: Vec::new(),
                    graph_requested: Vec::new(),
                    branches: listed_branches(&[], refreshed.branches, true),
                    latest: refreshed.latest,
                    selected_commit: None,
                    lit_branch: None,
                    view_id: egui::Id::unique(("repo-view", self.opened_count)),
                    terminal: None,
                    github: refreshed.github,
                    hover: hover::HoverCache::default(),
                    diffs: changes::DiffCache::default(),
                    changes: None,
                });
                // No tips means an unborn repository, so the center stays
                // "No commits yet."
                let tips = repo.selected_tips();
                let graph_load = (!tips.is_empty()).then(|| GraphLoad::start(ctx, &repo, tips));
                self.screen = Screen::Repo {
                    repo,
                    graph_load,
                    sync: None,
                };
            }
            Err(error) => {
                self.error = Some(error.to_string());
                if self.settings.last_repository.as_deref() == Some(path) {
                    self.update_settings(|settings| {
                        if settings.last_repository.as_deref() == Some(path) {
                            settings.forget_last_repository();
                        }
                    });
                }
                self.go_home(ctx);
            }
        }
    }

    fn poll_picker(&mut self, ctx: &egui::Context) {
        let Some((_, done)) = take_finished(&mut self.picker, |task| task) else {
            return;
        };
        // A dialog that failed opens nothing, like a cancelled one.
        if let Ok(Some(path)) = done {
            self.open(ctx, path);
        }
    }

    /// Applies `change` to the settings and saves them.
    ///
    /// Another window may have saved since this one read the file, so the
    /// change goes on the file as it is now, and this window adopts the
    /// result. Writing this window's own copy would bring back what the other
    /// one changed: its recents, or avatars it turned off. A file that cannot
    /// be read now is not written, and the change stays in memory. A failure
    /// keeps the app running; its message joins any current error.
    fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        if let Some(path) = self.save_path.clone() {
            match Settings::load_from(&path) {
                Ok(mut current) => {
                    change(&mut current);
                    let written = current.save_to(&path);
                    self.settings = current;
                    if let Err(error) = written {
                        self.report_error(&error.to_string());
                    }
                }
                Err(error) => {
                    change(&mut self.settings);
                    self.report_error(&error.to_string());
                }
            }
        } else {
            change(&mut self.settings);
        }
        // The adopted file may say otherwise than this window did.
        self.avatars.set_enabled(self.settings.author_avatars);
    }

    fn report_error(&mut self, message: &str) {
        self.error = Some(match self.error.take() {
            Some(previous) => format!("{previous}\n{message}"),
            None => message.to_owned(),
        });
    }

    /// The folder dialog starts next to the most recent repository.
    fn browse_start(&self) -> Option<&Path> {
        self.settings
            .recent_repositories
            .first()
            .and_then(|recent| recent.parent())
    }

    /// A folder dialog or an open is running, so another one cannot start.
    fn busy(&self) -> bool {
        self.opening.is_some() || self.picker.is_some()
    }
}

/// The settings at `path` (`None`: no home folder), where later saves may
/// write them, and the error to show.
///
/// A missing file is the defaults and is written on the first change. A file
/// that could not be read or parsed is the user's: the window shows the
/// error and keeps the defaults in memory, and nothing is ever written over
/// it, including recents, the theme, and `github_token_in_keyring`.
/// A poisoned lock only means a thread panicked while it held the lock; what
/// it guards is whole, so the window keeps going. `github/token.rs` has its
/// own copy: the lib and the bin share no private helper.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn load_settings(path: Option<PathBuf>) -> (Settings, Option<PathBuf>, Option<String>) {
    let Some(path) = path else {
        let error = "No home folder was found, so settings will not be saved.";
        return (Settings::default(), None, Some(error.to_owned()));
    };
    match Settings::load_from(&path) {
        Ok(settings) => (settings, Some(path), None),
        Err(error) => (Settings::default(), None, Some(error.to_string())),
    }
}

impl eframe::App for CthulhuApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.poll_opening(ui.ctx());
        self.poll_graph();
        self.poll_sync();
        self.poll_picker(ui.ctx());
        self.poll_github(ui.ctx());
        self.avatars.poll(ui.ctx());
        self.fonts.sync(
            ui.ctx(),
            self.settings.ui_font.as_deref(),
            self.settings.terminal_font.as_deref(),
        );
        if self.settings_screen.is_some() {
            self.ensure_git_version(ui.ctx());
        }
        self.poll_git_version();
        if let Screen::Home(scan) = &mut self.screen {
            scan.poll();
        }

        let syncing = self.sync_for_open_repo();
        let history_loading = self.history_loading();
        let busy = self.busy();
        let actions = if let Some(settings_screen) = &mut self.settings_screen {
            // The repository stays underneath. Keep the shell alive and take
            // keystrokes away from the hidden terminal.
            if let Screen::Repo { repo, .. } = &mut self.screen {
                terminal::service(ui.ctx(), &mut repo.terminal);
                terminal::surrender_focus(ui.ctx(), repo.view_id);
            }
            let cwd = match &self.screen {
                Screen::Repo { repo, .. } => Some(repo.info.root.as_path()),
                Screen::Home(_) => None,
            };
            terminal::service(ui.ctx(), &mut settings_screen.preview);
            // The probe started above, so no version yet means it still runs.
            let git_label = self.git_version.as_deref().unwrap_or("Checking…");
            let view = settings::SettingsView {
                author_avatars: self.settings.author_avatars,
                api_status: self.avatars.api_status(),
                busy,
                about: settings::AboutInfo::current(git_label),
            };
            settings::show(
                ui,
                self.settings.ui_font.as_deref(),
                self.settings.terminal_font.as_deref(),
                &mut settings_screen.preview,
                cwd,
                &view,
                &mut self.github,
            )
        } else {
            match &mut self.screen {
                Screen::Home(scan) => home::show(
                    ui,
                    &home::HomeState {
                        recent: &self.settings.recent_repositories,
                        glances: &scan.glances,
                        busy,
                        opening: self.opening.as_ref().map(|opening| opening.path.as_path()),
                        error: self.error.as_deref(),
                    },
                )
                .into_iter()
                .collect(),
                Screen::Repo { repo, .. } => repo_view::show(
                    ui,
                    repo,
                    &repo_view::ViewState {
                        error: self.error.as_deref(),
                        panels: repo_view::Panels {
                            branches: !self.settings.branches_sidebar_hidden,
                            detail: !self.settings.detail_sidebar_hidden,
                            terminal: !self.settings.terminal_hidden,
                        },
                        syncing,
                        columns: self.settings.history_columns,
                        history_loading,
                        busy,
                    },
                    &mut self.avatars,
                ),
            }
        };

        for action in actions {
            match action {
                // The folder dialog needs the window's frame.
                Action::Browse => {
                    if !self.busy() {
                        self.error = None;
                        self.picker =
                            Some(folder_picker::open(ui.ctx(), frame, self.browse_start()));
                    }
                }
                action => self.apply_action(ui.ctx(), action),
            }
        }
        self.sync_graph(ui.ctx());
    }

    /// The shells stop as closing their panel stops them. A stop takes about
    /// a tenth of a second; the limit keeps a stuck one from holding the exit.
    fn on_exit(&mut self) {
        let repo = match &mut self.screen {
            Screen::Repo { repo, .. } => repo.terminal.take(),
            Screen::Home(_) => None,
        };
        let preview = self
            .settings_screen
            .as_mut()
            .and_then(|screen| screen.preview.take());
        terminal::close_all(repo.into_iter().chain(preview), Duration::from_secs(2));
    }
}

impl CthulhuApp {
    /// Every action except [`Action::Browse`], which [`eframe::App::ui`] handles
    /// because it needs the frame.
    fn apply_action(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Browse => {}
            Action::Open(path) => {
                self.error = None;
                self.open(ctx, path);
            }
            Action::Home => {
                self.error = None;
                self.settings_screen = None;
                self.go_home(ctx);
            }
            Action::OpenSettings => {
                self.settings_screen.get_or_insert_default();
            }
            Action::CloseSettings => {
                self.settings_screen = None;
            }
            Action::SetPanels(panels) => {
                self.update_settings(|settings| {
                    settings.branches_sidebar_hidden = !panels.branches;
                    settings.detail_sidebar_hidden = !panels.detail;
                    settings.terminal_hidden = !panels.terminal;
                });
            }
            Action::SetUiFont(name) => {
                self.update_settings(|settings| settings.set_ui_font(name));
            }
            Action::SetTerminalFont(name) => {
                self.update_settings(|settings| settings.set_terminal_font(name));
            }
            Action::Fetch(branch) => {
                self.start_sync(ctx, SyncCommand::Fetch(branch));
            }
            Action::Pull => {
                self.start_sync(ctx, SyncCommand::Pull);
            }
            Action::Checkout(name) => {
                self.start_sync(ctx, SyncCommand::Checkout(name));
            }
            Action::SetHistoryColumns(columns) => {
                let columns = columns.normalized();
                if self.settings.history_columns != columns {
                    self.update_settings(|settings| settings.history_columns = columns);
                }
            }
            Action::SetAuthorAvatars(on) => {
                self.update_settings(|settings| settings.author_avatars = on);
            }
        }
    }
}

struct Refreshed {
    git: Git,
    info: RepoInfo,
    branches: Vec<Branch>,
    latest: Option<CommitDetail>,
    github: Option<GitHubRepo>,
}

/// One repository at a time. A dropped receiver stops the loop once the
/// repository being read is done; each of its git commands keeps its own
/// time limit.
fn scan_glances(
    find_git: &GitFinder,
    paths: Vec<PathBuf>,
    sender: &Sender<(PathBuf, home::Glance)>,
    ctx: &egui::Context,
) {
    let git = find_git.git().ok();
    for path in paths {
        let glance = match &git {
            Some(git) => match git::glance(git, &path) {
                Ok(ready) => home::Glance::Ready(ready),
                Err(error) => {
                    find_git.forget_if_gone(&error);
                    home::Glance::Unreadable
                }
            },
            None => home::Glance::Unreadable,
        };
        if sender.send((path, glance)).is_err() {
            break;
        }
        ctx.request_repaint();
    }
}

/// The repository chrome: HEAD, branches and the latest commit, on an open
/// and after a sync. The history graph is read later, so a log failure stays
/// on the repository screen and keeps `last_repository`.
fn reload_repo(git: Git, path: &Path) -> Result<Refreshed, GitError> {
    let info = git::inspect(&git, path)?;
    let branches = git::branches(&git, &info.root, &info.head)?;
    let latest = git::latest_commit(&git, &info.root, &info.head)?;
    // Remotes only enable avatars and links, so an unreadable config is not an error.
    let github = git::remotes(&git, &info.root)
        .ok()
        .and_then(|remotes| gh::github_repo(&remotes));
    Ok(Refreshed {
        git,
        info,
        branches,
        latest,
        github,
    })
}

enum SyncCommand {
    Fetch(String),
    Pull,
    Checkout(String),
}

struct SyncJob {
    kind: SyncKind,
    task: Task<Result<Refreshed, GitError>>,
}

fn run_sync(git: Git, root: &Path, command: &SyncCommand) -> Result<Refreshed, GitError> {
    match command {
        SyncCommand::Fetch(branch) => git::fetch(&git, root, branch)?,
        SyncCommand::Pull => git::pull_ff_only(&git, root)?,
        SyncCommand::Checkout(name) => git::switch_branch(&git, root, name)?,
    }
    reload_repo(git, root)
}

/// The sidebar rows for `branches`. Each keeps its checkbox from `previous`;
/// a branch that was not listed yet stays unchecked, so a fetch does not pull
/// it into the graph. `check_current` also checks the current branch: on
/// open, so the graph is that one line until the user marks more, and after
/// a switch.
fn listed_branches(
    previous: &[ListedBranch],
    branches: Vec<Branch>,
    check_current: bool,
) -> Vec<ListedBranch> {
    branches
        .into_iter()
        .map(|branch| {
            let kept = previous
                .iter()
                .find(|listed| listed.branch.name == branch.name)
                .is_some_and(|listed| listed.checked);
            ListedBranch {
                checked: (check_current && branch.current) || kept,
                branch,
            }
        })
        .collect()
}

impl OpenedRepo {
    /// Checked branches that have commits, in sidebar order, plus detached HEAD.
    ///
    /// Colors and the principal lane come from [`git::graph_tips`], which the
    /// branch list uses as well.
    fn selected_tips(&self) -> Vec<GraphTip> {
        let candidates: Vec<GraphCandidate<'_>> = self
            .branches
            .iter()
            .map(|listed| GraphCandidate {
                name: listed.branch.name.as_str(),
                oid: listed.branch.oid.as_deref(),
                current: listed.branch.current,
                committer_time: listed.branch.committer_time,
                checked: listed.checked,
            })
            .collect();
        git::graph_tips(&candidates, self.info.head.detached_oid())
    }
}

/// The history graph being read for `selection`.
struct GraphLoad {
    selection: Vec<GraphTip>,
    task: Task<Result<HistoryGraph, GitError>>,
}

impl GraphLoad {
    fn start(ctx: &egui::Context, repo: &OpenedRepo, selection: Vec<GraphTip>) -> Self {
        let (git, root, tips) = (repo.git.clone(), repo.info.root.clone(), selection.clone());
        let task = Task::spawn(ctx, move || {
            git::branch_graph(&git, &root, &tips, HISTORY_LIMIT)
        });
        Self { selection, task }
    }
}

impl CthulhuApp {
    fn history_loading(&self) -> bool {
        matches!(
            self.screen,
            Screen::Repo {
                graph_load: Some(_),
                ..
            }
        )
    }

    fn sync_for_open_repo(&self) -> Option<SyncKind> {
        match &self.screen {
            Screen::Repo { sync, .. } => sync.as_ref().map(|job| job.kind),
            Screen::Home(_) => None,
        }
    }

    fn start_sync(&mut self, ctx: &egui::Context, command: SyncCommand) {
        let Screen::Repo { repo, sync, .. } = &mut self.screen else {
            return;
        };
        if sync.is_some() {
            return;
        }
        let root = repo.info.root.clone();
        let git = repo.git.clone();
        let kind = match &command {
            SyncCommand::Fetch(_) => SyncKind::Fetch,
            SyncCommand::Pull => SyncKind::Pull,
            SyncCommand::Checkout(_) => SyncKind::Checkout,
        };
        let task = Task::spawn(ctx, move || run_sync(git, &root, &command));
        *sync = Some(SyncJob { kind, task });
        self.error = None;
    }

    /// Applies a finished fetch, pull or checkout.
    fn poll_sync(&mut self) {
        let Screen::Repo { repo, sync, .. } = &mut self.screen else {
            return;
        };
        let Some((job, done)) = take_finished(sync, |job| &job.task) else {
            return;
        };
        match self
            .find_git
            .outcome(done, "The Git command stopped unexpectedly. Try again.")
        {
            Ok(refreshed) => {
                repo.info = refreshed.info;
                repo.latest = refreshed.latest;
                repo.github = refreshed.github;
                let switched = job.kind == SyncKind::Checkout;
                repo.branches = listed_branches(&repo.branches, refreshed.branches, switched);
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// A graph read for checkboxes that changed since is dropped;
    /// [`Self::sync_graph`] asks for the new selection.
    fn poll_graph(&mut self) {
        let Screen::Repo {
            repo, graph_load, ..
        } = &mut self.screen
        else {
            return;
        };
        let Some((load, done)) = take_finished(graph_load, |load| &load.task) else {
            return;
        };
        if repo.selected_tips() != load.selection {
            return;
        }
        match self
            .find_git
            .outcome(done, "The history graph stopped unexpectedly. Try again.")
        {
            Ok(graph) => {
                repo.graph = graph;
                repo.graph_selection.clone_from(&load.selection);
                repo.graph_requested = load.selection;
                self.error = None;
            }
            Err(error) => {
                repo.graph_requested = load.selection;
                self.error = Some(error.to_string());
            }
        }
    }

    /// Reads the graph again when the checkboxes changed. Neither the
    /// selection in flight nor the last one that failed is asked again.
    fn sync_graph(&mut self, ctx: &egui::Context) {
        let Screen::Repo {
            repo, graph_load, ..
        } = &mut self.screen
        else {
            return;
        };
        let desired = repo.selected_tips();
        if desired == repo.graph_selection {
            return;
        }
        if desired.is_empty() {
            *graph_load = None;
            repo.graph = HistoryGraph::default();
            repo.graph_selection.clear();
            repo.graph_requested.clear();
            return;
        }
        let asked = match graph_load {
            Some(load) => load.selection == desired,
            None => desired == repo.graph_requested,
        };
        if !asked {
            *graph_load = Some(GraphLoad::start(ctx, repo, desired));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use cthulhu_git::git::{Git, GitError, Head, HistoryGraph, RepoInfo};
    use cthulhu_git::settings::{HistoryColumns, Settings};
    use eframe::egui;
    use serde_json::json;
    use tempfile::TempDir;

    use super::avatars::AvatarService;
    use super::home::Glance;
    use super::repo_view::Panels;
    use super::task::Task;
    use super::terminal::{Terminal, TerminalError};
    use super::test_support::{absent_git, commit, listed, opened};
    use super::{
        Action, CthulhuApp, GitFinder, GitHubAuth, GraphLoad, Opening, Refreshed, Screen,
        SettingsScreen, Startup, SyncJob, SyncKind,
    };

    /// The app as it starts on `settings_path`, with a git that is installed nowhere.
    fn app(ctx: &egui::Context, settings_path: Option<PathBuf>) -> CthulhuApp {
        CthulhuApp::new(
            ctx,
            Startup {
                command_line: None,
                settings_path,
                avatars: |_| AvatarService::disabled(),
                find_git: || Ok(absent_git()),
                github: GitHubAuth::offline,
            },
        )
    }

    /// Git is looked for once, and again only after a command could not
    /// start it.
    #[test]
    fn git_is_searched_again_only_once_it_cannot_start() {
        static SEARCHES: AtomicUsize = AtomicUsize::new(0);
        #[expect(
            clippy::unnecessary_wraps,
            reason = "`GitFinder::new` takes a search with the signature of `Git::discover`"
        )]
        fn search() -> Result<Git, GitError> {
            SEARCHES.fetch_add(1, Ordering::SeqCst);
            Ok(absent_git())
        }
        let rejected = GitError::OutputLimit {
            command: "git log".to_owned(),
        };
        let gone = GitError::Spawn(io::ErrorKind::NotFound.into());
        // (the error a command returned before this find, searches so far)
        let cases = [(None, 1), (None, 1), (Some(rejected), 1), (Some(gone), 2)];
        let finder = GitFinder::new(search);
        for (step, (error, searches)) in cases.into_iter().enumerate() {
            if let Some(error) = error {
                finder.fail(error);
            }
            assert!(finder.git().is_ok(), "step {step}");
            assert_eq!(SEARCHES.load(Ordering::SeqCst), searches, "step {step}");
        }
    }

    #[test]
    fn checking_main_makes_it_the_principal_lane() {
        let mut repo = opened("lanes", commit("one"));
        repo.branches = vec![listed("feature", true), listed("main", false)];
        let alone = repo.selected_tips();
        assert_eq!(alone.len(), 1);
        assert!(alone[0].principal);
        assert!(alone[0].current);
        assert_eq!(alone[0].name, "feature");

        repo.branches[1].checked = true;
        let both = repo.selected_tips();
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

    /// How the settings file stands when the app starts.
    #[derive(Debug, Clone, Copy)]
    enum Start {
        Missing,
        Bytes(&'static [u8]),
        Directory,
        NoHomeFolder,
        /// Read fine, then another window leaves it unreadable.
        BrokenLater,
    }

    /// Each action that changes a saved setting, in order, and fields the
    /// file holds after it.
    fn persisting_actions() -> [(Action, serde_json::Value); 5] {
        let columns = HistoryColumns {
            branch: 5,
            graph: 300,
            ..HistoryColumns::default()
        };
        [
            (
                Action::SetPanels(Panels {
                    branches: false,
                    detail: true,
                    terminal: true,
                }),
                json!({
                    "history_sidebar_hidden": true, "detail_sidebar_hidden": false,
                    "terminal_hidden": false
                }),
            ),
            (
                Action::SetUiFont(Some("inter".to_owned())),
                json!({ "ui_font": "inter" }),
            ),
            (
                Action::SetTerminalFont(Some("obel-mono".to_owned())),
                json!({ "terminal_font": "obel-mono" }),
            ),
            // A width out of range goes back to its default.
            (
                Action::SetHistoryColumns(columns),
                json!({ "history_columns": {
                    "branch": 180, "graph": 300, "hash": 110, "message": 370, "author": 200
                } }),
            ),
            (
                Action::SetAuthorAvatars(false),
                json!({ "author_avatars": false }),
            ),
        ]
    }

    /// A file that could not be read is the user's: no later action replaces
    /// it with defaults. A missing file counts as read. After a good load,
    /// another window saves its recents, avatars off and a keychain token;
    /// every action here keeps them, and this window turns its avatars off.
    /// A file that turns unreadable is not written either: each change stays
    /// in this window, and each failed read is shown.
    #[test]
    fn settings_are_written_only_after_a_good_load() {
        // (start, loaded)
        const STARTS: [(Start, bool); 6] = [
            (Start::Missing, true),
            (Start::Bytes(b"{}"), true),
            (Start::Bytes(b"{"), false),
            (Start::Directory, false),
            (Start::NoHomeFolder, false),
            (Start::BrokenLater, true),
        ];
        let ctx = egui::Context::default();
        for (start, loaded) in STARTS {
            let dir = TempDir::new().expect("temp dir");
            let path = dir.path().join("settings.json");
            match start {
                Start::Bytes(bytes) => fs::write(&path, bytes).expect("seed settings"),
                Start::BrokenLater => fs::write(&path, b"{}").expect("seed settings"),
                Start::Directory => fs::create_dir(&path).expect("directory"),
                Start::Missing | Start::NoHomeFolder => {}
            }
            let home = !matches!(start, Start::NoHomeFolder);
            let mut app = app(&ctx, home.then(|| path.clone()));
            // Started the way the window starts it: on, as the defaults say.
            app.avatars.set_enabled(app.settings.author_avatars);
            assert_eq!(app.save_path.is_some(), loaded, "{start:?}");
            assert_eq!(app.error.is_none(), loaded, "{start:?}: {:?}", app.error);
            let error = app.error.clone();
            let other = json!({
                "recent_repositories": ["/other"], "last_repository": "/other",
                "author_avatars": false, "github_token_in_keyring": true
            });
            let broken = matches!(start, Start::BrokenLater);
            if broken {
                fs::write(&path, b"{").expect("the other window breaks the file");
            } else if loaded {
                fs::write(&path, other.to_string()).expect("the other window saves");
            }
            for (action, fields) in persisting_actions() {
                let name = format!("{action:?}");
                let before = fs::read(&path).ok();
                app.apply_action(&ctx, action);
                let avatars = app.avatars.enabled();
                assert_eq!(avatars, app.settings.author_avatars, "{start:?}: {name}");
                let after = fs::read(&path).ok();
                if !loaded || broken {
                    assert_eq!(after, before, "{start:?}: {name} wrote the file");
                    if broken {
                        let kept = serde_json::to_value(&app.settings).expect("settings as JSON");
                        for (field, value) in fields.as_object().expect("fields") {
                            assert_eq!(&kept[field], value, "{start:?}: {name} kept {field}");
                        }
                    }
                    continue;
                }
                let saved: serde_json::Value = serde_json::from_slice(&after.unwrap_or_default())
                    .unwrap_or_else(|error| panic!("{start:?}: {name}: {error}"));
                let other = other.as_object().expect("other");
                for (field, value) in fields.as_object().expect("fields").iter().chain(other) {
                    assert_eq!(&saved[field], value, "{start:?}: {name} saved {field}");
                }
            }
            let error = if broken {
                let read = Settings::load_from(&path).expect_err("still unreadable");
                Some(vec![read.to_string(); persisting_actions().len()].join("\n"))
            } else {
                error
            };
            assert_eq!(app.error, error, "{start:?}");
        }
    }

    /// The app's exit takes the repository's shell and the settings
    /// preview's to `close_all`.
    #[test]
    fn exit_closes_the_repository_and_preview_shells() {
        let ctx = egui::Context::default();
        let mut app = app(&ctx, None);
        let exited = || Some(Terminal::Exited(TerminalError::ShellExited));
        let mut repo = opened("exit", commit("one"));
        repo.terminal = exited();
        app.screen = Screen::Repo {
            repo: Box::new(repo),
            graph_load: None,
            sync: None,
        };
        app.settings_screen = Some(SettingsScreen { preview: exited() });
        eframe::App::on_exit(&mut app);
        let Screen::Repo { repo, .. } = &app.screen else {
            panic!("the exit left the repository");
        };
        assert!(repo.terminal.is_none(), "the repository's shell");
        let preview = app.settings_screen.and_then(|screen| screen.preview);
        assert!(preview.is_none(), "the preview's shell");
    }

    /// The folder chosen in the dialog opens, and an open waits for its
    /// worker. Either one keeps the app busy. A worker that dies is an error
    /// on Home.
    #[test]
    fn an_open_waits_for_its_worker() {
        let ctx = egui::Context::default();
        let mut app = app(&ctx, None);
        let path = PathBuf::from("/repos/slow");
        let (chosen, picked) = mpsc::channel();
        let _ = chosen.send(Some(path.clone()));
        app.picker = Some(Task::from_receiver(picked));
        assert!(app.busy(), "the dialog is open");
        app.poll_picker(&ctx);
        let opened = app.opening.as_ref().map(|opening| &opening.path);
        assert_eq!(opened, Some(&path), "the chosen folder");
        assert!(app.picker.is_none(), "the dialog is still open");
        let (sender, receiver) = mpsc::channel();
        app.opening = Some(Opening {
            path,
            task: Task::from_receiver(receiver),
        });
        app.poll_opening(&ctx);
        assert!(app.opening.is_some(), "the open ended before its worker");
        assert!(app.busy(), "opening");
        drop(sender);
        app.poll_opening(&ctx);
        assert!(app.opening.is_none(), "a dead worker left the open running");
        let error = app.error.as_deref();
        assert_eq!(error, Some("Opening stopped unexpectedly. Try again."));
        assert!(matches!(app.screen, Screen::Home(_)));
    }

    /// The About page's git version and the recent cards' facts come from
    /// workers.
    #[test]
    fn workers_fill_the_about_page_and_the_recent_cards() {
        let ctx = egui::Context::default();
        let dir = TempDir::new().expect("temp dir");
        let settings = dir.path().join("settings.json");
        let gone = dir.path().join("gone");
        let seed = json!({ "recent_repositories": [gone] }).to_string();
        fs::write(&settings, seed).expect("seed settings");
        let mut app = app(&ctx, Some(settings));
        app.ensure_git_version(&ctx);
        let reported = (0..500).any(|_| {
            app.poll_git_version();
            let Screen::Home(scan) = &mut app.screen else {
                return false;
            };
            scan.poll();
            let done = app.git_version.is_some() && scan.glances.contains_key(&gone);
            if !done {
                thread::sleep(Duration::from_millis(10));
            }
            done
        });
        assert!(reported, "the workers never reported");
        assert_eq!(app.git_version.as_deref(), Some("2.43.0"));
        let Screen::Home(scan) = &app.screen else {
            panic!("not on Home");
        };
        assert!(matches!(scan.glances.get(&gone), Some(Glance::Unreadable)));
    }

    /// How a sync worker ends.
    #[derive(Debug, Clone, Copy)]
    enum Answer {
        /// The repository, reloaded with this current branch.
        Current(&'static str),
        Fails,
        Dies,
    }

    /// Each open has its own view and starts reading its history at once, so
    /// its first frame says the history is loading. One sync runs at a time;
    /// its result reloads the branches, and only a switch checks the new
    /// current branch.
    #[test]
    fn an_opened_repository_reads_its_history_and_takes_sync_results() {
        const REFUSED: &str = "`git pull` failed (rejected): refused";
        const STOPPED: &str = "The Git command stopped unexpectedly. Try again.";
        // (the job, how it ends, the error shown, `feature` checked after)
        const CASES: [(SyncKind, Answer, Option<&str>, bool); 4] = [
            (SyncKind::Checkout, Answer::Current("feature"), None, true),
            (SyncKind::Fetch, Answer::Current("feature"), None, false),
            (SyncKind::Pull, Answer::Fails, Some(REFUSED), false),
            (SyncKind::Pull, Answer::Dies, Some(STOPPED), false),
        ];
        let refreshed = |current: &str| Refreshed {
            git: absent_git(),
            info: RepoInfo {
                root: PathBuf::from("/repos/sync"),
                name: "sync".to_owned(),
                head: Head::Branch(current.to_owned()),
            },
            branches: ["main", "feature"]
                .map(|name| listed(name, name == current).branch)
                .into(),
            latest: None,
            github: None,
        };
        let ctx = egui::Context::default();
        let mut app = app(&ctx, None);
        let mut views = Vec::new();
        for (kind, answer, error, checked) in CASES {
            let case = format!("{kind:?} that {answer:?}");
            app.finish_open(&ctx, Path::new("/repos/sync"), Ok(refreshed("main")));
            assert!(app.history_loading(), "{case}: no history read at first");
            app.apply_action(&ctx, Action::Checkout("feature".to_owned()));
            app.apply_action(&ctx, Action::Pull);
            assert_eq!(app.sync_for_open_repo(), Some(SyncKind::Checkout), "{case}");
            let (sender, receiver) = mpsc::channel();
            let task = Task::from_receiver(receiver);
            let _ = match answer {
                Answer::Current(name) => sender.send(Ok(refreshed(name))),
                Answer::Fails => sender.send(Err(GitError::Rejected {
                    command: "git pull".to_owned(),
                    reason: "refused".to_owned(),
                })),
                Answer::Dies => Ok(()),
            };
            drop(sender);
            let Screen::Repo { repo, sync, .. } = &mut app.screen else {
                panic!("{case}: not opened: {:?}", app.error);
            };
            views.push(repo.view_id);
            *sync = Some(SyncJob { kind, task });
            app.poll_sync();
            assert_eq!(app.sync_for_open_repo(), None, "{case}");
            assert_eq!(app.error.as_deref(), error, "{case}");
            let Screen::Repo { repo, .. } = &app.screen else {
                panic!("{case}: not on the repository");
            };
            let feature = repo
                .branches
                .iter()
                .find(|listed| listed.branch.name == "feature");
            assert_eq!(
                feature.map(|listed| listed.checked),
                Some(checked),
                "{case}"
            );
        }
        views.dedup();
        assert_eq!(views.len(), CASES.len(), "opens share a view");
    }

    /// What happens on screen while the history worker reads the graph.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Meanwhile {
        Nothing,
        OpenAnother,
        GoHome,
        CheckTopic,
        UncheckFeature,
        UncheckAll,
    }

    /// How the worker ends.
    #[derive(Debug, Clone, Copy)]
    enum Worker {
        Sends,
        Fails,
        Dies,
        Busy,
    }

    /// The drawn graph after the next frame.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Graph {
        Kept,
        Applied,
        Cleared,
    }

    /// The history load after the next frame.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Load {
        Idle,
        Same,
        Restarted,
    }

    const EARLIER: &str = "an earlier error";
    const FAILED: &str = "`git log` failed (rejected): the log failed";
    const STOPPED: &str = "The history graph stopped unexpectedly. Try again.";

    /// Meanwhile, worker, loading, graph, error, requested, load.
    #[rustfmt::skip]
    type GraphCase = (Meanwhile, Worker, bool, Graph, Option<&'static str>, bool, Load);

    /// The repository shows the graph of `main`; the user has just checked
    /// `feature`, and the worker is reading `main` and `feature`.
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one table of what happens meanwhile and how the worker answers"
    )]
    fn a_graph_result_lands_only_on_the_selection_that_asked() {
        #[rustfmt::skip]
        const CASES: [GraphCase; 9] = [
            (Meanwhile::Nothing, Worker::Sends, true, Graph::Applied, None, true, Load::Idle),
            // A failure is not asked again until the checkboxes change.
            (Meanwhile::Nothing, Worker::Fails, true, Graph::Kept, Some(FAILED), true, Load::Idle),
            (Meanwhile::Nothing, Worker::Dies, true, Graph::Kept, Some(STOPPED), true, Load::Idle),
            // The same selection is not asked twice while it is in flight.
            (Meanwhile::Nothing, Worker::Busy, true, Graph::Kept, Some(EARLIER), false, Load::Same),
            // The repository on screen keeps its load while another one opens.
            (Meanwhile::OpenAnother, Worker::Sends, true, Graph::Applied, None, true, Load::Idle),
            (Meanwhile::GoHome, Worker::Sends, false, Graph::Kept, None, false, Load::Idle),
            (Meanwhile::CheckTopic, Worker::Busy, true, Graph::Kept, Some(EARLIER), false, Load::Restarted),
            (Meanwhile::UncheckFeature, Worker::Sends, true, Graph::Kept, Some(EARLIER), false, Load::Idle),
            (Meanwhile::UncheckAll, Worker::Sends, true, Graph::Cleared, Some(EARLIER), false, Load::Idle),
        ];
        let ctx = egui::Context::default();
        for (meanwhile, worker, loading, graph, error, requested, load) in CASES {
            let case = format!("{meanwhile:?}, then the worker {worker:?}");
            let dir = TempDir::new().expect("temp dir");
            let settings = dir.path().join("settings.json");
            let mut app = app(&ctx, Some(settings.clone()));
            let last = Some(PathBuf::from("/repos/history"));
            app.settings.last_repository.clone_from(&last);
            app.error = Some(EARLIER.to_owned());
            let mut repo = opened("history", commit("one"));
            let mut feature = listed("feature", false);
            feature.checked = true;
            feature.branch.oid = Some("b".repeat(40));
            repo.branches.push(feature);
            let selection = repo.selected_tips();
            match meanwhile {
                Meanwhile::CheckTopic => {
                    let mut topic = listed("topic", false);
                    topic.checked = true;
                    topic.branch.oid = Some("c".repeat(40));
                    repo.branches.push(topic);
                }
                Meanwhile::UncheckFeature => repo.branches[1].checked = false,
                Meanwhile::UncheckAll => {
                    for branch in &mut repo.branches {
                        branch.checked = false;
                    }
                }
                _ => {}
            }
            let (sender, receiver) = mpsc::channel();
            let task = Task::from_receiver(receiver);
            let selection_load = GraphLoad {
                selection: selection.clone(),
                task,
            };
            let (repo, graph_load) = (Box::new(repo), Some(selection_load));
            app.screen = Screen::Repo {
                repo,
                graph_load,
                sync: None,
            };
            match meanwhile {
                Meanwhile::OpenAnother => {
                    app.apply_action(&ctx, Action::Open(PathBuf::from("/repos/another")));
                }
                Meanwhile::GoHome => {
                    // The frame that handles Home ends with `sync_graph`.
                    app.apply_action(&ctx, Action::Home);
                    app.sync_graph(&ctx);
                }
                _ => {}
            }
            assert_eq!(app.history_loading(), loading, "{case}");

            // A dropped load has no receiver left, so a send may fail.
            let _ = match worker {
                Worker::Sends => sender.send(Ok(HistoryGraph {
                    truncated: true,
                    ..HistoryGraph::default()
                })),
                Worker::Fails => sender.send(Err(GitError::Rejected {
                    command: "git log".to_owned(),
                    reason: "the log failed".to_owned(),
                })),
                Worker::Dies | Worker::Busy => Ok(()),
            };
            // Moved in either way, so a dead worker's sender is gone now.
            let sender = (!matches!(worker, Worker::Dies)).then_some(sender);
            app.poll_graph();
            app.sync_graph(&ctx);

            assert_eq!(app.error.as_deref(), error, "{case}");
            // Only the load the test started still listens to its sender.
            let same =
                sender.is_some_and(|sender| sender.send(Ok(HistoryGraph::default())).is_ok());
            let now = match (app.history_loading(), same) {
                (false, _) => Load::Idle,
                (true, true) => Load::Same,
                (true, false) => Load::Restarted,
            };
            assert_eq!(now, load, "{case}");
            match &app.screen {
                Screen::Repo { repo, .. } => {
                    let shown = if repo.graph.truncated {
                        Graph::Applied
                    } else if repo.graph.rows.is_empty() {
                        Graph::Cleared
                    } else {
                        Graph::Kept
                    };
                    assert_eq!(shown, graph, "{case}");
                    assert_eq!(repo.graph_requested == selection, requested, "{case}");
                }
                Screen::Home(_) => assert_eq!(meanwhile, Meanwhile::GoHome, "{case}"),
            }
            // Leaving the repository keeps it for the next launch, and nothing
            // here is a reason to write the settings.
            assert_eq!(app.settings.last_repository, last, "{case}");
            assert!(!settings.exists(), "{case}: settings were written");
        }
    }
}
