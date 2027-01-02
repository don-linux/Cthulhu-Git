//! Branches whose names differ only in case. `packed-refs` can hold both,
//! but where the disk ignores case they share one file once either moves,
//! and git then reads and deletes one for the other.

use std::path::Path;

use super::exec::{Git, GitError, rejected};
use super::remotes::config_read;

/// Another of `names` that a disk ignoring case takes for `name`: the same
/// name in another case, or a file where the other needs a folder.
fn case_twin<'a>(name: &str, names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let folded = name.to_lowercase();
    names.into_iter().find(|other| {
        if *other == name {
            return false;
        }
        let other = other.to_lowercase();
        let inside = |outer: &str, inner: &str| {
            inner
                .strip_prefix(outer)
                .is_some_and(|rest| rest.starts_with('/'))
        };
        other == folded || inside(&folded, &other) || inside(&other, &folded)
    })
}

/// Refuses to delete `name` while it has a twin that git would confuse it
/// with. `worktrees` is what `git worktree list --porcelain` printed: a
/// branch checked out with no commits yet has no ref.
pub(super) fn refuse_twin(
    git: &Git,
    root: &Path,
    name: &str,
    worktrees: &str,
) -> Result<(), GitError> {
    let args = ["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"];
    let listed = git.require_ok(root, &args)?;
    let listed = String::from_utf8_lossy(&listed.stdout);
    let open = worktrees
        .lines()
        .filter_map(|line| line.strip_prefix("branch refs/heads/"));
    let Some(twin) = case_twin(name, listed.lines().chain(open)) else {
        return Ok(());
    };
    if !ignores_case(git, root)? {
        return Ok(());
    }
    Err(rejected(
        "git branch",
        format!(
            "{name} and {twin} differ only in upper and lower case, and on this disk git can \
             delete one for the other. Rename one of them in a terminal first"
        ),
    ))
}

/// What to tell who switched to `name`, one of `names`, when it has a twin
/// that git would confuse it with. The switch is done, so a failure to find
/// out says nothing.
pub fn twin_warning<'a>(
    git: &Git,
    root: &Path,
    name: &str,
    names: impl IntoIterator<Item = &'a str>,
) -> Option<String> {
    let twin = case_twin(name, names)?;
    ignores_case(git, root).unwrap_or(false).then(|| {
        format!(
            "{name} and {twin} differ only in upper and lower case. On this disk git can mix \
             up their commits: rename one of them in a terminal before you commit here."
        )
    })
}

/// What git found when it made the repository, or what the disk says now:
/// a repository copied from another disk keeps the old answer.
fn ignores_case(git: &Git, root: &Path) -> Result<bool, GitError> {
    let entry = root.join(".git");
    if entry.symlink_metadata().is_ok() && root.join(".GIT").symlink_metadata().is_ok() {
        return Ok(true);
    }
    let args = ["config", "--bool", "--get", "core.ignorecase"];
    Ok(config_read(git, root, &args)?.starts_with(b"true"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_twin_differs_only_in_case() {
        const NAMES: [&str; 5] = ["main", "Feature", "topic/one", "Ärger", "topics"];
        const CASES: [(&str, Option<&str>); 8] = [
            ("feature", Some("Feature")),
            ("MAIN", Some("main")),
            ("ärger", Some("Ärger")),
            ("Topic", Some("topic/one")),
            ("main/sub", Some("main")),
            ("main", None),
            ("topic/two", None),
            ("Topic/two", None),
        ];
        for case @ (name, twin) in CASES {
            assert_eq!(case_twin(name, NAMES), twin, "{case:?}");
        }
    }
}
