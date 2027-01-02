//! What changed since the last commit, and the commands that prepare and
//! record a commit.
//!
//! Finding the changes compares the work tree with the index, and there git
//! runs the `clean` and `process` commands of a filter the repository names.
//! Reading never runs code of the repository, so every read here turns those
//! filters off first ([`without_filters`]). `add` and `commit` run them, with
//! the hooks and the signing program, as they do in a terminal.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::thread;
use std::time::Duration;

use super::diff::{FileView, NOTICE_EMPTY, NOTICE_NOT_UTF8, literal, read_view};
use super::exec::{
    COMMIT_TIMEOUT, Git, GitError, WRITE_TIMEOUT, classify_failure, has_git_folder, rejected,
};
use super::log::is_oid;
use super::remotes::config_read;

/// One path that differs from the last commit, as `git status` prints it: the
/// index against the commit, then the work tree against the index. A space is
/// no difference and `?` a file git does not track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// From the root, with `/` on every system. A repository inside this one
    /// ends in `/` until it is staged.
    pub path: String,
    index: u8,
    work_tree: u8,
}

/// How much of a change the next commit takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageState {
    Unstaged,
    /// Staged, and changed again since.
    Partial,
    Staged,
    /// A merge left both versions.
    Conflict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    New,
    Modified,
    Deleted,
    Conflict,
}

/// Which half of a change to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkSide {
    /// What the next commit takes.
    Staged,
    /// What it leaves out.
    Unstaged,
}

impl Change {
    #[must_use]
    pub fn new(path: impl Into<String>, status: [u8; 2]) -> Self {
        Self {
            path: path.into(),
            index: status[0],
            work_tree: status[1],
        }
    }

    pub fn state(&self) -> StageState {
        match (self.index, self.work_tree) {
            (b'U', _) | (_, b'U') | (b'A', b'A') | (b'D', b'D') => StageState::Conflict,
            (b' ' | b'?', _) => StageState::Unstaged,
            (_, b' ') => StageState::Staged,
            _ => StageState::Partial,
        }
    }

    pub fn kind(&self) -> ChangeKind {
        match (self.state(), self.index, self.work_tree) {
            (StageState::Conflict, ..) => ChangeKind::Conflict,
            // Out of the index with the file still there: the commit deletes
            // it, and staging it keeps it.
            (_, b'D', b'?') => ChangeKind::Modified,
            (_, _, b'D') | (_, b'D', _) => ChangeKind::Deleted,
            (_, b'?' | b'A', _) | (_, b' ', b'A') => ChangeKind::New,
            _ => ChangeKind::Modified,
        }
    }

    /// Git printed a name that is not valid Unicode. The name kept here
    /// matches no file, so no command can be given it.
    pub fn is_unnameable(&self) -> bool {
        self.path.contains(char::REPLACEMENT_CHARACTER)
    }
}

/// `-c` settings that leave every filter driver of the config without a
/// command. Git runs none for an empty value, and `required` would make that
/// an error. An empty `process` already keeps git from looking at `clean`;
/// `clean` is emptied too, so that this does not hang on that order.
///
/// A driver that `-c` cannot name is refused, because the read would run it:
/// git splits a `-c` at its first `=`, and a name that is not Unicode would
/// not arrive as it is.
fn without_filters(git: &Git, root: &Path) -> Result<Vec<String>, GitError> {
    let listed = config_read(git, root, &["config", "-z", "--get-regexp", r"^filter\."])?;
    let mut drivers = BTreeSet::new();
    for entry in listed.split(|byte| *byte == 0) {
        let key = entry.split(|byte| *byte == b'\n').next().unwrap_or(entry);
        let Some(rest) = key.strip_prefix(b"filter.") else {
            continue;
        };
        // `[filter] clean = …`, without a driver name, is no driver.
        let Some(dot) = rest.iter().rposition(|byte| *byte == b'.') else {
            continue;
        };
        let name = &rest[..dot];
        match std::str::from_utf8(name) {
            Ok(name) if !name.contains('=') => drivers.insert(name),
            _ => {
                return Err(rejected(
                    "git status",
                    format!(
                        "the filter {:?} cannot be turned off, and reading must not run it",
                        String::from_utf8_lossy(name)
                    ),
                ));
            }
        };
    }
    Ok(drivers
        .into_iter()
        .flat_map(|name| {
            ["clean=", "process=", "required=false"]
                .map(|setting| format!("filter.{name}.{setting}"))
        })
        .collect())
}

/// Every path that differs from the last commit, sorted by path so that
/// staging one does not move it. Files `.gitignore` names are left out.
///
/// A repository without a `.git` has no changes to show: it is only read, and
/// a clone can carry one.
pub fn work_status(git: &Git, root: &Path) -> Result<Vec<Change>, GitError> {
    if !has_git_folder(root) {
        return Ok(Vec::new());
    }
    let mut settings = without_filters(git, root)?;
    // One row for each path. Git before 2.18 pairs renames anyway.
    settings.push("status.renames=false".to_owned());
    let args = [
        "status",
        "--porcelain",
        "-z",
        "--untracked-files=all",
        // Not `none`: git would run in each submodule, with its own config.
        "--ignore-submodules=dirty",
    ];
    let output = git.run_with(root, &settings, &args)?;
    if !output.status.success() {
        return Err(classify_failure(
            root,
            &args[..1],
            output.status,
            &output.stderr,
        ));
    }
    parse_status(&output.stdout).ok_or_else(|| rejected("git status", "unrecognized output"))
}

/// Parses `git status --porcelain -z`: `XY path\0`, and after a rename or a
/// copy, the path it came from.
pub(crate) fn parse_status(stdout: &[u8]) -> Option<Vec<Change>> {
    let mut changes = Vec::new();
    let mut entries = stdout.split(|byte| *byte == 0).peekable();
    while let Some(entry) = entries.next() {
        // `-z` ends every entry with NUL, so the last piece is empty.
        if entry.is_empty() {
            continue;
        }
        let ([index, work_tree, b' '], path) = entry.split_first_chunk::<3>()? else {
            return None;
        };
        if path.is_empty() {
            return None;
        }
        let path = String::from_utf8_lossy(path);
        let (mut index, mut work_tree) = (*index, *work_tree);
        if matches!(index, b'R' | b'C') {
            let from = entries.next().filter(|from| !from.is_empty())?;
            if index == b'R' {
                changes.push(Change::new(String::from_utf8_lossy(from), *b"D "));
            }
            index = b'A';
        }
        // Only a git before 2.18 pairs a deleted file with a `git add -N`,
        // and nothing turns it off. The first ones give just the old name.
        if work_tree == b'R' {
            work_tree = match entries.next_if(|next| !next.is_empty() && !is_record(next)) {
                Some(from) => {
                    changes.push(Change::new(String::from_utf8_lossy(from), *b" D"));
                    b'A'
                }
                None => b'D',
            };
        }
        changes.push(Change::new(path, [index, work_tree]));
    }
    changes.sort_by(|left, right| left.path.cmp(&right.path));
    // `git rm --cached` leaves two entries for a file that is still there.
    changes.dedup_by(|second, first| {
        let same = first.path == second.path;
        if same {
            let deleted = first.index == b'D' || second.index == b'D';
            first.index = if deleted { b'D' } else { first.index };
            first.work_tree = b'?';
        }
        same
    });
    Some(changes)
}

/// Whether `entry` starts as every line of `git status --porcelain` does.
fn is_record(entry: &[u8]) -> bool {
    matches!(entry, [index, work_tree, b' ', ..]
        if [index, work_tree].iter().all(|code| b" MTADRCU?".contains(code)))
}

/// The staged or the unstaged half of one change. A conflict shows the file
/// with its markers against this branch's version.
pub fn work_diff(
    git: &Git,
    root: &Path,
    change: &Change,
    side: WorkSide,
) -> Result<FileView, GitError> {
    if !has_git_folder(root) {
        return Err(rejected(
            "git diff",
            "a repository without a .git folder has no changes to show",
        ));
    }
    if change.is_unnameable() {
        return Ok(FileView::Notice(NOTICE_NOT_UTF8));
    }
    let conflict = change.state() == StageState::Conflict;
    let untracked = side == WorkSide::Unstaged && change.work_tree == b'?';
    if untracked {
        if change.path.ends_with('/') {
            return Ok(FileView::Notice(NOTICE_REPOSITORY));
        }
        // `--no-index` would follow a link to a folder.
        if let Ok(target) = std::fs::read_link(root.join(&change.path)) {
            return Ok(FileView::Texts {
                old: String::new(),
                new: target.to_string_lossy().into_owned(),
            });
        }
    }
    let mut settings = without_filters(git, root)?;
    // Otherwise a diff writes the index when only a file's date changed.
    settings.push("diff.autoRefreshIndex=false".to_owned());
    // `./` keeps a file called `-` from being read as standard input.
    let file = format!("./{}", change.path);
    let view = read_view(&[&change.path], |context, specs| {
        let mut args = vec!["diff"];
        if untracked {
            args.push("--no-index");
        } else if conflict {
            args.push("--ours");
        } else if side == WorkSide::Staged {
            args.push("--cached");
        }
        args.extend([
            "--no-color",
            "--no-textconv",
            "--no-ext-diff",
            "--no-renames",
            "--ignore-submodules=dirty",
            "--submodule=short",
            context,
            "--",
        ]);
        if untracked {
            args.extend(["/dev/null", &file]);
        } else {
            args.extend(specs.iter().map(String::as_str));
        }
        let output = git.run_with(root, &settings, &args)?;
        // `--no-index` exits with 1 when the files differ, and also when it
        // could not read one, which it says on stderr.
        let differs = untracked && output.status.code() == Some(1) && !output.stdout.is_empty();
        if output.status.success() || differs {
            return Ok(output.stdout);
        }
        Err(classify_failure(
            root,
            &args[..1],
            output.status,
            &output.stderr,
        ))
    })?;
    Ok(match view {
        // Git has no version of this branch, or nothing else, to compare.
        FileView::Notice(NOTICE_EMPTY) if conflict => FileView::Notice(NOTICE_ONE_SIDED),
        view => view,
    })
}

const NOTICE_REPOSITORY: &str = "Another Git repository. Only its current commit is recorded.";
const NOTICE_ONE_SIDED: &str = "Changed on one side of the merge and deleted on the other.";

/// `git add` of one path, or `git rm --cached` of one that is gone: `git add`
/// of a file that a folder replaced would take the folder too.
pub fn stage(git: &Git, root: &Path, change: &Change) -> Result<(), GitError> {
    let path = literal(&change.path);
    let args: &[&str] = if change.work_tree == b'D' {
        // Without `-f` git refuses a file staged and deleted afterwards.
        &["rm", "--cached", "-f", "-q", "--", &path]
    } else {
        &["add", "--", &path]
    };
    git.require_ok_staging(root, args, WRITE_TIMEOUT).map(drop)
}

/// `git add .` from the root: every change, deletions included.
pub fn stage_all(git: &Git, root: &Path) -> Result<(), GitError> {
    git.require_ok_staging(root, &["add", "--all"], WRITE_TIMEOUT)
        .map(drop)
}

/// Takes one path out of the next commit. The file itself is not touched.
pub fn unstage(git: &Git, root: &Path, change: &Change) -> Result<(), GitError> {
    reset(git, root, None, &[literal(&change.path)])
}

pub fn unstage_all(git: &Git, root: &Path) -> Result<(), GitError> {
    reset(git, root, None, &[EVERYTHING.to_owned()])
}

const EVERYTHING: &str = ".";

/// `git reset` always gets a path: without one it would also drop the state
/// of a merge under way.
fn reset(git: &Git, root: &Path, tree: Option<&str>, specs: &[String]) -> Result<(), GitError> {
    let mut args = vec!["reset", "-q"];
    args.extend(tree);
    args.push("--");
    args.extend(specs.iter().map(String::as_str));
    git.require_ok_staging(root, &args, WRITE_TIMEOUT).map(drop)
}

/// What was staged at one moment, to go back to it, and what the steps run
/// through it changed since.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// `None` on a branch with no commits.
    head: Option<String>,
    tree: String,
    /// Each path the steps changed, unless a later one put it back.
    touched: BTreeMap<Vec<u8>, Touch>,
    /// What a step changed is not known: more paths differ than one answer of
    /// git lists, or git failed to list them. The whole index goes back then.
    unread: bool,
}

/// One path the steps changed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Touch {
    /// `git add -N` had announced the file, which no tree holds.
    announced: bool,
    /// What the last step left in the index.
    left: Option<Entry>,
}

impl Touch {
    fn before(&self) -> Option<&Entry> {
        self.announced.then_some(&Entry::Announced)
    }
}

/// What the index holds for a path where that differs from a tree. `None`
/// stands for what the tree holds.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Entry {
    /// Mode and object name; zeros for a path that is gone.
    Other(String),
    /// `git add -N`.
    Announced,
    Conflict,
}

/// Where the index differs from a tree, by path.
type Index = BTreeMap<Vec<u8>, Entry>;

/// The most bytes of paths given to one git. Windows takes 32,767 characters
/// for a whole command line.
const MAX_PATH_BYTES: usize = 16 * 1024;

/// The waits before each new try while another git holds the lock of the
/// index. Most let it go in a moment. All together they end well within the
/// time the app waits as it closes.
const LOCK_PAUSES: [Duration; 5] = [
    Duration::from_millis(50),
    Duration::from_millis(100),
    Duration::from_millis(200),
    Duration::from_millis(300),
    Duration::from_millis(400),
];

/// The paths a warning names; it counts the others.
const NAMED_PATHS: usize = 3;

/// Git knows the empty tree without storing it. SHA-1, then SHA-256.
const EMPTY_TREES: [&str; 2] = [
    "4b825dc642cb6eb9a060e54bf8d69288fbee4904",
    "6ef19b41225c5369f1c104d45d8d85efa9b057b53b14b4b9b939dd74decc5321",
];

/// The content git shows for a `git add -N`. SHA-1, then SHA-256.
const EMPTY_BLOBS: [&str; 2] = [
    "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391",
    "473a0f4c3be8a93681a267e3b1e9a7dcda1185436fe141f7749120a303721813",
];

impl Snapshot {
    /// Reads what is staged. Fails during a conflict, which no tree can hold.
    pub fn take(git: &Git, root: &Path) -> Result<Self, GitError> {
        let output = git.require_ok_staging(root, &["write-tree"], WRITE_TIMEOUT)?;
        let tree = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if !is_oid(&tree) {
            return Err(rejected("git write-tree", "unrecognized output"));
        }
        Ok(Self {
            head: head(git, root)?,
            tree,
            touched: BTreeMap::new(),
            unread: false,
        })
    }

    /// [`stage`] of `change`, or [`stage_all`] without one. Every path it
    /// changes in the index is noted for [`Self::restore`].
    pub fn stage(
        &mut self,
        git: &Git,
        root: &Path,
        change: Option<&Change>,
    ) -> Result<(), GitError> {
        self.step(git, root, || match change {
            Some(change) => stage(git, root, change),
            None => stage_all(git, root),
        })
    }

    /// [`unstage`] of `change`, or [`unstage_all`] without one, noted as
    /// [`Self::stage`] notes.
    pub fn unstage(
        &mut self,
        git: &Git,
        root: &Path,
        change: Option<&Change>,
    ) -> Result<(), GitError> {
        self.step(git, root, || match change {
            Some(change) => unstage(git, root, change),
            None => unstage_all(git, root),
        })
    }

    fn step(
        &mut self,
        git: &Git,
        root: &Path,
        command: impl FnOnce() -> Result<(), GitError>,
    ) -> Result<(), GitError> {
        if self.unread {
            return command();
        }
        let before = match index_since(git, root, &self.tree) {
            Ok(before) => before,
            Err(GitError::OutputLimit { .. }) => {
                self.unread = true;
                return command();
            }
            Err(error) => return Err(error),
        };
        // Read after a failure too: a git killed halfway may have written.
        let done = command();
        match index_since(git, root, &self.tree) {
            Ok(after) => self.note(&before, &after),
            Err(_) => self.unread = true,
        }
        done
    }

    fn note(&mut self, before: &Index, after: &Index) {
        let paths: BTreeSet<&Vec<u8>> = before.keys().chain(after.keys()).collect();
        for path in paths {
            let (was, left) = (before.get(path), after.get(path));
            if was == left {
                continue;
            }
            let announced = self
                .touched
                .remove(path)
                .map_or(was == Some(&Entry::Announced), |touch| touch.announced);
            let touch = Touch {
                announced,
                left: left.cloned(),
            };
            if touch.before() != left {
                self.touched.insert(path.clone(), touch);
            }
        }
    }

    /// Stages again what was staged when this was taken, in each path the
    /// steps changed. No other path is touched.
    ///
    /// A path that another program changed since stays as that one left it,
    /// and the `Some` says which. So does a path that a new last commit
    /// changed, where going back would stage the removal of what was
    /// committed; when nothing of it is staged any more there is nothing to
    /// say.
    pub fn restore(&self, git: &Git, root: &Path) -> Result<Option<String>, GitError> {
        if !has_git_folder(root) {
            // Every write refuses it there, in the same words.
            reset(git, root, Some(&self.tree), &[EVERYTHING.to_owned()])?;
        }
        if self.touched.is_empty() && !self.unread {
            return Ok(None);
        }
        // Each try reads again: whoever held the lock may have committed.
        retry_while_locked(thread::sleep, || self.put_back(git, root))
    }

    fn put_back(&self, git: &Git, root: &Path) -> Result<Option<String>, GitError> {
        let last = head(git, root)?;
        let moved = last != self.head;
        if self.unread {
            if moved {
                return Ok(Some(format!(
                    "What was staged before the commit window was not put back: {ELSEWHERE}"
                )));
            }
            reset(git, root, Some(&self.tree), &[EVERYTHING.to_owned()])?;
            return Ok(None);
        }
        let now = index_since(git, root, &self.tree)?;
        let (committed, staged) = if moved {
            let new = self.tree_of(last.as_deref());
            let old = self.tree_of(self.head.as_deref());
            (
                differences(git, root, &["diff-tree", "-r"], &[old, new])?,
                differences(git, root, &CACHED, &["--ita-invisible-in-index", new])?,
            )
        } else {
            (Index::new(), Index::new())
        };

        let mut back = BTreeSet::new();
        let mut announce = Vec::new();
        let mut kept = Vec::new();
        let mut skipped = Vec::new();
        let all = self
            .touched
            .keys()
            .chain(now.keys())
            .chain(committed.keys());
        for (top, paths) in families(all) {
            let differs = paths.iter().any(|path| now.contains_key(*path));
            let touches = || {
                paths
                    .iter()
                    .filter_map(|path| Some((*path, self.touched.get(*path)?)))
            };
            let pending = touches().any(|(path, touch)| now.get(path) != touch.before());
            if !pending {
                if differs {
                    kept.push(top);
                }
                continue;
            }
            let ours = if paths.iter().any(|path| committed.contains_key(*path)) {
                if !paths.iter().any(|path| staged.contains_key(*path)) {
                    kept.push(top);
                    continue;
                }
                false
            } else {
                paths.iter().all(|path| {
                    let entry = now.get(*path);
                    self.touched.get(*path).map_or(entry.is_none(), |touch| {
                        // An earlier try may have reset it and stopped there.
                        entry == touch.left.as_ref()
                            || entry == touch.before()
                            || (touch.announced && entry.is_none())
                    })
                })
            };
            if !ours {
                kept.push(top);
                skipped.push(top);
                continue;
            }
            if differs {
                back.insert(top);
            }
            announce.extend(
                touches()
                    .filter(|(_, touch)| touch.announced)
                    .map(|(path, _)| (top, path)),
            );
        }

        let (batches, unnamed) = pathspecs(&back, &kept);
        skipped.extend(unnamed.iter().copied());
        for batch in &batches {
            reset(git, root, Some(&self.tree), batch)?;
        }
        let mut specs = Vec::new();
        for (top, path) in announce {
            if unnamed.contains(&top) {
                continue;
            }
            let Ok(name) = std::str::from_utf8(path) else {
                skipped.push(path);
                continue;
            };
            if root.join(name).symlink_metadata().is_ok() {
                specs.push(literal(name));
            }
        }
        for batch in in_batches(specs) {
            let mut args = vec!["add", "-N", "--"];
            args.extend(batch.iter().map(String::as_str));
            git.require_ok_staging(root, &args, WRITE_TIMEOUT)?;
        }
        skipped.sort_unstable();
        Ok(skipped_warning(&skipped))
    }

    /// What names the files of `commit`; no files on a branch without one.
    fn tree_of<'a>(&self, commit: Option<&'a str>) -> &'a str {
        commit.unwrap_or(if self.tree.len() > 40 {
            EMPTY_TREES[1]
        } else {
            EMPTY_TREES[0]
        })
    }
}

const ELSEWHERE: &str =
    "another program or window changed the repository meanwhile. Check what is staged now.";

fn skipped_warning(skipped: &[&[u8]]) -> Option<String> {
    let mut names: Vec<String> = skipped
        .iter()
        .take(NAMED_PATHS)
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect();
    match skipped.len().saturating_sub(NAMED_PATHS) {
        0 => {}
        1 => names.push("1 more file".to_owned()),
        more => names.push(format!("{more} more files")),
    }
    let last = names.pop()?;
    let names = if names.is_empty() {
        last
    } else {
        format!("{} and {last}", names.join(", "))
    };
    Some(format!(
        "What was staged for {names} was not put back: {ELSEWHERE}"
    ))
}

/// Runs `attempt` again while it fails because another git holds the lock of
/// the index.
fn retry_while_locked<T>(
    mut pause: impl FnMut(Duration),
    mut attempt: impl FnMut() -> Result<T, GitError>,
) -> Result<T, GitError> {
    for wait in LOCK_PAUSES {
        match attempt() {
            Err(GitError::Command { stderr, .. }) if stderr.contains("index.lock") => pause(wait),
            other => return other,
        }
    }
    attempt()
}

const CACHED: [&str; 2] = ["diff-index", "--cached"];

/// Where the index differs from `tree`, the files of a `git add -N` included.
fn index_since(git: &Git, root: &Path, tree: &str) -> Result<Index, GitError> {
    let empty = |entry: &Entry| match entry {
        Entry::Other(held) => EMPTY_BLOBS.iter().any(|empty| held.ends_with(empty)),
        Entry::Announced | Entry::Conflict => false,
    };
    let mut index = differences(git, root, &CACHED, &["--ita-visible-in-index", tree])?;
    if index.values().any(empty) {
        // Git shows such a file as an empty one, or not at all when asked.
        let without = differences(git, root, &CACHED, &["--ita-invisible-in-index", tree])?;
        for (path, entry) in &mut index {
            if empty(entry) && without.get(path) != Some(entry) {
                *entry = Entry::Announced;
            }
        }
    }
    Ok(index)
}

/// The plumbing compares trees and the index alone: it reads no file of the
/// work tree, runs no diff driver and pairs no renames.
fn differences(
    git: &Git,
    root: &Path,
    command: &[&str],
    trees: &[&str],
) -> Result<Index, GitError> {
    let mut args = command.to_vec();
    args.extend(["--raw", "-z", "--no-renames", "--ignore-submodules=none"]);
    args.extend(trees);
    args.push("--");
    let output = git.run_with(root, &[], &args)?;
    if !output.status.success() {
        return Err(classify_failure(
            root,
            &args[..1],
            output.status,
            &output.stderr,
        ));
    }
    parse_differences(&output.stdout)
        .ok_or_else(|| rejected(&format!("git {}", args[0]), "unrecognized output"))
}

/// Parses `--raw -z`: `:old-mode new-mode old-id new-id status\0path\0`.
fn parse_differences(stdout: &[u8]) -> Option<Index> {
    let mut index = Index::new();
    if stdout.is_empty() {
        return Some(index);
    }
    let mut fields = stdout.strip_suffix(b"\0")?.split(|byte| *byte == 0);
    while let Some(record) = fields.next() {
        let record = std::str::from_utf8(record).ok()?.strip_prefix(':')?;
        let path = fields.next().filter(|path| !path.is_empty())?;
        let [_, mode, old, new, status] = record.split(' ').collect::<Vec<_>>()[..] else {
            return None;
        };
        if !is_oid(old) || !is_oid(new) || !mode.bytes().all(|digit| digit.is_ascii_digit()) {
            return None;
        }
        let entry = match status {
            "A" | "D" | "M" | "T" => Entry::Other(format!("{mode} {new}")),
            "U" => Entry::Conflict,
            _ => return None,
        };
        index.insert(path.to_vec(), entry);
    }
    Some(index)
}

/// The folders above `path`, the outermost first.
fn above(path: &[u8]) -> impl Iterator<Item = &[u8]> {
    path.iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'/')
        .map(|(at, _)| &path[..at])
}

/// `paths` by the outermost of them that holds each. A file and a folder of
/// the same name go together: the index cannot hold both, and `git reset` of
/// the file takes the folder too.
fn families<'a>(paths: impl Iterator<Item = &'a Vec<u8>>) -> BTreeMap<&'a [u8], Vec<&'a [u8]>> {
    let paths: BTreeSet<&[u8]> = paths.map(Vec::as_slice).collect();
    let mut families: BTreeMap<&[u8], Vec<&[u8]>> = BTreeMap::new();
    for path in &paths {
        let top = above(path).find(|top| paths.contains(top)).unwrap_or(path);
        families.entry(top).or_default().push(path);
    }
    families
}

/// The pathspecs of each `git reset` that together name `back` and nothing of
/// `kept`, and the paths of `back` that none can name.
fn pathspecs<'a>(
    back: &BTreeSet<&'a [u8]>,
    kept: &[&'a [u8]],
) -> (Vec<Vec<String>>, Vec<&'a [u8]>) {
    if back.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let named = |path: &[u8]| std::str::from_utf8(path).ok().map(str::to_owned);
    let (mut specs, mut unnamed) = (Vec::new(), Vec::new());
    for path in back {
        match named(path) {
            Some(name) => specs.push(literal(&name)),
            None => unnamed.push(*path),
        }
    }
    if unnamed.is_empty() && fits(&specs) {
        return (vec![specs], unnamed);
    }
    // Everything but what stays is one command, however many paths go back,
    // and reaches a name that is not Unicode.
    let spared: Option<Vec<String>> = kept
        .iter()
        .map(|path| named(path).map(|name| format!(":(exclude,literal){name}")))
        .collect();
    match spared {
        Some(spared) if fits(&spared) => {
            let mut specs = vec![EVERYTHING.to_owned()];
            specs.extend(spared);
            (vec![specs], Vec::new())
        }
        _ => (in_batches(specs), unnamed),
    }
}

fn fits(specs: &[String]) -> bool {
    specs.iter().map(|spec| spec.len() + 1).sum::<usize>() <= MAX_PATH_BYTES
}

fn in_batches(specs: Vec<String>) -> Vec<Vec<String>> {
    let mut batches: Vec<Vec<String>> = Vec::new();
    let mut bytes = 0;
    for spec in specs {
        bytes += spec.len() + 1;
        match batches.last_mut() {
            Some(batch) if bytes <= MAX_PATH_BYTES => batch.push(spec),
            _ => {
                bytes = spec.len() + 1;
                batches.push(vec![spec]);
            }
        }
    }
    batches
}

/// The last commit, or `None` on a branch with no commits.
fn head(git: &Git, root: &Path) -> Result<Option<String>, GitError> {
    let args = ["rev-parse", "--verify", "-q", "HEAD^{commit}"];
    let output = git.run(root, &args)?;
    if output.status.code() == Some(1) {
        return Ok(None);
    }
    if !output.status.success() {
        return Err(classify_failure(root, &args, output.status, &output.stderr));
    }
    Ok(Some(
        String::from_utf8_lossy(&output.stdout).trim().to_owned(),
    ))
}

/// Commits what is staged. The repository's hooks run, and the program that
/// signs when the user's config asks for it.
///
/// Git can fail with the commit already there, such as when a `post-commit`
/// hook does not end in time. That is a success with a warning: the error is
/// the `Some`.
///
/// `--cleanup=whitespace` keeps a line that starts with `#`, such as `#123`,
/// which git drops from a message written in an editor.
pub fn commit(git: &Git, root: &Path, message: &str) -> Result<Option<String>, GitError> {
    if message.trim().is_empty() {
        return Err(rejected("git commit", "the message is empty"));
    }
    let message = format!("--message={message}");
    let args = ["commit", "--cleanup=whitespace", &message];
    let before = head(git, root)?;
    match git.require_ok_staging(root, &args, COMMIT_TIMEOUT) {
        Ok(_) => Ok(None),
        Err(error) if head(git, root).is_ok_and(|now| now != before) => Ok(Some(error.to_string())),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_records_become_one_change_for_each_path() {
        use {ChangeKind as Kind, StageState as State};
        // (case, git's output, path, state, kind of each change)
        type Rows<'a> = &'a [(&'a str, State, Kind)];
        let cases: &[(&str, &[u8], Rows<'_>)] = &[
            ("nothing changed", b"", &[]),
            (
                "each half on its own, and both",
                b" M a\0M  b\0MM c\0?? d\0A  e\0 D f\0D  g\0AD h\0 A i\0 T j\0",
                &[
                    ("a", State::Unstaged, Kind::Modified),
                    ("b", State::Staged, Kind::Modified),
                    ("c", State::Partial, Kind::Modified),
                    ("d", State::Unstaged, Kind::New),
                    ("e", State::Staged, Kind::New),
                    ("f", State::Unstaged, Kind::Deleted),
                    ("g", State::Staged, Kind::Deleted),
                    ("h", State::Partial, Kind::Deleted),
                    ("i", State::Unstaged, Kind::New),
                    ("j", State::Unstaged, Kind::Modified),
                ],
            ),
            (
                "every kind of conflict",
                b"UU a\0AA b\0DD c\0AU d\0UD e\0UA f\0DU g\0",
                &[
                    ("a", State::Conflict, Kind::Conflict),
                    ("b", State::Conflict, Kind::Conflict),
                    ("c", State::Conflict, Kind::Conflict),
                    ("d", State::Conflict, Kind::Conflict),
                    ("e", State::Conflict, Kind::Conflict),
                    ("f", State::Conflict, Kind::Conflict),
                    ("g", State::Conflict, Kind::Conflict),
                ],
            ),
            (
                "a rename from a git that pairs them",
                b"RM new\0old\0",
                &[
                    ("new", State::Partial, Kind::New),
                    ("old", State::Staged, Kind::Deleted),
                ],
            ),
            (
                "a work tree rename from git 2.17, and from 2.15",
                b" R new\0old\0 R gone\0 M z\0",
                &[
                    ("gone", State::Unstaged, Kind::Deleted),
                    ("new", State::Unstaged, Kind::New),
                    ("old", State::Unstaged, Kind::Deleted),
                    ("z", State::Unstaged, Kind::Modified),
                ],
            ),
            (
                "taken out of the index with the file still there",
                b"D  kept\0?? kept\0",
                &[("kept", State::Partial, Kind::Modified)],
            ),
            (
                "names with a newline, a space and an arrow",
                b"?? b -> c\0?? a\nb\0",
                &[
                    ("a\nb", State::Unstaged, Kind::New),
                    ("b -> c", State::Unstaged, Kind::New),
                ],
            ),
        ];
        for (case, stdout, expected) in cases {
            let changes = parse_status(stdout).expect(case);
            let rows: Vec<_> = changes
                .iter()
                .map(|change| (change.path.as_str(), change.state(), change.kind()))
                .collect();
            assert_eq!(rows, *expected, "{case:?}");
        }
    }

    #[test]
    fn a_status_record_cut_short_is_refused() {
        for stdout in ["M", " M", " M ", "xM", "?? a\0RM new\0", "MMa\0"] {
            assert_eq!(parse_status(stdout.as_bytes()), None, "{stdout:?}");
        }
    }

    /// A file and a folder that swap the same name go together, and only
    /// those.
    #[test]
    fn a_file_and_the_folder_of_the_same_name_go_together() {
        let paths: Vec<Vec<u8>> = ["a", "a/b", "a/b/c", "a-b", "a.txt", "c/d", "c/e"]
            .into_iter()
            .map(|path| path.as_bytes().to_vec())
            .collect();
        let found: Vec<(String, usize)> = families(paths.iter())
            .into_iter()
            .map(|(top, paths)| (String::from_utf8_lossy(top).into_owned(), paths.len()))
            .collect();
        let expected = [("a", 3), ("a-b", 1), ("a.txt", 1), ("c/d", 1), ("c/e", 1)]
            .map(|(top, count)| (top.to_owned(), count));
        assert_eq!(found, expected);
    }

    #[test]
    fn differences_are_read_whole_or_refused() {
        let record =
            |status: &str| format!(":100644 100755 {0} {0} {status}\0a b\0", EMPTY_BLOBS[0]);
        let held = Entry::Other(format!("100755 {}", EMPTY_BLOBS[0]));
        for (status, entry) in [
            ("M", Some(held.clone())),
            ("T", Some(held)),
            ("U", Some(Entry::Conflict)),
            ("R100", None),
            ("X", None),
        ] {
            let read = parse_differences(record(status).as_bytes());
            let expected = entry.map(|entry| Index::from([(b"a b".to_vec(), entry)]));
            assert_eq!(read, expected, "{status:?}");
        }
        let whole = record("M");
        for cut in [
            &whole[..whole.len() - 1],
            whole.split_inclusive('\0').next().expect("record"),
            "not what git prints\n",
            ":100644 100644 x y M\0a\0",
        ] {
            assert_eq!(parse_differences(cut.as_bytes()), None, "{cut:?}");
        }
        assert_eq!(parse_differences(b""), Some(Index::new()));
    }

    /// Only a lock that another git holds is waited for, and not for ever.
    #[test]
    fn only_a_held_lock_is_tried_again() {
        const LOCKED: &str = "fatal: Unable to create '/r/.git/index.lock': File exists.";
        let tries = LOCK_PAUSES.len() + 1;
        // (case, what git says, failures before it works, tries made)
        for (case, stderr, failures, made) in [
            ("free", LOCKED, 0, 1),
            ("held for a moment", LOCKED, 2, 3),
            ("held for good", LOCKED, usize::MAX, tries),
            ("another failure", "fatal: bad object", usize::MAX, 1),
        ] {
            let (mut tried, mut paused) = (0, 0);
            let result = retry_while_locked(
                |_| paused += 1,
                || {
                    tried += 1;
                    if tried > failures {
                        return Ok(());
                    }
                    Err(GitError::Command {
                        command: "git reset".to_owned(),
                        status: crate::git::exec::tests::status_raw(1),
                        stderr: stderr.to_owned(),
                    })
                },
            );
            assert_eq!((tried, paused), (made, made - 1), "{case:?}");
            assert_eq!(result.is_ok(), failures < made, "{case:?}");
        }
    }

    /// A name that is not Unicode cannot be given to git. It goes back with
    /// everything else that is not kept, or is reported.
    #[test]
    fn a_name_that_is_not_unicode_goes_back_around_the_others() {
        // (kept, pathspecs, names left out)
        type Case<'a> = (&'a [&'a [u8]], &'a [&'a str], &'a [&'a [u8]]);
        let odd: &[u8] = b"caf\xe9";
        let back = BTreeSet::from([odd, b"a".as_slice()]);
        let cases: [Case<'_>; 3] = [
            (&[], &["."], &[]),
            (&[b"b"], &[".", ":(exclude,literal)b"], &[]),
            (&[b"\xff"], &[":(literal)a"], &[odd]),
        ];
        for case @ (kept, specs, unnamed) in cases {
            let (batches, left) = pathspecs(&back, kept);
            assert_eq!(batches, [specs], "{case:?}");
            assert_eq!(left, unnamed, "{case:?}");
        }
    }

    #[test]
    fn a_warning_names_a_few_files_and_counts_the_rest() {
        let paths: [&[u8]; 5] = [b"a", b"b", b"c", b"d", b"e"];
        for (count, says) in [
            (1, "for a was"),
            (3, "for a, b and c was"),
            (4, "for a, b, c and 1 more file was"),
            (5, "for a, b, c and 2 more files was"),
        ] {
            let said = skipped_warning(&paths[..count]).expect("a warning");
            assert!(said.contains(says), "{count}: {said}");
        }
        assert_eq!(skipped_warning(&[]), None);
    }
}
