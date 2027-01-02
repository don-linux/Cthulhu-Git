//! What is not committed yet: listing it, showing it, staging it, going back
//! to what was staged, and committing it, against real temporary repositories
//! and the system git.

#[path = "common/mod.rs"]
mod common;

use std::fs;

use cthulhu_git::git::{
    Change, ChangeKind, FileView, GitError, Snapshot, StageState, WorkSide, commit, stage,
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
            self.git(&["ls-files", "--stage"]),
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
    let mut snapshot = Snapshot::take(git, root).expect("snapshot");
    for path in paths {
        click(repo, &mut snapshot, path);
    }
    if let Some(stage) = all {
        if stage {
            snapshot.stage(git, root, None).expect("stage all");
        } else {
            snapshot.unstage(git, root, None).expect("unstage all");
        }
    }
    assert_eq!(snapshot.restore(git, root).expect("restore"), None);
}

/// A click on the box of `path`.
fn click(repo: &Repo, snapshot: &mut Snapshot, path: &str) {
    let (git, root) = (&repo.git, &repo.root);
    let change = repo.change(path);
    match change.state() {
        StageState::Staged => snapshot.unstage(git, root, Some(&change)),
        _ => snapshot.stage(git, root, Some(&change)),
    }
    .unwrap_or_else(|error| panic!("{path:?}: {error}"));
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
    let cases: [Case<'_>; 14] = [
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
        ("no file, one announced", &mixed, Some(false), &[]),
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

/// More paths than one command line takes on Windows go back, and what
/// another program staged meanwhile stays, however much of it there is.
#[test]
fn leaving_puts_back_hundreds_of_paths() {
    let folder = "long-folder-name".repeat(6);
    // (case, files staged elsewhere)
    for (case, elsewhere) in [("nothing else", 0), ("one other", 1), ("many others", 170)] {
        let repo = Repo::with_files(&[("kept", "1\n")]);
        for number in 0..170 {
            repo.write(&format!("{folder}/{number}"), "1\n");
        }
        let before = repo.git(&["ls-files", "--stage", "--", &folder]);
        let mut snapshot = Snapshot::take(&repo.git, &repo.root).expect("snapshot");
        snapshot
            .stage(&repo.git, &repo.root, None)
            .expect("stage all");
        for number in 0..elsewhere {
            repo.write(&format!("other-{folder}/{number}"), "1\n");
        }
        repo.git(&["add", "--all"]);
        let others = format!("other-{folder}");
        let staged = repo.git(&["ls-files", "--stage", "--", &others]);
        let warning = snapshot.restore(&repo.git, &repo.root).expect("restore");
        assert_eq!(warning, None, "{case:?}");
        assert_eq!(
            repo.git(&["ls-files", "--stage", "--", &folder]),
            before,
            "{case:?}"
        );
        assert_eq!(
            repo.git(&["ls-files", "--stage", "--", &others]),
            staged,
            "{case:?}: what was staged elsewhere"
        );
    }
}

/// Someone committed in a terminal meanwhile. Going back to the old index
/// would stage the removal of what they committed. What that commit left out
/// goes back.
#[test]
fn leaving_after_a_commit_keeps_what_it_took() {
    // (case, the branch had a commit, the commit made elsewhere)
    const CASES: [(&str, bool, &[&str]); 4] = [
        ("everything", true, &["commit", "-m", "from a terminal"]),
        ("one file", true, &["commit", "--only", "-m", "x", "a"]),
        (
            "a first commit",
            false,
            &["commit", "-m", "from a terminal"],
        ),
        (
            "a first commit of one file",
            false,
            &["commit", "--only", "-m", "x", "a"],
        ),
    ];
    for (case, born, commit) in CASES {
        let repo = if born {
            Repo::with_files(&[("a", "1\n")])
        } else {
            Repo::init()
        };
        repo.write("a", "2\n");
        repo.write("b", "2\n");
        let mut snapshot = Snapshot::take(&repo.git, &repo.root).expect("snapshot");
        snapshot
            .stage(&repo.git, &repo.root, None)
            .expect("stage all");
        repo.git(commit);
        let warning = snapshot.restore(&repo.git, &repo.root).expect(case);
        assert_eq!(warning, None, "{case:?}");
        assert_eq!(
            repo.git(&["diff", "--cached", "--name-only"]),
            "",
            "{case:?}"
        );
    }
}

/// Another program works on the repository while the modal is open. What it
/// left alone goes back, what it did to other files stays, and a file both
/// changed stays as that program left it and is named.
#[test]
fn leaving_keeps_what_another_program_did() {
    // (case, every file or else `a` and `b`, what happens elsewhere, the
    // files staged afterwards, the file that stays as left elsewhere, whether
    // a warning names it)
    type Case<'a> = (&'a str, bool, &'a dyn Fn(&Repo), &'a str, &'a str, bool);
    let stage_other = |repo: &Repo| {
        repo.write("other", "1\n");
        repo.git(&["add", "other"]);
    };
    let cases: [Case<'_>; 9] = [
        (
            "an empty commit",
            false,
            &|repo| {
                repo.git(&["commit", "--allow-empty", "--only", "-m", "x"]);
            },
            "",
            "",
            false,
        ),
        (
            "a commit of another file",
            true,
            &|repo| {
                repo.write("other", "1\n");
                repo.git(&["add", "other"]);
                repo.git(&["commit", "--only", "-m", "x", "other"]);
            },
            "",
            "other",
            false,
        ),
        (
            "the last commit undone under the staged files",
            false,
            &|repo| {
                repo.git(&["reset", "-q", "--soft", "HEAD~1"]);
            },
            "a",
            "a",
            true,
        ),
        (
            "another file staged",
            false,
            &stage_other,
            "other",
            "other",
            false,
        ),
        (
            "another file staged after every file",
            true,
            &stage_other,
            "other",
            "other",
            false,
        ),
        (
            "another file announced",
            true,
            &|repo| {
                repo.write("other", "1\n");
                repo.git(&["add", "-N", "other"]);
            },
            "",
            "other",
            false,
        ),
        (
            "the same file staged again",
            false,
            &|repo| {
                repo.write("a", "changed elsewhere\n");
                repo.git(&["add", "a"]);
            },
            "a",
            "a",
            true,
        ),
        (
            "the same file unstaged",
            true,
            &|repo| {
                repo.git(&["reset", "-q", "--", "a"]);
            },
            "",
            "a",
            false,
        ),
        (
            "a conflict in the same file",
            false,
            &|repo| {
                let oid = repo.git(&["rev-parse", "HEAD:a"]);
                repo.git(&["rm", "-q", "-f", "--cached", "a"]);
                let entries = repo.tmp.path().join("entries");
                fs::write(&entries, format!("100644 {oid} 2\ta\n100644 {oid} 3\ta\n"))
                    .expect("write");
                let mut command = common::git_command(&repo.git.path, repo.tmp.path(), &repo.root);
                command.stdin(fs::File::open(&entries).expect("open"));
                let args = ["update-index", "--index-info"];
                common::git_output(command.args(args), &args);
            },
            "a",
            "a",
            true,
        ),
    ];
    for (case, all, elsewhere, staged, theirs, named) in cases {
        let repo = Repo::with_files(&[("a", "1\n"), ("b", "1\n")]);
        repo.write("a", "2\n");
        repo.git(&["commit", "-am", "second"]);
        repo.write("a", "3\n");
        repo.write("b", "3\n");
        let mut snapshot = Snapshot::take(&repo.git, &repo.root).expect("snapshot");
        if all {
            snapshot
                .stage(&repo.git, &repo.root, None)
                .expect("stage all");
        } else {
            click(&repo, &mut snapshot, "a");
            click(&repo, &mut snapshot, "b");
        }
        elsewhere(&repo);
        let entry = || repo.git(&["ls-files", "--stage", "--", theirs]);
        let left = (!theirs.is_empty()).then(entry);
        let warning = snapshot.restore(&repo.git, &repo.root).expect(case);
        assert_eq!(
            repo.git(&[
                "diff",
                "--cached",
                "--name-only",
                "--ita-invisible-in-index"
            ]),
            staged,
            "{case:?}"
        );
        if let Some(left) = left {
            assert!(!left.is_empty(), "{case:?}: control");
            assert_eq!(entry(), left, "{case:?}: what was done elsewhere");
        }
        match warning {
            Some(said) if named => {
                assert!(said.contains(&format!("for {theirs} ")), "{case:?}: {said}");
            }
            None if !named => {}
            said => panic!("{case:?}: {said:?}"),
        }
    }
}

/// Two windows on one repository. The second found staged what the first
/// had staged and left it so. Once the first takes that back, the second has
/// nothing to put back.
#[test]
fn leaving_after_another_window_does_not_bring_back_its_files() {
    let repo = Repo::with_files(&[("a", "1\n"), ("b", "1\n")]);
    repo.write("a", "2\n");
    repo.write("b", "2\n");
    let before = repo.index();
    let mut first = Snapshot::take(&repo.git, &repo.root).expect("snapshot");
    first.stage(&repo.git, &repo.root, None).expect("stage all");
    let mut second = Snapshot::take(&repo.git, &repo.root).expect("snapshot");
    click(&repo, &mut second, "a");
    click(&repo, &mut second, "a");
    assert_eq!(first.restore(&repo.git, &repo.root).expect("first"), None);
    assert_eq!(second.restore(&repo.git, &repo.root).expect("second"), None);
    assert_eq!(repo.index(), before);
}

/// A file and the folder that replaced it go back together or not at all.
#[test]
fn leaving_keeps_a_file_and_its_folder_together() {
    // (case, what happens elsewhere, the files staged afterwards, warned)
    type Case<'a> = (&'a str, &'a dyn Fn(&Repo), &'a str, bool);
    let cases: [Case<'_>; 3] = [
        ("nothing elsewhere", &|_| {}, "", false),
        (
            "another file staged in the folder",
            &|repo| {
                repo.write("a/c", "3\n");
                repo.git(&["add", "a/c"]);
            },
            "a\na/b\na/c",
            true,
        ),
        (
            "the folder committed",
            &|repo| {
                repo.git(&["commit", "-m", "x"]);
            },
            "",
            false,
        ),
    ];
    for (case, elsewhere, staged, warned) in cases {
        let repo = Repo::with_files(&[("a", "1\n")]);
        repo.remove("a");
        repo.write("a/b", "2\n");
        let mut snapshot = Snapshot::take(&repo.git, &repo.root).expect("snapshot");
        click(&repo, &mut snapshot, "a/b");
        elsewhere(&repo);
        let warning = snapshot.restore(&repo.git, &repo.root).expect(case);
        assert_eq!(warning.is_some(), warned, "{case:?}: {warning:?}");
        assert_eq!(
            repo.git(&["diff", "--cached", "--name-only", "--no-renames"]),
            staged,
            "{case:?}"
        );
    }
}

/// Another git holds the lock of the index for a moment. Leaving waits for
/// it, and then counts what that git did meanwhile.
#[cfg(unix)]
#[test]
fn leaving_waits_for_a_lock_held_for_a_moment() {
    // (case, what the other git runs before it lets go, staged afterwards,
    // warned)
    const CASES: [(&str, &str, &str, bool); 3] = [
        ("it only looked", "status", "", false),
        ("it committed the file", "commit -q -m x", "", false),
        (
            "it staged the file again",
            "update-index --cacheinfo 100644,OID,a",
            "a",
            true,
        ),
    ];
    for (case, meanwhile, staged, warned) in CASES {
        let repo = Repo::with_files(&[("a", "1\n"), ("b", "other\n")]);
        repo.write("a", "2\n");
        let mut snapshot = Snapshot::take(&repo.git, &repo.root).expect("snapshot");
        click(&repo, &mut snapshot, "a");
        repo.write(".git/index.lock", "");
        let wrapper = repo.tmp.path().join("unlocking-git");
        let real = common::sh_quote(&repo.git.path);
        let meanwhile = meanwhile.replace("OID", &repo.git(&["rev-parse", "HEAD:b"]));
        common::write_executable(
            &wrapper,
            &format!(
                "#!/bin/sh\n\
                 case \" $* \" in\n\
                 *\" reset \"*)\n\
                 if [ -e .git/index.lock ]; then\n\
                 {real} \"$@\"; status=$?\n\
                 rm .git/index.lock\n\
                 {real} {meanwhile} >/dev/null 2>&1\n\
                 exit $status\n\
                 fi ;;\n\
                 esac\n\
                 exec {real} \"$@\"\n"
            ),
        );
        let git = cthulhu_git::git::Git {
            path: wrapper,
            version: repo.git.version.clone(),
        };
        let warning = snapshot.restore(&git, &repo.root).expect(case);
        assert_eq!(warning.is_some(), warned, "{case:?}: {warning:?}");
        assert_eq!(
            repo.git(&["diff", "--cached", "--name-only"]),
            staged,
            "{case:?}"
        );
    }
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

/// A hook that runs a test suite can print more than a read may. The commit
/// goes on, as in a terminal, and a refusal shows the end of what was said.
#[test]
fn a_hook_that_prints_megabytes_does_not_stop_the_commit() {
    // (case, the hook's exit code)
    for case @ (_, exit) in [("it passes", 0), ("it refuses", 1)] {
        let repo = Repo::with_files(&[("a", "1\n")]);
        common::write_executable(
            &repo.root.join(".git/hooks/pre-commit"),
            &format!(
                "#!/bin/sh\necho 'the first line'\nyes 'one more test passed' | head -c 9000000\necho\necho 'the last line'\nexit {exit}\n"
            ),
        );
        repo.write("a", "2\n");
        stage_all(&repo.git, &repo.root).expect("stage");
        let result = commit(&repo.git, &repo.root, "Open the gate");
        if exit == 0 {
            assert_eq!(result.expect("committed"), None, "{case:?}");
            assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "Open the gate");
        } else {
            let said = result.expect_err("refused").to_string();
            assert!(said.ends_with("the last line"), "{case:?}: {said:.200}");
            assert!(!said.contains("the first line"), "{case:?}");
            assert!(said.len() < 64 * 1024, "{case:?}: {} bytes", said.len());
        }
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

/// Cancelling stops the commit under way and refuses the writes after it.
/// One cancelled once the commit is there still counts as made.
#[test]
fn a_cancelled_commit_stops_and_says_whether_it_was_made() {
    use cthulhu_git::git::Cancel;
    use std::time::{Duration, Instant};

    // (case, the hook that waits, whether the commit is made)
    const CASES: [(&str, &str, bool); 2] = [
        ("before the commit", "pre-commit", false),
        ("after the commit", "post-commit", true),
    ];
    for case @ (_, hook, made) in CASES {
        let repo = Repo::with_files(&[("a", "1\n")]);
        common::write_executable(
            &repo.root.join(".git/hooks").join(hook),
            "#!/bin/sh\n: > .git/waiting\nsleep 30\n",
        );
        repo.write("a", "2\n");
        stage_all(&repo.git, &repo.root).expect("stage");
        let cancel = Cancel::default();
        let (result, later) = std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                cancel.scope(|| {
                    let result = commit(&repo.git, &repo.root, "Open the gate");
                    (result, unstage_all(&repo.git, &repo.root))
                })
            });
            let deadline = Instant::now() + Duration::from_secs(20);
            while !repo.root.join(".git/waiting").exists() {
                assert!(Instant::now() < deadline, "{case:?}: the hook never ran");
                std::thread::sleep(Duration::from_millis(20));
            }
            cancel.cancel();
            worker.join().expect(case.0)
        });
        match result {
            Ok(Some(warning)) if made => assert!(warning.contains("cancelled"), "{case:?}"),
            Err(GitError::Cancelled { .. }) if !made => {}
            other => panic!("{case:?}: {other:?}"),
        }
        assert!(
            matches!(later, Err(GitError::Cancelled { .. })),
            "{case:?}: {later:?}"
        );
        let subject = repo.git(&["log", "-1", "--format=%s"]);
        assert_eq!(subject == "Open the gate", made, "{case:?}");
    }
}

/// A write cut short by its time limit gets to remove `.git/index.lock`,
/// which would fail every later write. Git waits for a pipe nobody writes
/// to: killing a filter or a hook first can let git clean up by itself.
#[cfg(unix)]
#[test]
fn a_write_out_of_time_leaves_no_lock() {
    let repo = Repo::with_files(&[("a", "1\n")]);
    repo.write("a", "changed\n");
    let pipe = repo.tmp.path().join("pipe");
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; it makes the pipe git waits on"
    )]
    let made = std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .expect("mkfifo");
    assert!(made.success(), "mkfifo: {made}");
    let message = format!("--file={}", pipe.display());
    let limit = std::time::Duration::from_millis(1500);
    let result = repo
        .git
        .run_for(&repo.root, &["commit", "--all", &message], limit);
    assert!(
        matches!(result, Err(GitError::TimedOut { .. })),
        "{result:?}"
    );
    assert!(
        !repo.root.join(".git/index.lock").exists(),
        "the lock stayed"
    );
    repo.git(&["add", "a"]);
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
