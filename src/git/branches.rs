//! Local branches (`refs/heads`): how each one stands against its upstream,
//! and deleting one.
//!
//! `for-each-ref` does not expand `%xNN` the way `git log --format` does, so
//! the field separator is a literal unit separator in the format string.
//! Branch names cannot contain ASCII control characters, and `%(upstream:track)`
//! is a fixed phrase, so that byte cannot appear in a field.

use std::path::Path;

use super::exec::{Git, GitError, rejected};
use super::log::{self, FIELD_SEPARATOR, count};
use super::repo::Head;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    /// Full hash of the commit this branch points at. `None` when the branch
    /// has no commits yet.
    pub oid: Option<String>,
    /// Committer time of that commit, seconds since the Unix epoch.
    /// `None` when the branch has no commits yet, or git cannot read the date.
    pub committer_time: Option<i64>,
    pub upstream: Upstream,
    /// This branch is what HEAD points at.
    pub current: bool,
}

/// The upstream a branch tracks (`branch.<name>.merge`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Upstream {
    /// No upstream is configured.
    None,
    /// `branch.<name>.merge` is set, but the upstream ref is gone.
    Gone {
        name: String,
        /// The upstream was a remote-tracking ref, as in [`Upstream::Tracking`].
        remote: bool,
    },
    Tracking {
        name: String,
        /// The upstream is a remote-tracking ref (`refs/remotes/…`), which a
        /// fetch can update. A branch that tracks a local branch
        /// (`branch.<name>.remote = .`) has nothing to fetch.
        remote: bool,
        ahead: u64,
        behind: u64,
    },
}

/// Lists local branches. `HEAD` on a branch that has no commits yet is included
/// without a commit, because that ref does not exist until the first one.
///
/// One git, however many branches there are.
pub fn branches(git: &Git, root: &Path, head: &Head) -> Result<Vec<Branch>, GitError> {
    let separator = FIELD_SEPARATOR as char;
    // `lstrip=2`, not `short`: `short` prints `heads/v1` when a tag has the
    // same name, and `heads/HEAD` for a branch called HEAD. Neither is the
    // name HEAD points at or a switch takes. `lstrip=2` is the name under
    // `refs/heads/`.
    let format = format!(
        "--format=%(refname:lstrip=2){separator}%(objectname){separator}%(upstream:short){separator}%(upstream){separator}%(upstream:track){separator}%(committerdate:unix)"
    );
    let args = ["for-each-ref", format.as_str(), "refs/heads"];
    let output = git.require_ok(root, &args)?;
    let branches = parse_refs(&output.stdout).ok_or_else(|| {
        rejected(
            &format!("git {}", args.join(" ")),
            "unrecognized for-each-ref output",
        )
    })?;

    Ok(finish(branches, head))
}

/// Commits reachable from `oid`, itself included. In a long history this
/// takes a good part of a second, so [`branches`] leaves it to the caller to
/// ask for the branches that need it.
///
/// It takes a commit hash, not a name: a branch whose name is not UTF-8 still
/// counts, and a hash cannot be read as an option.
pub fn count_commits(git: &Git, root: &Path, oid: &str) -> Result<u64, GitError> {
    // `--` keeps a file named like the hash in the work tree from making git
    // refuse it.
    rev_list_count(git, root, &["rev-list", "--count", oid, "--"])
}

fn rev_list_count(git: &Git, root: &Path, args: &[&str]) -> Result<u64, GitError> {
    let output = git.require_ok(root, args)?;
    parse_count(&output.stdout).ok_or_else(|| {
        rejected(
            &format!("git {}", args.join(" ")),
            "unrecognized rev-list output",
        )
    })
}

/// What deleting a branch would do, for the user to agree to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deletion {
    pub name: String,
    /// Full hash of its last commit.
    pub tip: String,
    /// How many of its commits nothing else reaches: they would be lost.
    pub lost: u64,
}

/// Deletes the local branch `name` and returns the full hash of its last
/// commit, the way back to it.
///
/// It deletes only what was `agreed` to. Without that, or when the branch or
/// what would be lost with it is no longer the same, nothing is deleted and
/// [`GitError::NotAgreed`] says what to ask.
///
/// A branch that is checked out, here or in another worktree, is an error
/// before it is a question: git would refuse it whatever the answer.
pub fn delete_branch(
    git: &Git,
    root: &Path,
    name: &str,
    agreed: Option<&Deletion>,
) -> Result<String, GitError> {
    let branch = format!("refs/heads/{name}");
    let found = git.run(root, &["rev-parse", "--verify", "--quiet", &branch])?;
    let tip = log::single_value(&found.stdout)
        .filter(|oid| found.status.success() && log::is_oid(oid))
        .ok_or_else(|| rejected("git branch", "the branch does not exist"))?;
    let worktrees = git.require_ok(root, &["worktree", "list", "--porcelain"])?;
    let worktrees = String::from_utf8_lossy(&worktrees.stdout);
    if let Some(path) = checked_out_at(&worktrees, &branch) {
        return Err(rejected(
            "git branch",
            format!("{name} is checked out at {path}"),
        ));
    }
    let deletion = Deletion {
        name: name.to_owned(),
        tip: tip.to_owned(),
        lost: only_reached_by(git, root, &branch, tip)?,
    };
    if agreed != Some(&deletion) {
        return Err(GitError::NotAgreed(deletion));
    }
    git.require_ok_online(root, &["branch", "-D", "--", name])?;
    Ok(deletion.tip)
}

/// Commits of `branch`, whose last one is `tip`, that no other branch,
/// remote-tracking branch or tag reaches.
///
/// Not `--all`: a stash, a bisect, `git maintenance` and other tools keep
/// refs of their own that the window does not show and that may go at any
/// time, as a detached `HEAD` does. A branch name has no character that
/// `--exclude` reads as a pattern.
fn only_reached_by(git: &Git, root: &Path, branch: &str, tip: &str) -> Result<u64, GitError> {
    let itself = format!("--exclude={branch}");
    let args = [
        "rev-list",
        "--count",
        tip,
        "--not",
        &itself,
        "--glob=refs/heads/*",
        "--remotes",
        "--tags",
        "--",
    ];
    rev_list_count(git, root, &args)
}

/// The worktree that `branch` is checked out in, from
/// `git worktree list --porcelain`: a `worktree <path>` line, then its others.
fn checked_out_at<'a>(worktrees: &'a str, branch: &str) -> Option<&'a str> {
    let mut path = "";
    for line in worktrees.lines() {
        if let Some(next) = line.strip_prefix("worktree ") {
            path = next;
        } else if line.strip_prefix("branch ") == Some(branch) {
            return Some(path);
        }
    }
    None
}

fn parse_count(stdout: &[u8]) -> Option<u64> {
    log::single_value(stdout).and_then(count)
}

/// `name SEP oid SEP upstream SEP upstream-ref SEP track SEP committer-time`,
/// one branch per line, none marked current yet. The committer time is Unix
/// seconds, empty when the ref has no commit.
fn parse_refs(stdout: &[u8]) -> Option<Vec<Branch>> {
    let mut refs = Vec::new();
    for line in stdout.split(|byte| *byte == b'\n') {
        if line.is_empty() {
            continue;
        }
        refs.push(parse_ref_line(line)?);
    }
    Some(refs)
}

fn parse_ref_line(line: &[u8]) -> Option<Branch> {
    let mut parts = line.splitn(6, |byte| *byte == FIELD_SEPARATOR);
    let name = parts.next()?;
    let oid = parts.next()?;
    let upstream = parts.next()?;
    let remote = parts.next()?.starts_with(b"refs/remotes/");
    let track = parts.next()?;
    let committer_time = parts.next()?;
    if name.is_empty() {
        return None;
    }
    let oid = if oid.is_empty() {
        None
    } else if log::is_oid(oid) {
        Some(String::from_utf8_lossy(oid).into_owned())
    } else {
        return None;
    };
    let name = String::from_utf8_lossy(name).into_owned();
    let upstream = String::from_utf8_lossy(upstream).into_owned();
    let track = String::from_utf8_lossy(track).into_owned();
    Some(Branch {
        name,
        oid,
        committer_time: log::unix_time(committer_time)?,
        upstream: classify_upstream(&upstream, remote, &track)?,
        current: false,
    })
}

/// `%(upstream:track)` is empty when there is no upstream and when the branch
/// is even with its upstream. `[gone]` means the upstream ref disappeared.
fn classify_upstream(name: &str, remote: bool, track: &str) -> Option<Upstream> {
    if track == "[gone]" {
        return Some(Upstream::Gone {
            name: name.to_owned(),
            remote,
        });
    }
    if name.is_empty() && track.is_empty() {
        return Some(Upstream::None);
    }
    let (ahead, behind) = if track.is_empty() {
        (0, 0)
    } else {
        parse_ahead_behind(track)?
    };
    Some(Upstream::Tracking {
        name: name.to_owned(),
        remote,
        ahead,
        behind,
    })
}

/// Git prints `[ahead N]`, `[behind M]`, or `[ahead N, behind M]`.
fn parse_ahead_behind(track: &str) -> Option<(u64, u64)> {
    let inner = track.strip_prefix('[')?.strip_suffix(']')?;
    if let Some(rest) = inner.strip_prefix("ahead ") {
        if let Some((ahead, behind)) = rest.split_once(", behind ") {
            return Some((count(ahead)?, count(behind)?));
        }
        return Some((count(rest)?, 0));
    }
    let behind = inner.strip_prefix("behind ")?;
    if behind.contains("ahead ") {
        return None;
    }
    Some((0, count(behind)?))
}

fn finish(mut branches: Vec<Branch>, head: &Head) -> Vec<Branch> {
    let current_name = match head {
        Head::Branch(name) | Head::Unborn(name) => Some(name.as_str()),
        Head::Detached { .. } => None,
    };
    if let Some(name) = current_name {
        match branches.iter_mut().find(|branch| branch.name == name) {
            Some(branch) => branch.current = true,
            None => branches.push(Branch {
                name: name.to_owned(),
                oid: None,
                committer_time: None,
                upstream: Upstream::None,
                current: true,
            }),
        }
    }
    branches.sort_by(|left, right| {
        right
            .current
            .cmp(&left.current)
            .then_with(|| left.name.cmp(&right.name))
    });
    branches
}

#[cfg(test)]
mod tests {
    use super::*;

    const OID: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

    fn line(name: &str, upstream: &str, track: &str) -> Vec<u8> {
        line_with_oid(name, OID, upstream, track, "1700000000")
    }

    /// The upstream ref is derived from the short name: with a `/` it is a
    /// remote-tracking ref, without one a local branch.
    fn line_with_oid(name: &str, oid: &str, upstream: &str, track: &str, when: &str) -> Vec<u8> {
        let full = match upstream {
            "" => String::new(),
            short if short.contains('/') => format!("refs/remotes/{short}"),
            short => format!("refs/heads/{short}"),
        };
        let mut out = name.as_bytes().to_vec();
        for field in [oid, upstream, &full, track, when] {
            out.push(FIELD_SEPARATOR);
            out.extend_from_slice(field.as_bytes());
        }
        out.push(b'\n');
        out
    }

    fn parsed(stdout: &[u8]) -> Vec<Branch> {
        parse_refs(stdout).expect("parsable")
    }

    #[test]
    fn parses_ahead_behind_gone_and_in_sync() {
        let mut stdout = line("feature", "main", "[ahead 1, behind 2]");
        stdout.extend(line("topic", "origin/topic", "[ahead 4]"));
        stdout.extend(line("old", "origin/old", "[behind 3]"));
        stdout.extend(line("even", "origin/even", ""));
        stdout.extend(line("local", "", ""));
        stdout.extend(line("missing", "origin/missing", "[gone]"));

        let refs = parsed(&stdout);
        assert_eq!(refs.len(), 6);
        assert_eq!(refs[0].oid.as_deref(), Some(OID));
        assert_eq!(
            refs[0].upstream,
            Upstream::Tracking {
                name: "main".to_owned(),
                remote: false,
                ahead: 1,
                behind: 2
            }
        );
        assert_eq!(
            refs[1].upstream,
            Upstream::Tracking {
                name: "origin/topic".to_owned(),
                remote: true,
                ahead: 4,
                behind: 0
            }
        );
        assert_eq!(
            refs[2].upstream,
            Upstream::Tracking {
                name: "origin/old".to_owned(),
                remote: true,
                ahead: 0,
                behind: 3
            }
        );
        assert_eq!(
            refs[3].upstream,
            Upstream::Tracking {
                name: "origin/even".to_owned(),
                remote: true,
                ahead: 0,
                behind: 0
            }
        );
        assert_eq!(refs[4].upstream, Upstream::None);
        assert_eq!(
            refs[5].upstream,
            Upstream::Gone {
                name: "origin/missing".to_owned(),
                remote: true,
            }
        );
    }

    #[test]
    fn empty_output_is_no_branches() {
        assert_eq!(parse_refs(b"").map(|refs| refs.len()), Some(0));
        assert_eq!(parse_refs(b"\n").map(|refs| refs.len()), Some(0));
    }

    #[test]
    fn malformed_lines_are_rejected() {
        assert!(parse_refs(b"no separators\n").is_none());
        assert!(parse_refs(b"\x1fmain\x1f\n").is_none());
        // Every other field is whole: only the name is missing.
        assert!(parse_refs(&line("", "main", "")).is_none());
        assert!(parse_refs(&line("feature", "main", "[ahead]")).is_none());
        assert!(parse_refs(&line("feature", "main", "ahead 1")).is_none());
        assert!(parse_refs(&line("feature", "main", "[behind 1, ahead 2]")).is_none());
        assert!(parse_refs(&line_with_oid("feature", "not-hex", "main", "", "1")).is_none());
        assert!(parse_refs(&line_with_oid("feature", OID, "", "", "yesterday")).is_none());
        // Every other field is whole: only the committer time is missing.
        let undated = format!("feature\x1f{OID}\x1f\x1f\x1f\n");
        assert!(parse_refs(undated.as_bytes()).is_none());
        assert!(parse_refs(b"feature\x1fmain\x1f\n").is_none());
    }

    #[test]
    fn committer_time_is_unix_seconds_or_absent() {
        let dated = parsed(&line_with_oid("feature", OID, "", "", "1700000000"));
        assert_eq!(dated[0].committer_time, Some(1_700_000_000));
        let ancient = parsed(&line_with_oid("old", OID, "", "", "-10"));
        assert_eq!(ancient[0].committer_time, Some(-10));
        // A date before 1970, as `for-each-ref` prints it.
        let wrapped = line_with_oid("old", OID, "", "", "18446744073709551606");
        assert_eq!(parsed(&wrapped)[0].committer_time, None);
        let unborn = parsed(&line_with_oid("main", "", "", "", ""));
        assert_eq!(unborn[0].oid, None);
        assert_eq!(unborn[0].committer_time, None);
    }

    #[test]
    fn counts_are_unsigned_integers() {
        assert_eq!(parse_count(b"12\n"), Some(12));
        assert_eq!(parse_count(b"0\r\n"), Some(0));
        assert_eq!(parse_count(b"\n"), None);
        assert_eq!(parse_count(b"12 commits\n"), None);
    }

    fn sample(name: &str) -> Branch {
        Branch {
            name: name.to_owned(),
            oid: None,
            committer_time: None,
            upstream: Upstream::None,
            current: false,
        }
    }

    #[test]
    fn current_branch_is_first_and_unborn_is_inserted() {
        // The current branch sorts after the other by name, so only the
        // current-first rule can put it on top.
        let rows = vec![sample("feature"), sample("main")];
        let finished = finish(rows, &Head::Branch("main".to_owned()));
        assert_eq!(finished[0].name, "main");
        assert!(finished[0].current);
        assert_eq!(finished[1].name, "feature");
        assert!(!finished[1].current);

        let unborn = finish(Vec::new(), &Head::Unborn("main".to_owned()));
        assert_eq!(
            unborn,
            vec![Branch {
                name: "main".to_owned(),
                oid: None,
                committer_time: None,
                upstream: Upstream::None,
                current: true,
            }]
        );
    }

    #[test]
    fn detached_head_marks_no_branch_current() {
        let finished = finish(
            vec![sample("zeta"), sample("alpha")],
            &Head::Detached {
                short_oid: "0123456789ab".to_owned(),
            },
        );
        assert_eq!(
            finished
                .iter()
                .map(|branch| branch.name.as_str())
                .collect::<Vec<_>>(),
            ["alpha", "zeta"]
        );
        assert!(finished.iter().all(|branch| !branch.current));
    }
}
