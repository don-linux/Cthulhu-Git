//! What is not committed yet: listing it, showing it, staging it, going back
//! to what was staged, and committing it, against real temporary repositories
//! and the system git.

#[path = "common/mod.rs"]
mod common;

use std::fs;

use cthulhu_git::git::{
    Change, ChangeKind, FileView, GitError, Snapshot, StageState, Touched, WorkSide, commit, stage,
    stage_all, unstage, unstage_all, work_diff, work_status,
};

type Repo = common::TempRepo;

impl Repo {
    /// An identity and hooks of its own: the client's git reads the
    /// `~/.gitconfig` of whoever runs the tests.
    fn init() -> Self {
        let repo = Self::in_scratch("cthulhu-commit-", "demo").on_main(&["init"]);
        let hooks = repo.root.join(".git/hooks");
        let hooks = hooks.to_str().expect("UTF-8 temp path");
        for (key, value) in [
            ("user.name", "cthulhu"),
            ("user.email", "cthulhu@example.invalid"),
            ("core.hooksPath", hooks),
        ] {
            repo.git(&["config", "--local", key, value]);
        }
        repo
    }

    /// `files` committed, and nothing else in the work tree.
    fn with_files(files: &[(&str, &str)]) -> Self {
        let repo = Self::init();
        for (path, contents) in files {
            repo.write(path, contents);
        }
        repo.git(&["add", "--all"]);
        repo.git(&["commit", "-m", "first"]);
        repo
    }

    fn write(&self, relative: &str, contents: &str) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("parent dir");
        fs::write(path, contents).expect("write");
    }

    fn remove(&self, relative: &str) {
        fs::remove_file(self.root.join(relative)).expect("remove");
    }

    fn git(&self, args: &[&str]) -> String {
        let mut command = common::git_command(&self.git.path, self.tmp.path(), &self.root);
        common::trimmed_stdout(common::git_output(command.args(args), args))
    }

    fn status(&self) -> Vec<Change> {
        work_status(&self.git, &self.root).expect("status")
    }

    fn change(&self, path: &str) -> Change {
        let changes = self.status();
        let found = changes.iter().find(|change| change.path == path);
        found
            .unwrap_or_else(|| panic!("{path:?} is not in {changes:?}"))
            .clone()
    }

    fn diff(&self, path: &str, side: WorkSide) -> FileView {
        work_diff(&self.git, &self.root, &self.change(path), side).expect("diff")
    }

    /// Everything the index holds, and how it differs from the two trees
    /// around it.
    fn index(&self) -> (String, String) {
        (
            self.git(&["ls-files", "--stage", "-v"]),
            self.git(&["status", "--porcelain", "--untracked-files=all"]),
        )
    }

    /// A repository with one commit in the folder `name`.
    fn repository_inside(&self, name: &str) {
        let inner = self.root.join(name);
        fs::create_dir(&inner).expect("folder");
        common::init_main(&self.git.path, self.tmp.path(), &inner, &["init"]);
        let mut command = common::git_command(&self.git.path, self.tmp.path(), &inner);
        let args = ["commit", "--allow-empty", "-m", "inner"];
        common::git_output(command.args(args), &args);
    }

    /// Two branches that changed `clash.txt`, half merged: `clash.txt` is in
    /// conflict and `theirs.txt` is staged.
    fn in_a_merge() -> Self {
        let repo = Self::with_files(&[("clash.txt", "base\n"), ("other.txt", "base\n")]);
        repo.git(&["checkout", "-q", "-b", "topic"]);
        repo.write("clash.txt", "theirs\n");
        repo.write("theirs.txt", "theirs\n");
        repo.git(&["add", "--all"]);
        repo.git(&["commit", "-m", "topic"]);
        repo.git(&["checkout", "-q", "main"]);
        repo.write("clash.txt", "ours\n");
        repo.git(&["commit", "-am", "ours"]);
        let mut merge = common::git_command(&repo.git.path, repo.tmp.path(), &repo.root);
        let merged = merge.args(["merge", "topic"]).output().expect("git merge");
        assert!(
            !merged.status.success(),
            "control: the merge has no conflict"
        );
        repo
    }
}

fn texts(old: &str, new: &str) -> FileView {
    FileView::Texts {
        old: old.to_owned(),
        new: new.to_owned(),
    }
}

#[track_caller]
fn notice(view: FileView) -> &'static str {
    match view {
        FileView::Notice(notice) => notice,
        other => panic!("not a notice: {other:?}"),
    }
}

/// Names git, a pathspec or a shell reads as something else.
fn odd_names() -> Vec<&'static str> {
    let mut names = vec![
        "-dash",
        "two words",
        "[a]",
        "a$b",
        "año.txt",
        "folder/deep/x",
    ];
    if cfg!(unix) {
        names.extend([
            ":colon",
            ":(glob)*",
            "*",
            "a\nb",
            "\"quoted\"",
            "back\\slash",
        ]);
    }
    names
}

#[test]
fn every_kind_of_change_is_listed_once() {
    use {ChangeKind as Kind, StageState as State};
    let repo = Repo::with_files(&[
        ("edited", "1\n"),
        ("deleted", "1\n"),
        ("staged", "1\n"),
        ("partial", "1\n"),
        ("removed", "1\n"),
        ("moved", "one\ntwo\nthree\n"),
        ("untracked-again", "1\n"),
        ("same", "1\n"),
        (".gitignore", "ignored\n"),
    ]);
    // Git before 2.18 pairs renames in `status` whatever it is told.
    repo.git(&["config", "status.renames", "copies"]);
    repo.write("edited", "2\n");
    repo.remove("deleted");
    repo.write("staged", "2\n");
    repo.write("partial", "2\n");
    repo.git(&["add", "staged", "partial"]);
    repo.write("partial", "3\n");
    repo.git(&["rm", "-q", "removed"]);
    repo.git(&["mv", "moved", "moved-here"]);
    repo.git(&["rm", "-q", "--cached", "untracked-again"]);
    repo.write("new/file", "1\n");
    repo.write("ignored", "1\n");

    let listed: Vec<_> = repo
        .status()
        .iter()
        .map(|change| (change.path.clone(), change.state(), change.kind()))
        .collect();
    let expected = [
        ("deleted", State::Unstaged, Kind::Deleted),
        ("edited", State::Unstaged, Kind::Modified),
        ("moved", State::Staged, Kind::Deleted),
        ("moved-here", State::Staged, Kind::New),
        ("new/file", State::Unstaged, Kind::New),
        ("partial", State::Partial, Kind::Modified),
        ("removed", State::Staged, Kind::Deleted),
        ("staged", State::Staged, Kind::Modified),
        ("untracked-again", State::Partial, Kind::Modified),
    ]
    .map(|(path, state, kind)| (path.to_owned(), state, kind));
    assert_eq!(listed, expected);
}

/// Checking a box takes that file and no other, whatever its name looks like,
/// and clearing it gives back the index there was.
#[test]
fn a_box_stages_one_path_and_clears_it() {
    let names = odd_names();
    for existing in [false, true] {
        let repo = Repo::with_files(&[("kept", "1\n")]);
        for name in &names {
            repo.write(name, "before\n");
        }
        if existing {
            repo.git(&["add", "--all"]);
            repo.git(&["commit", "-m", "names"]);
            for name in &names {
                repo.write(name, "after\n");
            }
        }
        let untouched = repo.index();
        for name in &names {
            let case = (name, existing);
            stage(&repo.git, &repo.root, &repo.change(name)).expect("stage");
            let staged: Vec<_> = repo
                .status()
                .into_iter()
                .filter(|change| change.state() != StageState::Unstaged)
                .map(|change| change.path)
                .collect();
            assert_eq!(staged, [*name], "{case:?}");
            let old = if existing { "before\n" } else { "" };
            let new = if existing { "after\n" } else { "before\n" };
            assert_eq!(
                repo.diff(name, WorkSide::Staged),
                texts(old, new),
                "{case:?}"
            );
            unstage(&repo.git, &repo.root, &repo.change(name)).expect("unstage");
            assert_eq!(repo.index(), untouched, "{case:?}");
            assert_eq!(
                repo.diff(name, WorkSide::Unstaged),
                texts(old, new),
                "{case:?}"
            );
        }
    }
}

/// A deleted file and a folder of its name are two rows. `git add` of the
/// first would take the second along.
#[test]
fn staging_a_deleted_file_leaves_the_folder_in_its_place() {
    let repo = Repo::with_files(&[("a", "1\n")]);
    repo.remove("a");
    repo.write("a/b", "2\n");
    stage(&repo.git, &repo.root, &repo.change("a")).expect("stage");
    let states: Vec<_> = repo
        .status()
        .iter()
        .map(|change| (change.path.clone(), change.state()))
        .collect();
    assert_eq!(
        states,
        [
            ("a".to_owned(), StageState::Staged),
            ("a/b".to_owned(), StageState::Unstaged),
        ]
    );
    assert_eq!(repo.diff("a", WorkSide::Staged), texts("1\n", ""));
    assert_eq!(repo.diff("a/b", WorkSide::Unstaged), texts("", "2\n"));
}

#[test]
fn each_half_of_a_change_is_shown_on_its_own() {
    let repo = Repo::with_files(&[
        ("partial", "1\n"),
        ("crlf", "a\r\nb\r\n"),
        ("no-newline", "a\nb"),
        ("deleted", "gone\n"),
        ("binary", "a"),
        ("same", "1\n"),
    ]);
    repo.write("partial", "2\n");
    repo.git(&["add", "partial"]);
    repo.write("partial", "3\n");
    repo.write("crlf", "a\r\nc\r\n");
    repo.write("no-newline", "a\nb\n");
    repo.remove("deleted");
    repo.write("binary", "a\0b");
    repo.write("empty", "");
    for (path, side, view) in [
        ("partial", WorkSide::Staged, texts("1\n", "2\n")),
        ("partial", WorkSide::Unstaged, texts("2\n", "3\n")),
        (
            "crlf",
            WorkSide::Unstaged,
            texts("a\r\nb\r\n", "a\r\nc\r\n"),
        ),
        ("no-newline", WorkSide::Unstaged, texts("a\nb", "a\nb\n")),
        ("deleted", WorkSide::Unstaged, texts("gone\n", "")),
    ] {
        assert_eq!(repo.diff(path, side), view, "{path:?} {side:?}");
    }
    for (path, says) in [("binary", "Binary file."), ("empty", "No line changes.")] {
        assert_eq!(
            notice(repo.diff(path, WorkSide::Unstaged)),
            says,
            "{path:?}"
        );
    }
}

/// A repository inside this one is recorded as a commit. Its files belong to
/// it, and `git diff` cannot open it as a file.
#[test]
fn a_repository_inside_is_staged_as_one_commit() {
    let repo = Repo::with_files(&[("kept", "1\n")]);
    repo.repository_inside("inner");
    let untouched = repo.index();
    let change = repo.change("inner/");
    assert_eq!(
        notice(work_diff(&repo.git, &repo.root, &change, WorkSide::Unstaged).expect("diff")),
        "Another Git repository. Only its current commit is recorded."
    );
    stage(&repo.git, &repo.root, &change).expect("stage");
    assert_eq!(
        notice(repo.diff("inner", WorkSide::Staged)),
        "Submodule update."
    );
    unstage(&repo.git, &repo.root, &repo.change("inner")).expect("unstage");
    assert_eq!(repo.index(), untouched);
}

/// A link is its target, not the file it leads to: that one may be outside
/// the repository.
#[cfg(unix)]
#[test]
fn a_link_shows_its_target_and_not_the_file_behind_it() {
    use std::os::unix::fs::symlink;

    let repo = Repo::with_files(&[("kept", "1\n")]);
    fs::write(repo.tmp.path().join("secret"), "outside\n").expect("write");
    fs::create_dir(repo.tmp.path().join("folder")).expect("folder");
    for (link, target) in [
        ("to-file", "../secret"),
        ("to-folder", "../folder"),
        ("to-nothing", "../missing"),
    ] {
        symlink(target, repo.root.join(link)).expect("link");
        for (side, staged) in [(WorkSide::Unstaged, false), (WorkSide::Staged, true)] {
            if staged {
                stage(&repo.git, &repo.root, &repo.change(link)).expect("stage");
            }
            assert_eq!(
                repo.diff(link, side),
                texts("", target),
                "{link:?} {side:?}"
            );
        }
    }
}

#[test]
fn a_conflict_is_shown_against_this_branch_and_blocks_staging() {
    let repo = Repo::in_a_merge();
    let clash = repo.change("clash.txt");
    assert_eq!(clash.state(), StageState::Conflict);
    let FileView::Texts { old, new } = repo.diff("clash.txt", WorkSide::Unstaged) else {
        panic!("the conflict has no text");
    };
    assert_eq!(old, "ours\n");
    assert!(
        new.starts_with("<<<<<<< ") && new.contains("theirs\n"),
        "{new:?}"
    );
    // No tree can hold it, so there would be no way back.
    Snapshot::take(&repo.git, &repo.root).expect_err("a snapshot during a conflict");

    repo.git(&["rm", "-q", "--cached", "clash.txt"]);
    let base = repo.git(&["rev-parse", "main~1:clash.txt"]);
    let theirs = repo.git(&["rev-parse", "topic:clash.txt"]);
    let mut command = common::git_command(&repo.git.path, repo.tmp.path(), &repo.root);
    let index = repo.tmp.path().join("entries");
    fs::write(
        &index,
        format!("100644 {base} 1\tclash.txt\n100644 {theirs} 3\tclash.txt\n"),
    )
    .expect("write");
    command.stdin(fs::File::open(&index).expect("open"));
    let args = ["update-index", "--index-info"];
    common::git_output(command.args(args), &args);
    assert_eq!(
        notice(repo.diff("clash.txt", WorkSide::Unstaged)),
        "Changed on one side of the merge and deleted on the other."
    );
}

/// What the modal does: a snapshot, a few boxes, and out without a commit.
fn touch_and_leave(repo: &Repo, all: Option<bool>, paths: &[&str]) {
    let (git, root) = (&repo.git, &repo.root);
    let snapshot = Snapshot::take(git, root).expect("snapshot");
    let mut touched = Touched::default();
    for path in paths {
        let changes = repo.status();
        let change = repo.change(path);
        touched.add(&change, &changes);
        match change.state() {
            StageState::Staged => unstage(git, root, &change),
            _ => stage(git, root, &change),
        }
        .unwrap_or_else(|error| panic!("{path:?}: {error}"));
    }
    if let Some(stage) = all {
        touched.add_all(&repo.status());
        if stage {
            stage_all(git, root).expect("stage all");
        } else {
            unstage_all(git, root).expect("unstage all");
        }
    }
    snapshot.restore(git, root, &touched).expect("restore");
}

/// Leaving without a commit gives back the index there was, down to a file
/// staged in part and a merge under way.
#[test]
fn leaving_puts_back_what_was_staged() {
    // (case, repository, the box over the list, boxes clicked first)
    type Case<'a> = (&'a str, &'a dyn Fn() -> Repo, Option<bool>, &'a [&'a str]);
    let mixed = || {
        let repo = Repo::with_files(&[
            ("edited", "1\n"),
            ("staged", "1\n"),
            ("partial", "1\n"),
            ("deleted", "1\n"),
            ("removed", "1\n"),
            ("swapped", "1\n"),
        ]);
        for path in ["edited", "staged", "partial"] {
            repo.write(path, "2\n");
        }
        repo.git(&["add", "staged", "partial"]);
        repo.write("partial", "3\n");
        repo.remove("deleted");
        repo.git(&["rm", "-q", "removed"]);
        repo.write("new", "1\n");
        // Unlike `deleted`: git 2.15 takes two alike for a rename, and does
        // not name this one.
        repo.write("announced", "nothing like the others\n");
        repo.git(&["add", "-N", "announced"]);
        repo.remove("swapped");
        repo.write("swapped/inside", "1\n");
        repo
    };
    let unborn = || {
        let repo = Repo::init();
        repo.write("staged", "1\n");
        repo.git(&["add", "staged"]);
        repo.write("staged", "2\n");
        repo.write("new", "1\n");
        repo
    };
    let resolved_merge = || {
        let repo = Repo::in_a_merge();
        repo.write("clash.txt", "both\n");
        repo.git(&["add", "clash.txt"]);
        repo.write("other.txt", "2\n");
        repo
    };
    let nested = || {
        let repo = Repo::with_files(&[("kept", "1\n")]);
        repo.repository_inside("inner");
        repo
    };
    // More paths than one command line takes on Windows.
    let many = || {
        let repo = Repo::with_files(&[("kept", "1\n")]);
        for number in 0..300 {
            repo.write(&format!("{}/{number}", "long-folder-name".repeat(6)), "1\n");
        }
        repo
    };
    let marked = || {
        let repo = Repo::with_files(&[("assumed", "1\n"), ("dir/second", "1\n"), ("other", "1\n")]);
        for path in ["assumed", "dir/second", "other"] {
            repo.write(path, "2\n");
        }
        repo.git(&["add", "--all"]);
        repo.git(&[
            "update-index",
            "--assume-unchanged",
            "assumed",
            "dir/second",
        ]);
        repo
    };
    let cases: [Case<'_>; 15] = [
        (
            "assume-unchanged",
            &marked,
            None,
            &["assumed", "dir/second"],
        ),
        ("assume-unchanged, no file", &marked, Some(false), &[]),
        ("nothing touched", &mixed, None, &[]),
        ("staged in part", &mixed, None, &["partial"]),
        ("staged, cleared", &mixed, None, &["staged", "removed"]),
        (
            "staged and cleared again",
            &mixed,
            None,
            &["edited", "edited"],
        ),
        ("new, deleted", &mixed, None, &["new", "deleted"]),
        ("git add -N", &mixed, None, &["announced"]),
        (
            "a file a folder replaced",
            &mixed,
            None,
            &["swapped/inside"],
        ),
        ("every file", &mixed, Some(true), &["partial"]),
        ("no file", &mixed, Some(false), &["announced"]),
        ("a branch with no commits", &unborn, Some(true), &["staged"]),
        ("a repository inside", &nested, None, &["inner/"]),
        ("a merge", &resolved_merge, Some(false), &["other.txt"]),
        ("hundreds of files", &many, Some(true), &[]),
    ];
    for (case, repo, all, paths) in cases {
        let repo = repo();
        let before = repo.index();
        let merging = repo.root.join(".git/MERGE_HEAD").exists();
        touch_and_leave(&repo, all, paths);
        assert_eq!(repo.index(), before, "{case:?}");
        assert_eq!(
            repo.root.join(".git/MERGE_HEAD").exists(),
            merging,
            "{case:?}: the merge under way"
        );
    }
}

/// Hundreds of boxes clicked one by one are more paths than one command line
/// takes on Windows.
#[test]
fn leaving_puts_back_hundreds_of_paths() {
    let repo = Repo::with_files(&[("kept", "1\n")]);
    let folder = "long-folder-name".repeat(6);
    for number in 0..300 {
        repo.write(&format!("{folder}/{number}"), "1\n");
    }
    let before = repo.index();
    let snapshot = Snapshot::take(&repo.git, &repo.root).expect("snapshot");
    let changes = repo.status();
    let mut touched = Touched::default();
    for change in &changes {
        touched.add(change, &changes);
    }
    stage_all(&repo.git, &repo.root).expect("stage all");
    snapshot
        .restore(&repo.git, &repo.root, &touched)
        .expect("restore");
    assert_eq!(repo.index(), before);
}

/// Someone committed in a terminal meanwhile. Going back to the old index
/// would stage the removal of what they committed.
#[test]
fn leaving_after_a_commit_changes_nothing() {
    let repo = Repo::with_files(&[("a", "1\n")]);
    repo.write("a", "2\n");
    let snapshot = Snapshot::take(&repo.git, &repo.root).expect("snapshot");
    let mut touched = Touched::default();
    touched.add_all(&repo.status());
    stage_all(&repo.git, &repo.root).expect("stage all");
    repo.git(&["commit", "-m", "from a terminal"]);
    let after = repo.index();
    let left = snapshot.restore(&repo.git, &repo.root, &touched);
    assert!(
        matches!(&left, Err(GitError::NotPutBack(paths)) if paths == &["a"]),
        "{left:?}"
    );
    assert_eq!(repo.index(), after);
    assert_eq!(repo.status(), []);
}

/// What another program's commit did not change goes back, and what it did
/// change is named.
#[test]
fn leaving_after_a_commit_puts_back_what_it_did_not_change() {
    // (case, the box over the list, what the other program commits, the
    // files left as they are)
    const CASES: [(&str, bool, &str, &[&str]); 5] = [
        ("nothing", false, "", &[]),
        ("nothing, every file", true, "", &[]),
        ("a file not touched here", false, "theirs", &[]),
        ("a file touched here", false, "taken", &["taken"]),
        (
            "a file touched with every other",
            true,
            "theirs",
            &["theirs"],
        ),
    ];
    for case @ (_, all, committed, left) in CASES {
        let repo = Repo::with_files(&[
            ("mine", "1\n"),
            ("taken", "1\n"),
            ("theirs", "1\n"),
            ("folder/deep", "1\n"),
        ]);
        repo.write("mine", "2\n");
        repo.git(&["add", "mine"]);
        for path in ["mine", "taken", "theirs", "folder/deep", "new"] {
            repo.write(path, "3\n");
        }
        repo.write("announced", "nothing like the others\n");
        repo.git(&["add", "-N", "announced"]);
        let paths = ["mine", "taken", "theirs", "folder/deep", "new", "announced"];
        let entry = |path: &str| repo.git(&["ls-files", "--stage", "--", path]);
        let before = paths.map(entry);

        let snapshot = Snapshot::take(&repo.git, &repo.root).expect("snapshot");
        let changes = repo.status();
        let mut touched = Touched::default();
        if all {
            touched.add_all(&changes);
            stage_all(&repo.git, &repo.root).expect("stage all");
        } else {
            for change in changes.iter().filter(|change| change.path != "theirs") {
                touched.add(change, &changes);
                stage(&repo.git, &repo.root, change).expect("stage");
            }
        }
        if committed.is_empty() {
            repo.git(&["commit", "--allow-empty", "--only", "-m", "other"]);
        } else {
            repo.git(&["commit", "--only", "-m", "other", "--", committed]);
        }
        let after = paths.map(entry);

        let result = snapshot.restore(&repo.git, &repo.root, &touched);
        if left.is_empty() {
            assert!(result.is_ok(), "{case:?}: {result:?}");
        } else {
            assert!(
                matches!(&result, Err(GitError::NotPutBack(named)) if named == left),
                "{case:?}: {result:?}"
            );
            let said = result.expect_err("left").to_string();
            assert!(said.ends_with(committed), "{case:?}: {said}");
        }
        for (index, path) in paths.into_iter().enumerate() {
            let expected = if path == committed { &after } else { &before };
            assert_eq!(entry(path), expected[index], "{case:?}: {path}");
        }
    }
}

/// The first commit of a branch, made elsewhere, and a commit that put a
/// folder where a touched file was.
#[test]
fn leaving_after_a_first_commit_or_a_swap_keeps_what_was_committed() {
    let repo = Repo::init();
    repo.write("mine", "1\n");
    repo.write("taken", "1\n");
    let snapshot = Snapshot::take(&repo.git, &repo.root).expect("snapshot");
    let mut touched = Touched::default();
    touched.add_all(&repo.status());
    stage_all(&repo.git, &repo.root).expect("stage all");
    repo.git(&["commit", "--only", "-m", "other", "--", "taken"]);
    let result = snapshot.restore(&repo.git, &repo.root, &touched);
    assert!(
        matches!(&result, Err(GitError::NotPutBack(named)) if named == &["taken"]),
        "{result:?}"
    );
    assert_eq!(repo.git(&["ls-files"]), "taken");

    repo.remove("mine");
    repo.write("taken", "2\n");
    let snapshot = Snapshot::take(&repo.git, &repo.root).expect("snapshot");
    let changes = repo.status();
    let mut touched = Touched::default();
    touched.add(&changes[0], &changes);
    stage(&repo.git, &repo.root, &changes[0]).expect("stage");
    repo.git(&["rm", "-q", "-f", "taken"]);
    repo.write("taken/inside", "3\n");
    repo.git(&["add", "taken/inside"]);
    repo.git(&["commit", "-m", "swap"]);
    let after = repo.index();
    let result = snapshot.restore(&repo.git, &repo.root, &touched);
    assert!(
        matches!(&result, Err(GitError::NotPutBack(named)) if named == &["taken"]),
        "{result:?}"
    );
    assert_eq!(repo.index(), after);
}

/// An index made elsewhere can hold a name Git for Windows refuses. Taking
/// that file out works and putting it back does not, so it is left alone.
#[cfg(windows)]
#[test]
fn a_name_git_for_windows_refuses_is_left_alone() {
    use cthulhu_git::git::{stage_all_but, unstage_all_but};

    let repo = Repo::with_files(&[("a", "1\n")]);
    let blob = repo.git(&["rev-parse", "HEAD:a"]);
    let entry = format!("100644,{blob},aux.txt");
    let loose = ["-c", "core.protectNTFS=false"];
    repo.git(
        &[
            &loose[..],
            &["update-index", "--add", "--cacheinfo", &entry],
        ]
        .concat(),
    );
    repo.git(&[&loose[..], &["commit", "-m", "from elsewhere"]].concat());
    repo.git(&["config", "core.protectNTFS", "true"]);
    repo.write("a", "2\n");
    let before = repo.index();
    let (git, root) = (&repo.git, &repo.root);

    let refused = repo.change("aux.txt");
    assert!(!refused.can_stage(), "{refused:?}");
    assert!(stage(git, root, &refused).is_err(), "staged");
    assert!(unstage(git, root, &refused).is_err(), "unstaged");
    assert_eq!(repo.index(), before);

    let snapshot = Snapshot::take(git, root).expect("snapshot");
    let changes = repo.status();
    let mut touched = Touched::default();
    touched.add_all(&changes);
    stage_all_but(git, root, &changes).expect("stage all");
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "a");
    unstage_all_but(git, root, &changes).expect("unstage all");
    stage_all_but(git, root, &changes).expect("stage all");
    snapshot.restore(git, root, &touched).expect("restore");
    assert_eq!(repo.index(), before);
}

/// The commit holds what is staged and nothing else, with the message as it
/// was typed.
#[test]
fn a_commit_takes_what_is_staged_and_the_message_as_typed() {
    let repo = Repo::init();
    for (number, message) in [
        "#123 fixes the gate",
        "-x --amend",
        "año: \"ñ\" 'x' $HOME `ls`",
    ]
    .into_iter()
    .enumerate()
    {
        let staged = format!("staged-{number}");
        repo.write(&staged, "1\n");
        repo.write("left-out", &format!("{number}\n"));
        stage(&repo.git, &repo.root, &repo.change(&staged)).expect("stage");
        let warning = commit(&repo.git, &repo.root, message).expect("commit");
        assert_eq!(warning, None, "{message:?}");
        assert_eq!(repo.git(&["log", "-1", "--format=%B"]), message);
        assert_eq!(
            repo.git(&["show", "--name-only", "--format=", "HEAD"]),
            staged,
            "{message:?}"
        );
        assert_eq!(repo.change("left-out").state(), StageState::Unstaged);
    }
}

/// A commit that is refused says why, in the words of who refused it, and
/// leaves the branch and the index alone.
#[test]
fn a_refused_commit_says_why_and_commits_nothing() {
    // (case, what is in the way, message, what the error says)
    type Case<'a> = (&'a str, &'a dyn Fn(&Repo), &'a str, &'a str);
    const MESSAGE: &str = "a message the error must not repeat";
    let hook = |name: &'static str| {
        move |repo: &Repo| {
            common::write_executable(
                &repo.root.join(".git/hooks").join(name),
                "#!/bin/sh\necho 'the hook says no' >&2\nexit 1\n",
            );
        }
    };
    let nothing = |repo: &Repo| unstage_all(&repo.git, &repo.root).expect("unstage");
    let cases: [Case<'_>; 5] = [
        (
            "pre-commit",
            &hook("pre-commit"),
            MESSAGE,
            "the hook says no",
        ),
        (
            "commit-msg",
            &hook("commit-msg"),
            MESSAGE,
            "the hook says no",
        ),
        (
            "nothing staged",
            &nothing,
            MESSAGE,
            "no changes added to commit",
        ),
        ("no message", &|_| {}, "", "the message is empty"),
        ("a blank message", &|_| {}, " \n\t", "the message is empty"),
    ];
    for (case, obstacle, message, says) in cases {
        let repo = Repo::with_files(&[("a", "1\n")]);
        repo.write("a", "2\n");
        stage_all(&repo.git, &repo.root).expect("stage");
        obstacle(&repo);
        let before = (repo.git(&["rev-parse", "HEAD"]), repo.index());
        let error = commit(&repo.git, &repo.root, message).expect_err(case);
        let said = error.to_string();
        assert!(said.contains(says), "{case:?}: {said}");
        assert!(!said.contains(MESSAGE), "{case:?}: {said}");
        // Git's warning about the client's own empty GIT_GRAFT_FILE, which
        // only Windows gives, is no reason for anything.
        assert!(!said.contains("unable to access"), "{case:?}: {said}");
        assert_eq!(
            (repo.git(&["rev-parse", "HEAD"]), repo.index()),
            before,
            "{case:?}"
        );
    }
}

/// A `post-commit` hook that does not end is killed with its git, and the
/// commit is there by then. Taken for a failure, the window would offer to make
/// it again. This hook ends that git itself.
#[cfg(unix)]
#[test]
fn a_git_killed_after_the_commit_still_committed() {
    let repo = Repo::with_files(&[("a", "1\n")]);
    common::write_executable(
        &repo.root.join(".git/hooks/post-commit"),
        "#!/bin/sh\nkill -9 \"$PPID\"\n",
    );
    repo.write("a", "2\n");
    stage_all(&repo.git, &repo.root).expect("stage");
    let warning = commit(&repo.git, &repo.root, "Open the gate").expect("committed");
    let warning = warning.expect("what became of git");
    assert!(warning.contains("git commit"), "{warning}");
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "Open the gate");
}

#[test]
fn a_long_file_shows_what_changed() {
    let before = "short\n".repeat(50_001);
    let repo = Repo::with_files(&[("long.txt", &before)]);
    repo.write("long.txt", &format!("{before}the change\n"));
    let FileView::Excerpt { old, new, .. } = repo.diff("long.txt", WorkSide::Unstaged) else {
        panic!("compared whole");
    };
    assert_eq!(new, format!("{old}the change\n"));
}

/// The error of a file that cannot be read reaches the user.
#[test]
fn a_file_that_is_gone_is_an_error_and_not_an_empty_change() {
    let repo = Repo::with_files(&[("kept", "1\n")]);
    repo.write("brief", "1\n");
    let change = repo.change("brief");
    repo.remove("brief");
    let shown = work_diff(&repo.git, &repo.root, &change, WorkSide::Unstaged);
    assert!(matches!(shown, Err(GitError::Command { .. })), "{shown:?}");
}
