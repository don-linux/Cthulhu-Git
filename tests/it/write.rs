//! The three commands that change a repository: switch, pull and fetch.

use std::fs;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
use cthulhu_git::git::Git;
use cthulhu_git::git::{
    GitError, Head, branches, fetch, latest_commit, pull_ff_only, switch_branch,
};

use crate::support::{Repo, git_at, sh_quote, write_executable};
#[cfg(unix)]
use crate::support::{fake_git, sidecar};

/// `main` has `a.txt=base` and `keep.txt=same`; `other` changes `a.txt`.
/// HEAD is on `main`.
fn diverged() -> Repo {
    let repo = Repo::init("diverge");
    repo.write("a.txt", "base");
    repo.write("keep.txt", "same");
    repo.git(&["add", "a.txt", "keep.txt"]);
    repo.commit("base");
    repo.git(&["switch", "-c", "other"]);
    repo.write("a.txt", "other");
    repo.git(&["commit", "-am", "other tip"]);
    repo.git(&["switch", "main"]);
    repo
}

fn read(repo: &Repo, name: &str) -> String {
    fs::read_to_string(repo.root.join(name)).expect(name)
}

/// Logs to `log` what a switch runs: the smudge filter of `a.txt`, then the
/// post-checkout hook with its third argument, 1 for a branch switch. Both
/// come from the local config, which a user's global one cannot replace.
fn log_switch_effects(repo: &Repo, log: &Path) {
    let (scripts, log) = (repo.tmp.path(), sh_quote(log));
    let hook = format!("#!/bin/sh\necho \"post-checkout $3\" >> {log}\n");
    write_executable(&scripts.join("hooks/post-checkout"), &hook);
    let smudge = format!("#!/bin/sh\necho smudge >> {log}\ncat\n");
    write_executable(&scripts.join("smudge.sh"), &smudge);
    for (key, file) in [
        ("core.hooksPath", "hooks"),
        ("filter.evil.smudge", "smudge.sh"),
    ] {
        repo.git(&["config", key, scripts.join(file).to_str().expect("utf-8")]);
    }
    repo.write(".git/info/attributes", "a.txt filter=evil\n");
}

/// The options every git call starts with, which a repository cannot turn
/// back on.
#[cfg(unix)]
const HARDENING: [&str; 7] = [
    "--no-optional-locks",
    "--no-pager",
    "--no-replace-objects",
    "-c",
    "core.fsmonitor=",
    "-c",
    "log.showSignature=false",
];

/// The argv after the program name that `call` hands to a recording git
/// 2.33.0 under `dir`, run with `command_timeout`.
#[cfg(unix)]
fn received(
    dir: &Path,
    command_timeout: Duration,
    call: impl FnOnce(&Git) -> Result<(), GitError>,
) -> Vec<String> {
    let recorder = fake_git(&dir.join("bin/git"), "2.33.0", "argv");
    call(&Git {
        command_timeout,
        ..git_at(recorder.clone())
    })
    .expect("the recorder succeeds");
    let argv = fs::read(sidecar(&recorder, ".argv")).expect("git ran");
    let argv = String::from_utf8(argv).expect("utf-8 argv");
    argv.split_terminator('\0').map(str::to_owned).collect()
}

/// After a switch to `name`, HEAD is attached to it, it is the one current
/// branch and sorts first, and the latest commit is its tip.
fn assert_switched_to(case: &str, repo: &Repo, name: &str) {
    let expected = format!("refs/heads/{name}");
    assert_eq!(
        repo.git(&["symbolic-ref", "--quiet", "HEAD"]),
        expected,
        "{case:?}"
    );
    let info = repo.info();
    assert_eq!(info.head, Head::Branch(name.to_owned()), "{case:?}");
    let rows = branches(&repo.git, &repo.root, &info.head).expect(case);
    assert!(
        rows.first()
            .is_some_and(|row| row.current && row.name == name),
        "{case:?}: {rows:?}"
    );
    assert_eq!(rows.iter().filter(|row| row.current).count(), 1, "{case:?}");
    // One row per branch ref: no row left over from an unborn branch.
    let refs = repo.git(&["for-each-ref", "refs/heads"]);
    assert_eq!(rows.len(), refs.lines().count(), "{case:?}: {rows:?}");
    let detail = latest_commit(&repo.git, &repo.root, &info.head)
        .expect(case)
        .expect(case);
    assert_eq!(detail.oid, repo.git(&["rev-parse", &expected]), "{case:?}");
}

/// Each switch also leaves nothing staged, and the files as `files` says:
/// the branch's content, an edit the switch did not need to touch, and what
/// the repository's filters and hooks logged, as `git switch` in a terminal.
#[test]
fn switch_attaches_head_to_the_named_branch() {
    // (case, branch, setup, files afterwards)
    type Case = (
        &'static str,
        &'static str,
        fn(&Repo),
        &'static [(&'static str, &'static str)],
    );
    #[cfg_attr(not(unix), expect(unused_mut, reason = "only Unix adds a row below"))]
    let mut cases: Vec<Case> = vec![
        ("a plain branch", "other", |_| {}, &[("a.txt", "other")]),
        (
            "a nested name",
            "feature/foo",
            |repo| {
                repo.git(&["branch", "feature/foo"]);
            },
            &[("a.txt", "base")],
        ),
        // `git branch` refuses these names; the refs are still branches.
        (
            "a name like an option",
            "-switch",
            |repo| {
                repo.git(&["update-ref", "refs/heads/-switch", "HEAD"]);
            },
            &[],
        ),
        (
            "a name like a dangerous option",
            "--upload-pack=evil",
            |repo| {
                repo.git(&["update-ref", "refs/heads/--upload-pack=evil", "other"]);
            },
            &[("a.txt", "other")],
        ),
        (
            "an edit the switch does not touch",
            "other",
            |repo| repo.write("keep.txt", "edited"),
            &[("keep.txt", "edited"), ("a.txt", "other")],
        ),
        (
            "from an unborn orphan",
            "main",
            |repo| {
                repo.git(&["checkout", "--orphan", "unborn"]);
            },
            &[("a.txt", "base")],
        ),
        (
            "from a detached HEAD",
            "main",
            |repo| {
                repo.git(&["checkout", "--detach", "HEAD"]);
            },
            &[],
        ),
        (
            "a packed ref",
            "other",
            |repo| {
                repo.git(&["pack-refs", "--all"]);
                let _ = fs::remove_file(repo.root.join(".git/refs/heads/other"));
            },
            &[],
        ),
    ];
    #[cfg(unix)]
    cases.push((
        "smudge, then post-checkout",
        "other",
        |repo| log_switch_effects(repo, &repo.root.join(".git/ran.log")),
        &[
            ("a.txt", "other"),
            (".git/ran.log", "smudge\npost-checkout 1\n"),
        ],
    ));
    for (case, name, setup, files) in cases {
        let repo = diverged();
        setup(&repo);
        switch_branch(&repo.git, &repo.root, name)
            .unwrap_or_else(|error| panic!("{case:?}: {error}"));
        assert_switched_to(case, &repo, name);
        assert_eq!(repo.git(&["diff", "--cached"]), "", "{case:?}");
        for (file, contents) in files {
            assert_eq!(read(&repo, file), *contents, "{case:?}: {file}");
        }
    }

    // What git receives: the hardening options, then the switch.
    #[cfg(unix)]
    {
        let tmp = tempfile::TempDir::with_prefix("cthulhu-switch-").expect("temp dir");
        // A local limit of zero: the switch runs on the longer write limit.
        let argv = received(tmp.path(), Duration::ZERO, |git| {
            switch_branch(git, tmp.path(), "other")
        });
        let switch = ["switch", "--no-guess", "--", "other"];
        assert_eq!(argv, [&HARDENING[..], &switch].concat());
    }
}

/// Every refusal leaves HEAD and the files where they were. Git's own refusal
/// is a `Command` error naming the branch, never a forced switch.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one table of refused switches and what each must leave in place"
)]
fn switch_refuses_and_leaves_the_repository_unchanged() {
    type Setup = fn(&Repo) -> PathBuf;
    type Check = fn(&str, &Repo, &Path);

    // Refused before git runs: this git does not exist, so running it would
    // be a spawn error instead.
    let nowhere = git_at(PathBuf::from("/nonexistent/git"));
    for name in ["", " ", "ma\nin", "..", "../../.git", "foo/../../.git"] {
        let result = switch_branch(&nowhere, Path::new("/nonexistent"), name);
        assert!(
            matches!(result, Err(GitError::Rejected { .. })),
            "{name:?}: {result:?}"
        );
    }

    // (case, branch, setup returning where to switch, expected stderr, extra check)
    let cases: [(&str, &str, Setup, Option<&str>, Check); 4] = [
        (
            "a dirty file the switch would overwrite",
            "other",
            |repo| {
                repo.write("a.txt", "dirty");
                log_switch_effects(repo, &repo.tmp.path().join("ran.log"));
                repo.root.clone()
            },
            Some("would be overwritten"),
            |case, repo, _| {
                assert_eq!(read(repo, "a.txt"), "dirty", "{case:?}");
                assert_eq!(repo.git(&["diff", "--cached"]), "", "{case:?}");
                let ran = repo.tmp.path().join("ran.log");
                assert!(!ran.exists(), "{case:?}: a filter or hook ran");
            },
        ),
        (
            "a branch checked out in a linked worktree",
            "other",
            |repo| {
                let linked = repo.tmp.path().join("linked");
                repo.git(&["worktree", "add", linked.to_str().expect("utf-8"), "other"]);
                repo.root.clone()
            },
            Some("already used by worktree"),
            |case, repo, _| {
                let linked = repo.tmp.path().join("linked");
                let head = repo.git_in(&linked, &["symbolic-ref", "--quiet", "HEAD"]);
                assert_eq!(head, "refs/heads/other", "{case:?}");
            },
        ),
        (
            "a bare repository",
            "other",
            |repo| {
                let bare = repo.tmp.path().join("demo.git");
                let source = repo.root.to_str().expect("utf-8");
                repo.git(&["clone", "--bare", source, bare.to_str().expect("utf-8")]);
                bare
            },
            Some("must be run in a work tree"),
            |case, repo, bare| {
                let head = repo.git_in(bare, &["symbolic-ref", "--quiet", "HEAD"]);
                assert_eq!(head, "refs/heads/main", "{case:?}");
            },
        ),
        // `checkout.defaultRemote` from an included file must not make the
        // switch create a branch from a remote. Older git words this
        // refusal differently, so only the result is checked.
        (
            "a branch only a remote has",
            "shared",
            |repo| {
                for remote in ["origin", "evil"] {
                    let path = repo.tmp.path().join(remote);
                    fs::create_dir(&path).expect("remote dir");
                    repo.git_in(&path, &["init", "-b", "main"]);
                    repo.git_in(&path, &["commit", "--allow-empty", "-m", remote]);
                    repo.git_in(&path, &["branch", "shared"]);
                    repo.git(&["remote", "add", remote, path.to_str().expect("utf-8")]);
                    repo.git(&["fetch", remote]);
                }
                let included = repo.tmp.path().join("checkout.gitconfig");
                fs::write(
                    &included,
                    "[checkout]\n\tguess = true\n\tdefaultRemote = evil\n",
                )
                .expect("included config");
                let included = included.to_str().expect("utf-8");
                repo.git(&["config", "--local", "include.path", included]);
                assert_eq!(repo.git(&["config", "checkout.defaultRemote"]), "evil");
                repo.root.clone()
            },
            None,
            |case, repo, _| {
                let refs = repo.git(&["for-each-ref", "refs/heads/shared"]);
                assert_eq!(refs, "", "{case:?}: the switch created a local branch");
            },
        ),
    ];
    for (case, name, setup, stderr, check) in cases {
        let repo = diverged();
        let root = setup(&repo);
        let head = repo.git_in(&root, &["rev-parse", "HEAD"]);
        let files = file_tree(repo.tmp.path());

        let error = switch_branch(&repo.git, &root, name).expect_err(case);
        if let Some(expected) = stderr {
            let GitError::Command {
                command, stderr, ..
            } = &error
            else {
                panic!("{case:?}: expected git's refusal, got {error:?}");
            };
            assert!(stderr.contains(expected), "{case:?}: {stderr}");
            assert!(command.contains(name), "{case:?}: {command}");
            assert!(!command.contains("--force"), "{case:?}: {command}");
        }
        assert_eq!(
            repo.git_in(&root, &["symbolic-ref", "--quiet", "HEAD"]),
            "refs/heads/main",
            "{case:?}"
        );
        assert_eq!(repo.git_in(&root, &["rev-parse", "HEAD"]), head, "{case:?}");
        // Covers every directory of the row, so a checkout that lands next
        // to a bare repository or in a subfolder is caught too.
        assert_eq!(file_tree(repo.tmp.path()), files, "{case:?}");
        check(case, &repo, &root);
    }
}

/// Every path under `dir`, relative and sorted.
fn file_tree(dir: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).expect("read dir") {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            if entry.file_type().expect("file type").is_dir() {
                pending.push(path.clone());
            }
            paths.push(path.strip_prefix(dir).expect("under dir").to_path_buf());
        }
    }
    paths.sort();
    paths
}

/// Pull is a fast-forward or nothing, whatever the repository asks for. Each
/// row starts with neither rebase key set, then sets its own.
#[test]
fn pull_ff_only_never_rebases() {
    let origin = Repo::init("origin");
    origin.write("tracked.txt", "base\n");
    origin.git(&["add", "tracked.txt"]);
    origin.git(&["commit", "-m", "base"]);
    let clone = origin.tmp.path().join("clone");
    let source = origin.root.to_str().expect("utf-8");
    origin.git(&["clone", "--", source, clone.to_str().expect("utf-8")]);
    origin.write("tracked.txt", "origin only\n");
    origin.git(&["commit", "-am", "origin"]);
    fs::write(clone.join("tracked.txt"), "local only\n").expect("local edit");
    origin.git_in(&clone, &["commit", "-am", "local"]);
    // A rebase that started would open one of these.
    let marker = origin.tmp.path().join("editor-ran");
    let editor = origin.tmp.path().join("editor.sh");
    write_executable(
        &editor,
        &format!("#!/bin/sh\ntouch {}\nexit 1\n", sh_quote(&marker)),
    );
    for key in ["sequence.editor", "core.editor"] {
        origin.git_in(&clone, &["config", key, editor.to_str().expect("utf-8")]);
    }
    let head = origin.git_in(&clone, &["rev-parse", "HEAD"]);
    let set_rebase = |settings: &[(&str, &str)]| {
        for key in ["pull.rebase", "branch.main.rebase"] {
            // Exits 5 when the key is not set.
            let _ = origin
                .command(&clone)
                .args(["config", "--unset-all", key])
                .status();
        }
        for (key, value) in settings {
            origin.git_in(&clone, &["config", key, value]);
        }
    };

    let cases: [(&str, &[(&str, &str)]); 8] = [
        ("pull.rebase=true", &[("pull.rebase", "true")]),
        ("pull.rebase=merges", &[("pull.rebase", "merges")]),
        ("pull.rebase=m", &[("pull.rebase", "m")]),
        ("pull.rebase=interactive", &[("pull.rebase", "interactive")]),
        ("pull.rebase=i", &[("pull.rebase", "i")]),
        // Removed from git, but --no-rebase means it is never read.
        ("pull.rebase=preserve", &[("pull.rebase", "preserve")]),
        (
            "branch.main.rebase=interactive",
            &[("branch.main.rebase", "interactive")],
        ),
        (
            "both true",
            &[("pull.rebase", "true"), ("branch.main.rebase", "true")],
        ),
    ];
    for (case, settings) in cases {
        set_rebase(settings);
        let result = pull_ff_only(&origin.git, &clone);
        assert!(
            matches!(result, Err(GitError::Command { .. })),
            "{case:?}: {result:?}"
        );
        assert_eq!(
            origin.git_in(&clone, &["rev-parse", "HEAD"]),
            head,
            "{case:?}"
        );
        assert!(!marker.exists(), "{case:?}: an editor ran");
        for state in ["rebase-merge", "rebase-apply", "MERGE_HEAD"] {
            assert!(
                !clone.join(".git").join(state).exists(),
                "{case:?}: {state}"
            );
        }
    }

    // Control: behind instead of diverged, the same pull fast-forwards.
    origin.git_in(&clone, &["reset", "--hard", "HEAD~1"]);
    set_rebase(&[("pull.rebase", "false")]);
    pull_ff_only(&origin.git, &clone).expect("fast-forward");
    assert_eq!(
        origin.git_in(&clone, &["rev-parse", "HEAD"]),
        origin.git(&["rev-parse", "main"])
    );

    // From Git 2.34 `--ff-only` alone wins, so the rows above pass on a
    // current git either way. 2.15 through 2.33 rebase unless `--no-rebase`
    // is on the command line, so check what reaches git, behind the
    // hardening options. A local limit of zero also checks that pull runs on
    // the network limit.
    #[cfg(unix)]
    {
        let argv = received(origin.tmp.path(), Duration::ZERO, |git| {
            pull_ff_only(git, &clone)
        });
        let pull = [
            "-c",
            "safe.bareRepository=explicit",
            "pull",
            "--ff-only",
            "--no-rebase",
        ];
        assert_eq!(argv, [&HARDENING[..], &pull].concat());
    }
}

/// Fetch updates the tracking ref git itself maps the upstream to: the
/// remote's name has a `/`, and git's upstream is the first `merge` value.
#[test]
fn fetch_updates_the_tracking_ref_git_names_as_upstream() {
    let origin = Repo::init("origin");
    origin.commit("base");
    origin.git(&["branch", "other"]);
    let clone = origin.tmp.path().join("clone");
    let source = origin.root.to_str().expect("utf-8");
    origin.git(&["clone", "--", source, clone.to_str().expect("utf-8")]);
    // Split at its first `/`, `team/origin/main` would name a remote `team`.
    origin.git_in(&clone, &["remote", "rename", "origin", "team/origin"]);
    // `config --get` would read the last value instead.
    origin.git_in(
        &clone,
        &["config", "--add", "branch.main.merge", "refs/heads/other"],
    );
    origin.commit("origin ahead");

    fetch(&origin.git, &clone, "main").expect("fetch");
    assert_eq!(
        origin.git_in(&clone, &["rev-parse", "refs/remotes/team/origin/main"]),
        origin.git(&["rev-parse", "main"])
    );

    // A clone can track a bare repository with its own hooks. Opened as a
    // repository, it offers Fetch, which refuses it instead of running them.
    let bare = clone.join("vendored.git");
    origin.git(&[
        "clone",
        "--bare",
        "--",
        source,
        bare.to_str().expect("utf-8"),
    ]);
    for (key, value) in [
        ("branch.main.remote", "origin"),
        ("branch.main.merge", "refs/heads/main"),
        ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
    ] {
        origin.git_in(&bare, &["config", key, value]);
    }
    let marker = origin.tmp.path().join("hook-ran");
    write_executable(
        &bare.join("hooks/reference-transaction"),
        &format!("#!/bin/sh\ntouch {}\n", sh_quote(&marker)),
    );
    let refused = fetch(&origin.git, &bare, "main");
    assert!(
        matches!(&refused, Err(GitError::Command { stderr, .. }) if stderr.contains("safe.bareRepository")),
        "{refused:?}"
    );
    assert!(!marker.exists(), "the tracked bare repository's hook ran");
    // Armed: plain git in the same folder runs the hook, once the helper's
    // empty `core.hooksPath` points back at the repository's own.
    let hooks = format!("core.hooksPath={}", bare.join("hooks").display());
    origin.git_in(&bare, &["-c", &hooks, "fetch", "origin"]);
    assert!(marker.exists(), "the hook is armed");
}
