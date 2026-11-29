use std::fmt;
use std::path::{Path, PathBuf};

use super::exec::{Cr, Git, GitError, trim_eol};
use super::log::{is_oid, short_oid};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    /// A branch with no commits yet, e.g. right after `git init`.
    Unborn(String),
    /// The full hash of the commit checked out. That commit stays in the
    /// graph with no branch checkbox of its own.
    Detached {
        oid: String,
    },
}

impl Head {
    pub fn detached_oid(&self) -> Option<&str> {
        match self {
            Self::Detached { oid } => Some(oid),
            Self::Branch(_) | Self::Unborn(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoInfo {
    pub root: PathBuf,
    pub name: String,
    pub head: Head,
}

impl fmt::Display for Head {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Branch(name) => f.write_str(name),
            Self::Unborn(name) => write!(f, "{name} (no commits yet)"),
            Self::Detached { oid } => write!(f, "Detached HEAD at {}", short_oid(oid)),
        }
    }
}

/// Resolves the repository containing `path` and reads its name and current branch.
///
/// HEAD is read with `symbolic-ref` and `rev-parse`, not `git status`. Status
/// refreshes the index and runs clean/process filters from the repository, so
/// opening a hostile repo would execute commands planted in its config.
pub fn inspect(git: &Git, path: &Path) -> Result<RepoInfo, GitError> {
    let dir = require_directory(path)?;
    let root = repository_root(git, &dir)?;
    let name = repo_name(&root);
    let head = read_head(git, &root)?;
    Ok(RepoInfo { root, name, head })
}

/// The name a repository at `path` goes by: its folder's name, or the whole
/// path when it has none, such as `/` or `C:\`.
pub fn repo_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn require_directory(path: &Path) -> Result<PathBuf, GitError> {
    if !path.is_dir() {
        return Err(GitError::NotADirectory(path.to_path_buf()));
    }
    dunce::canonicalize(path).map_err(|_| GitError::NotADirectory(path.to_path_buf()))
}

fn repository_root(git: &Git, dir: &Path) -> Result<PathBuf, GitError> {
    let bare = git.require_ok(dir, &["rev-parse", "--is-bare-repository"])?;
    let ask = if stdout_text(&bare.stdout) == "true" {
        "--absolute-git-dir"
    } else {
        "--show-toplevel"
    };
    git_path(&git.require_ok(dir, &["rev-parse", ask])?.stdout)
}

/// Git ends a line with `\n` on Unix and `\r\n` on Windows. A directory whose
/// name itself ends in CR or LF must keep that byte.
const LINE_CR: Cr = if cfg!(windows) { Cr::Any } else { Cr::Kept };

fn git_path(stdout: &[u8]) -> Result<PathBuf, GitError> {
    let stdout = trim_eol(stdout, LINE_CR);
    if stdout.is_empty() {
        return Err(super::exec::rejected("git rev-parse", "empty output"));
    }

    // Git for Windows prints `C:/...`; canonicalizing gives native separators.
    let root = path_from_bytes(stdout);
    Ok(dunce::canonicalize(&root).unwrap_or(root))
}

fn read_head(git: &Git, root: &Path) -> Result<Head, GitError> {
    let args = ["symbolic-ref", "--quiet", "HEAD"];
    let symbolic = git.run(root, &args)?;
    if symbolic.status.success() {
        let name = branch_name(&symbolic.stdout);
        let verified = git.run(root, &["rev-parse", "--verify", "--quiet", "HEAD"])?;
        return Ok(if verified.status.success() {
            Head::Branch(name)
        } else {
            Head::Unborn(name)
        });
    }

    // Detached HEAD: `symbolic-ref --quiet` exits 1 and prints nothing.
    if symbolic.status.code() == Some(1) && symbolic.stderr.is_empty() {
        return detached_head(git, root);
    }

    Err(super::exec::classify_failure(
        root,
        &args,
        symbolic.status,
        &symbolic.stderr,
    ))
}

fn branch_name(stdout: &[u8]) -> String {
    let full = stdout_text(stdout);
    full.trim_prefix("refs/heads/").to_owned()
}

fn detached_head(git: &Git, root: &Path) -> Result<Head, GitError> {
    let args = ["rev-parse", "--verify", "HEAD"];
    git.read(root, &args, "rev-parse", |stdout| {
        let oid = trim_eol(stdout, Cr::Any);
        is_oid(oid).then(|| Head::Detached {
            oid: String::from_utf8_lossy(oid).into_owned(),
        })
    })
}

fn stdout_text(stdout: &[u8]) -> String {
    String::from_utf8_lossy(trim_eol(stdout, LINE_CR)).into_owned()
}

#[cfg(unix)]
fn path_from_bytes(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
}

#[cfg(not(unix))]
fn path_from_bytes(bytes: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_display_matches_ui_wording() {
        assert_eq!(Head::Branch("main".to_owned()).to_string(), "main");
        assert_eq!(
            Head::Unborn("main".to_owned()).to_string(),
            "main (no commits yet)"
        );
        assert_eq!(
            Head::Detached {
                oid: "abc1234def567890abc1234def567890abc12345".to_owned()
            }
            .to_string(),
            "Detached HEAD at abc1234def56"
        );
    }
}
