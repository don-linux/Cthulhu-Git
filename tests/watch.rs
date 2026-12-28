//! `Watch` against real temporary repositories: which changes to `.git` it
//! reports, and which it leaves out.

#[path = "common/mod.rs"]
mod common;

use std::fs;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use cthulhu_git::git::{Git, Moved, Watch, branches, inspect, latest_commit, work_status};

type Repo = common::TempRepo;

/// What to do, and what the watch has to say about it.
type Row<'a> = (&'a str, &'a dyn Fn(), Option<Moved>);

/// For something that has to arrive.
const LIMIT: Duration = Duration::from_secs(10);
/// Nothing else is coming after this long.
const SILENCE: Duration = Duration::from_millis(500);

impl Repo {
    fn with_commit(init: &[&str]) -> Self {
        let repo = Self::in_scratch("cthulhu-watch-", "watched").on_main(init);
        repo.write("kept.txt", "1\n");
        repo.git(&["add", "--all"]);
        repo.commit();
        repo
    }

    fn git_in(&self, cwd: &Path, args: &[&str]) {
        let mut command = common::git_command(&self.git.path, self.tmp.path(), cwd);
        common::git_output(command.args(args), args);
    }

    fn git(&self, args: &[&str]) {
        self.git_in(&self.root, args);
    }

    fn commit(&self) {
        self.git(&["commit", "--allow-empty", "-m", "Awaken"]);
    }

    fn write(&self, name: &str, contents: &str) {
        fs::write(self.root.join(name), contents).expect("write");
    }
}

struct Watching {
    moves: Receiver<Moved>,
    watch: Watch,
}

impl Watching {
    fn start(git: &Git, dir: &Path) -> Self {
        let (sender, moves) = mpsc::channel();
        let watch = Watch::start(git, dir, move |what| {
            let _ = sender.send(what);
        })
        .expect("watch");
        let watching = Self { moves, watch };
        // macOS can report what was written just before the watch started.
        watching.reported(SILENCE);
        watching
    }

    /// The most that was reported until nothing else comes.
    fn reported(&self, first: Duration) -> Option<Moved> {
        let mut most = self.moves.recv_timeout(first).ok()?;
        while let Ok(next) = self.moves.recv_timeout(SILENCE) {
            if next == Moved::Refs {
                most = next;
            }
        }
        Some(most)
    }

    #[track_caller]
    fn check(&self, rows: &[Row<'_>]) {
        for (case, act, expected) in rows {
            act();
            let first = if expected.is_some() { LIMIT } else { SILENCE };
            assert_eq!(self.reported(first), *expected, "{case:?}");
        }
    }
}

/// Reading reports nothing: a read that did would ask for the next one, and
/// the window would never stop. Neither does what the window does not show.
#[test]
fn only_a_change_the_window_shows_is_reported() {
    let repo = Repo::with_commit(&["init"]);
    let git_dir = repo.root.join(".git");
    let mut locks = vec!["HEAD.lock", "index.lock"];
    // Windows also reports the folder that held it, as it does for a new ref.
    if cfg!(not(windows)) {
        locks.push("refs/heads/main.lock");
    }
    let watching = Watching::start(&repo.git, &repo.root);
    watching.check(&[
        (
            "a new date, which a status would save in the index",
            &|| {
                let file = fs::File::options()
                    .write(true)
                    .open(repo.root.join("kept.txt"))
                    .expect("open");
                file.set_modified(std::time::UNIX_EPOCH).expect("date");
            },
            None,
        ),
        (
            "what the window reads",
            &|| {
                let info = inspect(&repo.git, &repo.root).expect("inspect");
                branches(&repo.git, &info.root, &info.head).expect("branches");
                latest_commit(&repo.git, &info.root, &info.head).expect("latest commit");
                work_status(&repo.git, &info.root).expect("status");
            },
            None,
        ),
        (
            "a file of the work tree",
            &|| repo.write("new.txt", "1\n"),
            None,
        ),
        (
            "an object",
            &|| repo.git(&["hash-object", "-w", "new.txt"]),
            None,
        ),
        (
            "a lock given up",
            &|| {
                for lock in &locks {
                    let lock = git_dir.join(lock);
                    fs::write(&lock, "").expect("lock");
                    fs::remove_file(&lock).expect("unlock");
                }
            },
            None,
        ),
        (
            "staging",
            &|| repo.git(&["add", "new.txt"]),
            Some(Moved::Index),
        ),
        ("a commit", &|| repo.commit(), Some(Moved::Refs)),
        (
            "a branch in a new folder",
            &|| repo.git(&["branch", "old/ones/first"]),
            Some(Moved::Refs),
        ),
        (
            "another one in that folder",
            &|| repo.git(&["branch", "old/ones/second"]),
            Some(Moved::Refs),
        ),
        ("a tag", &|| repo.git(&["tag", "sealed"]), Some(Moved::Refs)),
        (
            "packing the refs",
            &|| repo.git(&["pack-refs", "--all"]),
            Some(Moved::Refs),
        ),
        (
            "deleting a packed branch",
            &|| repo.git(&["branch", "-D", "old/ones/first"]),
            Some(Moved::Refs),
        ),
        (
            "a switch to the same commit",
            &|| repo.git(&["checkout", "old/ones/second"]),
            Some(Moved::Refs),
        ),
        (
            "a remote",
            &|| repo.git(&["remote", "add", "origin", "https://example.com/r.git"]),
            Some(Moved::Refs),
        ),
    ]);

    let Watching { moves, watch } = watching;
    drop(watch);
    assert_eq!(
        moves.recv_timeout(LIMIT),
        Err(RecvTimeoutError::Disconnected),
        "a dropped watch still holds what it calls"
    );
}

/// A linked worktree has its `HEAD` and its index outside the folder that
/// holds the refs, and `.git` is a file there. The `HEAD` and the index of the
/// main one are not its own.
#[test]
fn a_linked_worktree_reports_its_own_index_and_the_shared_refs() {
    // Git reads the format since 2.45.
    let reftable: &[&str] = &["init", "--ref-format=reftable"];
    for init in [&["init"], reftable] {
        let repo = Repo::in_scratch("cthulhu-watch-", "probe");
        if init == reftable && repo.git.version.numbers() < (2, 45, 0) {
            continue;
        }
        let repo = Repo::with_commit(init);
        let linked = repo.tmp.path().join("linked");
        let linked_arg = linked.to_str().expect("utf8");
        repo.git(&["worktree", "add", "-b", "linked", linked_arg]);
        let nested = linked.join("nested");
        fs::create_dir(&nested).expect("a folder inside");
        fs::write(nested.join("new.txt"), "1\n").expect("write");
        repo.write("new.txt", "1\n");

        // The watch starts from the folder that was picked, before anything
        // tells where the root is.
        Watching::start(&repo.git, &nested).check(&[
            (
                "staging here",
                &|| repo.git_in(&linked, &["add", "--all"]),
                Some(Moved::Index),
            ),
            ("staging there", &|| repo.git(&["add", "--all"]), None),
            (
                "a commit here",
                &|| repo.git_in(&linked, &["commit", "-m", "Awaken"]),
                Some(Moved::Refs),
            ),
            (
                "a branch there",
                &|| repo.git(&["branch", "other"]),
                Some(Moved::Refs),
            ),
            (
                "a remote added there",
                &|| repo.git(&["remote", "add", "origin", "https://example.com/r.git"]),
                Some(Moved::Refs),
            ),
            (
                "a detached HEAD here",
                &|| repo.git_in(&linked, &["checkout", "--detach"]),
                Some(Moved::Refs),
            ),
        ]);
    }
}

/// A bare repository is its own git folder, and a submodule keeps its own
/// inside the one of the repository around it.
#[test]
fn a_git_folder_elsewhere_is_found() {
    let repo = Repo::with_commit(&["init"]);
    let root = repo.root.to_str().expect("utf8");
    let bare = repo.tmp.path().join("bare.git");
    let around = Repo::with_commit(&["init"]);
    repo.git(&["clone", "--bare", root, bare.to_str().expect("utf8")]);
    around.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        root,
        "module",
    ]);
    for (case, dir) in [("bare", bare), ("submodule", around.root.join("module"))] {
        Watching::start(&repo.git, &dir).check(&[(
            case,
            &|| repo.git_in(&dir, &["branch", "other"]),
            Some(Moved::Refs),
        )]);
    }
}

/// A repository someone else made can hold links in its `refs`. Following one
/// to `/` would watch the whole disk.
#[cfg(unix)]
#[test]
fn a_link_in_the_refs_is_not_followed() {
    use std::os::unix::fs::symlink;

    for link in ["refs/heads/outside", "refs", "reftable"] {
        let repo = Repo::with_commit(&["init"]);
        let link_path = repo.root.join(".git").join(link);
        let outside = repo.tmp.path().join("outside");
        if link == "refs" {
            fs::rename(&link_path, &outside).expect("move the refs");
        } else {
            fs::create_dir(&outside).expect("a folder outside");
        }
        symlink(&outside, &link_path).expect("link");
        Watching::start(&repo.git, &repo.root).check(&[(
            link,
            &|| fs::write(outside.join("file"), "1\n").expect("write"),
            None,
        )]);
    }
}

#[test]
fn a_folder_outside_a_repository_is_not_watched() {
    let repo = Repo::in_scratch("cthulhu-watch-", "plain");
    assert!(Watch::start(&repo.git, &repo.root, |_| {}).is_err());
}
