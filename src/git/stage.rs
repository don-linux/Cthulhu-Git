//! What changed since the last commit, and the commands that prepare and
//! record a commit.
//!
//! Finding the changes compares the work tree with the index, and there git
//! runs the `clean` and `process` commands of a filter the repository names.
//! Reading never runs code of the repository, so every read here turns those
//! filters off first ([`without_filters`]). `add` and `commit` run them, with
//! the hooks and the signing program, as they do in a terminal.

use std::collections::BTreeSet;
use std::path::Path;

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

    /// A name Git for Windows refuses to put in the index. Taking it out
    /// works, and nothing could put it back.
    pub fn is_refused_here(&self) -> bool {
        cfg!(windows) && super::windows_names::refused(&self.path)
    }

    /// Whether this file can be staged or unstaged by itself and put back.
    pub fn can_stage(&self) -> bool {
        !self.is_unnameable() && !self.is_refused_here()
    }

    /// `git add -N`: git knows the file and has none of its content.
    fn is_intent_to_add(&self) -> bool {
        self.index == b' ' && self.work_tree == b'A'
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
    stageable(change)?;
    let path = literal(&change.path);
    let args: &[&str] = if change.work_tree == b'D' {
        // Without `-f` git refuses a file staged and deleted afterwards.
        &["rm", "--cached", "-f", "-q", "--", &path]
    } else {
        &["add", "--", &path]
    };
    git.require_ok_staging(root, args, WRITE_TIMEOUT).map(drop)
}

fn stageable(change: &Change) -> Result<(), GitError> {
    if change.is_refused_here() {
        return Err(rejected(
            "git add",
            "Git for Windows refuses this file name, so its staging could not be put back",
        ));
    }
    Ok(())
}

/// `git add .` from the root: every change, deletions included.
pub fn stage_all(git: &Git, root: &Path) -> Result<(), GitError> {
    stage_all_but(git, root, &[])
}

/// [`stage_all`], leaving out the files of `changes` that
/// [`Change::is_refused_here`].
pub fn stage_all_but(git: &Git, root: &Path, changes: &[Change]) -> Result<(), GitError> {
    let left_out = left_out(changes);
    let mut args = vec!["add", "--all"];
    if !left_out.is_empty() {
        args.extend(["--", EVERYTHING]);
        args.extend(left_out.iter().map(String::as_str));
    }
    git.require_ok_staging(root, &args, WRITE_TIMEOUT).map(drop)
}

/// Pathspecs that keep a command for every file off the refused ones.
fn left_out(changes: &[Change]) -> Vec<String> {
    changes
        .iter()
        .filter(|change| change.is_refused_here())
        .map(|change| excluded(&change.path))
        .collect()
}

fn excluded(path: &str) -> String {
    format!(":(exclude,literal){}", bare(path))
}

/// Takes one path out of the next commit. The file itself is not touched.
pub fn unstage(git: &Git, root: &Path, change: &Change) -> Result<(), GitError> {
    stageable(change)?;
    reset(git, root, None, &[literal(&change.path)])
}

pub fn unstage_all(git: &Git, root: &Path) -> Result<(), GitError> {
    unstage_all_but(git, root, &[])
}

/// [`unstage_all`], leaving out what [`stage_all_but`] does.
pub fn unstage_all_but(git: &Git, root: &Path, changes: &[Change]) -> Result<(), GitError> {
    let mut specs = vec![EVERYTHING.to_owned()];
    specs.extend(left_out(changes));
    reset(git, root, None, &specs)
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

/// What was staged at one moment, to go back to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// `None` on a branch with no commits.
    head: Option<String>,
    tree: String,
    /// Files marked `assume-unchanged`, which a tree cannot hold and
    /// `git reset` drops.
    assumed: BTreeSet<String>,
}

/// The paths staged or unstaged since a [`Snapshot`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Touched {
    everything: bool,
    paths: BTreeSet<String>,
    /// Files that were `git add -N`, which a tree cannot hold.
    intent_to_add: BTreeSet<String>,
    /// Files [`stage_all_but`] left out.
    left_out: BTreeSet<String>,
}

/// The most bytes of paths given to one git. Windows takes 32,767 characters
/// for a whole command line.
const MAX_PATH_BYTES: usize = 16 * 1024;

impl Touched {
    /// Notes `change`, one of `changes`. A file and a folder of the same name
    /// go together: staging `a/b` takes the deleted file `a` out of the index.
    pub fn add(&mut self, change: &Change, changes: &[Change]) {
        let inside = |outer: &str, inner: &str| {
            inner
                .strip_prefix(outer)
                .is_some_and(|rest| rest.starts_with('/'))
        };
        let path = change.path.as_str();
        for related in changes.iter().filter(|other| {
            other.path == path || inside(&other.path, path) || inside(path, &other.path)
        }) {
            if related.is_refused_here() {
                self.left_out.insert(related.path.clone());
            } else {
                self.note(related);
            }
        }
    }

    pub fn add_all(&mut self, changes: &[Change]) {
        self.everything = true;
        for change in changes {
            if change.is_refused_here() {
                self.left_out.insert(change.path.clone());
            } else {
                self.note(change);
            }
        }
    }

    fn note(&mut self, change: &Change) {
        // Only the state before the first touch counts.
        if self.paths.insert(change.path.clone()) && change.is_intent_to_add() {
            self.intent_to_add.insert(change.path.clone());
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.everything && self.paths.is_empty()
    }
}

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
            assumed: match listed_files(git, root) {
                Ok(listed) => listed
                    .into_iter()
                    .filter_map(|(assumed, path)| assumed.then_some(path))
                    .collect(),
                // Too many files to list. Staging them matters more.
                Err(GitError::OutputLimit { .. }) => BTreeSet::new(),
                Err(error) => return Err(error),
            },
        })
    }

    /// Stages again what was staged when this was taken, for the paths in
    /// `touched`.
    ///
    /// When the last commit is another one by now, the paths that differ
    /// between the two commits are left as they are: going back would stage
    /// the removal of what was committed. The others go back, and
    /// [`GitError::NotPutBack`] names the ones left.
    pub fn restore(&self, git: &Git, root: &Path, touched: &Touched) -> Result<(), GitError> {
        if touched.is_empty() {
            return Ok(());
        }
        let now = head(git, root)?;
        if now != self.head && has_git_folder(root) {
            return self.restore_beside(git, root, touched, now.as_deref());
        }
        let bytes: usize = touched.paths.iter().map(String::len).sum();
        let everything = touched.everything || bytes > MAX_PATH_BYTES;
        let mut specs: Vec<String> = if everything {
            vec![EVERYTHING.to_owned()]
        } else {
            touched.paths.iter().map(|path| literal(path)).collect()
        };
        specs.extend(touched.left_out.iter().map(|path| excluded(path)));
        reset(git, root, Some(&self.tree), &specs)?;
        announce_again(git, root, &touched.intent_to_add)?;
        self.assume_again(git, root, |path| {
            everything || related_to_any(&touched.paths, path)
        })
    }

    /// Marks again the `restored` files that lost the mark. Only those still
    /// in the index: `update-index` stops at one that is not.
    fn assume_again(
        &self,
        git: &Git,
        root: &Path,
        restored: impl Fn(&str) -> bool,
    ) -> Result<(), GitError> {
        if !self.assumed.iter().any(|path| restored(path)) {
            return Ok(());
        }
        let listed = listed_files(git, root)?;
        let lost: Vec<&str> = listed
            .iter()
            .filter(|(assumed, path)| !assumed && self.assumed.contains(path) && restored(path))
            .map(|(_, path)| path.as_str())
            .collect();
        for group in groups(&lost, ToOwned::to_owned) {
            let mut args = vec!["update-index", "--assume-unchanged", "--"];
            args.extend(group.iter().map(String::as_str));
            git.require_ok_staging(root, &args, WRITE_TIMEOUT)?;
        }
        Ok(())
    }

    /// [`Self::restore`] once `HEAD` is on `now`.
    fn restore_beside(
        &self,
        git: &Git,
        root: &Path,
        touched: &Touched,
        now: Option<&str>,
    ) -> Result<(), GitError> {
        let moved = match (self.head.as_deref(), now) {
            (Some(before), Some(now)) => names(
                git,
                root,
                &[
                    "diff-tree",
                    "-r",
                    "-z",
                    "--name-only",
                    "--no-renames",
                    before,
                    now,
                    "--",
                ],
            )?,
            (Some(only), None) | (None, Some(only)) => names(
                git,
                root,
                &["ls-tree", "-r", "-z", "--name-only", only, "--"],
            )?,
            (None, None) => BTreeSet::new(),
        };
        let differs = names(
            git,
            root,
            &[
                "diff-index",
                "--cached",
                "-z",
                "--name-only",
                "--no-renames",
                &self.tree,
                "--",
            ],
        )?;
        let noted: BTreeSet<String> = touched
            .paths
            .iter()
            .map(|path| bare(path).to_owned())
            .collect();
        let mut candidates: BTreeSet<&str> = noted.iter().map(String::as_str).collect();
        if touched.everything {
            candidates.extend(differs.iter().map(String::as_str));
        }
        let mut back = Vec::new();
        let mut left = Vec::new();
        for path in candidates {
            if !related_to_any(&differs, path) || touched.left_out.contains(path) {
                continue;
            }
            if !related_to_any(&moved, path) && !path.contains(char::REPLACEMENT_CHARACTER) {
                back.push(path);
            } else if related_to_any(&noted, path) {
                // What only the other commit changed was never touched here.
                left.push(path.to_owned());
            }
        }
        for specs in batches(&back) {
            reset(git, root, Some(&self.tree), &specs)?;
        }
        let announced = touched
            .intent_to_add
            .iter()
            .filter(|path| !related_to_any(&moved, bare(path)))
            .cloned()
            .collect();
        announce_again(git, root, &announced)?;
        let back: BTreeSet<String> = back.into_iter().map(str::to_owned).collect();
        self.assume_again(git, root, |path| related_to_any(&back, path))?;
        if left.is_empty() {
            Ok(())
        } else {
            Err(GitError::NotPutBack(left))
        }
    }
}

fn announce_again(git: &Git, root: &Path, paths: &BTreeSet<String>) -> Result<(), GitError> {
    for path in paths {
        if root.join(path).symlink_metadata().is_ok() {
            let args = ["add", "-N", "--", &literal(path)];
            git.require_ok_staging(root, &args, WRITE_TIMEOUT)?;
        }
    }
    Ok(())
}

/// The paths a plumbing command prints with `-z --name-only`.
fn names(git: &Git, root: &Path, args: &[&str]) -> Result<BTreeSet<String>, GitError> {
    let output = git.require_ok(root, args)?;
    Ok(output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect())
}

fn bare(path: &str) -> &str {
    path.trim_end_matches('/')
}

/// Whether `paths` holds `path`, a file where one of its folders is, or
/// something inside it: git cannot hold a file and a folder of one name.
fn related_to_any(paths: &BTreeSet<String>, path: &str) -> bool {
    let mut above = path.match_indices('/').map(|(end, _)| &path[..end]);
    let folder = format!("{path}/");
    paths.contains(path)
        || above.any(|outer| paths.contains(outer))
        || paths
            .range(folder.clone()..)
            .next()
            .is_some_and(|next| next.starts_with(&folder))
}

/// Every file of the index, and whether it is marked `assume-unchanged`:
/// `git ls-files -v` gives those a lowercase letter.
fn listed_files(git: &Git, root: &Path) -> Result<Vec<(bool, String)>, GitError> {
    let output = git.require_ok(root, &["ls-files", "-v", "-z"])?;
    Ok(output
        .stdout
        .split(|byte| *byte == 0)
        .filter_map(|entry| match entry {
            // A name that is not Unicode could not be given back.
            [mark, b' ', path @ ..] => Some((
                mark.is_ascii_lowercase(),
                std::str::from_utf8(path).ok()?.to_owned(),
            )),
            _ => None,
        })
        .collect())
}

/// `paths` as pathspecs, in groups one command line takes.
fn batches(paths: &[&str]) -> Vec<Vec<String>> {
    groups(paths, literal)
}

fn groups(paths: &[&str], spec: impl Fn(&str) -> String) -> Vec<Vec<String>> {
    let mut groups: Vec<Vec<String>> = Vec::new();
    let mut bytes = 0;
    for path in paths {
        let spec = spec(path);
        bytes += spec.len();
        match groups.last_mut() {
            Some(group) if bytes <= MAX_PATH_BYTES => group.push(spec),
            _ => {
                bytes = spec.len();
                groups.push(vec![spec]);
            }
        }
    }
    groups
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

    /// Staging a path also moves the entries of a file and a folder that swap
    /// the same name, and only those.
    #[test]
    fn touching_a_path_takes_the_file_or_folder_of_the_same_name() {
        let changes: Vec<Change> = [
            ("a", *b" D"),
            ("a/b", *b"??"),
            ("a/b/c", *b"??"),
            ("a.txt", *b" M"),
            ("other", *b" A"),
        ]
        .into_iter()
        .map(|(path, status)| Change::new(path, status))
        .collect();
        // (index of the change touched, paths)
        for (index, paths) in [
            (0, &["a", "a/b", "a/b/c"][..]),
            (1, &["a", "a/b", "a/b/c"]),
            (3, &["a.txt"]),
            (4, &["other"]),
        ] {
            let mut touched = Touched::default();
            touched.add(&changes[index], &changes);
            let noted: Vec<&str> = touched.paths.iter().map(String::as_str).collect();
            assert_eq!(noted, paths, "{:?}", changes[index]);
            assert_eq!(
                touched.intent_to_add.contains("other"),
                index == 4,
                "{:?}",
                changes[index]
            );
        }
    }
}
