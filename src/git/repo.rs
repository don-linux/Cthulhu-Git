use std::path::{Path, PathBuf};
use std::{fmt, fs, io};

use super::exec::{Git, GitError, is_access_denied, unreadable_folder};
use super::log::{short_oid, trim_record_end};

/// Where `HEAD` points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Head {
    /// A branch with commits, by its short name.
    Branch(String),
    /// A branch with no commits yet, e.g. right after `git init`.
    Unborn(String),
    Detached {
        /// The commit, cut by [`short_oid`].
        short_oid: String,
    },
}

impl Head {
    /// The branch `HEAD` is on, with commits or without.
    pub fn branch(&self) -> Option<&str> {
        match self {
            Self::Branch(name) | Self::Unborn(name) => Some(name),
            Self::Detached { .. } => None,
        }
    }
}

/// A repository as it was opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoInfo {
    /// The work tree's root, or the git directory of a bare repository.
    pub root: PathBuf,
    /// The last component of `root`, which the top bar shows.
    pub name: String,
    pub head: Head,
}

impl fmt::Display for Head {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Branch(name) => f.write_str(name),
            Self::Unborn(name) => write!(f, "{name} (no commits yet)"),
            Self::Detached { short_oid } => write!(f, "Detached HEAD at {short_oid}"),
        }
    }
}

/// Resolves the repository containing `path` and reads its name and current branch.
///
/// HEAD is read with `symbolic-ref` and `rev-parse`, not `git status`. Status
/// refreshes the index and runs clean/process filters from the repository, so
/// opening a hostile repo would execute commands planted in its config.
pub fn inspect(git: &Git, path: &Path) -> Result<RepoInfo, GitError> {
    inspect_from(git, path, false)
}

/// [`inspect`] for a folder that opened before as a repository's root. Git
/// looks for a repository upwards, so once that folder lost its `.git` it
/// would find the one around it: that is `NotARepository` instead.
pub fn inspect_root(git: &Git, root: &Path) -> Result<RepoInfo, GitError> {
    inspect_from(git, root, true)
}

fn inspect_from(git: &Git, path: &Path, at_root: bool) -> Result<RepoInfo, GitError> {
    let dir = require_directory(path)?;
    let root = repository_root(git, &dir)?;
    if at_root && root != dir {
        return Err(GitError::NotARepository(path.to_path_buf()));
    }
    let name = root.file_name().map_or_else(
        || root.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let head = read_head(git, &root)?;
    Ok(RepoInfo { root, name, head })
}

/// Only a path that is missing, or is not a folder, is `NotADirectory`: the
/// window forgets that one. A folder it may not enter is still there.
fn require_directory(path: &Path) -> Result<PathBuf, GitError> {
    let dir = dunce::canonicalize(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => {
            GitError::NotADirectory(path.to_path_buf())
        }
        _ => unreadable_folder(path, error),
    })?;
    if !dir.is_dir() {
        return Err(GitError::NotADirectory(path.to_path_buf()));
    }
    Ok(dir)
}

fn repository_root(git: &Git, dir: &Path) -> Result<PathBuf, GitError> {
    let args = ["rev-parse", "--is-bare-repository", "--is-inside-git-dir"];
    let kind = git.run(dir, &args)?;
    if !kind.status.success() {
        let error = super::exec::classify_failure(dir, &args, kind.status, &kind.stderr);
        let listed = fs::read_dir(dir).err();
        if access_denied(cfg!(target_os = "macos"), &error, listed.as_ref()) {
            return Err(GitError::AccessDenied(dir.to_path_buf()));
        }
        if matches!(error, GitError::NotARepository(_))
            && let Some(entry) = unreadable_git_entry(dir)
        {
            return Err(GitError::UnreadableGitDir(entry));
        }
        return Err(error);
    }

    let kind = stdout_text(&kind.stdout);
    let mut answers = kind.lines();
    if answers.next() == Some("true") {
        let git_dir = git.require_ok(dir, &["rev-parse", "--absolute-git-dir"])?;
        return git_path(dir, git_dir.stdout);
    }
    // `.git`, a folder inside it, or a `--separate-git-dir` gitdir has no
    // work tree. Opening the parent would be wrong for a separate gitdir or
    // a linked worktree, so the user picks the folder.
    if answers.next() == Some("true") {
        return Err(GitError::InsideGitDir(dir.to_path_buf()));
    }

    show_toplevel(git, dir)
}

/// Whether git failed in a folder that macOS protects. Such a folder can be
/// found and entered, and then not read: git says "fatal: Unable to read
/// current working directory: Operation not permitted". `listed` is why this
/// process could not list it, for a git that words that otherwise.
fn access_denied(mac: bool, error: &GitError, listed: Option<&io::Error>) -> bool {
    let said = match error {
        GitError::Command { stderr, .. } => stderr.lines().any(|line| {
            let line = line.trim().to_ascii_lowercase();
            line.starts_with("fatal: ") && line.ends_with(": operation not permitted")
        }),
        GitError::NotARepository(_) => false,
        _ => return false,
    };
    mac && (said || listed.is_some_and(|listed| is_access_denied(mac, listed)))
}

/// Git skips a `.git` it cannot read and keeps walking up, so its message only
/// says "not a git repository". The first `.git` at or above `dir` tells
/// whether a permission was the reason.
fn unreadable_git_entry(dir: &Path) -> Option<PathBuf> {
    let entry = dir
        .ancestors()
        .map(|folder| folder.join(".git"))
        .find(|entry| entry.symlink_metadata().is_ok())?;
    let read = if entry.is_dir() {
        fs::read_dir(&entry).map(drop)
    } else {
        fs::File::open(&entry).map(drop)
    };
    match read {
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => Some(entry),
        _ => None,
    }
}

/// Whether `root`, a folder that opened before, still holds a repository: a
/// `.git` entry, or the `HEAD` and `objects` of a bare one. Unreadable or
/// broken, it is still the user's repository; only a missing one is gone.
pub fn still_holds_a_repository(root: &Path) -> bool {
    root.join(".git").symlink_metadata().is_ok()
        || (root.join("HEAD").is_file() && root.join("objects").is_dir())
}

fn show_toplevel(git: &Git, dir: &Path) -> Result<PathBuf, GitError> {
    let output = git.require_ok(dir, &["rev-parse", "--show-toplevel"])?;
    git_path(dir, output.stdout)
}

/// The path git printed when it ran in `dir`, which a relative one starts at.
pub(super) fn git_path(dir: &Path, stdout: Vec<u8>) -> Result<PathBuf, GitError> {
    let mut stdout = stdout;
    // Git adds one trailing newline (`\n` on Unix, `\r\n` on Windows). A
    // directory whose name itself ends in CR or LF must keep that byte.
    if stdout.last() == Some(&b'\n') {
        stdout.pop();
    }
    #[cfg(windows)]
    if stdout.last() == Some(&b'\r') {
        stdout.pop();
    }
    if stdout.is_empty() {
        return Err(super::exec::rejected("git rev-parse", "empty output"));
    }

    // Git for Windows prints `C:/...`; canonicalizing gives native separators.
    let path = dir.join(path_from_bytes(stdout));
    Ok(dunce::canonicalize(&path).unwrap_or(path))
}

fn read_head(git: &Git, root: &Path) -> Result<Head, GitError> {
    let symbolic = git.run(root, &["symbolic-ref", "--quiet", "HEAD"])?;
    if symbolic.status.success() {
        let name = branch_name(&symbolic.stdout);
        let verified = git.run(root, &["rev-parse", "--verify", "--quiet", "HEAD"])?;
        return Ok(if verified.status.success() {
            Head::Branch(name)
        } else {
            Head::Unborn(name)
        });
    }

    // Detached HEAD: `symbolic-ref --quiet` exits 1. A broken one exits 128.
    // Stderr says nothing about it: git warns there of an outdated setting.
    if symbolic.status.code() == Some(1) {
        return detached_head(git, root);
    }

    Err(super::exec::classify_failure(
        root,
        &["symbolic-ref", "--quiet", "HEAD"],
        symbolic.status,
        &symbolic.stderr,
    ))
}

fn branch_name(stdout: &[u8]) -> String {
    stdout_text(stdout).trim_prefix("refs/heads/").to_owned()
}

fn detached_head(git: &Git, root: &Path) -> Result<Head, GitError> {
    let output = git.require_ok(root, &["rev-parse", "--verify", "HEAD"])?;
    let oid = stdout_text(&output.stdout);
    if oid.is_empty() {
        return Err(super::exec::rejected(
            "git rev-parse --verify HEAD",
            "empty output",
        ));
    }
    Ok(Head::Detached {
        short_oid: short_oid(&oid).to_owned(),
    })
}

fn stdout_text(stdout: &[u8]) -> String {
    String::from_utf8_lossy(trim_record_end(stdout)).into_owned()
}

#[cfg(unix)]
fn path_from_bytes(bytes: Vec<u8>) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    PathBuf::from(std::ffi::OsString::from_vec(bytes))
}

#[cfg(not(unix))]
fn path_from_bytes(bytes: Vec<u8>) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy_owned(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `.git` entry, or both halves of a bare layout. One half alone is a
    /// working tree that tracks a file or folder of that name.
    #[test]
    fn a_repository_is_a_git_entry_or_a_bare_layout() {
        // (case, entries to create, still a repository)
        let cases: [(&str, &[&str], bool); 4] = [
            ("empty", &[], false),
            (".git folder", &[".git/"], true),
            ("bare", &["HEAD", "objects/"], true),
            ("HEAD file only", &["HEAD"], false),
        ];
        for (case, entries, holds) in cases {
            let dir = tempfile::tempdir().expect("temp dir");
            for entry in entries {
                match entry.strip_suffix('/') {
                    Some(folder) => fs::create_dir(dir.path().join(folder)),
                    None => fs::write(dir.path().join(entry), ""),
                }
                .expect(case);
            }
            assert_eq!(still_holds_a_repository(dir.path()), holds, "{case}");
        }
    }

    /// What macOS answers after "Don't Allow" names the folder and where to
    /// allow it. Elsewhere, and for other failures, git's words stay.
    #[test]
    fn a_folder_macos_protects_says_where_to_allow_it() {
        let dir = Path::new("/Users/ada/Desktop/repo");
        let status = super::super::exec::tests::status_raw(128);
        let failed = |stderr: &str| {
            super::super::exec::classify_failure(dir, &["rev-parse"], status, stderr)
        };
        let eperm = io::Error::from_raw_os_error(1);
        let eacces = io::Error::from_raw_os_error(13);
        let cwd = "fatal: Unable to read current working directory: Operation not permitted";
        // (case, on macOS, git's stderr, why listing failed, denied)
        let cases = [
            ("the working directory", true, cwd, None, true),
            (
                "after a warning",
                true,
                &format!("warning: x\n{cwd}"),
                None,
                true,
            ),
            (
                "other words of git",
                true,
                "fatal: cannot use .git",
                Some(&eperm),
                true,
            ),
            (
                "no repository seen",
                true,
                "fatal: not a git repository",
                Some(&eperm),
                true,
            ),
            ("not on macOS", false, cwd, Some(&eperm), false),
            (
                "permissions of the folder",
                true,
                "fatal: Unable to read current working directory: Permission denied",
                Some(&eacces),
                false,
            ),
            (
                "only a warning",
                true,
                "warning: unable to access 'x': Operation not permitted\nfatal: bad config",
                None,
                false,
            ),
            (
                "in a path",
                true,
                "fatal: cannot open 'Operation not permitted': No such file",
                None,
                false,
            ),
            (
                "another owner",
                true,
                "fatal: detected dubious ownership in repository at '/x'",
                Some(&eperm),
                false,
            ),
        ];
        for case @ (_, mac, stderr, listed, denied) in cases {
            assert_eq!(
                access_denied(mac, &failed(stderr), listed),
                denied,
                "{case:?}"
            );
        }
        assert!(is_access_denied(true, &eperm), "EPERM on macOS");
        assert!(!is_access_denied(true, &eacces), "EACCES on macOS");
        let said = GitError::AccessDenied(dir.to_path_buf()).to_string();
        for part in [
            "/Users/ada/Desktop/repo",
            "Privacy & Security > Files & Folders",
        ] {
            assert!(said.contains(part), "{part:?} in {said:?}");
        }
    }

    #[test]
    fn head_display_matches_ui_wording() {
        assert_eq!(Head::Branch("main".to_owned()).to_string(), "main");
        assert_eq!(
            Head::Unborn("main".to_owned()).to_string(),
            "main (no commits yet)"
        );
        assert_eq!(
            Head::Detached {
                short_oid: "abc1234def56".to_owned()
            }
            .to_string(),
            "Detached HEAD at abc1234def56"
        );
    }
}
