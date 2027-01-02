//! What changed in the work tree, and the modal that commits it.
//!
//! A checked box is `git add`, run at once. Leaving the modal without a commit
//! puts back what was staged before the first box was touched, in the files
//! the boxes changed. One git runs at a time: boxes clicked meanwhile wait in
//! a queue, and each row shows the state it was asked for until git answers.

use std::collections::VecDeque;
use std::path::Path;
use std::time::{Duration, Instant};

use cthulhu_git::git::{
    self, Change, ChangeKind, Git, GitError, Head, Snapshot, StageState, WorkSide,
};
use eframe::egui::{
    Align, Button, Context, Key, Label, Layout, RichText, ScrollArea, TextEdit, Ui, Vec2,
};

use super::changes;
use super::diff_view::{self, Coloring, DiffView};
use super::hover::Reads;
use super::task::Task;
use super::theme::{self, Palette};
use super::watch::Unread;
use super::widgets;
use super::{Action, JobError, OpenedRepo, SyncKind};

const LIST_WIDTH: f32 = 280.0;
/// The rows the list shows. A folder someone forgot to ignore can hold a
/// hundred thousand files.
const MAX_ROWS: usize = 5_000;
/// Windows takes 32,767 characters for a whole command line.
const MAX_MESSAGE_CHARS: usize = 16_000;

const STOPPED: &str = "The Git command stopped unexpectedly. Try again.";

/// The changes of the open repository, and the modal while it is open.
pub struct WorkTree {
    changes: Vec<Change>,
    /// Why the changes could not be read, until they can.
    failure: Option<String>,
    /// Something may have changed since the last read started.
    stale: bool,
    running: Option<(Job, Task<Answer>)>,
    /// Stops the writes still running when the window closes.
    cancel: git::Cancel,
    /// The commit message. It outlives the modal, so leaving to check
    /// something does not lose it.
    message: String,
    session: Option<Session>,
    diffs: WorkDiffs,
}

/// Changes already read for the modal, by path, and by whether it is the half
/// left out of a file that is staged in part.
type WorkDiffs = Reads<(String, bool), DiffView, (Change, WorkSide), { diff_view::KEPT }>;

/// The modal, from opening it until what it staged is committed or put back.
struct Session {
    /// What was staged before the first box, and what each box changed since.
    /// `None` until one is clicked.
    snapshot: Option<Snapshot>,
    queue: VecDeque<Step>,
    selected: Option<String>,
    /// The half shown of a file staged in part.
    side: WorkSide,
    coloring: Coloring,
    error: Option<String>,
    /// Closed without a commit: only the way back is left to run.
    leaving: bool,
    focus_message: bool,
}

/// One click on a box.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    One { path: String, stage: bool },
    All { stage: bool },
}

enum Job {
    Read,
    Step(Step),
    Restore,
}

/// What a worker did, and the changes as they are afterwards.
struct Answer {
    /// Taken before the first step, or the one the step was given, with what
    /// the step changed.
    snapshot: Option<Snapshot>,
    command: Result<(), JobError>,
    /// Which files going back left as another program changed them.
    warning: Option<String>,
    /// `None` when git could not be run.
    changes: Option<Result<Vec<Change>, GitError>>,
}

impl Default for WorkTree {
    fn default() -> Self {
        Self {
            changes: Vec::new(),
            failure: None,
            stale: true,
            running: None,
            cancel: git::Cancel::default(),
            message: String::new(),
            session: None,
            diffs: WorkDiffs::default(),
        }
    }
}

/// A repository inside this one ends in `/` until it is staged.
fn same_path(one: &str, other: &str) -> bool {
    one.trim_end_matches('/') == other.trim_end_matches('/')
}

fn find<'a>(changes: &'a [Change], path: &str) -> Option<&'a Change> {
    changes.iter().find(|change| same_path(&change.path, path))
}

impl WorkTree {
    /// Asks for the changes again: a command ran, or the user was in another
    /// program.
    pub fn reread(&mut self) {
        self.stale = true;
    }

    /// Whether the bar has a Commit button, and why it cannot be clicked.
    pub fn offer(&self) -> Option<Result<usize, &str>> {
        match &self.failure {
            Some(failure) => Some(Err(failure)),
            None => (!self.changes.is_empty()).then_some(Ok(self.changes.len())),
        }
    }

    pub fn open(&mut self) {
        self.stale = true;
        self.diffs.refresh();
        self.session = Some(Session {
            snapshot: None,
            queue: VecDeque::new(),
            selected: None,
            side: WorkSide::Staged,
            coloring: Coloring::default(),
            error: None,
            leaving: false,
            focus_message: true,
        });
    }

    /// The modal is closed and what it staged is being put back.
    pub fn is_restoring(&self) -> bool {
        self.session.as_ref().is_some_and(|session| session.leaving)
    }

    fn leave(&mut self) {
        if let Some(session) = &mut self.session {
            session.queue.clear();
            session.coloring = Coloring::default();
            session.leaving = true;
        }
        // The way back reads the changes again when it ends.
        if self
            .running
            .take_if(|(job, _)| matches!(job, Job::Read))
            .is_some()
        {
            self.stale = true;
        }
    }

    /// Takes the end of a commit: what git warned about once it was made, or
    /// why there is none, which stays in the modal with the files and the
    /// message. Returns what the banner has to say.
    pub fn commit_ended(&mut self, command: Result<Option<String>, String>) -> Option<String> {
        match (command, &mut self.session) {
            (Ok(warning), _) => {
                self.session = None;
                self.message.clear();
                warning
            }
            (Err(error), Some(session)) => {
                session.error = Some(error);
                None
            }
            (Err(error), None) => Some(error),
        }
    }

    /// Lands what finished and starts what waits. Returns an error with no
    /// modal left to show it.
    pub fn poll(&mut self, ctx: &Context, root: &Path, unread: &Unread) -> Option<String> {
        self.poll_for(ctx, root, unread, Duration::ZERO)
    }

    fn poll_for(
        &mut self,
        ctx: &Context,
        root: &Path,
        unread: &Unread,
        limit: Duration,
    ) -> Option<String> {
        let mut said = None;
        if let Some((_, task)) = &self.running
            && let Some(answer) = task.wait(limit)
            && let Some((job, _)) = self.running.take()
        {
            let answer = answer.unwrap_or(Answer {
                snapshot: None,
                command: Err(JobError::Stopped(STOPPED)),
                warning: None,
                changes: None,
            });
            said = self.land(&job, answer);
        }
        self.start(ctx, root, unread);
        said
    }

    fn land(&mut self, job: &Job, answer: Answer) -> Option<String> {
        match answer.changes {
            Some(Ok(changes)) => {
                self.changes = changes;
                self.failure = None;
            }
            Some(Err(error)) => self.failure = Some(error.to_string()),
            None => {}
        }
        // The files on screen may read differently now.
        self.diffs.refresh();
        let error = answer.command.err().map(|error| error.to_string());
        match (job, &mut self.session) {
            (Job::Restore, _) => {
                self.session = None;
                return error
                    .map(|error| {
                        format!(
                            "What was staged before the commit window could not be put back. \
                             Check what is staged now. {error}"
                        )
                    })
                    .or(answer.warning);
            }
            (Job::Step(_), Some(session)) => {
                session.snapshot = answer.snapshot.or(session.snapshot.take());
                if error.is_some() {
                    session.queue.clear();
                    session.error = error;
                }
            }
            (Job::Read, _) if error.is_some() => self.failure = error,
            _ => {}
        }
        None
    }

    fn start(&mut self, ctx: &Context, root: &Path, unread: &Unread) {
        if self
            .running
            .as_ref()
            .is_some_and(|(job, _)| !matches!(job, Job::Read))
        {
            return;
        }
        let root = root.to_path_buf();
        let unread = unread.clone();
        // No box was clicked: there is nothing to put back.
        self.session
            .take_if(|session| session.leaving && session.snapshot.is_none());
        if let Some(session) = &mut self.session {
            if session.leaving {
                if let Some(snapshot) = session.snapshot.take() {
                    let cancel = self.cancel.clone();
                    let task = Task::spawn(ctx, move || {
                        cancel.scope(|| restore(&root, &snapshot, &unread))
                    });
                    self.running = Some((Job::Restore, task));
                }
                return;
            }
            while let Some(step) = session.queue.pop_front() {
                let change = match &step {
                    Step::One { path, .. } => {
                        // Gone since it was clicked: nothing to stage.
                        let Some(change) = find(&self.changes, path) else {
                            continue;
                        };
                        Some(change.clone())
                    }
                    Step::All { .. } => None,
                };
                let (Step::One { stage, .. } | Step::All { stage }) = step;
                let snapshot = session.snapshot.clone();
                let cancel = self.cancel.clone();
                let task = Task::spawn(ctx, move || {
                    cancel.scope(|| run_step(&root, snapshot, change.as_ref(), stage, &unread))
                });
                // A read under way answers for before this step.
                self.running = Some((Job::Step(step), task));
                return;
            }
        }
        if self.stale && self.running.is_none() {
            self.stale = false;
            let task = Task::spawn(ctx, move || match Git::discover() {
                Ok(git) => Answer {
                    snapshot: None,
                    command: Ok(()),
                    warning: None,
                    changes: Some(git::work_status(&git, &root)),
                },
                Err(error) => Answer::without_git(error),
            });
            self.running = Some((Job::Read, task));
        }
    }

    /// Puts back what the modal staged before the window closes, for as long
    /// as `limit`. A write that outlasts it is stopped.
    pub fn leave_now(&mut self, root: &Path, unread: &Unread, limit: Duration) {
        let deadline = Instant::now() + limit;
        self.leave();
        while self.is_restoring() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                self.cancel.cancel();
                if let Some((_, task)) = &self.running {
                    let _ = task.wait(super::STOP_WAIT);
                }
                return;
            }
            // No window is left to wake or to show an error.
            let _ = self.poll_for(&Context::default(), root, unread, left);
        }
    }

    /// The state a row shows: what git said, or what was asked of it since.
    fn shown_state(&self, change: &Change) -> StageState {
        let running = self.running.iter().filter_map(|(job, _)| match job {
            Job::Step(step) => Some(step),
            Job::Read | Job::Restore => None,
        });
        let queued = self.session.iter().flat_map(|session| &session.queue);
        let mut state = change.state();
        for step in running.chain(queued) {
            let stage = match step {
                Step::One { path, stage } if same_path(path, &change.path) => stage,
                Step::One { .. } => continue,
                Step::All { stage } => stage,
            };
            state = if *stage {
                StageState::Staged
            } else {
                StageState::Unstaged
            };
        }
        state
    }

    fn is_staging(&self) -> bool {
        matches!(self.running, Some((Job::Step(_), _)))
            || self
                .session
                .as_ref()
                .is_some_and(|session| !session.queue.is_empty())
    }

    fn has_conflicts(&self) -> bool {
        self.changes
            .iter()
            .any(|change| change.state() == StageState::Conflict)
    }

    /// Why Commit cannot be clicked.
    fn missing(&self) -> Option<&'static str> {
        if self.has_conflicts() {
            Some("Resolve the conflicts in a terminal first.")
        } else if self.is_staging() {
            Some("Wait for the files to be staged.")
        } else if !self
            .changes
            .iter()
            .any(|change| change.state() != StageState::Unstaged)
        {
            Some("Check at least one file.")
        } else if self.message.trim().is_empty() {
            Some("Write a commit message.")
        } else {
            None
        }
    }

    fn click(&mut self, step: Step) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.error = None;
        if matches!(step, Step::All { .. }) {
            // It answers for every box clicked before it.
            session.queue.clear();
        }
        session.queue.push_back(step);
    }
}

impl Answer {
    fn without_git(error: GitError) -> Self {
        Self {
            snapshot: None,
            command: Err(error.into()),
            warning: None,
            changes: None,
        }
    }
}

fn run_step(
    root: &Path,
    snapshot: Option<Snapshot>,
    change: Option<&Change>,
    stage: bool,
    unread: &Unread,
) -> Answer {
    let git = match Git::discover() {
        Ok(git) => git,
        Err(error) => return Answer::without_git(error),
    };
    let taken = snapshot.map_or_else(|| Snapshot::take(&git, root), Ok);
    let (snapshot, command) = match taken {
        Ok(mut snapshot) => {
            let command = if stage {
                snapshot.stage(&git, root, change)
            } else {
                snapshot.unstage(&git, root, change)
            };
            (Some(snapshot), command)
        }
        // Without a way back nothing is staged.
        Err(error) => (None, Err(error)),
    };
    unread.read_index();
    Answer {
        snapshot,
        command: command.map_err(JobError::from),
        warning: None,
        changes: Some(git::work_status(&git, root)),
    }
}

fn restore(root: &Path, snapshot: &Snapshot, unread: &Unread) -> Answer {
    let git = match Git::discover() {
        Ok(git) => git,
        Err(error) => return Answer::without_git(error),
    };
    let (command, warning) = match snapshot.restore(&git, root) {
        Ok(warning) => (Ok(()), warning),
        Err(error) => (Err(error.into()), None),
    };
    unread.read_index();
    Answer {
        snapshot: None,
        command,
        warning,
        changes: Some(git::work_status(&git, root)),
    }
}

/// Draws the modal when it is open. `Some` is the commit to make.
pub fn show(
    ctx: &Context,
    repo: &mut OpenedRepo,
    syncing: Option<SyncKind>,
    palette: &Palette,
) -> Option<Action> {
    let work = &mut repo.work;
    let session = work.session.as_mut().filter(|session| !session.leaving)?;
    let committing = syncing == Some(SyncKind::Commit);
    if session
        .selected
        .as_ref()
        .is_none_or(|path| find(&work.changes, path).is_none())
    {
        session.selected = work.changes.first().map(|change| change.path.clone());
    }
    let title = match &repo.info.head {
        Head::Branch(name) | Head::Unborn(name) => format!("Commit to {name}"),
        Head::Detached { .. } => "Commit on a detached HEAD".to_owned(),
    };
    let root = &repo.info.root;
    let mut action = None;
    let response = widgets::file_modal(ctx, "commit", palette, |ui| {
        action = header(ui, work, &title, committing, palette);
        notices(ui, work, palette);
        let body = ui.available_height();
        let list_width = (ui.available_width() * 0.4).min(LIST_WIDTH);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.allocate_ui(Vec2::new(list_width, body), |ui| {
                ui.add_enabled_ui(!committing, |ui| file_list(ui, work, palette, body));
            });
            change_pane(ui, work, root, palette, body);
        });
    });
    // The commit under way takes what is staged: there is no way back from it.
    if !committing && response.should_close() {
        work.leave();
    }
    action
}

/// The title, the message and the button that commits.
fn header(
    ui: &mut Ui,
    work: &mut WorkTree,
    title: &str,
    committing: bool,
    palette: &Palette,
) -> Option<Action> {
    let missing = work.missing();
    let mut asked = false;
    let mut stop = false;
    ui.horizontal(|ui| {
        let width = ui.available_width();
        ui.scope(|ui| {
            ui.set_max_width(width * 0.35);
            let title = RichText::new(title).strong().size(18.0);
            ui.add(Label::new(title.color(palette.text)).truncate());
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let name = if committing {
                "Committing…"
            } else {
                "Commit"
            };
            let button = Button::new(RichText::new(name).strong().color(palette.on_accent))
                .fill(palette.accent)
                .corner_radius(widgets::CORNER_RADIUS);
            let ready = !committing && missing.is_none();
            let button = ui
                .add_enabled(ready, button)
                .on_disabled_hover_text(missing.unwrap_or(name));
            asked |= button.clicked();
            if committing {
                stop = ui
                    .button("Cancel")
                    .on_hover_text("Stop the commit")
                    .clicked();
            }

            let field = TextEdit::singleline(&mut work.message)
                .hint_text("Commit message")
                .char_limit(MAX_MESSAGE_CHARS)
                .desired_width(ui.available_width());
            let field = ui
                .add_enabled(!committing, field)
                .accessible_name("Commit message");
            if let Some(session) = &mut work.session
                && std::mem::take(&mut session.focus_message)
            {
                field.request_focus();
            }
            if field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                asked = true;
                field.request_focus();
            }
        });
    });
    if stop {
        return Some(Action::CancelSync);
    }
    // Enter reaches here with nothing checked, too.
    if !asked || committing || work.missing().is_some() {
        return None;
    }
    if let Some(session) = &mut work.session {
        session.error = None;
    }
    Some(Action::Commit(work.message.trim().to_owned()))
}

fn notices(ui: &mut Ui, work: &WorkTree, palette: &Palette) {
    let error = work.session.as_ref().and_then(|session| {
        // The same words once: a git that is gone fails both.
        session.error.as_deref().or(work.failure.as_deref())
    });
    if let Some(error) = error {
        widgets::error_banner(ui, error);
    }
    let mut note = |text: &str, color| {
        ui.label(RichText::new(text).color(color));
    };
    if work.has_conflicts() {
        note(
            "Some files have conflicts. Resolve them in a terminal before committing.",
            palette.warning,
        );
    }
    if work.changes.len() > MAX_ROWS {
        note(
            "Showing the first 5,000 files. The box above the list takes all of them.",
            palette.text_muted,
        );
    }
}

fn stage_box(ui: &mut Ui, state: StageState, enabled: bool, name: &str) -> bool {
    let checked = match state {
        StageState::Staged => Some(true),
        StageState::Partial => None,
        StageState::Unstaged | StageState::Conflict => Some(false),
    };
    widgets::mixed_checkbox(ui, checked, enabled, name).clicked()
}

fn file_list(ui: &mut Ui, work: &mut WorkTree, palette: &Palette, height: f32) {
    let mut clicked = None;
    ui.vertical(|ui| {
        ui.set_width(ui.available_width());
        ui.set_height(height);
        let states: Vec<StageState> = work
            .changes
            .iter()
            .map(|change| work.shown_state(change))
            .collect();
        let staged = states
            .iter()
            .filter(|state| matches!(state, StageState::Staged | StageState::Partial))
            .count();
        let all = if states.iter().all(|state| *state == StageState::Staged) {
            StageState::Staged
        } else if staged > 0 {
            StageState::Partial
        } else {
            StageState::Unstaged
        };
        // No tree can hold a conflict, so there would be no way back.
        let can_stage = !work.changes.is_empty() && !work.has_conflicts();
        ui.horizontal(|ui| {
            if stage_box(ui, all, can_stage, "Stage every file") {
                let stage = all != StageState::Staged;
                clicked = Some(Step::All { stage });
            }
            let count = match states.len() {
                0 => "No changes.".to_owned(),
                1 => format!("{staged} of 1 file"),
                many => format!("{staged} of {many} files"),
            };
            ui.label(RichText::new(count).color(palette.text_muted));
        });
        let Some(session) = &mut work.session else {
            return;
        };
        ScrollArea::vertical()
            .id_salt("commit-files")
            .auto_shrink([false, false])
            .animated(false)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (change, state) in work.changes.iter().zip(states).take(MAX_ROWS) {
                    let selected = session
                        .selected
                        .as_ref()
                        .is_some_and(|path| same_path(path, &change.path));
                    let row = Vec2::new(ui.available_width(), changes::row_height(ui));
                    ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
                        let name = format!("Stage {}", change.path);
                        if stage_box(ui, state, can_stage && !change.is_unnameable(), &name) {
                            clicked = Some(Step::One {
                                path: change.path.clone(),
                                stage: state != StageState::Staged,
                            });
                        }
                        let row =
                            changes::path_row(ui, palette, (&change.path, None), selected, |ui| {
                                kind_tag(ui, change.kind(), palette);
                            });
                        if row.clicked() {
                            session.selected = Some(change.path.clone());
                        }
                    });
                }
                widgets::reveal_focus(ui);
            });
    });
    if let Some(step) = clicked {
        work.click(step);
    }
}

fn kind_tag(ui: &mut Ui, kind: ChangeKind, palette: &Palette) {
    let (text, color) = match kind {
        ChangeKind::New => ("new", palette.diff_added),
        ChangeKind::Deleted => ("deleted", palette.diff_removed),
        ChangeKind::Conflict => ("conflict", palette.warning),
        ChangeKind::Modified => return,
    };
    ui.label(RichText::new(text).small().color(color));
}

fn change_pane(ui: &mut Ui, work: &mut WorkTree, root: &Path, palette: &Palette, height: f32) {
    ui.vertical(|ui| {
        ui.set_height(height);
        ui.set_width(ui.available_width());
        let Some(session) = &mut work.session else {
            return;
        };
        let selected = session.selected.as_deref();
        let Some(change) = selected.and_then(|path| find(&work.changes, path)) else {
            session.coloring = Coloring::default();
            return;
        };
        let partial = change.state() == StageState::Partial;
        if partial {
            ui.horizontal(|ui| {
                for (side, name) in [
                    (WorkSide::Staged, "Staged"),
                    (WorkSide::Unstaged, "Not staged"),
                ] {
                    if ui.selectable_label(session.side == side, name).clicked() {
                        session.side = side;
                    }
                }
            });
        }
        let side = match change.state() {
            StageState::Partial => session.side,
            StageState::Staged => WorkSide::Staged,
            StageState::Unstaged | StageState::Conflict => WorkSide::Unstaged,
        };
        // One key for a file as it goes in and out of the commit: the change
        // is the same, and so is the line the reader is on.
        let key = (change.path.clone(), partial && side == WorkSide::Unstaged);
        work.diffs.want(key.clone(), (change.clone(), side));
        let theme = theme::current(ui.ctx());
        let ctx = ui.ctx().clone();
        work.diffs.advance(STOPPED, |_, (change, side)| {
            let root = root.to_path_buf();
            Task::spawn(&ctx, move || {
                let git = Git::discover()?;
                let view = git::work_diff(&git, &root, &change, side)?;
                Ok(DiffView::new(view, &change.path, theme))
            })
        });
        let shown = work.diffs.cached_mut(&key);
        let coloring = &mut session.coloring;
        diff_view::pane(ui, &change.path, &key, shown, coloring, palette);
    });
}

#[cfg(test)]
impl WorkTree {
    /// Changes read already, so a screen draws them without git.
    pub(super) fn planted(changes: Vec<Change>) -> Self {
        Self {
            changes,
            stale: false,
            ..Self::default()
        }
    }

    pub(super) fn is_idle(&self) -> bool {
        self.running.is_none() && !self.stale && !self.is_staging() && !self.is_restoring()
    }

    /// Whether the writes were told to stop and the one under way ends
    /// within `limit`.
    pub(super) fn stopped_within(&self, limit: Duration) -> bool {
        self.cancel.is_cancelled()
            && self
                .running
                .as_ref()
                .is_none_or(|(_, task)| task.wait(limit).is_some())
    }

    pub(super) fn message(&self) -> &str {
        &self.message
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use eframe::egui::{self, accesskit::Role};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::*;
    use crate::ui::test_support::{hover_tooltip, opened, painted, read_diff, visible_text};

    fn changes(rows: &[(&str, &[u8; 2])]) -> Vec<Change> {
        rows.iter()
            .map(|(path, status)| Change::new(*path, **status))
            .collect()
    }

    /// The modal over a repository with `rows`, their diffs read already.
    fn modal(
        rows: &[(&str, &[u8; 2])],
        size: Vec2,
        syncing: Option<SyncKind>,
    ) -> Harness<'static, OpenedRepo> {
        let mut repo = opened("commit", &[], false);
        repo.work = WorkTree::planted(changes(rows));
        repo.work.open();
        // The cache would drop the first ones to keep more.
        for change in repo.work.changes.iter().take(diff_view::KEPT / 2) {
            for left_out in [false, true] {
                let half = if left_out { "left out" } else { "taken" };
                let read = read_diff(&change.path, "", &format!("{} {half}", change.path));
                repo.work
                    .diffs
                    .insert((change.path.clone(), left_out), read);
            }
        }
        // The fonts of the tests have no glyph for the name that is not UTF-8.
        let builder = Harness::builder().with_size(size).allow_missing_glyphs();
        let mut harness = builder.build_ui_state(
            move |ui, repo: &mut OpenedRepo| {
                let palette = theme::DEFAULT_THEME.palette;
                let _ = show(ui.ctx(), repo, syncing, &palette);
            },
            repo,
        );
        harness.run_steps(3);
        harness
    }

    fn box_named<'a>(
        harness: &'a Harness<'_, OpenedRepo>,
        name: &'a str,
    ) -> egui_kittest::Node<'a> {
        harness.get_by_role_and_label(Role::CheckBox, name)
    }

    /// `Some(true)` for a checked box, `None` for one checked in part.
    fn checked(harness: &Harness<'_, OpenedRepo>, name: &str) -> Option<bool> {
        use egui::accesskit::Toggled;
        match box_named(harness, name).accesskit_node().toggled() {
            Some(Toggled::True) => Some(true),
            Some(Toggled::False) => Some(false),
            Some(Toggled::Mixed) => None,
            None => panic!("{name:?} is no checkbox"),
        }
    }

    fn work(rows: &[(&str, &[u8; 2])], message: &str) -> WorkTree {
        let mut work = WorkTree::planted(changes(rows));
        work.open();
        work.stale = false;
        message.clone_into(&mut work.message);
        work
    }

    /// Commit waits for something checked, a message, and git. Its tip says
    /// which one is missing.
    #[test]
    fn commit_says_what_it_waits_for() {
        // (case, changes, message, a box just clicked, what is missing)
        type Case<'a> = (
            &'a str,
            &'a [(&'a str, &'a [u8; 2])],
            &'a str,
            bool,
            Option<&'a str>,
        );
        const CONFLICT: &str = "Resolve the conflicts in a terminal first.";
        const CHECK: &str = "Check at least one file.";
        const WRITE: &str = "Write a commit message.";
        const WAIT: &str = "Wait for the files to be staged.";
        let staged: &[(&str, &[u8; 2])] = &[("a", b"M "), ("b", b"??")];
        let cases: [Case<'_>; 7] = [
            ("ready", staged, "Open", false, None),
            ("staged in part", &[("a", b"MM")], "Open", false, None),
            ("no message", staged, "", false, Some(WRITE)),
            ("a blank message", staged, "  ", false, Some(WRITE)),
            (
                "nothing checked",
                &[("a", b" M"), ("b", b"??")],
                "Open",
                false,
                Some(CHECK),
            ),
            (
                "a conflict",
                &[("a", b"M "), ("b", b"UU")],
                "Open",
                false,
                Some(CONFLICT),
            ),
            ("git is staging", staged, "Open", true, Some(WAIT)),
        ];
        for (case, rows, message, clicked, missing) in cases {
            let mut work = work(rows, message);
            if clicked {
                work.click(Step::All { stage: true });
            }
            assert_eq!(work.missing(), missing, "{case:?}");
        }
    }

    /// A box shows what was asked of it before git answers, and a click on it
    /// again asks for the opposite.
    #[test]
    fn a_box_answers_before_git_does() {
        // (case, steps still to run, state shown for `a`, `b` and `c`)
        use StageState::{Partial, Staged, Unstaged};
        let one = |path: &str, stage| Step::One {
            path: path.to_owned(),
            stage,
        };
        let cases = [
            ("none", vec![], [Unstaged, Staged, Partial]),
            ("one", vec![one("a", true)], [Staged, Staged, Partial]),
            (
                "one twice",
                vec![one("a", true), one("a", false)],
                [Unstaged, Staged, Partial],
            ),
            ("all", vec![Step::All { stage: true }], [Staged; 3]),
            (
                "all, then not one",
                vec![Step::All { stage: true }, one("b", false)],
                [Staged, Unstaged, Staged],
            ),
            (
                "none of them",
                vec![Step::All { stage: false }],
                [Unstaged; 3],
            ),
        ];
        for (case, steps, expected) in cases {
            let mut work = work(&[("a", b" M"), ("b", b"M "), ("c", b"MM")], "");
            let mut steps = steps.into_iter();
            // The first one is already with git.
            let (_git, answer) = mpsc::channel();
            if let Some(first) = steps.next() {
                work.running = Some((Job::Step(first), Task::from_receiver(answer)));
            }
            for step in steps {
                work.click(step);
            }
            let shown: Vec<_> = work
                .changes
                .iter()
                .map(|change| work.shown_state(change))
                .collect();
            assert_eq!(shown, expected, "{case:?}");
        }
    }

    /// The box over the list answers for every box clicked before it.
    #[test]
    fn the_box_over_the_list_replaces_the_clicks_that_wait() {
        let mut work = work(&[("a", b" M")], "");
        for _ in 0..3 {
            work.click(Step::One {
                path: "a".to_owned(),
                stage: true,
            });
        }
        work.click(Step::All { stage: false });
        let session = work.session.as_ref().expect("open");
        assert_eq!(session.queue, [Step::All { stage: false }]);
    }

    /// Going back once the commit is there would stage the removal of what it
    /// holds, so only a failure keeps the modal, with what was typed.
    #[test]
    fn how_a_commit_ends_decides_what_stays() {
        const SAYS: &str = "it failed";
        let says = || SAYS.to_owned();
        // (what git did, whether the modal and the message stay, the banner)
        for (command, stays, banner) in [
            (Ok(None), false, None),
            (Ok(Some(says())), false, Some(SAYS)),
            (Err(says()), true, None),
        ] {
            let mut work = work(&[("a", b"M ")], "Open");
            let said = work.commit_ended(command.clone());
            assert_eq!(said.as_deref(), banner, "{command:?}");
            assert_eq!(work.session.is_some(), stays, "{command:?}");
            assert_eq!(!work.message.is_empty(), stays, "{command:?}");
            let inside = work.session.and_then(|session| session.error);
            assert_eq!(inside.is_some(), stays, "{command:?}: said in the modal");
        }
    }

    /// However going back ends, the banner says that the files were not put
    /// back, unless they were.
    #[test]
    fn going_back_says_what_was_not_put_back() {
        const LEFT: &str = "a was left";
        // (case, the worker's answer, what the banner says)
        let cases = [
            ("all back", Some((Ok(()), None)), None),
            ("one left", Some((Ok(()), Some(LEFT))), Some(LEFT)),
            (
                "failed",
                Some((Err(JobError::Stopped("no luck")), None)),
                Some("could not be put back. Check what is staged now. no luck"),
            ),
            ("the worker stopped", None, Some("could not be put back")),
        ];
        for (case, answer, says) in cases {
            let mut work = work(&[("a", b"M ")], "");
            work.leave();
            let (sender, receiver) = mpsc::channel();
            if let Some((command, warning)) = answer {
                let answer = Answer {
                    snapshot: None,
                    command,
                    warning: warning.map(str::to_owned),
                    changes: None,
                };
                sender.send(answer).expect("send");
            }
            drop(sender);
            work.running = Some((Job::Restore, Task::from_receiver(receiver)));
            let said = work.poll(&Context::default(), Path::new("."), &Unread::default());
            assert!(!work.is_restoring(), "{case:?}");
            match (said, says) {
                (Some(said), Some(says)) => assert!(said.contains(says), "{case:?}: {said}"),
                (said, says) => assert_eq!(said.as_deref(), says, "{case:?}"),
            }
        }
    }

    /// The box over the list, the boxes in it, and the half shown of a file
    /// staged in part.
    #[test]
    fn the_list_shows_what_the_commit_takes() {
        // (changes, count, the box over the list)
        type Case<'a> = (&'a [(&'a str, &'a [u8; 2])], &'a str, Option<bool>);
        const ALL: &str = "Stage every file";
        let cases: [Case<'_>; 4] = [
            (&[("a", b" M"), ("b", b"??")], "0 of 2 files", Some(false)),
            (&[("a", b"M "), ("b", b"??")], "1 of 2 files", None),
            (&[("a", b"MM"), ("b", b"A ")], "2 of 2 files", None),
            (&[("a", b"M ")], "1 of 1 file", Some(true)),
        ];
        for (rows, count, all) in cases {
            let harness = modal(rows, Vec2::new(1000.0, 600.0), None);
            assert_eq!(checked(&harness, ALL), all, "{rows:?}");
            assert!(harness.query_by_label(count).is_some(), "{rows:?}");
        }
        let rows: &[(&str, &[u8; 2])] = &[("a", b"MM"), ("b", b"M "), ("c", b" D")];
        let mut harness = modal(rows, Vec2::new(1000.0, 600.0), None);
        for (name, state) in [
            ("Stage a", None),
            ("Stage b", Some(true)),
            ("Stage c", Some(false)),
        ] {
            assert_eq!(checked(&harness, name), state, "{name:?}");
        }
        assert_ne!(painted(&harness, "a taken"), []);
        harness.get_by_label("Not staged").click();
        harness.run_steps(2);
        assert_ne!(painted(&harness, "a left out"), []);
        assert_eq!(painted(&harness, "a taken"), []);
        harness.get_by_role_and_label(Role::Button, "b").click();
        harness.run_steps(2);
        assert_ne!(painted(&harness, "b taken"), []);
        assert!(harness.query_by_label("Not staged").is_none());
    }

    /// Boxes and fields that would be refused are off: during a conflict, on a
    /// name git cannot be given back, and while a commit runs.
    #[test]
    fn what_cannot_be_staged_cannot_be_checked() {
        // (case, changes, what runs, box, whether it is off)
        type Case<'a> = (
            &'a str,
            &'a [(&'a str, &'a [u8; 2])],
            Option<SyncKind>,
            &'a str,
            bool,
        );
        let cases: [Case<'_>; 6] = [
            ("a file", &[("a", b" M")], None, "Stage a", false),
            (
                "beside a conflict",
                &[("a", b" M"), ("b", b"UU")],
                None,
                "Stage a",
                true,
            ),
            (
                "every file",
                &[("b", b"UU")],
                None,
                "Stage every file",
                true,
            ),
            (
                "not UTF-8",
                &[("caf\u{FFFD}", b"??")],
                None,
                "Stage caf\u{FFFD}",
                true,
            ),
            (
                "a fetch runs",
                &[("a", b" M")],
                Some(SyncKind::Fetch),
                "Stage a",
                false,
            ),
            (
                "the commit runs",
                &[("a", b"M ")],
                Some(SyncKind::Commit),
                "Stage a",
                true,
            ),
        ];
        for (case, rows, syncing, name, off) in cases {
            let harness = modal(rows, Vec2::new(1000.0, 600.0), syncing);
            let node = box_named(&harness, name);
            assert_eq!(node.accesskit_node().is_disabled(), off, "{case:?}");
        }
    }

    /// The commit under way takes what is staged, so the modal waits for it.
    /// What the modal staged takes a while to go back, and meanwhile nobody
    /// sees the change it was coloring.
    #[test]
    fn escape_waits_for_the_commit_to_end() {
        for (syncing, closes) in [(None, true), (Some(SyncKind::Commit), false)] {
            let mut harness = modal(&[("a", b"M ")], Vec2::new(1000.0, 600.0), syncing);
            harness.key_press(Key::Escape);
            harness.run_steps(2);
            let work = &harness.state().work;
            assert_eq!(work.is_restoring(), closes);
            let session = work.session.as_ref().expect("nothing polls it here");
            assert_eq!(session.coloring.is_idle(), closes, "restoring: {closes}");
        }
    }

    /// Another program can commit or discard the last change with the modal
    /// open.
    #[test]
    fn coloring_stops_when_no_change_is_left() {
        let mut harness = modal(&[("a", b"M ")], Vec2::new(1000.0, 600.0), None);
        for (left, idle) in [(1, false), (0, true)] {
            harness.state_mut().work.changes.truncate(left);
            harness.run_steps(2);
            let session = harness.state().work.session.as_ref().expect("open");
            assert_eq!(session.coloring.is_idle(), idle, "{left} changes left");
        }
    }

    /// 520×400 is the app's minimum window.
    #[test]
    fn the_modal_fits_the_window() {
        let rows: Vec<(String, [u8; 2])> = (0..60)
            .map(|number| (format!("src/some/deep/folder/{number}.rs"), *b"MM"))
            .collect();
        let rows: Vec<(&str, &[u8; 2])> = rows
            .iter()
            .map(|(path, status)| (path.as_str(), status))
            .collect();
        for size in [Vec2::new(520.0, 400.0), Vec2::new(1280.0, 800.0)] {
            let mut harness = modal(&rows, size, None);
            let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let field = harness.get_by_role(Role::TextInput).rect();
            assert!(field.width() > 200.0, "{size:?}: a {field:?} field");
            let commit = harness.get_by_label("Commit").rect();
            for (what, rect) in [
                ("the message", field),
                ("Commit", commit),
                (
                    "the first box",
                    box_named(&harness, "Stage every file").rect(),
                ),
                (
                    "the first file",
                    harness.get_by_label("0.rs  src/some/deep/folder/").rect(),
                ),
                (
                    "its change",
                    painted(&harness, "src/some/deep/folder/0.rs taken")[0],
                ),
            ] {
                assert!(
                    window.contains(rect.left_top()) && window.contains(rect.center()),
                    "{size:?}: {what} at {rect:?} is outside the window\n{}",
                    visible_text(&harness)
                );
            }
            assert!(
                field.right() <= commit.left(),
                "{size:?}: the message is not left of the button"
            );
            assert_eq!(
                hover_tooltip(&mut harness, commit),
                "Write a commit message.",
                "{size:?}"
            );
        }
    }

    /// Someone forgot to ignore a folder: the list stops, and says so.
    #[test]
    fn a_huge_change_lists_its_first_files() {
        let rows: Vec<(String, [u8; 2])> = (0..=MAX_ROWS)
            .map(|number| (format!("{number:05}"), *b"??"))
            .collect();
        let rows: Vec<(&str, &[u8; 2])> = rows
            .iter()
            .map(|(path, status)| (path.as_str(), status))
            .collect();
        let mut repo = opened("commit", &[], false);
        repo.work = WorkTree::planted(changes(&rows));
        repo.work.open();
        let harness = Harness::builder()
            .with_size(Vec2::new(1000.0, 600.0))
            .build_ui_state(
                |ui, repo: &mut OpenedRepo| {
                    let palette = theme::DEFAULT_THEME.palette;
                    let _ = show(ui.ctx(), repo, None, &palette);
                },
                repo,
            );
        harness.get_by_label("0 of 5001 files");
        assert!(
            harness
                .query_by_label_contains("Showing the first 5,000 files.")
                .is_some()
        );
        assert_eq!(
            harness.query_all_by_role(Role::CheckBox).count(),
            MAX_ROWS + 1
        );
    }
}
