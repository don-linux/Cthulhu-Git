//! A short read of HEAD for the home screen.
//!
//! [`super::repo::inspect_root`] supplies the branch. One `git log -1` supplies the
//! subject and date. `git rev-list --left-right --count` supplies ahead/behind
//! when the branch tracks an upstream. None of these run `git status`, which
//! would refresh the index and could run clean or process filters.

use std::path::Path;

use super::exec::{Git, GitError};
use super::log;
use super::repo::Head;

/// Branch, latest commit line, and upstream divergence for one repository.
///
/// `latest` is absent on an unborn branch. `upstream` is absent when HEAD is
/// detached, unborn, has no upstream, or the count cannot be read. A missing
/// upstream is not an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoGlance {
    pub head: Head,
    pub latest: Option<CommitGlance>,
    pub upstream: Option<Divergence>,
}

/// Subject and local time of the newest commit on HEAD.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitGlance {
    pub subject: String,
    /// `YYYY-MM-DD HH:MM` in the local timezone, the same stamp as the detail
    /// view. Empty when git cannot read the date in the commit.
    pub when: String,
}

/// Commits on HEAD that the upstream does not have, and the reverse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Divergence {
    pub ahead: u64,
    pub behind: u64,
}

/// Reads [`RepoGlance`] for the repository whose root is `root`, a recent one.
pub fn glance(git: &Git, root: &Path) -> Result<RepoGlance, GitError> {
    let info = super::repo::inspect_root(git, root)?;
    let latest = log::head_commit(
        git,
        &info.root,
        &info.head,
        GLANCE_FORMAT,
        &SMALLER_GLANCE_FORMATS,
        parse_glance,
    )?;
    let upstream = match info.head {
        Head::Branch(_) => upstream_divergence(git, &info.root)?,
        Head::Unborn(_) | Head::Detached { .. } => None,
    };
    Ok(RepoGlance {
        head: info.head,
        latest,
        upstream,
    })
}

fn upstream_divergence(git: &Git, root: &Path) -> Result<Option<Divergence>, GitError> {
    // `--` keeps a file of the same name in the work tree from making git
    // refuse the range.
    let args = [
        "rev-list",
        "--left-right",
        "--count",
        "HEAD...@{upstream}",
        "--",
    ];
    let output = git.run(root, &args)?;
    // No upstream, the upstream ref is gone, or rev-list failed: Home shows no
    // divergence. The branch and commit still stand.
    if !output.status.success() {
        return Ok(None);
    }
    parse_divergence(&output.stdout).map(Some).ok_or_else(|| {
        super::exec::rejected(
            &format!("git {}", args.join(" ")),
            "unrecognized rev-list output",
        )
    })
}

/// Date first, so a unit separator inside the subject stays in the subject.
const GLANCE_FORMAT: &str = "--format=%ad%x1f%s";

/// [`GLANCE_FORMAT`] for a subject too long to print whole (see
/// [`log::read_within_cap`]).
const SMALLER_GLANCE_FORMATS: [(&str, log::Printed); 2] = [
    (
        "--format=%ad%x1f%<(16384,trunc)%s",
        log::Printed::Cut(log::MAX_COLUMNS),
    ),
    ("--format=%ad%x1f", log::Printed::Nothing),
];

fn parse_glance(stdout: &[u8], printed: log::Printed) -> Option<CommitGlance> {
    let parts = log::split_fields(log::trim_record_end(stdout), 2)?;
    let when = parts[0];
    let subject = parts[1];
    if !when.is_empty() && !is_local_stamp(when) {
        return None;
    }
    Some(CommitGlance {
        when: String::from_utf8_lossy(when).into_owned(),
        subject: printed.message(subject),
    })
}

/// `YYYY-MM-DD HH:MM`, the shape `--date=format-local:%Y-%m-%d %H:%M` prints.
/// The year has four digits or more: git prints a date past 9999 with a longer year.
fn is_local_stamp(stamp: &[u8]) -> bool {
    const TAIL: &[u8] = b"-00-00 00:00";
    let Some(year_len) = stamp.len().checked_sub(TAIL.len()) else {
        return false;
    };
    let (year, tail) = stamp.split_at(year_len);
    year.len() >= 4
        && year.iter().all(u8::is_ascii_digit)
        && tail.iter().zip(TAIL).all(|(byte, shape)| match shape {
            b'0' => byte.is_ascii_digit(),
            _ => byte == shape,
        })
}

/// `ahead\tbehind`. [`log::count`] takes digits only, so an empty count, a
/// line break or a third field leaves the output unrecognized.
fn parse_divergence(stdout: &[u8]) -> Option<Divergence> {
    let text = std::str::from_utf8(log::trim_record_end(stdout)).ok()?;
    let (ahead, behind) = text.split_once('\t')?;
    Some(Divergence {
        ahead: log::count(ahead)?,
        behind: log::count(behind)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_commit_glance(stdout: &[u8]) -> Option<CommitGlance> {
        parse_glance(stdout, log::Printed::Whole)
    }

    /// (`git log -1` output, the date and subject Home's card shows, or `None`).
    #[test]
    fn commit_glance_reads_the_date_and_the_whole_subject() {
        type Shown = Option<(&'static str, &'static str)>;
        let cases: [(&[u8], Shown); 8] = [
            (
                b"2026-11-10 01:23\x1fAwaken\x1fthe sleeper\n",
                Some(("2026-11-10 01:23", "Awaken\u{1f}the sleeper")),
            ),
            (b"2026-11-10 01:23\x1f\n", Some(("2026-11-10 01:23", ""))),
            (
                b"3170843-11-07 03:46\x1fFar\n",
                Some(("3170843-11-07 03:46", "Far")),
            ),
            (b"2026-11-10 01:23\n", None),
            (b"\x1fAwaken\n", Some(("", "Awaken"))),
            (b"yesterday\x1fAwaken\n", None),
            (b"999-12-31 18:00\x1fA\n", None),
            (b"", None),
        ];
        for (stdout, expected) in cases {
            let expected = expected.map(|(when, subject)| CommitGlance {
                when: when.to_owned(),
                subject: subject.to_owned(),
            });
            assert_eq!(
                parse_commit_glance(stdout),
                expected,
                "{:?}",
                String::from_utf8_lossy(stdout)
            );
        }
    }

    #[test]
    fn divergence_parses_ahead_and_behind() {
        assert_eq!(
            parse_divergence(b"2\t1\n"),
            Some(Divergence {
                ahead: 2,
                behind: 1
            })
        );
        assert_eq!(
            parse_divergence(b"0\t0"),
            Some(Divergence {
                ahead: 0,
                behind: 0
            })
        );
    }

    #[test]
    fn divergence_rejects_malformed_counts() {
        assert_eq!(parse_divergence(b""), None);
        assert_eq!(parse_divergence(b"2\n"), None);
        assert_eq!(parse_divergence(b"2\t1\t0\n"), None);
        assert_eq!(parse_divergence(b"2\t-1\n"), None);
        assert_eq!(parse_divergence(b"+2\t1\n"), None);
        assert_eq!(parse_divergence(b"2\t+1\n"), None);
        assert_eq!(parse_divergence(b"ahead\t1\n"), None);
        assert_eq!(parse_divergence(b"1\t2\nextra\n"), None);
    }
}
