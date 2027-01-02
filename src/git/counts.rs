//! How many commits each of many branches has, from one walk of the history.

use std::collections::HashMap;
use std::path::Path;

use super::branches::count_commits;
use super::exec::{Git, GitError};
use super::graph::{GraphTip, MAX_TIPS, oids_to_follow};
use super::log::is_oid;

/// The most tips one walk names: those the graph follows and the current
/// branch's. They fit a Windows command line, as [`MAX_TIPS`] says.
const TIPS_PER_WALK: usize = MAX_TIPS + 1;

/// The distinct oids of `tips` whose history the graph follows, at most
/// [`MAX_TIPS`].
pub fn followed_tips(tips: &[GraphTip]) -> Vec<&str> {
    oids_to_follow(tips).0
}

/// [`count_commits`] of each of `oids`, handed to `counted` as soon as it is
/// known, until `counted` returns `false`.
///
/// One `git rev-list --parents` walks the history of all of them, and the
/// commits each one reaches are counted here. When that walk prints more
/// than the output cap, or fails, each is counted on its own, so one broken
/// history costs only its own count.
pub fn count_each(
    git: &Git,
    root: &Path,
    oids: &[String],
    counted: impl FnMut(&str, Result<u64, GitError>) -> bool,
) {
    let walk = |oids: &[String]| {
        let mut args = vec!["rev-list", "--parents"];
        args.extend(oids.iter().map(String::as_str));
        // `--` keeps a file named like a hash from making git refuse it.
        args.push("--");
        git.require_ok(root, &args).map(|output| output.stdout)
    };
    count_with(oids, walk, |oid| count_commits(git, root, oid), counted);
}

fn count_with(
    oids: &[String],
    walk: impl Fn(&[String]) -> Result<Vec<u8>, GitError>,
    one: impl Fn(&str) -> Result<u64, GitError>,
    mut counted: impl FnMut(&str, Result<u64, GitError>) -> bool,
) {
    for chunk in oids.chunks(TIPS_PER_WALK) {
        // One alone is cheaper counted by git, which then prints a number.
        let together = if chunk.len() > 1 && chunk.iter().all(is_oid) {
            walk(chunk).ok().and_then(|stdout| reached(&stdout, chunk))
        } else {
            None
        };
        let together = together.unwrap_or_else(|| vec![None; chunk.len()]);
        for (oid, count) in chunk.iter().zip(together) {
            let count = count.map_or_else(|| one(oid), Ok);
            if !counted(oid, count) {
                return;
            }
        }
    }
}

/// How many commits each of `tips` reaches in what `git rev-list --parents`
/// printed, `None` for a tip that is not there. `None` altogether when the
/// output is not a whole history.
fn reached(stdout: &[u8], tips: &[String]) -> Option<Vec<Option<u64>>> {
    let mut index: HashMap<&[u8], usize> = HashMap::new();
    let mut lines: Vec<&[u8]> = Vec::new();
    for line in stdout.split(|byte| *byte == b'\n') {
        let line = line.trim_suffix(b"\r");
        if line.is_empty() {
            continue;
        }
        let (oid, parents) = line.split_once(|byte| *byte == b' ').unwrap_or((line, b""));
        if !is_oid(oid) || index.insert(oid, lines.len()).is_some() {
            return None;
        }
        lines.push(parents);
    }

    let mut parents: Vec<Vec<usize>> = Vec::with_capacity(lines.len());
    let mut children = vec![0usize; lines.len()];
    for line in &lines {
        let mut of = Vec::new();
        if !line.is_empty() {
            for parent in line.split(|byte| *byte == b' ') {
                let &parent = index.get(parent)?;
                children[parent] += 1;
                of.push(parent);
            }
        }
        parents.push(of);
    }

    // One bit for each tip, handed from every commit to its parents once all
    // of its children handed theirs. Git's order is not relied on: a commit
    // dated before its parent can come after it.
    let words = tips.len().div_ceil(64);
    let mut reach = vec![0u64; lines.len() * words];
    let mut found = Vec::with_capacity(tips.len());
    for (bit, tip) in tips.iter().enumerate() {
        let at = index.get(tip.as_bytes()).copied();
        if let Some(at) = at {
            reach[at * words + bit / 64] |= 1 << (bit % 64);
        }
        found.push(at.is_some());
    }

    let mut counts = vec![0u64; tips.len()];
    let mut ready: Vec<usize> = (0..lines.len()).filter(|&at| children[at] == 0).collect();
    let mut seen = 0;
    let mut bits = vec![0u64; words];
    while let Some(at) = ready.pop() {
        seen += 1;
        bits.copy_from_slice(&reach[at * words..(at + 1) * words]);
        for (word, &set) in bits.iter().enumerate() {
            let mut set = set;
            while set != 0 {
                counts[word * 64 + set.trailing_zeros() as usize] += 1;
                set &= set - 1;
            }
        }
        for &parent in &parents[at] {
            for (word, &set) in bits.iter().enumerate() {
                reach[parent * words + word] |= set;
            }
            children[parent] -= 1;
            if children[parent] == 0 {
                ready.push(parent);
            }
        }
    }
    (seen == lines.len()).then(|| {
        counts
            .into_iter()
            .zip(found)
            .map(|(count, found)| found.then_some(count))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    fn oids(list: &[&str]) -> Vec<String> {
        list.iter().map(|&oid| oid.to_owned()).collect()
    }

    #[test]
    fn each_tip_counts_the_commits_it_reaches_once() {
        // (case, what `git rev-list --parents` printed, tips, their counts)
        type Case = (
            &'static str,
            &'static str,
            &'static [&'static str],
            &'static [Option<u64>],
        );
        const CASES: &[Case] = &[
            ("a line", "c b\nb a\na\n", &["c", "b"], &[Some(3), Some(2)]),
            (
                "a diamond",
                "d b c\nb a\nc a\na\n",
                &["d", "c", "a"],
                &[Some(4), Some(2), Some(1)],
            ),
            (
                "an octopus",
                "e b c d\nb a\nc a\nd a\na\n",
                &["e", "d"],
                &[Some(5), Some(2)],
            ),
            (
                "unrelated histories",
                "b a\nd c\na\nc\n",
                &["b", "d"],
                &[Some(2), Some(2)],
            ),
            (
                "a parent before its child",
                "a\nb a\nc a b\n",
                &["c", "b"],
                &[Some(3), Some(2)],
            ),
            (
                "a parent named twice",
                "b a a\na\n",
                &["b", "b"],
                &[Some(2), Some(2)],
            ),
            ("CRLF", "b a\r\na\r\n", &["b", "a"], &[Some(2), Some(1)]),
            (
                "a tip that is no commit",
                "a\n",
                &["a", "f"],
                &[Some(1), None],
            ),
        ];
        for case @ (_, stdout, tips, counts) in CASES {
            assert_eq!(
                reached(stdout.as_bytes(), &oids(tips)).as_deref(),
                Some(*counts),
                "{case:?}"
            );
        }
    }

    #[test]
    fn more_tips_than_one_word_holds_are_told_apart() {
        // A line of 200 commits, each one a tip.
        let line: Vec<String> = (0..200).map(|n| format!("{n:x}")).collect();
        let stdout: String = (0..line.len())
            .rev()
            .map(|n| match n.checked_sub(1) {
                Some(parent) => format!("{} {}\n", line[n], line[parent]),
                None => format!("{}\n", line[n]),
            })
            .collect();
        let expected: Vec<Option<u64>> = (1..=200).map(Some).collect();
        assert_eq!(reached(stdout.as_bytes(), &line), Some(expected));
    }

    #[test]
    fn output_that_is_no_whole_history_is_refused() {
        const CASES: [(&str, &str); 5] = [
            ("garbage", "not what git prints\n"),
            ("a parent left out", "b a\n"),
            ("a commit twice", "a\na\n"),
            ("a cycle", "a b\nb a\n"),
            ("an empty parent", "b  a\na\n"),
        ];
        for case @ (_, stdout) in CASES {
            assert_eq!(
                reached(stdout.as_bytes(), &oids(&["a", "b"])),
                None,
                "{case:?}"
            );
        }
    }

    /// What `count_with` answers, how many walks it ran and which tips it
    /// counted alone. Alone, every tip has 7 commits.
    fn run(
        tips: &[&str],
        walked: fn() -> Result<Vec<u8>, GitError>,
        most: usize,
    ) -> (Vec<(String, u64)>, usize, Vec<String>) {
        let walks = RefCell::new(0);
        let alone = RefCell::new(Vec::new());
        let mut answers = Vec::new();
        count_with(
            &oids(tips),
            |_| {
                *walks.borrow_mut() += 1;
                walked()
            },
            |oid| {
                alone.borrow_mut().push(oid.to_owned());
                Ok(7)
            },
            |oid, count| {
                answers.push((oid.to_owned(), count.expect("a count")));
                answers.len() < most
            },
        );
        (answers, walks.into_inner(), alone.into_inner())
    }

    #[test]
    fn tips_are_counted_alone_only_when_one_walk_cannot() {
        type Walk = fn() -> Result<Vec<u8>, GitError>;
        const WALKED: Walk = || Ok(b"b a\na\n".to_vec());
        // (case, tips, the walk, walks run, tips counted alone, counts)
        type Case = (
            &'static str,
            &'static [&'static str],
            Walk,
            usize,
            &'static [&'static str],
            &'static [u64],
        );
        const CASES: &[Case] = &[
            ("together", &["b", "a"], WALKED, 1, &[], &[2, 1]),
            ("one tip", &["b"], WALKED, 0, &["b"], &[7]),
            ("no tip", &[], WALKED, 0, &[], &[]),
            (
                "past the output cap",
                &["b", "a"],
                || {
                    Err(GitError::OutputLimit {
                        command: "git rev-list".to_owned(),
                    })
                },
                1,
                &["b", "a"],
                &[7, 7],
            ),
            (
                "unrecognized output",
                &["b", "a"],
                || Ok(b"1\n2 3 4\n".to_vec()),
                1,
                &["b", "a"],
                &[7, 7],
            ),
            ("a tip left out", &["b", "c"], WALKED, 1, &["c"], &[2, 7]),
        ];
        for &(case, tips, walked, walks, alone, counts) in CASES {
            let expected: Vec<(String, u64)> =
                oids(tips).into_iter().zip(counts.iter().copied()).collect();
            assert_eq!(
                run(tips, walked, usize::MAX),
                (expected, walks, oids(alone)),
                "{case:?}"
            );
        }
    }

    #[test]
    fn counting_stops_when_nobody_listens() {
        let (answers, _, alone) = run(&["a", "b", "c"], || Ok(Vec::new()), 2);
        assert_eq!(answers.len(), 2);
        assert_eq!(alone, ["a", "b"]);
    }
}
