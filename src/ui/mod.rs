//! The window: a home screen, a repository view, and a settings screen.
//!
//! On launch, a folder passed on the command line opens first, then the last
//! repository from the settings, otherwise the home screen shows. Every open
//! runs on a worker; at launch it runs behind the startup animation, which
//! ends on the screen there is by then. The history graph follows on another
//! worker.
//! The screens, the workers and the open are described in `docs/UI.md`,
//! settings in `docs/SETTINGS.md`, themes in `docs/THEMES.md`, bundled faces
//! in `docs/FONTS.md`.

#[cfg(test)]
mod app_tests;
mod avatars;
mod branch_glow;
mod changes;
mod commit;
mod diff_view;
mod folder_picker;
mod fonts;
mod github_auth;
mod history;
#[cfg(test)]
mod history_tests;
mod home;
mod hover;
mod icons;
mod intro;
mod leave;
#[cfg(test)]
mod network_tests;
mod repo_view;
#[cfg(test)]
mod repo_view_tests;
mod settings;
mod shortcuts;
#[cfg(test)]
mod state_tests;
mod task;
mod terminal;
#[cfg(test)]
mod test_support;
mod theme;
mod watch;
mod widgets;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cthulhu_git::git::{
    self, Branch, CommitDetail, Deletion, Git, GitError, GraphCandidate, GraphTip, Head,
    HistoryGraph, Moved, RepoInfo,
};
use cthulhu_git::github::{self as gh, GitHubRemote};
use cthulhu_git::settings::{HistoryColumns, Settings, SettingsError};
use eframe::egui;

pub use avatars::AvatarService;
pub use branch_glow::install as install_branch_glow;
use folder_picker::FolderPicker;
pub use github_auth::GitHubAuth;
use intro::Exit;
pub use intro::Intro;
use shortcuts::Command;
use task::{Stopped, Task};
use watch::{Due, Unread, Watched};

/// Newest commits read for the branch graph; the view says when there are more.
const HISTORY_LIMIT: usize = 1000;

/// How long a launch without the animation waits for the first open while
/// eframe keeps the window hidden. A quick open is installed by then, so the first frame is the
/// repository, not Home. Comparing many branches with their upstreams in a
/// long history takes seconds, and a window hidden that long looks like a
/// launch that failed: it shows Home opening the folder instead.
const STARTUP_OPEN_WAIT: Duration = Duration::from_secs(1);

/// How long the window waits for git when it closes.
const EXIT_WAIT: Duration = Duration::from_secs(5);

/// How long a command that was told to stop has before the window closes.
const STOP_WAIT: Duration = Duration::from_secs(3);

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
    /// The branch HEAD was last on. A detached HEAD does not change it.
    pub last_branch: Option<String>,
    pub branches: Vec<ListedBranch>,
    /// Commits reachable from each tip counted so far, by hash. `None` when
    /// git could not walk them.
    pub counts: HashMap<String, Option<u64>>,
    /// The tips whose commits are being counted.
    pub counting: Option<Counting>,
    pub latest: Option<CommitDetail>,
    /// New on every open, so the history starts scrolled to the top each time.
    pub view_id: egui::Id,
    /// Shell for this repository. `None` until the terminal strip is shown.
    pub terminal: Option<terminal::Terminal>,
    /// The shortcut showed the terminal: it gets the keyboard once its shell
    /// has started.
    pub focus_terminal: bool,
    /// The terminal takes the place of the history and the commit details,
    /// instead of its strip. Not saved: a repository opens on its history.
    pub full_terminal: bool,
    /// The remotes on GitHub, the preferred one first: that one answers for
    /// avatars and issue links.
    pub github: Vec<GitHubRemote>,
    /// Commit details read for the history hover.
    pub hover: hover::HoverCache,
    /// Which of `github` each commit shown was pushed to, for its link.
    pub pushed: hover::PushedCache,
    /// The diffs of the changes modal. Kept across opens of the same file.
    pub diffs: changes::DiffCache,
    /// The file list and diff, when View changes is open.
    pub changes: Option<changes::Changes>,
    /// What is not committed yet, and the modal that commits it.
    pub work: commit::WorkTree,
    /// The branch the user is asked about before it is deleted.
    pub deletion: Option<Deletion>,
    pub watched: Watched,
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
    /// Local branch to delete.
    DeleteBranch {
        name: String,
        /// What the user agreed to, once asked.
        agreed: Option<Deletion>,
    },
    /// Commit what is staged, with this message.
    Commit(String),
    /// Stop the fetch, pull or commit under way.
    CancelSync,
    /// Read the repository again without running a command: the user left the
    /// terminal, where a command may have changed it. Coming back to the
    /// window does the same, without an action.
    Reload,
    SetHistoryColumns(HistoryColumns),
    /// The id of a shortcut and its new keys, `None` for the default ones.
    SetShortcut(&'static str, Option<String>),
    ResetShortcuts,
    SetAuthorAvatars(bool),
    /// For the next launch.
    SetStartupAnimation(bool),
}

/// Why the folder button is disabled while a dialog or an open is running.
const FOLDER_BUSY: &str = "A folder is already being opened.";

/// What is running against the open repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncKind {
    Fetch,
    Pull,
    Checkout,
    DeleteBranch,
    Commit,
    /// Putting back what was staged before a commit that was not made.
    Restore,
}

impl SyncKind {
    /// Why a control that would leave the repository is disabled meanwhile.
    fn wait(self) -> &'static str {
        match self {
            Self::Fetch => "Wait for the fetch to finish.",
            Self::Pull => "Wait for the pull to finish.",
            Self::Checkout => "Wait for the branch switch to finish.",
            Self::DeleteBranch => "Wait for the branch to be deleted.",
            Self::Commit => "Wait for the commit to finish.",
            Self::Restore => "Wait for the staged files to be put back.",
        }
    }
}

enum Screen {
    Home,
    Repo(Box<OpenedRepo>),
}

type OpenResult = Result<(Refreshed, Watched), GitError>;

struct Opening {
    path: PathBuf,
    task: Task<OpenResult>,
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

/// What the home-screen scan reads of one card, or one `Err` instead of any
/// when git could not be run.
type GlanceResult = Result<(PathBuf, home::Glance), GitError>;

pub struct CthulhuApp {
    settings: Settings,
    /// `None` when the OS reports no home folder; settings are then not saved.
    settings_path: Option<PathBuf>,
    /// Why the settings file was not read at startup. A missing file still
    /// counts as read. While this is set nothing is written, so the next
    /// action cannot replace the user's file with defaults, and every screen
    /// says so on a line that nothing clears.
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
    /// The shell drawn on the Terminal settings page, whether the list of
    /// typefaces is open, and the shortcut being changed. That shell is separate
    /// from the repository terminal so its size does not resize that session.
    /// Dropped when settings closes; not saved.
    page_state: settings::PageState,
    graph_load: Option<GraphLoad>,
    sync_job: Option<SyncJob>,
    avatars: AvatarService,
    github: GitHubAuth,
    /// `git --version` for the About page, or why it could not be read.
    /// `None` until Settings has asked. A failure is asked again the next
    /// time Settings opens: the user may have fixed git meanwhile.
    git_version: Option<Result<String, JobError>>,
    git_probe: Option<Task<Result<String, GitError>>>,
    /// Branch and latest commit for the recent list, kept until the next scan
    /// reports that path again. Missing means no scan has yet.
    glances: HashMap<PathBuf, home::Glance>,
    /// Paths the current or previous home scan was started with, in order.
    glance_paths: Vec<PathBuf>,
    /// The scan under way. Dropping it disconnects the worker, which stops
    /// after the git command it is already in.
    glance_scan: Option<Receiver<GlanceResult>>,
    /// Why the Home scan could not run git. Home says it once; the cards
    /// then show no facts rather than each one "Can't read".
    glance_git_error: Option<String>,
    /// The previous frame showed Home. Returning to it, from a repository or
    /// from Settings, scans again.
    was_home: bool,
    /// The startup animation, until it ends.
    intro: Option<Intro>,
    /// The window lost the focus since the repository on screen was opened.
    left_window: bool,
    leaving: leave::Leaving,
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
    ///
    /// `avatars` and `github` are how the window reaches GitHub, Gravatar and
    /// the keychain. The settings decide here whether a launch uses them.
    ///
    /// `intro` is the animation the window opens with, unless the settings turn
    /// it off. The startup repository opens behind it.
    pub fn new(
        ctx: &egui::Context,
        command_line: Option<PathBuf>,
        settings_path: Option<PathBuf>,
        mut avatars: AvatarService,
        mut github: GitHubAuth,
        intro: Option<Intro>,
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
        avatars.set_enabled(settings.author_avatars);
        let intro = intro.filter(|_| settings.startup_animation);
        // Only a user who saved a token ever reaches the keychain.
        if settings.github_token_in_keyring {
            github.load(ctx);
        }
        let mut app = Self::idle(
            settings,
            settings_path,
            settings_unread,
            fonts,
            avatars,
            github,
        );
        if let Some((path, saved)) = startup {
            app.open(ctx, path, saved);
            if intro.is_none() {
                app.poll_opening(ctx, STARTUP_OPEN_WAIT);
            }
        }
        app.intro = intro;
        app
    }

    /// Home, with no repository, job or answer yet.
    fn idle(
        settings: Settings,
        settings_path: Option<PathBuf>,
        settings_unread: Option<String>,
        fonts: fonts::FontService,
        avatars: AvatarService,
        github: GitHubAuth,
    ) -> Self {
        Self {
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
            page_state: settings::PageState::default(),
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
            intro: None,
            left_window: false,
            leaving: leave::Leaving::default(),
        }
    }

    /// One `git --version` when Settings opens. A later visit reuses an answer;
    /// a failure is asked again (`Action::OpenSettings` clears it).
    fn ensure_git_version(&mut self, ctx: &egui::Context) {
        if self.git_version.is_some() || self.git_probe.is_some() {
            return;
        }
        self.git_probe = Some(Task::spawn(ctx, || {
            Git::discover().map(|git| git.version.to_string())
        }));
    }

    fn poll_git_version(&mut self) {
        let Some(answer) = self.git_probe.as_ref().and_then(Task::poll) else {
            return;
        };
        self.git_probe = None;
        self.git_version = Some(match answer {
            Ok(answer) => answer.map_err(JobError::from),
            Err(Stopped) => Err(JobError::Stopped("The Git check stopped unexpectedly.")),
        });
    }

    /// Starts a scan when Home appears or the recent list changes. Repos are
    /// read one after another on one thread, and each result repaints.
    fn sync_glances(&mut self, ctx: &egui::Context) {
        self.poll_glances();
        // Behind the animation nobody reads the cards, and the repository that
        // is opening may take the place of Home.
        let hidden = self.intro.is_some() && self.opening.is_some();
        let on_home = matches!(self.screen, Screen::Home) && !self.settings_open && !hidden;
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
        self.glances.retain(|path, _| paths.contains(path));
        // The scan says again whether git runs. A repository that did not open
        // for the same reason left the same text on the banner.
        if let Some(stale) = self.glance_git_error.take() {
            self.drop_error(&stale);
        }
        self.glance_paths.clone_from(&paths);
        // Drop the previous receiver before the new thread starts, so the old
        // worker notices and does not keep reading after the list changed.
        self.glance_scan = None;
        if paths.is_empty() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        // Without a thread the cards keep what they last said.
        let _ = thread::Builder::new()
            .name("glances".to_owned())
            .spawn(move || scan_glances(paths, sender, ctx));
        self.glance_scan = Some(receiver);
    }

    fn poll_glances(&mut self) {
        let Some(scan) = self.glance_scan.take() else {
            return;
        };
        // `start_glance` drops the receiver of a list it replaces, so every
        // message is about `glance_paths`.
        loop {
            match scan.try_recv() {
                Ok(Ok((path, glance))) => {
                    self.glances.insert(path, glance);
                }
                Ok(Err(error)) => self.glance_git_error = Some(error.to_string()),
                Err(TryRecvError::Empty) => {
                    self.glance_scan = Some(scan);
                    return;
                }
                Err(TryRecvError::Disconnected) => return,
            }
        }
    }

    /// Moves the startup animation on, and draws it over a repository. Home
    /// draws it itself, since the logo lands there.
    fn advance_intro(&mut self, ctx: &egui::Context) {
        let Some(intro) = &mut self.intro else {
            return;
        };
        let in_repo = matches!(self.screen, Screen::Repo(_));
        let exit = if in_repo { Exit::Fade } else { Exit::Land };
        if !intro.advance(ctx, exit) {
            self.intro = None;
        } else if in_repo {
            intro.paint(ctx, None);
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
            // Saved even when this window's copy already says so: another
            // window may have changed the file.
            github_auth::Change::InKeychain(stored) => {
                self.update_settings(move |settings| {
                    settings.github_token_in_keyring = stored;
                });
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
        let worker_path = path.clone();
        let worker_ctx = ctx.clone();
        let task = Task::spawn(ctx, move || load(&worker_ctx, &worker_path, saved));
        self.opening = Some(Opening { path, task });
    }

    fn close_settings(&mut self) {
        self.settings_open = false;
        self.page_state = settings::PageState::default();
    }

    /// Installs the open's result if it arrives within `wait`.
    fn poll_opening(&mut self, ctx: &egui::Context, wait: Duration) {
        let Some(Opening { path, task }) = self.opening.take() else {
            return;
        };
        match task.wait(wait) {
            None => self.opening = Some(Opening { path, task }),
            Some(Ok(result)) => {
                self.finish_open(&path, result);
                // Not left to the end of the frame: the center would first
                // say "No commits yet."
                self.sync_graph(ctx);
            }
            // A worker that died says nothing about the folder: it stays the
            // last repository.
            Some(Err(Stopped)) => self.note_error("Opening stopped unexpectedly. Try again."),
        }
    }

    /// Installs the repository. A failed open shows its error on the screen
    /// it was started from: Home at launch, or the repository still open, so
    /// a folder that is not a repository does not cost the user that one.
    ///
    /// The history graph is not part of this result. A later log failure stays
    /// on the repository screen and keeps `last_repository`.
    fn finish_open(&mut self, path: &Path, result: OpenResult) {
        match result {
            Ok((refreshed, watched)) => {
                // The history of the repository it replaces is not waited for.
                self.graph_load = None;
                let root = refreshed.info.root.clone();
                self.update_settings(move |settings| settings.remember_repository(&root));
                self.opened_count += 1;
                // Just read: the focus that comes back from the folder dialog
                // has nothing new to read.
                self.left_window = false;
                self.screen = Screen::Repo(Box::new(OpenedRepo {
                    last_branch: refreshed.info.head.branch().map(str::to_owned),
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
                    // Only the current branch starts checked, so the graph is
                    // one line until the user marks more.
                    branches: refreshed
                        .branches
                        .into_iter()
                        .map(|branch| ListedBranch {
                            checked: branch.current,
                            branch,
                        })
                        .collect(),
                    counts: HashMap::new(),
                    counting: None,
                    latest: refreshed.latest,
                    view_id: egui::Id::unique(("repo-view", self.opened_count)),
                    terminal: None,
                    focus_terminal: false,
                    full_terminal: false,
                    github: refreshed.github,
                    hover: hover::HoverCache::default(),
                    pushed: hover::PushedCache::default(),
                    diffs: changes::DiffCache::default(),
                    changes: None,
                    work: commit::WorkTree::default(),
                    deletion: None,
                    watched,
                }));
                self.clear_error();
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
            }
        }
    }

    fn poll_picker(&mut self, ctx: &egui::Context) {
        let Some(choice) = self.picker.as_ref().and_then(FolderPicker::poll) else {
            return;
        };
        self.picker = None;
        if let Some(path) = choice {
            self.leave(ctx, leave::Leave::Open(path));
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

    /// What the shortcuts pressed in this frame ask for. They wait while a
    /// modal is open, which would lose what it holds or stay over another
    /// screen; the one of Settings reads the new keys of a shortcut.
    fn pressed_shortcuts(&mut self, ctx: &egui::Context) -> Vec<Action> {
        let modal = ctx.memory(|memory| memory.top_modal_layer().is_some());
        if modal {
            return Vec::new();
        }
        shortcuts::take(ctx, &self.settings.shortcuts)
            .into_iter()
            .filter_map(|command| {
                if let Screen::Repo(repo) = &mut self.screen
                    && !self.settings_open
                    && repo_view::lone_shortcut(ctx, repo, command, &self.settings)
                {
                    return None;
                }
                self.shortcut_action(command)
            })
            .collect()
    }

    /// `None` where the button that does the same is disabled or not there, and
    /// when only the place of the terminal changes, which is not a setting.
    fn shortcut_action(&mut self, command: Command) -> Option<Action> {
        let syncing = self.sync_for_open_repo().is_some();
        let at_home = matches!(self.screen, Screen::Home) && !self.settings_open;
        let repo = match &mut self.screen {
            Screen::Repo(repo) if !self.settings_open => Some(repo),
            _ => None,
        };
        match command {
            Command::OpenSettings => (!self.settings_open).then_some(Action::OpenSettings),
            Command::Home => (!syncing && !at_home).then_some(Action::Home),
            Command::Browse => (!syncing).then_some(Action::Browse),
            Command::ToggleBranches => repo.map(|_| Action::ToggleBranchesSidebar),
            Command::ToggleDetail => {
                // Under the full terminal they may be open already.
                let covered = std::mem::take(&mut repo?.full_terminal);
                (!covered || self.settings.detail_sidebar_hidden)
                    .then_some(Action::ToggleDetailSidebar)
            }
            Command::ToggleTerminal => {
                let repo = repo?;
                // The strip lives in the detail sidebar: hiding that hides it too.
                let sidebar_hidden = self.settings.detail_sidebar_hidden;
                let strip_hidden = sidebar_hidden || self.settings.terminal_hidden;
                // The full terminal goes back to its strip.
                let was_full = std::mem::take(&mut repo.full_terminal);
                repo.focus_terminal = was_full || strip_hidden;
                if was_full && !strip_hidden {
                    None
                } else if sidebar_hidden && !self.settings.terminal_hidden {
                    Some(Action::ToggleDetailSidebar)
                } else {
                    Some(Action::ToggleTerminal)
                }
            }
            Command::ToggleFullTerminal => {
                let repo = repo?;
                repo.full_terminal = !repo.full_terminal;
                repo.focus_terminal = repo.full_terminal;
                None
            }
        }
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
/// file is left as it is. Avatars start off then: the file may turn them off.
fn loaded_settings(loaded: Option<Result<Settings, SettingsError>>) -> (Settings, Option<String>) {
    match loaded {
        Some(Ok(settings)) => (settings, None),
        Some(Err(error)) => {
            let settings = Settings {
                author_avatars: false,
                ..Settings::default()
            };
            (settings, Some(error.to_string()))
        }
        None => (
            Settings::default(),
            Some("No home folder was found, so settings will not be saved.".to_owned()),
        ),
    }
}

impl eframe::App for CthulhuApp {
    fn on_exit(&mut self) {
        self.leave_commit();
        let repo = match &mut self.screen {
            Screen::Repo(repo) => repo.terminal.take(),
            Screen::Home => None,
        };
        let preview = self.page_state.preview.take();
        terminal::close_all(repo.into_iter().chain(preview), Duration::from_secs(2));
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.poll_opening(ui.ctx(), Duration::ZERO);
        self.advance_intro(ui.ctx());
        self.poll_graph();
        self.poll_sync(ui.ctx());
        self.poll_watch(ui.ctx());
        self.poll_work(ui.ctx());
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
        // Before anything draws: the terminal and the fields take the keys.
        let pressed = self.pressed_shortcuts(ui.ctx());

        let syncing = self.sync_for_open_repo();
        let history_loading = self.history_loading();
        // One box over the history: a second would leave it no room in the
        // smallest window.
        let joined = self
            .settings_unread
            .as_ref()
            .zip(self.error.as_ref())
            .map(|(unread, error)| format!("{unread}\n{error}"));
        let banner = joined
            .as_deref()
            .or(self.settings_unread.as_deref())
            .or(self.error.as_deref());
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
            terminal::service(ui.ctx(), &mut self.page_state.preview);
            // Settings asked above, so no answer yet means it is on its way.
            let git_label = match &self.git_version {
                Some(Ok(answer)) => answer.clone(),
                Some(Err(error)) => error.to_string(),
                None => "Checking…".to_owned(),
            };
            let view = settings::SettingsView {
                author_avatars: self.settings.author_avatars,
                startup_animation: self.settings.startup_animation,
                shortcuts: self.settings.shortcuts.clone(),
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
                &mut self.page_state,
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
                        intro: self.intro.as_ref(),
                    },
                )
                .into_iter()
                .collect(),
                Screen::Repo(repo) => repo_view::show(
                    ui,
                    repo,
                    &repo_view::ViewState {
                        error: banner,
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

        for action in pressed.into_iter().chain(actions) {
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
                Action::Home => self.leave(ui.ctx(), leave::Leave::Home),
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
                Action::DeleteBranch { name, agreed } => {
                    self.start_sync(ui.ctx(), SyncCommand::DeleteBranch { name, agreed });
                }
                Action::Commit(message) => {
                    self.start_sync(ui.ctx(), SyncCommand::Commit(message));
                }
                Action::CancelSync => {
                    if let Some(job) = &self.sync_job {
                        job.cancel.cancel();
                    }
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
                Action::SetShortcut(id, keys) => {
                    self.update_settings(move |settings| {
                        match &keys {
                            Some(keys) => settings.shortcuts.insert(id.to_owned(), keys.clone()),
                            None => settings.shortcuts.remove(id),
                        };
                    });
                }
                Action::ResetShortcuts => {
                    self.update_settings(|settings| settings.shortcuts.clear());
                }
                Action::SetAuthorAvatars(on) => {
                    self.avatars.set_enabled(on);
                    self.update_settings(move |settings| settings.author_avatars = on);
                }
                Action::SetStartupAnimation(on) => {
                    self.update_settings(move |settings| settings.startup_animation = on);
                }
            }
        }
        self.poll_leaving(ui.ctx());
        self.sync_graph(ui.ctx());
        self.sync_counts(ui.ctx());
    }
}

struct Refreshed {
    info: RepoInfo,
    branches: Vec<Branch>,
    latest: Option<CommitDetail>,
    detached_oid: Option<String>,
    github: Vec<GitHubRemote>,
}

/// One repository at a time. A dropped receiver stops the loop; the git
/// command already running is left to finish under its own time limit.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the worker thread owns the sender and the egui context until the scan ends"
)]
fn scan_glances(paths: Vec<PathBuf>, sender: Sender<GlanceResult>, ctx: egui::Context) {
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
        if sender.send(Ok((path, glance))).is_err() {
            break;
        }
        ctx.request_repaint();
    }
}

/// Repository chrome. The history graph is not built here, so a log failure
/// does not reject the open or forget the repository.
/// A `saved` path is a root that opened before, and must still be one (see
/// [`git::inspect_root`]). Any other may be a folder inside the repository.
fn load(ctx: &egui::Context, path: &Path, saved: bool) -> OpenResult {
    let git = Git::discover()?;
    let watched = Watched::start(ctx, &git, path);
    let info = if saved {
        git::inspect_root(&git, path)?
    } else {
        git::inspect(&git, path)?
    };
    Ok((read_repo(&git, info)?, watched))
}

/// Branches and the latest commit of the repository `info` found, without
/// rebuilding the graph.
fn read_repo(git: &Git, info: git::RepoInfo) -> Result<Refreshed, GitError> {
    let branches = git::branches(git, &info.root, &info.head)?;
    let latest = git::latest_commit(git, &info.root, &info.head)?;
    let detached_oid = match &info.head {
        Head::Detached { .. } => Some(git::head_commit_oid(git, &info.root)?),
        Head::Branch(_) | Head::Unborn(_) => None,
    };
    // Remotes only enable avatars and links, so an unreadable config is not an error.
    let github =
        git::remotes(git, &info.root).map_or_default(|remotes| gh::github_remotes(&remotes));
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
    DeleteBranch {
        name: String,
        agreed: Option<Deletion>,
    },
    Commit(String),
    Reload,
}

impl SyncCommand {
    /// What the bar shows while it runs. A reload shows nothing.
    fn kind(&self) -> Option<SyncKind> {
        match self {
            Self::Fetch(_) => Some(SyncKind::Fetch),
            Self::Pull => Some(SyncKind::Pull),
            Self::Checkout(_) => Some(SyncKind::Checkout),
            Self::DeleteBranch { .. } => Some(SyncKind::DeleteBranch),
            Self::Commit(_) => Some(SyncKind::Commit),
            Self::Reload => None,
        }
    }
}

struct SyncJob {
    view_id: egui::Id,
    /// `None` for a reload, which keeps the controls enabled and which a
    /// command replaces: the command reads the repository again anyway.
    kind: Option<SyncKind>,
    task: Task<SyncOutcome>,
    /// A reload was asked for while this job ran. The shell may have changed
    /// the repository after the job read it, so one more starts when it lands.
    reread: bool,
    cancel: git::Cancel,
}

/// The command's own result and the repository as it is afterwards.
///
/// A failed command can still have changed the repository: a pull fetches
/// before it refuses, and a failing `post-checkout` hook runs after HEAD has
/// moved. So the repository is read again either way.
struct SyncOutcome {
    /// `Ok` carries what git warned about while succeeding, or which branch
    /// was deleted.
    command: Result<Option<String>, JobError>,
    /// `None` when git could not be run or the worker stopped.
    refreshed: Option<Result<Refreshed, GitError>>,
}

fn run_sync(root: &Path, command: &SyncCommand, unread: &Unread) -> SyncOutcome {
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
        SyncCommand::DeleteBranch { name, agreed } => {
            git::delete_branch(&git, root, name, agreed.as_ref())
                .map(|tip| Some(format!("Deleted {name} (was {})", git::short_oid(&tip))))
        }
        SyncCommand::Commit(message) => git::commit(&git, root, message),
        SyncCommand::Reload => Ok(None),
    };
    unread.read_all();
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

/// Keeps the sidebar checkboxes while HEAD stays on its branch. One that was
/// not in the list yet stays unchecked, so a fetch does not pull it into the
/// graph. A switch, here or in another program, leaves only the branch it
/// landed on, as when the repository opens: otherwise each one would add a
/// branch and none would ever go.
fn apply_refresh(repo: &mut OpenedRepo, refreshed: Refreshed) {
    // A rebase detaches HEAD and comes back to the branch it left. That is no
    // switch.
    let landed = refreshed.info.head.branch();
    let switched = landed.is_some() && landed != repo.last_branch.as_deref();
    if switched {
        repo.last_branch = landed.map(str::to_owned);
    }
    let previous = std::mem::take(&mut repo.branches);
    repo.info = refreshed.info;
    repo.latest = refreshed.latest;
    repo.detached_oid = refreshed.detached_oid;
    repo.github = refreshed.github;
    repo.branches = refreshed
        .branches
        .into_iter()
        .map(|branch| {
            let checked = if switched {
                branch.current
            } else {
                previous
                    .iter()
                    .find(|listed| listed.branch.name == branch.name)
                    .is_some_and(|listed| listed.checked)
            };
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
    task: Task<Result<HistoryGraph, GitError>>,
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
            .or_else(|| repo.work.is_restoring().then_some(SyncKind::Restore))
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
        let unread = repo.watched.unread.clone();
        let cancel = git::Cancel::default();
        let handle = cancel.clone();
        let task = Task::spawn(ctx, move || {
            handle.scope(|| run_sync(&root, &command, &unread))
        });
        // A reload is not something the user asked for: the banner stays.
        if kind.is_some() {
            self.clear_error();
        }
        self.sync_job = Some(SyncJob {
            view_id,
            kind,
            task,
            reread: false,
            cancel,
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
        let Some(outcome) = self.sync_job.as_ref().and_then(|job| job.task.poll()) else {
            return;
        };
        let Some(job) = self.sync_job.take() else {
            return;
        };
        let outcome = outcome.unwrap_or(SyncOutcome {
            command: Err(JobError::Stopped(
                "The Git command stopped unexpectedly. Try again.",
            )),
            refreshed: None,
        });
        let Screen::Repo(repo) = &mut self.screen else {
            return;
        };
        if repo.view_id != job.view_id {
            return;
        }
        let read_again = outcome.refreshed.is_some();
        let read_error = match outcome.refreshed {
            Some(Ok(refreshed)) => {
                apply_refresh(repo, refreshed);
                None
            }
            Some(Err(error)) => Some(error.to_string()),
            None => None,
        };
        // A commit may have a new tag or be on GitHub now, and what a hover, a
        // diff, a count or the history failed on, such as an object not fetched
        // yet, may be fixed now. A patch that was read does not change.
        if outcome.command.is_ok() {
            repo.hover.refresh();
            repo.pushed.refresh();
            repo.diffs.forget_failures();
            repo.counts.retain(|_, count| count.is_some());
            if repo.history_failure.is_some() {
                repo.graph_requested.clear();
            }
        }
        repo.work.reread();
        let said = match (job.kind, outcome.command) {
            (Some(SyncKind::Commit), command) => repo
                .work
                .commit_ended(command.map_err(|error| error.to_string())),
            (Some(SyncKind::DeleteBranch), Ok(deleted)) => {
                if let Some(notice) = deleted {
                    widgets::show_deleted(ctx, notice);
                }
                None
            }
            // Not a failure: this is what the window asks.
            (_, Err(JobError::Git(GitError::NotAgreed(deletion)))) => {
                repo.deletion = Some(deletion);
                None
            }
            (_, Ok(warning)) => warning,
            (_, Err(error)) => Some(error.to_string()),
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

    /// Reads again what another program changed in `.git`.
    fn poll_watch(&mut self, ctx: &egui::Context) {
        let Screen::Repo(repo) = &mut self.screen else {
            return;
        };
        // What runs now reads the repository when it ends, and with it what it
        // changed itself. What is still unread then came from elsewhere.
        let running = self
            .sync_job
            .as_ref()
            .is_some_and(|job| job.view_id == repo.view_id);
        if running {
            return;
        }
        match repo.watched.unread.due(Instant::now()) {
            Some(Due::Now(Moved::Refs)) => self.start_sync(ctx, SyncCommand::Reload),
            Some(Due::Now(Moved::Index)) => repo.work.reread(),
            Some(Due::In(wait)) => ctx.request_repaint_after(wait),
            None => {}
        }
    }

    /// Reads the repository again when the user comes back to the window: they
    /// may have edited a file, committed or pushed in another program meanwhile.
    /// The focus a new window gets is no return.
    fn poll_work(&mut self, ctx: &egui::Context) {
        let mut returned = false;
        ctx.input(|input| {
            for event in &input.events {
                match event {
                    egui::Event::WindowFocused(false) => self.left_window = true,
                    egui::Event::WindowFocused(true) => {
                        returned |= std::mem::take(&mut self.left_window);
                    }
                    _ => {}
                }
            }
        });
        if returned {
            self.start_sync(ctx, SyncCommand::Reload);
        }
        let Screen::Repo(repo) = &mut self.screen else {
            return;
        };
        if returned {
            // The reload asks for this too, once it lands. In a long history
            // comparing the branches takes seconds, and an edited file should
            // not wait for that.
            repo.work.reread();
        }
        if let Some(error) = repo.work.poll(ctx, &repo.info.root, &repo.watched.unread) {
            self.note_error(&error);
        }
    }

    /// The window closes: a command under way gets a moment to end and is
    /// then stopped, since nobody would be left to enforce its time limit.
    /// What Commit staged goes back, unless it was committed.
    fn leave_commit(&mut self) {
        self.leave_commit_within(EXIT_WAIT);
    }

    fn leave_commit_within(&mut self, grace: Duration) {
        let Screen::Repo(repo) = &mut self.screen else {
            return;
        };
        if let Some(job) = &self.sync_job
            && let Some(kind) = job.kind
        {
            let wait = if job.cancel.is_cancelled() {
                Duration::ZERO
            } else {
                grace
            };
            let mut ended = job.task.wait(wait);
            if ended.is_none() {
                job.cancel.cancel();
                ended = job.task.wait(STOP_WAIT);
            }
            if kind == SyncKind::Commit {
                match ended {
                    // Still running: it may be taking what is staged.
                    None => return,
                    // A file unchecked for this commit stays out after it.
                    Some(Ok(outcome)) if outcome.command.is_ok() => return,
                    Some(_) => {}
                }
            }
        }
        repo.work
            .leave_now(&repo.info.root, &repo.watched.unread, EXIT_WAIT);
    }

    fn poll_graph(&mut self) {
        if !matches!(self.screen, Screen::Repo(_)) {
            self.graph_load = None;
            return;
        }

        let Some(answer) = self.graph_load.as_ref().and_then(|load| load.task.poll()) else {
            return;
        };
        let Some(load) = self.graph_load.take() else {
            return;
        };
        let result = match answer {
            Ok(result) => result.map_err(JobError::from),
            Err(Stopped) => Err(JobError::Stopped(
                "The history graph stopped unexpectedly. Try again.",
            )),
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

    /// Reads the history of what is checked, unless it is on screen, on its
    /// way, or the read that failed last.
    fn sync_graph(&mut self, ctx: &egui::Context) {
        let Screen::Repo(repo) = &mut self.screen else {
            return;
        };
        let desired = selected_tips(&repo.branches, repo.detached_oid.as_deref());
        if desired == repo.graph_selection {
            if repo.history_failure.is_some() {
                self.settle_graph();
            }
        } else if desired.is_empty() {
            // A load in flight is kept: dropping it would let a branch checked
            // again start a second `git log` beside it. `poll_graph` drops its
            // result unless that selection is back by then.
            repo.graph = HistoryGraph::default();
            repo.graph_selection.clear();
            self.settle_graph();
        } else if self.graph_load.is_none() && desired != repo.graph_requested {
            // One `git log` at a time: a large repository would pile them up
            // as the checkboxes change. The load in flight finishes first;
            // `poll_graph` drops it if the selection moved on, and the next
            // frame starts the one wanted then.
            let root = repo.info.root.clone();
            let requested = desired.clone();
            self.graph_load = Some(GraphLoad {
                selection: desired,
                task: Task::spawn(ctx, move || reload_graph(&root, &requested)),
            });
        }
    }

    /// Counts the commits of the current branch and of the checked ones the
    /// graph follows. Each tip is counted once, and one worker at a time
    /// counts all that are missing: in a long history a count costs a good
    /// part of a second, and a repository can have hundreds of branches.
    fn sync_counts(&mut self, ctx: &egui::Context) {
        let Screen::Repo(repo) = &mut self.screen else {
            return;
        };
        if let Some(mut counting) = repo.counting.take() {
            let ended = loop {
                match counting.task.poll() {
                    Some(Ok((oid, count))) => {
                        repo.counts.insert(oid, count);
                    }
                    Some(Err(Stopped)) => break true,
                    None => break false,
                }
            };
            counting.tips.retain(|tip| !repo.counts.contains_key(tip));
            if !ended {
                if !counting.unwanted.load(Ordering::Relaxed) {
                    let wanted: HashSet<String> = uncounted_tips(repo).into_iter().collect();
                    if counting.tips.iter().any(|tip| !wanted.contains(tip)) {
                        counting.unwanted.store(true, Ordering::Relaxed);
                    }
                }
                repo.counting = Some(counting);
                return;
            }
            if !counting.unwanted.load(Ordering::Relaxed) {
                repo.counts
                    .extend(counting.tips.into_iter().map(|tip| (tip, None)));
            }
        }
        let tips = uncounted_tips(repo);
        if !tips.is_empty() {
            repo.counting = Some(Counting::start(ctx, repo.info.root.clone(), tips));
        }
    }
}

/// A worker that counts the commits of several tips.
pub struct Counting {
    /// The tips it has not answered for yet.
    tips: Vec<String>,
    task: Task<(String, Option<u64>)>,
    /// One of `tips` is no longer wanted. The worker stops after the count
    /// under way, and another one counts what is wanted then.
    unwanted: Arc<AtomicBool>,
}

impl Counting {
    fn start(ctx: &egui::Context, root: PathBuf, tips: Vec<String>) -> Self {
        let unwanted = Arc::new(AtomicBool::new(false));
        let (asked, stop) = (tips.clone(), Arc::clone(&unwanted));
        let task = Task::stream(ctx, move |wake| {
            let Ok(git) = Git::discover() else {
                return;
            };
            git::count_each(&git, &root, &asked, |oid, count| {
                wake.part((oid.to_owned(), count.ok())) && !stop.load(Ordering::Relaxed)
            });
        });
        Self {
            tips,
            task,
            unwanted,
        }
    }
}

/// The tips whose commits the sidebar shows and that have no count yet.
fn uncounted_tips(repo: &OpenedRepo) -> Vec<String> {
    let tips = selected_tips(&repo.branches, repo.detached_oid.as_deref());
    let followed: HashSet<&str> = git::followed_tips(&tips).into_iter().collect();
    let mut seen = HashSet::new();
    repo.branches
        .iter()
        .filter_map(|listed| Some((listed, listed.branch.oid.as_deref()?)))
        .filter(|(listed, oid)| listed.branch.current || (listed.checked && followed.contains(oid)))
        .map(|(_, oid)| oid)
        .filter(|oid| !repo.counts.contains_key(*oid) && seen.insert(*oid))
        .map(str::to_owned)
        .collect()
}

fn reload_graph(root: &Path, tips: &[GraphTip]) -> Result<HistoryGraph, GitError> {
    let git = Git::discover()?;
    git::branch_graph(&git, root, tips, HISTORY_LIMIT)
}
