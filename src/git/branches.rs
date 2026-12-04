//! Local branches (`refs/heads`) and how each one stands against its upstream.
//!
//! `for-each-ref` has no `%xNN` escape like `git log --format`, so the field
//! separator is its own `%1f` (Git 2.15 already has it). Branch names cannot
//! contain ASCII control characters, and `%(upstream:track)` is a fixed
//! phrase, so that byte cannot appear in a field.

use std::path::Path;

use super::exec::{Cr, Git, GitError, trim_eol};
use super::log::{is_oid, parse_digits, split_fields};
use super::repo::Head;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    /// Full hash of the commit this branch points at. `None` when the branch
    /// has no commits yet.
    pub oid: Option<String>,
    /// Committer time of that commit, seconds since the Unix epoch.
    /// `None` when the branch has no commits yet.
    pub committer_time: Option<i64>,
    /// Commits reachable from the branch tip, including ancestors.
    pub commit_count: u64,
    pub upstream: Upstream,
    /// This branch is what HEAD points at.
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Upstream {
    None,
    /// `branch.<name>.merge` is set, but the upstream ref is gone.
    Gone {
        name: String,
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
/// with a count of zero, because that ref does not exist until the first commit.
///
/// Commit counts are one `git rev-list --count` per branch, on the caller's
/// thread. Opening a repository already runs git off the UI thread. The only
/// count git batches, `for-each-ref`'s `%(ahead-behind:…)`, needs Git 2.41.
pub fn branches(git: &Git, root: &Path, head: &Head) -> Result<Vec<Branch>, GitError> {
    // `lstrip=2`, not `short`: `short` prints `heads/v1` for a branch that
    // shares its name with a tag, which is not a branch name.
    let args = [
        "for-each-ref",
        "--format=%(refname:lstrip=2)%1f%(objectname)%1f%(upstream:short)%1f%(upstream)%1f%(upstream:track)%1f%(committerdate:unix)",
        "refs/heads",
    ];
    let mut rows = git.read(root, &args, "for-each-ref", parse_refs)?;
    for branch in &mut rows {
        if let Some(oid) = &branch.oid {
            branch.commit_count = commit_count(git, root, oid)?;
        }
    }
    Ok(finish(rows, head))
}

/// Counted by the oid, not the name: a name that is not UTF-8 reads back
/// lossy and names no ref. A full hex oid is never read as an option, and
/// git takes it over a ref of the same name.
fn commit_count(git: &Git, root: &Path, oid: &str) -> Result<u64, GitError> {
    git.read(root, &["rev-list", "--count", oid], "rev-list", parse_count)
}

fn parse_count(stdout: &[u8]) -> Option<u64> {
    parse_digits(trim_eol(stdout, Cr::Any))
}

/// `name SEP oid SEP upstream SEP upstream-ref SEP track SEP committer-time`,
/// one branch per line.
/// The committer time is Unix seconds, empty when the ref has no commit.
/// Commit counts are left at zero for [`branches`] to fill.
fn parse_refs(stdout: &[u8]) -> Option<Vec<Branch>> {
    stdout
        .split(|byte| *byte == b'\n')
        .map(|line| line.trim_suffix(b"\r"))
        .filter(|line| !line.is_empty())
        .map(parse_ref_line)
        .collect()
}

fn parse_ref_line(line: &[u8]) -> Option<Branch> {
    let [name, oid, upstream, upstream_ref, track, committer_time] = split_fields(line)?;
    if name.is_empty() {
        return None;
    }
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let oid = if oid.is_empty() {
        None
    } else if is_oid(oid) {
        Some(text(oid))
    } else {
        return None;
    };
    let remote = upstream_ref.starts_with(b"refs/remotes/");
    Some(Branch {
        name: text(name),
        oid,
        committer_time: parse_committer_time(committer_time)?,
        commit_count: 0,
        upstream: classify_upstream(&text(upstream), remote, &text(track))?,
        current: false,
    })
}

/// Empty when the branch has no commit. Anything that is not an integer rejects
/// the whole record.
#[expect(
    clippy::option_option,
    reason = "the outer `None` rejects the record, as in every parser here; the inner one is the field"
)]
fn parse_committer_time(bytes: &[u8]) -> Option<Option<i64>> {
    if bytes.is_empty() {
        return Some(None);
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let digits = text.trim_prefix('-');
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(Some(text.parse().ok()?))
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
    let count = |text: &str| parse_digits(text.as_bytes());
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

/// Marks the current branch, adding it when it is unborn, and moves it first.
/// The rest keep the refname order `for-each-ref` printed them in, its
/// default `--sort`; the sort is stable.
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
                commit_count: 0,
                upstream: Upstream::None,
                current: true,
            }),
        }
    }
    branches.sort_by_key(|branch| !branch.current);
    branches
}

#[cfg(test)]
mod tests {
    use super::super::log::FIELD_SEPARATOR;
    use super::*;
    use crate::test_support::OID_A;

    /// The upstream ref is derived from the short name: with a `/` it is a
    /// remote-tracking ref, without one a local branch.
    fn line(name: &str, oid: &str, upstream: &str, track: &str, when: &str) -> Vec<u8> {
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

    fn tracked(name: &str, upstream: &str, track: &str) -> Vec<u8> {
        line(name, OID_A, upstream, track, "1700000000")
    }

    fn tracking(name: &str, remote: bool, ahead: u64, behind: u64) -> Upstream {
        Upstream::Tracking {
            name: name.to_owned(),
            remote,
            ahead,
            behind,
        }
    }

    #[test]
    fn parse_refs_table() {
        let dated = Some(1_700_000_000);
        let mut crlf = tracked("feature", "main", "[ahead 1]");
        crlf.pop();
        crlf.extend_from_slice(b"\r\n");
        let cases = [
            (
                [
                    tracked("feature", "main", "[ahead 1, behind 2]"),
                    tracked("topic", "origin/topic", "[ahead 4]"),
                    tracked("old", "origin/old", "[behind 3]"),
                    tracked("even", "origin/even", ""),
                    tracked("local", "", ""),
                    tracked("missing", "origin/missing", "[gone]"),
                ]
                .concat(),
                Some(vec![
                    ("feature", Some(OID_A), dated, tracking("main", false, 1, 2)),
                    (
                        "topic",
                        Some(OID_A),
                        dated,
                        tracking("origin/topic", true, 4, 0),
                    ),
                    (
                        "old",
                        Some(OID_A),
                        dated,
                        tracking("origin/old", true, 0, 3),
                    ),
                    (
                        "even",
                        Some(OID_A),
                        dated,
                        tracking("origin/even", true, 0, 0),
                    ),
                    ("local", Some(OID_A), dated, Upstream::None),
                    (
                        "missing",
                        Some(OID_A),
                        dated,
                        Upstream::Gone {
                            name: "origin/missing".to_owned(),
                            remote: true,
                        },
                    ),
                ]),
            ),
            (b"".to_vec(), Some(vec![])),
            (b"\n".to_vec(), Some(vec![])),
            (
                crlf,
                Some(vec![(
                    "feature",
                    Some(OID_A),
                    dated,
                    tracking("main", false, 1, 0),
                )]),
            ),
            (
                line("old", OID_A, "", "", "-10"),
                Some(vec![("old", Some(OID_A), Some(-10), Upstream::None)]),
            ),
            // A branch with no commit yet has no oid and no time.
            (
                line("main", "", "", "", ""),
                Some(vec![("main", None, None, Upstream::None)]),
            ),
            (b"no separators\n".to_vec(), None),
            (b"\x1fmain\x1f\n".to_vec(), None),
            (tracked("feature", "main", "[ahead]"), None),
            (tracked("feature", "main", "ahead 1"), None),
            (tracked("feature", "main", "[behind 1, ahead 2]"), None),
            (tracked("feature", "main", "[ahead +1]"), None),
            (line("feature", "not-hex", "main", "", "1"), None),
            // `str::parse` alone would read `+5` as a time.
            (line("feature", OID_A, "", "", "+5"), None),
            // A record without the committer-time field is incomplete.
            (format!("feature\x1f{OID_A}\x1f\x1f\n").into_bytes(), None),
            (b"feature\x1fmain\x1f\n".to_vec(), None),
        ];
        for (stdout, expected) in cases {
            let parsed = parse_refs(&stdout).map(|refs| {
                refs.into_iter()
                    .map(|parsed| {
                        (
                            parsed.name,
                            parsed.oid,
                            parsed.committer_time,
                            parsed.upstream,
                        )
                    })
                    .collect::<Vec<_>>()
            });
            let expected = expected.map(|refs| {
                refs.into_iter()
                    .map(|(name, oid, time, upstream)| {
                        (name.to_owned(), oid.map(str::to_owned), time, upstream)
                    })
                    .collect::<Vec<_>>()
            });
            assert_eq!(parsed, expected, "{stdout:?}");
        }
    }

    /// Git for Windows ends the count with CRLF. Plain counts and refused
    /// ones are the `parse_digits` rows of `empty_and_malformed_hover_records`.
    #[test]
    fn counts_are_unsigned_integers() {
        assert_eq!(parse_count(b"0\r\n"), Some(0));
    }

    fn branch(name: &str, count: u64, current: bool) -> Branch {
        Branch {
            name: name.to_owned(),
            oid: None,
            committer_time: None,
            commit_count: count,
            upstream: Upstream::None,
            current,
        }
    }

    /// An unborn current branch is added beside the others, then sorted
    /// first. The others keep the order `for-each-ref` printed.
    #[test]
    fn finish_puts_the_current_branch_first() {
        let rows = vec![branch("alpha", 3, false), branch("zeta", 1, false)];
        assert_eq!(
            finish(rows, &Head::Unborn("main".to_owned())),
            [
                branch("main", 0, true),
                branch("alpha", 3, false),
                branch("zeta", 1, false)
            ]
        );
        // Real branches have a commit, and a detached HEAD still marks none.
        let tip = |name| Branch {
            oid: Some(OID_A.to_owned()),
            ..branch(name, 1, false)
        };
        let detached = Head::Detached {
            oid: OID_A.to_owned(),
        };
        let listed = finish(vec![tip("alpha"), tip("zeta")], &detached);
        assert_eq!(listed, [tip("alpha"), tip("zeta")]);
    }
}
