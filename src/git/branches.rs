//! Local branches (`refs/heads`) and how each one stands against its upstream.
//!
//! `for-each-ref` does not expand `%xNN` the way `git log --format` does, so
//! the field separator is a literal unit separator in the format string.
//! Branch names cannot contain ASCII control characters, and `%(upstream:track)`
//! is a fixed phrase, so that byte cannot appear in a field.

use std::path::Path;

use super::exec::{Git, GitError};
use super::repo::Head;

const FIELD_SEPARATOR: u8 = 0x1f;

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

struct ParsedRef {
    name: String,
    oid: Option<String>,
    committer_time: Option<i64>,
    upstream: Upstream,
}

/// Lists local branches. `HEAD` on a branch that has no commits yet is included
/// with a count of zero, because that ref does not exist until the first commit.
///
/// Commit counts are one `git rev-list --count` per branch, on the caller's
/// thread. Opening a repository already runs git off the UI thread.
pub fn branches(git: &Git, root: &Path, head: &Head) -> Result<Vec<Branch>, GitError> {
    let separator = FIELD_SEPARATOR as char;
    // `lstrip=2`, not `short`: `short` prints `heads/v1` when a tag has the
    // same name, and `heads/HEAD` for a branch called HEAD. Counting commits
    // on that string asks git for a ref that does not exist, and the whole
    // repository fails to open. `lstrip=2` is the name under `refs/heads/`.
    let format = format!(
        "--format=%(refname:lstrip=2){separator}%(objectname){separator}%(upstream:short){separator}%(upstream){separator}%(upstream:track){separator}%(committerdate:unix)"
    );
    let args = ["for-each-ref", format.as_str(), "refs/heads"];
    let output = git.require_ok(root, &args)?;
    let refs = parse_refs(&output.stdout).ok_or_else(|| {
        super::exec::rejected(
            &format!("git {}", args.join(" ")),
            "unrecognized for-each-ref output",
        )
    })?;

    let mut rows = Vec::with_capacity(refs.len());
    for parsed in refs {
        // Count by oid. A branch whose name is not UTF-8 still opens; the
        // ref path would not survive the command line.
        let commit_count = match parsed.oid.as_deref() {
            Some(oid) => commit_count(git, root, oid)?,
            None => 0,
        };
        rows.push(Branch {
            name: parsed.name,
            oid: parsed.oid,
            committer_time: parsed.committer_time,
            commit_count,
            upstream: parsed.upstream,
            current: false,
        });
    }
    Ok(finish(rows, head))
}

fn commit_count(git: &Git, root: &Path, oid: &str) -> Result<u64, GitError> {
    // The revision is a commit hash, so it cannot be read as an option.
    let args = ["rev-list", "--count", oid];
    let output = git.require_ok(root, &args)?;
    parse_count(&output.stdout).ok_or_else(|| {
        super::exec::rejected(
            &format!("git {}", args.join(" ")),
            "unrecognized rev-list output",
        )
    })
}

fn parse_count(stdout: &[u8]) -> Option<u64> {
    let mut bytes = stdout.to_vec();
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    if bytes.last() == Some(&b'\r') {
        bytes.pop();
    }
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(&bytes).ok()?.parse().ok()
}

/// `name SEP oid SEP upstream SEP upstream-ref SEP track SEP committer-time`,
/// one branch per line.
/// The committer time is Unix seconds, empty when the ref has no commit.
fn parse_refs(stdout: &[u8]) -> Option<Vec<ParsedRef>> {
    let mut refs = Vec::new();
    for mut line in stdout.split(|byte| *byte == b'\n') {
        if line.last() == Some(&b'\r') {
            line = &line[..line.len() - 1];
        }
        if line.is_empty() {
            continue;
        }
        refs.push(parse_ref_line(line)?);
    }
    Some(refs)
}

fn parse_ref_line(line: &[u8]) -> Option<ParsedRef> {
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
    } else if oid.iter().all(u8::is_ascii_hexdigit) {
        Some(String::from_utf8_lossy(oid).into_owned())
    } else {
        return None;
    };
    let name = String::from_utf8_lossy(name).into_owned();
    let upstream = String::from_utf8_lossy(upstream).into_owned();
    let track = String::from_utf8_lossy(track).into_owned();
    Some(ParsedRef {
        name,
        oid,
        committer_time: parse_committer_time(committer_time)?,
        upstream: classify_upstream(&upstream, remote, &track)?,
    })
}

/// Empty when the branch has no commit. Anything that is not an integer rejects
/// the whole record.
#[expect(
    clippy::option_option,
    reason = "no timestamp, a timestamp, and a record that must be rejected are three answers"
)]
fn parse_committer_time(bytes: &[u8]) -> Option<Option<i64>> {
    if bytes.is_empty() {
        return Some(None);
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let digits = text.strip_prefix('-').unwrap_or(text);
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

/// Digits only. `str::parse` accepts `+5`, which is not a count git prints.
fn count(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn finish(mut branches: Vec<Branch>, head: &Head) -> Vec<Branch> {
    for branch in &mut branches {
        branch.current = false;
    }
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

    fn parsed(stdout: &[u8]) -> Vec<ParsedRef> {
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
    fn windows_carriage_return_is_stripped() {
        let mut stdout = line("feature", "main", "[ahead 1]");
        stdout.pop();
        stdout.extend_from_slice(b"\r\n");
        let refs = parsed(&stdout);
        assert_eq!(refs[0].name, "feature");
        assert_eq!(
            refs[0].upstream,
            Upstream::Tracking {
                name: "main".to_owned(),
                remote: false,
                ahead: 1,
                behind: 0
            }
        );
    }

    #[test]
    fn malformed_lines_are_rejected() {
        assert!(parse_refs(b"no separators\n").is_none());
        assert!(parse_refs(b"\x1fmain\x1f\n").is_none());
        assert!(parse_refs(&line("feature", "main", "[ahead]")).is_none());
        assert!(parse_refs(&line("feature", "main", "ahead 1")).is_none());
        assert!(parse_refs(&line("feature", "main", "[behind 1, ahead 2]")).is_none());
        assert!(parse_refs(&line_with_oid("feature", "not-hex", "main", "", "1")).is_none());
        assert!(parse_refs(&line_with_oid("feature", OID, "", "", "yesterday")).is_none());
        // A record from before the committer time was added is no longer complete.
        assert!(
            parse_refs(b"feature\x1f4b825dc642cb6eb9a060e54bf8d69288fbee4904\x1f\x1f\n").is_none()
        );
        assert!(parse_refs(b"feature\x1fmain\x1f\n").is_none());
    }

    #[test]
    fn committer_time_is_unix_seconds_or_absent() {
        let dated = parsed(&line_with_oid("feature", OID, "", "", "1700000000"));
        assert_eq!(dated[0].committer_time, Some(1_700_000_000));
        let ancient = parsed(&line_with_oid("old", OID, "", "", "-10"));
        assert_eq!(ancient[0].committer_time, Some(-10));
        let unborn = parsed(&line_with_oid("main", "", "", "", ""));
        assert_eq!(unborn[0].oid, None);
        assert_eq!(unborn[0].committer_time, None);
    }

    #[test]
    fn empty_oid_is_a_branch_with_no_commit() {
        let refs = parsed(&line_with_oid("main", "", "", "", ""));
        assert_eq!(refs[0].oid, None);
        assert_eq!(refs[0].committer_time, None);
    }

    #[test]
    fn counts_are_unsigned_integers() {
        assert_eq!(parse_count(b"12\n"), Some(12));
        assert_eq!(parse_count(b"0\r\n"), Some(0));
        assert_eq!(parse_count(b"\n"), None);
        assert_eq!(parse_count(b"12 commits\n"), None);
    }

    fn sample(name: &str, count: u64) -> Branch {
        Branch {
            name: name.to_owned(),
            oid: None,
            committer_time: None,
            commit_count: count,
            upstream: Upstream::None,
            current: false,
        }
    }

    #[test]
    fn current_branch_is_first_and_unborn_is_inserted() {
        let rows = vec![sample("feature", 2), sample("main", 1)];
        let finished = finish(rows, &Head::Branch("feature".to_owned()));
        assert_eq!(finished[0].name, "feature");
        assert!(finished[0].current);
        assert_eq!(finished[1].name, "main");
        assert!(!finished[1].current);

        let unborn = finish(Vec::new(), &Head::Unborn("main".to_owned()));
        assert_eq!(
            unborn,
            vec![Branch {
                name: "main".to_owned(),
                oid: None,
                committer_time: None,
                commit_count: 0,
                upstream: Upstream::None,
                current: true,
            }]
        );
    }

    #[test]
    fn detached_head_marks_no_branch_current() {
        let finished = finish(
            vec![sample("zeta", 1), sample("alpha", 3)],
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

    #[test]
    fn a_leading_plus_is_not_a_count() {
        assert_eq!(parse_ahead_behind("[ahead +1]"), None);
        assert_eq!(parse_ahead_behind("[ahead +1, behind 2]"), None);
        assert_eq!(parse_ahead_behind("[behind +3]"), None);
        assert_eq!(parse_ahead_behind("[ahead 4, behind +1]"), None);
        assert_eq!(parse_ahead_behind("[ahead 4, behind 1]"), Some((4, 1)));
        assert!(
            parse_ref_line(b"main\x1fabc\x1f\x1f\x1f\x1f+5").is_none(),
            "a committer time of +5 is not a timestamp"
        );
    }
}
