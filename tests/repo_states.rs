//! Unusual repository states for `inspect`, `branches`, `latest_commit`,
//! `branch_graph`, `switch_branch` and `delete_branch`.
//!
//! Fixtures shell out to the system git. Author identity is set on those
//! commands only, so the test process environment stays untouched.

#[path = "common/mod.rs"]
mod common;

use std::ffi::OsStr;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use cthulhu_git::git::{
    Branch, Deletion, Git, GitError, GitVersion, GraphTip, Head, HistoryGraph, RepoInfo,
    SHORT_OID_LEN, branch_graph, branches, commit_hover, count_commits, delete_branch, glance,
    inspect, latest_commit, pull_ff_only, short_oid, switch_branch,
};

type Repo = common::TempRepo;

impl Repo {
    fn init_named(name: impl AsRef<OsStr>) -> Self {
        Self::init_with(name.as_ref(), &["init"])
    }

    fn init_sha256() -> Self {
        Self::init_with("sha256-demo".as_ref(), &["init", "--object-format=sha256"])
    }

    fn init_bare() -> Self {
        Self::init_with("empty.git".as_ref(), &["init", "--bare"])
    }

    fn init_with(name: &OsStr, init: &[&str]) -> Self {
        Self::in_scratch("cthulhu-repo-states-", name).on_main(init)
    }

    fn with_commit() -> Self {
        let repo = Self::init_named("cthulhu-demo");
        repo.commit("Awaken");
        repo
    }

    fn command(&self, cwd: &Path) -> Command {
        common::git_command(&self.git.path, self.tmp.path(), cwd)
    }

    fn run(&self, cwd: &Path, args: &[&str]) -> std::process::Output {
        common::git_output(self.command(cwd).args(args), args)
    }

    fn git_at(&self, cwd: &Path, args: &[&str]) -> String {
        common::trimmed_stdout(self.run(cwd, args))
    }

    fn git(&self, args: &[&str]) -> String {
        self.git_at(&self.root, args)
    }

    fn commit(&self, message: &str) {
        self.commit_in(&self.root, message);
    }

    fn commit_bytes(&self, message: &[u8]) {
        let path = self.tmp.path().join("message.txt");
        fs::write(&path, message).expect("write message");
        let path = path.to_str().expect("utf8 message path").to_owned();
        self.git(&["commit", "--allow-empty", "-F", &path]);
    }

    fn commit_at(&self, message: &str, unix: i64) {
        self.git_dated(&["commit", "--allow-empty", "-m", message], unix);
    }

    /// `git args` with the author and committer date set to `unix`.
    fn git_dated(&self, args: &[&str], unix: i64) {
        let date = format!("{unix} +0000");
        let mut command = self.command(&self.root);
        command
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date);
        common::git_output(command.args(args), args);
    }

    fn commit_in(&self, cwd: &Path, message: &str) {
        self.run(cwd, &["commit", "--allow-empty", "-m", message]);
    }

    fn add(&self, path: &str) {
        self.git(&["add", "--", path]);
    }

    fn write(&self, name: &str, contents: &str) {
        fs::write(self.root.join(name), contents).expect("write");
    }

    fn canonical(&self) -> PathBuf {
        dunce::canonicalize(&self.root).expect("canonical root")
    }

    fn info(&self) -> RepoInfo {
        inspect(&self.git, &self.root).expect("inspect")
    }

    fn open_history(&self, limit: usize) -> Result<HistoryGraph, GitError> {
        let info = inspect(&self.git, &self.root)?;
        common::opened_history(&self.git, &info.root, &info.head, limit)
    }

    /// Opens on `main` with `oid`, whose subject is `summary`, as its only
    /// commit, shown under its short oid.
    #[track_caller]
    fn assert_single_commit(&self, oid: &str, summary: &str) -> RepoInfo {
        let info = self.info();
        assert_eq!(info.head, Head::Branch("main".to_owned()));
        let hist = self.open_history(10).expect("history");
        assert_eq!(hist.rows.len(), 1);
        assert_eq!(hist.rows[0].oid, oid);
        assert_eq!(hist.rows[0].summary, summary);
        assert_eq!(short_oid(&hist.rows[0].oid), &oid[..SHORT_OID_LEN]);
        info
    }

    /// A linked worktree at `linked` in the scratch directory, `git worktree
    /// add` given `args` after its path.
    fn add_linked_worktree(&self, args: &[&str]) -> PathBuf {
        let linked = self.tmp.path().join("linked");
        let linked_arg = linked.to_str().expect("utf8");
        self.git(&[&["worktree", "add", linked_arg][..], args].concat());
        linked
    }

    /// Drops one loose object so a later history walk cannot read it.
    /// `inspect` only verifies `HEAD`, which still exists.
    fn remove_loose_object(&self, oid: &str) {
        assert!(
            oid.len() > 2 && oid.chars().all(|ch| ch.is_ascii_hexdigit()),
            "commit id {oid}"
        );
        let git_dir = self.git(&["rev-parse", "--absolute-git-dir"]);
        let path = Path::new(&git_dir)
            .join("objects")
            .join(&oid[..2])
            .join(&oid[2..]);
        assert!(
            path.is_file(),
            "object {oid} must be loose so the history walk can be broken"
        );
        fs::remove_file(&path).expect("remove loose object");
    }

    /// `git commit` and plain `git hash-object` reject a NUL in the message.
    /// `--literally` stores the bytes anyway.
    fn hash_commit_literally(&self, object: &[u8]) -> String {
        let path = self.tmp.path().join("commit-object");
        fs::write(&path, object).expect("write commit object");
        let file = File::open(&path).expect("open commit object");
        let args = [
            "hash-object",
            "--literally",
            "-t",
            "commit",
            "-w",
            "--stdin",
        ];
        let mut command = self.command(&self.root);
        command.args(args).stdin(Stdio::from(file));
        common::trimmed_stdout(common::git_output(&mut command, &args))
    }
}

/// A failed history read must not be reported as "this path is not a repository".
/// The open already returned `RepoInfo`.
fn assert_history_failure_stays_off_the_open(error: &GitError) {
    assert!(
        !matches!(
            error,
            GitError::NotARepository(_) | GitError::UnsafeRepository(_)
        ),
        "history failure must stay off the open, got {error}"
    );
    assert!(
        matches!(error, GitError::Command { .. } | GitError::Rejected { .. }),
        "typed log error, got {error:?}"
    );
    let message = error.to_string();
    assert!(
        !message.contains("is not inside a Git repository"),
        "{message}"
    );
}

fn assert_subject_preserved(summary: &str) {
    let repo = Repo::init_named("subjects");
    let mut message = summary.as_bytes().to_vec();
    message.push(b'\n');
    repo.commit_bytes(&message);
    let hist = repo
        .open_history(5)
        .expect("weird but valid subject must not fail history");
    assert_eq!(hist.rows.len(), 1);
    assert_eq!(hist.rows[0].summary, summary);
    assert!(!hist.truncated);
}

#[test]
fn a_nul_in_a_subject_keeps_the_history_open() {
    // "nul" is a reserved device name on Windows, so the directory cannot be called that.
    let repo = Repo::init_named("nul-subject");
    repo.commit("normal parent");
    let parent = repo.git(&["rev-parse", "HEAD"]);
    let tree = repo.git(&["write-tree"]);
    let mut body = format!(
        "tree {tree}\nparent {parent}\n\
         author cthulhu <cthulhu@example.invalid> 1 +0000\n\
         committer cthulhu <cthulhu@example.invalid> 1 +0000\n\n"
    )
    .into_bytes();
    body.extend_from_slice(b"subject with NUL\x00 and more\n");
    let oid = repo.hash_commit_literally(&body);
    repo.git(&["update-ref", "refs/heads/main", &oid]);

    let hist = repo.open_history(10).unwrap_or_else(|error| {
        panic!("history must stay Ok when a commit subject contains NUL, got {error}")
    });
    assert_eq!(hist.rows.len(), 2, "{hist:?}");
    assert_eq!(hist.rows[0].oid, oid);
    assert!(
        hist.rows[0].summary.starts_with("subject with NUL"),
        "summary may truncate at the NUL but must keep the prefix, got {:?}",
        hist.rows[0].summary
    );
    assert_eq!(hist.rows[1].summary, "normal parent");
    assert!(!hist.truncated);
}

#[test]
fn history_keeps_hostile_subjects() {
    for summary in [
        "line with CR\r inside",
        "before \u{202E} after",
        "\u{1}\u{7}\u{1b}\u{7f} controls",
    ] {
        assert_subject_preserved(summary);
    }
}

#[test]
fn a_huge_subject_is_cut_and_the_history_opens() {
    let summary = "A".repeat(1024 * 1024);
    let repo = Repo::init_named("subjects");
    let mut message = summary.into_bytes();
    message.push(b'\n');
    repo.commit_bytes(&message);
    let hist = repo
        .open_history(5)
        .expect("a one mebibyte subject must not fail the history walk");
    assert_eq!(hist.rows.len(), 1);
    assert!(!hist.truncated);
    let shown = &hist.rows[0].summary;
    assert!(shown.ends_with('…'), "the subject is cut");
    assert!(shown.len() < 1024 * 1024);
    assert!(shown.chars().all(|ch| ch == 'A' || ch == '…'));
}

/// A `git fast-import` stream of `messages` on `branch`, oldest first. The
/// first commit adds a file.
fn import_stream(branch: &str, messages: &[Vec<u8>]) -> Vec<u8> {
    let mut stream = Vec::new();
    for (index, message) in messages.iter().enumerate() {
        let head = format!(
            "commit refs/heads/{branch}\ncommitter cthulhu <cthulhu@example.invalid> {} +0000\ndata {}\n",
            1_700_000_000 + index,
            message.len()
        );
        stream.extend_from_slice(head.as_bytes());
        stream.extend_from_slice(message);
        stream.push(b'\n');
        if index == 0 {
            stream.extend_from_slice(b"M 100644 inline a.txt\ndata 2\na\n");
        }
        stream.push(b'\n');
    }
    stream
}

/// More than the 8 MiB of git output the client reads.
const PAST_THE_CAP: usize = 8 * 1024 * 1024 + 1024;

/// `start`, then `len` bytes of `filler` over and over, then `end`.
fn filled(start: &str, filler: &str, len: usize, end: &[u8]) -> Vec<u8> {
    let mut message = start.as_bytes().to_vec();
    message.extend(filler.bytes().cycle().take(len));
    message.extend_from_slice(end);
    message
}

/// Whether `shown` is the start of `whole` and `…`.
fn is_cut_from(shown: &str, whole: &[u8]) -> bool {
    shown
        .strip_suffix('…')
        .is_some_and(|kept| kept.len() >= 1000 && whole.starts_with(kept.as_bytes()))
}

/// Anyone who can push can write more text than one git read takes. Every
/// read of that commit still answers, with the start of the text.
#[test]
fn a_commit_past_the_output_cap_is_still_read() {
    const CO_AUTHOR: &[u8] = b"\n\nCo-authored-by: Ada Voss <ada@miskatonic.test>\n";
    let line = "The tide comes in over the drowned city.\n";
    // (case, message, whether the subject is long, whether Ada co-wrote it)
    let cases = [
        (
            "one long subject",
            filled("Rise ", "from the sea ", PAST_THE_CAP, b"\n"),
            true,
            false,
        ),
        (
            "a long body",
            filled("Rise\n\n", line, PAST_THE_CAP, CO_AUTHOR),
            false,
            true,
        ),
        (
            "long trailers",
            filled(
                "Rise\n\nCo-authored-by: Ada Voss <ada@miskatonic.test>\nNotes: ",
                "tide ",
                PAST_THE_CAP,
                b"\n",
            ),
            false,
            true,
        ),
    ];
    let repo = Repo::init_named("long-messages");
    let mut stream = Vec::new();
    for (index, (_, message, ..)) in cases.iter().enumerate() {
        stream.extend(import_stream(
            &format!("case{index}"),
            std::slice::from_ref(message),
        ));
    }
    repo.fast_import(&stream);

    for (index, (case, message, long_subject, co_written)) in cases.iter().enumerate() {
        repo.git(&["symbolic-ref", "HEAD", &format!("refs/heads/case{index}")]);
        let info = repo.info();
        let (git, root) = (&repo.git, &info.root);
        let fail = |what: &str, error: GitError| -> ! { panic!("{case:?}, {what}: {error}") };
        let co_authors: &[&str] = if *co_written { &["Ada Voss"] } else { &[] };
        let subject_fits = |shown: &str| {
            if *long_subject {
                is_cut_from(shown, message)
            } else {
                shown == "Rise"
            }
        };

        let detail = latest_commit(git, root, &info.head)
            .unwrap_or_else(|error| fail("latest commit", error))
            .expect("a commit");
        let hover =
            commit_hover(git, root, &detail.oid).unwrap_or_else(|error| fail("hover", error));
        let card = glance(git, root)
            .unwrap_or_else(|error| fail("card", error))
            .latest
            .expect("a commit");
        let history = repo
            .open_history(10)
            .unwrap_or_else(|error| fail("history", error));
        let row = &history.rows[0];

        assert!(is_cut_from(&detail.message, message), "{case:?}: detail");
        assert!(is_cut_from(&hover.message, message), "{case:?}: hover");
        assert!(subject_fits(&card.subject), "{case:?}: card");
        assert!(subject_fits(&row.summary), "{case:?}: history");
        assert_eq!(hover.files.len(), 1, "{case:?}: the files");
        assert!(!card.when.is_empty(), "{case:?}: the date");
        for (author, others) in [
            (&detail.author, &detail.co_authors),
            (&hover.author, &hover.co_authors),
            (&row.author, &row.co_authors),
        ] {
            assert_eq!(author.name, "cthulhu", "{case:?}");
            let names: Vec<&str> = others.iter().map(|other| other.name.as_str()).collect();
            assert_eq!(names, co_authors, "{case:?}");
        }
    }
}

/// The history keeps all its commits when their subjects together, or one
/// of them, pass the output cap.
#[test]
fn a_history_past_the_output_cap_keeps_every_commit() {
    let short = |text: &str| format!("{text}\n").into_bytes();
    let many: Vec<Vec<u8>> = (0..1001)
        .map(|index| filled(&format!("{index} "), "tide ", 9 * 1024, b"\n"))
        .collect();
    // (case, messages oldest first, the rows shown, whether there are more)
    let cases = [
        (
            "an earlier long subject",
            vec![
                short("Awaken"),
                filled("Rise ", "tide ", PAST_THE_CAP, b"\n"),
                short("Co-written\n\nCo-authored-by: Ada Voss <ada@miskatonic.test>"),
            ],
            3,
            false,
        ),
        ("many long subjects", many, 1000, true),
    ];
    let repo = Repo::init_named("long-history");
    for (index, (case, messages, rows, truncated)) in cases.iter().enumerate() {
        let branch = format!("case{index}");
        repo.fast_import(&import_stream(&branch, messages));
        repo.git(&["symbolic-ref", "HEAD", &format!("refs/heads/{branch}")]);

        let history = repo
            .open_history(1000)
            .unwrap_or_else(|error| panic!("{case:?}: {error}"));
        assert_eq!(history.rows.len(), *rows, "{case:?}");
        assert_eq!(history.truncated, *truncated, "{case:?}");
        for (row, message) in history.rows.iter().zip(messages.iter().rev()) {
            let message = String::from_utf8_lossy(message);
            let subject = message.lines().next().unwrap_or_default();
            if subject.len() > 1024 {
                assert!(is_cut_from(&row.summary, subject.as_bytes()), "{case:?}");
            } else {
                assert_eq!(row.summary, subject, "{case:?}");
            }
            let co_authors = usize::from(message.contains("Co-authored-by"));
            assert_eq!(row.co_authors.len(), co_authors, "{case:?}");
        }
    }
}

/// Git does not cut a text that is not UTF-8. The commit is still read,
/// without that text.
#[test]
fn a_commit_git_cannot_cut_is_still_read() {
    let repo = Repo::init_named("uncut");
    let message = filled("Rise ", "tide ", PAST_THE_CAP, b"\xff\n");
    repo.fast_import(&import_stream("main", &[message]));
    let info = repo.info();
    let (git, root) = (&repo.git, &info.root);

    let detail = latest_commit(git, root, &info.head)
        .expect("latest commit")
        .expect("a commit");
    assert_eq!(detail.oid, repo.git(&["rev-parse", "HEAD"]));
    assert!(!detail.authored_at.is_empty(), "the date is kept");
    let hover = commit_hover(git, root, &detail.oid).expect("hover");
    assert_eq!(hover.files.len(), 1, "the files are kept");
    let card = glance(git, root).expect("card").latest.expect("a commit");
    let history = repo.open_history(10).expect("history");
    for case @ (_, shown) in [
        ("latest commit", &detail.message),
        ("hover", &hover.message),
        ("card", &card.subject),
        ("history", &history.rows[0].summary),
    ] {
        assert_eq!(shown, "…", "{case:?}");
    }
}

#[test]
fn a_sha256_repository_shows_full_oids() {
    let repo = Repo::init_sha256();
    assert_eq!(repo.git(&["rev-parse", "--show-object-format"]), "sha256");
    repo.commit("hashed");
    let oid = repo.git(&["rev-parse", "HEAD"]);
    assert_eq!(oid.len(), 64, "{oid}");
    assert!(oid.chars().all(|ch| ch.is_ascii_hexdigit()), "{oid}");

    let info = repo.assert_single_commit(&oid, "hashed");
    let detail = latest_commit(&repo.git, &repo.root, &info.head)
        .expect("latest commit")
        .expect("sha256 branch has a commit");
    assert_eq!(detail.oid, oid);
}

#[test]
fn a_linked_worktree_opens_at_its_own_root() {
    let repo = Repo::with_commit();
    let linked = repo.add_linked_worktree(&[]);

    let info = inspect(&repo.git, &linked).expect("inspect worktree");
    let linked_root = dunce::canonicalize(&linked).expect("canonical worktree");
    assert_eq!(info.root, linked_root);
    assert_ne!(info.root, repo.canonical());
    assert_eq!(info.name, "linked");
    assert_eq!(info.head, Head::Branch("linked".to_owned()));
}

#[test]
fn a_submodule_opens_at_its_own_root() {
    let super_repo = Repo::init_named("super");
    super_repo.commit("super initial");

    let origin = super_repo.tmp.path().join("origin");
    fs::create_dir(&origin).expect("origin dir");
    common::init_main(
        &super_repo.git.path,
        super_repo.tmp.path(),
        &origin,
        &["init"],
    );
    super_repo.commit_in(&origin, "module initial");

    let url = file_url(&origin);
    let super_root = super_repo.root.clone();
    super_repo.git_at(
        &super_root,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            &url,
            "module",
        ],
    );
    super_repo.commit("add module");

    let module = super_repo.root.join("module");
    let info = inspect(&super_repo.git, &module).expect("inspect submodule");
    let module_root = dunce::canonicalize(&module).expect("canonical module");
    assert_eq!(info.root, module_root);
    assert_ne!(info.root, super_repo.canonical());
    assert_eq!(info.name, "module");
    assert_eq!(info.head, Head::Branch("main".to_owned()));
}

/// A bare repository opens at its git folder: a clone with its branch, and
/// a fresh `init --bare` with its unborn one.
#[test]
fn a_bare_repository_opens_at_its_git_dir() {
    let repo = Repo::with_commit();
    let clone = repo.tmp.path().join("demo.git");
    let clone_arg = clone.to_str().expect("utf8").to_owned();
    let src = repo.root.to_str().expect("utf8").to_owned();
    let cwd = repo.tmp.path().to_path_buf();
    repo.git_at(&cwd, &["clone", "--bare", &src, &clone_arg]);
    let empty = Repo::init_bare();

    let cases = [
        (&repo, clone.as_path(), Head::Branch("main".to_owned())),
        (
            &empty,
            empty.root.as_path(),
            Head::Unborn("main".to_owned()),
        ),
    ];
    for (owner, bare, head) in cases {
        let case = bare.display();
        assert_eq!(
            owner.git_at(bare, &["rev-parse", "--is-bare-repository"]),
            "true",
            "{case}"
        );
        let canonical = dunce::canonicalize(bare).expect("canonical bare");
        let info = inspect(&owner.git, bare).unwrap_or_else(|error| panic!("{case}: {error}"));
        assert_eq!(info.root, canonical, "{case}");
        assert_eq!(info.head, head, "{case}");
        let name = canonical.file_name().expect("bare repo name");
        assert_eq!(info.name, name.to_string_lossy(), "{case}");
    }
}

fn missing_gitdir() -> &'static str {
    // Git for Windows rewrites a POSIX absolute path, so the gitfile has to
    // name a drive path or the assertion is about that rewrite.
    if cfg!(windows) {
        r"C:\does\not\exist"
    } else {
        "/does/not/exist"
    }
}

/// `file://` URL for a local path. Windows needs `file:///C:/...`.
fn file_url(path: &Path) -> String {
    let canonical = dunce::canonicalize(path)
        .unwrap_or_else(|error| panic!("canonical {}: {error}", path.display()));
    #[cfg(windows)]
    {
        let text = canonical
            .to_str()
            .unwrap_or_else(|| panic!("utf-8 path {}", canonical.display()))
            .replace('\\', "/");
        format!("file:///{text}")
    }
    #[cfg(not(windows))]
    {
        format!("file://{}", canonical.display())
    }
}

/// A `.git` that points nowhere is not a repository, and failing to open it
/// is no permission problem.
#[test]
fn a_git_entry_that_points_nowhere_is_not_a_repository() {
    let repo = Repo::init_named("gitfile-host");
    let broken = repo.tmp.path().join("broken-gitfile");
    fs::create_dir(&broken).expect("dir");
    fs::write(
        broken.join(".git"),
        format!("gitdir: {}\n", missing_gitdir()),
    )
    .expect("gitfile");
    // Creating a link needs a privilege on Windows.
    #[cfg(unix)]
    let dangling = {
        let folder = repo.tmp.path().join("dangling-link");
        fs::create_dir(&folder).expect("dir");
        std::os::unix::fs::symlink(missing_gitdir(), folder.join(".git")).expect("link");
        Some(("dangling link", folder))
    };
    #[cfg(not(unix))]
    let dangling = None;

    for (case, folder) in std::iter::once(("gitfile", broken)).chain(dangling) {
        let error = inspect(&repo.git, &folder).expect_err(case);
        // inspect canonicalizes before classifying. The typed error carries that path.
        let canonical = dunce::canonicalize(&folder).expect("canonical folder");
        assert!(
            matches!(error, GitError::NotARepository(ref path) if path == &canonical),
            "{case}: must be NotARepository, got {error:?}"
        );
    }
}

/// Git does not recognize a `.git` whose `HEAD` is not a ref. One whose
/// `HEAD` names a ref no branch can have is a repository whose branch git
/// cannot read, and the error is git's own.
#[test]
fn a_corrupt_head_does_not_open() {
    type Expected = fn(&GitError, &Path) -> bool;
    // (case, what `HEAD` holds, the error, given the canonical root)
    let cases: [(&str, &str, Expected); 2] = [
        (
            "not a ref",
            "this is not a ref\n",
            |error, root| matches!(error, GitError::NotARepository(path) if path == root),
        ),
        (
            "a ref no branch can have",
            "ref: refs/heads/a..b\n",
            |error, _| matches!(error, GitError::Command { command, .. } if command == "git symbolic-ref --quiet HEAD"),
        ),
    ];
    for (case, head, expected) in cases {
        let repo = Repo::with_commit();
        fs::write(repo.root.join(".git/HEAD"), head).expect("write HEAD");

        let error = inspect(&repo.git, &repo.root).expect_err(case);
        assert!(expected(&error, &repo.canonical()), "{case:?}: {error:?}");
    }
}

#[test]
fn a_shallow_clone_shows_only_its_commits() {
    // `--depth` is ignored for local-path clones; `file://` makes a real shallow clone.
    let repo = Repo::init_named("full");
    repo.commit("first");
    repo.commit("second");
    let shallow = repo.tmp.path().join("shallow");
    let url = file_url(&repo.root);
    let shallow_arg = shallow.to_str().expect("utf8").to_owned();
    let cwd = repo.tmp.path().to_path_buf();
    repo.git_at(
        &cwd,
        &[
            "-c",
            "protocol.file.allow=always",
            "clone",
            "--depth",
            "1",
            &url,
            &shallow_arg,
        ],
    );
    assert!(
        shallow.join(".git/shallow").is_file(),
        "clone was not shallow"
    );

    let info = inspect(&repo.git, &shallow).expect("inspect shallow");
    let hist = common::opened_history(&repo.git, &info.root, &info.head, 10).expect("history");
    assert_eq!(hist.rows.len(), 1);
    assert_eq!(hist.rows[0].summary, "second");
    assert!(!hist.truncated);
}

#[test]
fn packed_refs_open_like_loose_refs() {
    let repo = Repo::with_commit();
    let oid = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["pack-refs", "--all"]);
    let loose = repo.root.join(".git/refs/heads/main");
    if loose.exists() {
        fs::remove_file(&loose).expect("remove loose ref");
    }
    assert!(!loose.exists(), "loose ref must be gone");
    let packed = fs::read_to_string(repo.root.join(".git/packed-refs")).expect("packed-refs");
    assert!(packed.contains(&oid), "{packed}");

    repo.assert_single_commit(&oid, "Awaken");
}

#[cfg(unix)]
fn assert_directory_name_kept(name: &OsStr) {
    use std::os::unix::ffi::OsStrExt;

    let repo = Repo::init_named(name);
    let canonical = repo.canonical();
    assert!(
        canonical.as_os_str().as_bytes().ends_with(name.as_bytes()),
        "fixture directory does not end with the requested name"
    );
    let info = inspect(&repo.git, &repo.root).unwrap_or_else(|error| {
        panic!("inspect must open this repository and keep its real root, got {error}")
    });
    assert_eq!(
        info.root, canonical,
        "root must be the canonical path, not one with a trailing CR/LF stripped"
    );
    let expected_name = canonical.file_name().expect("file name").to_string_lossy();
    assert_eq!(info.name, expected_name);
    assert_eq!(info.head, Head::Unborn("main".to_owned()));
}

#[cfg(unix)]
#[test]
fn a_folder_name_ending_in_cr_or_lf_keeps_its_root() {
    use std::os::unix::ffi::OsStrExt;
    for name in [&b"endnl\n"[..], b"endcr\r"] {
        assert_directory_name_kept(OsStr::from_bytes(name));
    }
}

/// Git ends the root and the branch with one newline, and only that byte is
/// dropped: an answer without it is kept whole. A repository at the root of
/// a disk is named by that root, which has no last component.
#[cfg(unix)]
#[test]
fn inspect_keeps_what_git_answers_for_the_root_and_the_branch() {
    let tmp = common::scratch("cthulhu-repo-states-answers-");
    let folder = tmp.path().join("repo");
    fs::create_dir(&folder).expect("repo folder");
    let folder = dunce::canonicalize(&folder).expect("canonical folder");
    let fake = tmp.path().join("git");
    common::write_executable(
        &fake,
        "#!/bin/sh\n\
         case \" $* \" in\n\
           *\" --is-bare-repository \"*) printf 'false\\nfalse\\n' ;;\n\
           *\" --show-toplevel \"*) cat \"$0.toplevel\" ;;\n\
           *\" symbolic-ref \"*) cat \"$0.head\" ;;\n\
           *\" rev-parse --verify \"*) ;;\n\
           *) echo \"unexpected: $*\" >&2; exit 1 ;;\n\
         esac\n",
    );
    let git = Git {
        path: fake,
        version: GitVersion::parse("git version 2.43.0").expect("version"),
    };
    let named = folder.to_str().expect("UTF-8 temp path");
    // (case, the root git prints, the branch git prints, the root and the
    // name the window shows)
    let cases = [
        (
            "without a newline",
            named.to_owned(),
            "refs/heads/main",
            folder.clone(),
            "repo",
        ),
        (
            "the root of the disk",
            "/\n".to_owned(),
            "refs/heads/main\n",
            PathBuf::from("/"),
            "/",
        ),
    ];
    for case @ (_, toplevel, head, root, name) in &cases {
        fs::write(tmp.path().join("git.toplevel"), toplevel).expect("toplevel");
        fs::write(tmp.path().join("git.head"), head).expect("head");
        let info = inspect(&git, &folder).unwrap_or_else(|error| panic!("{case:?}: {error}"));
        assert_eq!(&info.root, root, "{case:?}");
        assert_eq!(info.name, *name, "{case:?}");
        assert_eq!(info.head, Head::Branch("main".to_owned()), "{case:?}");
    }
}

#[test]
fn a_folder_with_a_quote_and_a_space_opens() {
    let repo = Repo::init_named("quote's repo");
    repo.commit("kept");
    let info = repo.info();
    assert_eq!(info.name, "quote's repo");
    assert_eq!(info.root, repo.canonical());
    assert_eq!(info.head, Head::Branch("main".to_owned()));
}

// APFS rejects a directory name that is not valid UTF-8. Linux accepts the byte.
#[cfg(target_os = "linux")]
#[test]
fn a_non_utf8_folder_name_opens() {
    use std::os::unix::ffi::OsStrExt;

    let repo = Repo::init_named(OsStr::from_bytes(b"rlyeh_\xff_deep"));
    let info = inspect(&repo.git, &repo.root).expect("non-utf8 directory name");
    assert_eq!(info.root, repo.canonical());
    assert_ne!(info.name, "");
    assert_eq!(info.head, Head::Unborn("main".to_owned()));
    assert_eq!(
        common::opened_history(&repo.git, &info.root, &info.head, 5).expect("history"),
        HistoryGraph::default()
    );
}

/// Restores the mode of a folder before `TempDir` cleanup. Locals drop in
/// reverse declaration order, so the guard is created after the repo.
#[cfg(unix)]
struct ModeRestore {
    path: PathBuf,
    mode: u32,
}

#[cfg(unix)]
impl ModeRestore {
    fn lock_down(path: &Path) -> Self {
        use std::os::unix::fs::PermissionsExt;

        let mode = fs::metadata(path).expect("metadata").permissions().mode() & 0o777;
        common::strip_acls(path);
        fs::set_permissions(path, fs::Permissions::from_mode(0o000)).expect("chmod 000");
        Self {
            path: path.to_path_buf(),
            mode,
        }
    }
}

#[cfg(unix)]
impl Drop for ModeRestore {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(self.mode));
    }
}

#[cfg(unix)]
#[test]
fn an_unreadable_git_folder_is_named_with_its_permission_error() {
    let repo = Repo::init_named("noperm");
    let sub = repo.root.join("sub");
    fs::create_dir(&sub).expect("subfolder");
    let git_dir = repo.root.join(".git");
    let _restore = ModeRestore::lock_down(&git_dir);
    // Root, or an ACL the test cannot strip, gets in despite the mode. Nothing
    // can be checked then: the test passes without checking anything.
    if File::open(&git_dir).is_ok() {
        return;
    }
    // Git itself says only "not a git repository", from the root or below it.
    let expected = repo.canonical().join(".git");
    for picked in [&repo.root, &sub] {
        let error = inspect(&repo.git, picked).expect_err("unreadable .git");
        assert!(
            matches!(&error, GitError::UnreadableGitDir(path) if path == &expected),
            "{picked:?}: {error:?}"
        );
        assert!(
            error.to_string().contains("permission denied"),
            "{picked:?}: {error}"
        );
    }
}

/// Git is fine there: what fails is entering the folder to run it.
#[cfg(unix)]
#[test]
fn a_folder_that_may_not_be_entered_is_not_blamed_on_git() {
    let repo = Repo::init_named("noentry");
    let root = repo.canonical();
    let _restore = ModeRestore::lock_down(&root);
    // Root gets in despite the mode, and then there is nothing to check.
    if root.join(".git").metadata().is_ok() {
        return;
    }
    let error = inspect(&repo.git, &root).expect_err("a folder nobody may enter");
    assert!(
        matches!(&error, GitError::UnreadableFolder(path, _) if path == &root),
        "{error:?}"
    );
}

/// What git prints in a folder under Desktop after macOS was told not to
/// allow access.
#[cfg(unix)]
#[test]
fn a_folder_macos_keeps_closed_is_named() {
    let repo = Repo::init_named("protected");
    let fake = repo.tmp.path().join("denied-git");
    common::write_executable(
        &fake,
        "#!/bin/sh\necho 'fatal: Unable to read current working directory: Operation not permitted' >&2\nexit 128\n",
    );
    let git = Git {
        path: fake,
        version: repo.git.version.clone(),
    };
    let error = inspect(&git, &repo.root).expect_err("denied");
    if cfg!(target_os = "macos") {
        assert!(
            matches!(&error, GitError::AccessDenied(path) if path == &repo.canonical()),
            "{error:?}"
        );
    } else {
        assert!(matches!(error, GitError::Command { .. }), "{error:?}");
    }
}

/// Git warns on stderr of an outdated setting, such as
/// `core.fsyncObjectFiles`, in every command. A detached `HEAD` still opens.
#[cfg(unix)]
#[test]
fn a_detached_head_opens_whatever_git_warns() {
    let repo = Repo::init_named("warned");
    repo.write("a.txt", "a\n");
    repo.add("a.txt");
    repo.commit_at("one", 1_000_000_000);
    repo.git(&["checkout", "--detach"]);
    let oid = repo.git(&["rev-parse", "HEAD"]);
    let noisy = repo.tmp.path().join("noisy-git");
    let real = common::sh_quote(&repo.git.path);
    common::write_executable(
        &noisy,
        &format!("#!/bin/sh\necho 'warning: an outdated setting' >&2\nexec {real} \"$@\"\n"),
    );
    let git = Git {
        path: noisy,
        version: repo.git.version.clone(),
    };
    let info = inspect(&git, &repo.root).expect("a detached HEAD opens");
    assert!(
        matches!(&info.head, Head::Detached { short_oid } if oid.starts_with(short_oid)),
        "{:?}",
        info.head
    );
}

/// A partial clone has only the files of the branch it checked out. A switch
/// and a pull download the others, as they do in a terminal.
#[test]
fn a_partial_clone_switches_and_pulls() {
    let origin = Repo::init_named("origin");
    // Partial clones arrived in git 2.19; 2.30 is the oldest this was tried on.
    if origin.git.version.numbers() < (2, 30, 0) {
        return;
    }
    for (key, value) in [
        ("uploadpack.allowFilter", "true"),
        ("uploadpack.allowAnySHA1InWant", "true"),
    ] {
        origin.git(&["config", key, value]);
    }
    let commit = |contents: &str, date| {
        origin.write("note.txt", contents);
        origin.add("note.txt");
        origin.commit_at(contents.trim(), date);
    };
    commit("one\n", 1_000_000_000);
    origin.git(&["checkout", "-b", "topic"]);
    commit("on the topic\n", 1_000_000_100);
    origin.git(&["checkout", "main"]);
    let clone = origin.tmp.path().join("partial");
    let url = file_url(&origin.root);
    let target = clone.to_str().expect("UTF-8 temp path");
    origin.git(&["clone", "--filter=blob:none", "--", &url, target]);
    origin.git(&["-C", target, "branch", "topic", "origin/topic"]);
    commit("two\n", 1_000_000_200);

    let note = || fs::read_to_string(clone.join("note.txt")).expect("note");
    pull_ff_only(&origin.git, &clone).expect("pull");
    assert_eq!(note().trim(), "two");
    switch_branch(&origin.git, &clone, "topic").expect("switch");
    assert_eq!(note().trim(), "on the topic");
}

#[test]
fn a_merge_is_listed_once_in_date_order() {
    let repo = Repo::init_named("merge");
    repo.write("a.txt", "a\n");
    repo.add("a.txt");
    repo.commit_at("base", 1_000_000_000);
    repo.git(&["checkout", "-b", "side"]);
    repo.write("b.txt", "b\n");
    repo.add("b.txt");
    repo.commit_at("side", 1_000_000_100);
    repo.git(&["checkout", "main"]);
    repo.write("c.txt", "c\n");
    repo.add("c.txt");
    repo.commit_at("mainline", 1_000_000_200);

    repo.git_dated(
        &["merge", "--no-ff", "side", "-m", "Merge branch side"],
        1_000_000_300,
    );

    let hist = repo.open_history(10).expect("merge history");
    let summaries: Vec<&str> = hist
        .rows
        .iter()
        .map(|commit| commit.summary.as_str())
        .collect();
    assert_eq!(summaries, ["Merge branch side", "mainline", "side", "base"]);
}

/// `main` has `a.txt=base` and `keep.txt=same`. `other` has `a.txt=other`
/// and the same `keep.txt`. HEAD is back on `main`.
fn repo_with_diverged_a_txt() -> Repo {
    let repo = Repo::init_named("diverge");
    repo.write("a.txt", "base");
    repo.write("keep.txt", "same");
    repo.add("a.txt");
    repo.add("keep.txt");
    repo.commit("base");
    repo.git(&["branch", "other"]);
    repo.git(&["checkout", "other"]);
    repo.write("a.txt", "other");
    repo.add("a.txt");
    repo.commit("other tip");
    repo.git(&["checkout", "main"]);
    repo
}

/// After `switch_branch`, HEAD is attached to `name`, that row is the only
/// current branch and sorts first, and the latest commit is that branch tip.
fn assert_switched_to(repo: &Repo, name: &str) -> Vec<Branch> {
    let expected_ref = format!("refs/heads/{name}");
    assert_eq!(
        repo.git(&["symbolic-ref", "--quiet", "HEAD"]),
        expected_ref,
        "HEAD must be attached to {name}"
    );

    let info = repo.info();
    assert_eq!(info.head, Head::Branch(name.to_owned()));

    let rows = branches(&repo.git, &repo.root, &info.head)
        .unwrap_or_else(|error| panic!("branches after switching to {name}: {error}"));
    assert!(
        rows.first()
            .is_some_and(|row| row.current && row.name == name),
        "current branch {name} must sort first, got {rows:?}"
    );
    assert_eq!(
        rows.iter().filter(|row| row.current).count(),
        1,
        "one current branch, got {rows:?}"
    );

    let tip = repo.git(&["rev-parse", &expected_ref]);
    let detail = latest_commit(&repo.git, &repo.root, &info.head)
        .unwrap_or_else(|error| panic!("latest commit on {name}: {error}"))
        .unwrap_or_else(|| panic!("latest commit on {name} must be Some"));
    assert_eq!(detail.oid, tip);
    rows
}

/// A refused switch is git's own failure: [`GitError::Command`], not
/// `Rejected` or `NotARepository`. The command line includes `name` and
/// never `--force`. Stderr stays English because the library sets `LC_ALL=C`.
fn assert_command_failure(error: GitError, name: &str) -> String {
    let display = error.to_string();
    match error {
        GitError::Command {
            command, stderr, ..
        } => {
            assert!(
                display.contains(name) || command.contains(name),
                "branch name {name} missing from `{display}` / `{command}`"
            );
            assert!(!command.contains("--force"), "{command}");
            assert!(!display.contains("--force"), "{display}");
            stderr
        }
        GitError::Rejected { .. } => panic!("expected Command, got Rejected: {display}"),
        GitError::NotARepository(path) => {
            panic!(
                "expected Command, got NotARepository({}): {display}",
                path.display()
            )
        }
        other => panic!("expected Command, got {other:?}: {display}"),
    }
}

/// Git's stderr from the switch.
fn switch_ok(repo: &Repo, name: &str) -> String {
    switch_branch(&repo.git, &repo.root, name)
        .unwrap_or_else(|error| panic!("switch to {name} must succeed, got {error}"))
}

#[test]
fn switch_attaches_head_and_lists_the_branch_first() {
    let repo = Repo::with_commit();
    repo.git(&["branch", "feature/foo"]);
    switch_ok(&repo, "feature/foo");

    let rows = assert_switched_to(&repo, "feature/foo");
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0].name, "feature/foo");
    assert!(rows[0].current, "{rows:?}");
    assert_eq!(rows[1].name, "main");
    assert!(!rows[1].current, "{rows:?}");
}

/// Git 2.15 to 2.22 switch with `git checkout <name> --`, which would make a
/// new local branch from a remote one of that name. Only a local branch is
/// switched to.
#[test]
fn old_git_switch_refuses_a_remote_only_branch() {
    let repo = Repo::with_commit();
    repo.git(&["branch", "feature/foo"]);
    repo.git(&["update-ref", "refs/remotes/origin/remote-only", "HEAD"]);
    repo.git(&["config", "remote.origin.url", "/nowhere"]);
    repo.git(&[
        "config",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    let old = Git {
        version: GitVersion::parse("git version 2.15.0").expect("version"),
        ..repo.git.clone()
    };

    switch_branch(&old, &repo.root, "feature/foo").expect("a local branch");
    assert_switched_to(&repo, "feature/foo");
    let error = switch_branch(&old, &repo.root, "remote-only").expect_err("remote only");
    assert!(error.to_string().contains("does not exist"), "{error}");
    assert_eq!(
        repo.git(&["branch", "--list", "remote-only"]),
        "",
        "a local branch was made from the remote one"
    );
    assert_switched_to(&repo, "feature/foo");
}

#[test]
fn switch_refuses_to_overwrite_a_dirty_file() {
    let repo = repo_with_diverged_a_txt();
    repo.write("a.txt", "dirty");

    let error = switch_branch(&repo.git, &repo.root, "other").expect_err("overlapping dirty file");
    let stderr = assert_command_failure(error, "other");
    assert!(
        stderr.contains("would be overwritten"),
        "english overwrite refusal, got {stderr}"
    );

    assert_eq!(fs::read(repo.root.join("a.txt")).expect("a.txt"), b"dirty");
    // `Repo::git` trims, which would hide the leading space in porcelain.
    // An empty index diff and a worktree diff keep the edit unstaged.
    assert_eq!(repo.git(&["diff", "--cached", "--", "a.txt"]), "");
    let diff = repo.git(&["diff", "--", "a.txt"]);
    assert!(diff.contains("-base"), "{diff}");
    assert!(diff.contains("+dirty"), "{diff}");
    assert_eq!(
        repo.git(&["symbolic-ref", "--quiet", "HEAD"]),
        "refs/heads/main"
    );
}

#[test]
fn switch_carries_an_unrelated_edit() {
    let repo = repo_with_diverged_a_txt();
    let other_tip = repo.git(&["rev-parse", "refs/heads/other"]);
    repo.write("keep.txt", "edited");

    switch_ok(&repo, "other");
    assert_switched_to(&repo, "other");
    assert_eq!(
        fs::read(repo.root.join("keep.txt")).expect("keep.txt"),
        b"edited"
    );
    assert_eq!(repo.git(&["diff", "--cached", "--", "keep.txt"]), "");
    let diff = repo.git(&["diff", "--", "keep.txt"]);
    assert!(diff.contains("-same"), "{diff}");
    assert!(diff.contains("+edited"), "{diff}");
    assert_eq!(fs::read(repo.root.join("a.txt")).expect("a.txt"), b"other");

    let info = repo.info();
    let detail = latest_commit(&repo.git, &repo.root, &info.head)
        .expect("latest commit")
        .expect("other has a commit");
    assert_eq!(detail.oid, other_tip);
}

#[test]
fn switch_refuses_a_branch_open_in_another_worktree() {
    let repo = Repo::with_commit();
    repo.git(&["branch", "topic"]);
    let linked = repo.add_linked_worktree(&["topic"]);

    let error = switch_branch(&repo.git, &repo.root, "topic").expect_err("worktree lock");
    let stderr = assert_command_failure(error, "topic");
    assert!(
        stderr.contains("already used by worktree"),
        "english worktree refusal, got {stderr}"
    );
    assert_eq!(
        repo.git(&["symbolic-ref", "--quiet", "HEAD"]),
        "refs/heads/main"
    );
    assert_eq!(
        repo.git_at(&linked, &["symbolic-ref", "--quiet", "HEAD"]),
        "refs/heads/topic"
    );
}

/// `git branch -- -switch` is rejected. `refs/heads/-switch` is still a real
/// branch. Git 2.23 and later switch to it. Older git has only `checkout`,
/// which would read the name as an option, so the switch is refused before
/// git runs and `HEAD` stays where it was.
#[test]
fn switch_to_a_dash_named_branch_attaches_head_or_is_refused_on_old_git() {
    // (case, the version the client is told, or None for the real one)
    const CASES: [(&str, Option<&str>); 2] = [
        ("git 2.22, which has no switch", Some("git version 2.22.0")),
        ("the git that runs the tests", None),
    ];
    let repo = Repo::with_commit();
    repo.git(&["update-ref", "refs/heads/-switch", "HEAD"]);
    let before = repo.git(&["symbolic-ref", "--quiet", "HEAD"]);
    for case @ (_, told) in CASES {
        let mut git = repo.git.clone();
        if let Some(told) = told {
            git.version = GitVersion::parse(told).expect("version");
        }
        let result = switch_branch(&git, &repo.root, "-switch");
        if git.version.numbers() < (2, 23, 0) {
            assert!(
                matches!(result, Err(GitError::Rejected { .. })),
                "{case:?}: {result:?}"
            );
            assert_eq!(
                repo.git(&["symbolic-ref", "--quiet", "HEAD"]),
                before,
                "{case:?}"
            );
            continue;
        }
        result.unwrap_or_else(|error| panic!("{case:?}: {error}"));
        assert_eq!(
            repo.git(&["symbolic-ref", "--quiet", "HEAD"]),
            "refs/heads/-switch",
            "{case:?}"
        );
        assert_eq!(
            repo.info().head,
            Head::Branch("-switch".to_owned()),
            "{case:?}"
        );
        assert_switched_to(&repo, "-switch");
    }
}

/// A branch is deleted only by who agreed to what is lost with it now. What
/// is on another branch, a remote or a tag is not lost.
#[test]
fn a_branch_is_deleted_only_after_agreeing_to_what_is_lost() {
    // (case, the branch, git commands run on main, commits that would be lost)
    const CASES: [(&str, &str, &[&[&str]], u64); 17] = [
        ("merged", "topic", &[&["merge", "topic"]], 0),
        (
            "in another branch",
            "topic",
            &[&["branch", "topic-2", "topic"]],
            0,
        ),
        (
            "in a branch inside a folder",
            "topic",
            &[&["branch", "kept/topic", "topic"]],
            0,
        ),
        ("tagged", "topic", &[&["tag", "keep", "topic"]], 0),
        (
            "pushed, with no upstream",
            "topic",
            &[&["update-ref", "refs/remotes/origin/topic", "topic"]],
            0,
        ),
        ("nowhere else", "topic", &[], 2),
        (
            "its first commit elsewhere",
            "topic",
            &[&["branch", "topic-2", "topic~1"]],
            1,
        ),
        (
            "only in a stash",
            "topic",
            &[&["update-ref", "refs/stash", "topic"]],
            2,
        ),
        (
            "only in a bisect",
            "topic",
            &[&["update-ref", "refs/bisect/bad", "topic"]],
            2,
        ),
        (
            "only in the backup of filter-branch",
            "topic",
            &[&["update-ref", "refs/original/refs/heads/topic", "topic"]],
            2,
        ),
        (
            "only in a prefetch",
            "topic",
            &[&["update-ref", "refs/prefetch/remotes/origin/topic", "topic"]],
            2,
        ),
        (
            "only in another tool's ref",
            "topic",
            &[&["update-ref", "refs/jj/keep/topic", "topic"]],
            2,
        ),
        (
            "only in ORIG_HEAD",
            "topic",
            &[&["update-ref", "ORIG_HEAD", "topic"]],
            2,
        ),
        (
            "only under a detached HEAD",
            "topic",
            &[&["checkout", "--detach", "topic"]],
            2,
        ),
        (
            "main has no commits",
            "topic",
            &[
                &["symbolic-ref", "HEAD", "refs/heads/empty"],
                &["branch", "-D", "main"],
            ],
            3,
        ),
        ("a name like an option", "-D", &[], 2),
        ("a name git reads as the previous branch", "-", &[], 2),
    ];
    for case @ (_, name, setup, lost) in CASES {
        let repo = Repo::with_commit();
        let branch = format!("refs/heads/{name}");
        let commit_on_it = |message| {
            repo.git(&["checkout", "--detach", &branch]);
            repo.commit(message);
            repo.git(&["update-ref", &branch, "HEAD"]);
            repo.git(&["checkout", "main"]);
        };
        repo.git(&["update-ref", &branch, "HEAD"]);
        commit_on_it("one");
        commit_on_it("two");
        let tip = repo.git(&["rev-parse", &branch]);
        repo.git(&[
            "config",
            &format!("branch.{name}.description"),
            "kept with it",
        ]);
        for args in setup {
            repo.git(args);
        }
        let delete = |agreed| delete_branch(&repo.git, &repo.root, name, agreed);
        let left = || repo.git(&["for-each-ref", &branch]);

        let deletion = Deletion {
            name: name.to_owned(),
            tip: tip.clone(),
            lost,
        };
        let on_another_commit = Deletion {
            tip: repo.git(&["rev-parse", &format!("{branch}~1")]),
            ..deletion.clone()
        };
        let losing_more = Deletion {
            lost: lost + 1,
            ..deletion.clone()
        };
        for agreed in [None, Some(&on_another_commit), Some(&losing_more)] {
            match delete(agreed) {
                Err(GitError::NotAgreed(asked)) => assert_eq!(asked, deletion, "{case:?}"),
                other => panic!("{case:?}, agreed to {agreed:?}: {other:?}"),
            }
            assert_ne!(left(), "", "{case:?}: deleted without agreeing");
        }
        assert_eq!(delete(Some(&deletion)).expect(name), tip, "{case:?}");
        assert_eq!(left(), "", "{case:?}: still there");
        let config = fs::read_to_string(repo.root.join(".git/config")).expect("config");
        assert!(!config.contains("kept with it"), "{case:?}: {config}");
        assert!(
            matches!(delete(None), Err(GitError::Rejected { .. })),
            "{case:?}: a branch that is gone"
        );
    }
}

/// A branch that is checked out stays, and says where instead of asking.
#[test]
fn a_checked_out_branch_is_not_deleted() {
    let repo = Repo::with_commit();
    let linked = repo.add_linked_worktree(&["-b", "topic"]);
    repo.commit("only on main");
    repo.commit_in(&linked, "only on topic");
    for name in ["main", "topic"] {
        let error = delete_branch(&repo.git, &repo.root, name, None).expect_err(name);
        assert!(
            matches!(&error, GitError::Rejected { stderr, .. } if stderr.contains("is checked out at")),
            "{name:?}: {error:?}"
        );
        repo.git(&["rev-parse", "--verify", &format!("refs/heads/{name}")]);
    }
}

/// The detached tip still verifies, so `inspect` returns the repository.
/// The parent object is gone, and that failure belongs to the history calls.
#[test]
fn a_detached_head_opens_when_its_history_is_broken() {
    let repo = Repo::init_named("detached-missing-parent");
    repo.commit("parent");
    repo.commit("child");
    let parent = repo.git(&["rev-parse", "HEAD~1"]);
    repo.git(&["checkout", "--detach", "HEAD"]);
    let tip = repo.git(&["rev-parse", "HEAD"]);
    assert!(tip.len() > SHORT_OID_LEN, "{tip}");
    repo.remove_loose_object(&parent);
    assert_eq!(
        repo.git(&["rev-parse", "--verify", "HEAD"]),
        tip,
        "HEAD must still resolve after the parent object is removed"
    );

    let info =
        inspect(&repo.git, &repo.root).expect("detached repository opens without walking parents");
    assert_eq!(info.root, repo.canonical());
    assert_eq!(info.name, "detached-missing-parent");
    assert_eq!(
        info.head,
        Head::Detached {
            short_oid: tip[..SHORT_OID_LEN].to_owned(),
        }
    );

    let tips = [GraphTip {
        name: "HEAD".to_owned(),
        oid: tip.clone(),
        color: 0,
        principal: true,
        current: true,
    }];
    let graphed = branch_graph(&repo.git, &info.root, &tips, 10)
        .expect_err("history graph fails independently of inspect");
    assert_history_failure_stays_off_the_open(&graphed);

    // Counting `main` walks the missing parent too; listing it does not.
    let listed = branches(&repo.git, &info.root, &info.head).expect("branch list");
    let listed: Vec<_> = listed
        .iter()
        .map(|branch| (branch.name.as_str(), branch.oid.as_deref()))
        .collect();
    assert_eq!(listed, [("main", Some(tip.as_str()))]);
    let counted = count_commits(&repo.git, &info.root, &tip);
    assert!(
        matches!(counted, Err(GitError::Command { .. })),
        "{counted:?}"
    );
}

/// git prints nothing for a date it cannot read, and digits no `i64` holds
/// for a huge one or a committer date before 1970. Everything that reads the
/// commit still does.
#[test]
fn a_commit_with_an_unusable_date_still_opens() {
    let repo = Repo::init_named("dates");
    let tree = repo.git(&["write-tree"]);
    for date in ["", "soon +0000", "99999999999999999999 +0000", "-10 +0000"] {
        let object = format!(
            "tree {tree}\nauthor cthulhu <cthulhu@example.invalid> {date}\n\
             committer cthulhu <cthulhu@example.invalid> {date}\n\nAwaken\n"
        );
        let oid = repo.hash_commit_literally(object.as_bytes());
        repo.git(&["update-ref", "refs/heads/main", &oid]);

        let info = repo.assert_single_commit(&oid, "Awaken");
        let (git, root) = (&repo.git, &info.root);
        for (read, result) in [
            ("the branch list", branches(git, root, &info.head).map(drop)),
            (
                "the latest commit",
                latest_commit(git, root, &info.head).map(drop),
            ),
            ("Home's card", glance(git, root).map(drop)),
            ("the hover", commit_hover(git, root, &oid).map(drop)),
        ] {
            assert!(result.is_ok(), "{read}, date {date:?}: {result:?}");
        }
    }
}

/// Git lists a Latin-1 name with U+FFFD. Asking for that lossy name matches
/// no file, so the patch must say why instead of "No line changes." A name
/// that really holds U+FFFD is valid UTF-8 and keeps its patch. macOS rejects
/// the Latin-1 name at creation (`Illegal byte sequence`).
#[cfg(target_os = "linux")]
#[test]
fn only_a_name_git_lists_lossy_is_said_to_be_not_utf8() {
    use std::os::unix::ffi::OsStrExt;

    use cthulhu_git::git::{FileView, file_diff};

    const NOT_UTF8: &str =
        "File name is not valid UTF-8. Open the repository in a terminal to see its changes.";
    // (case, name on disk, notice). The Latin-1 name is listed as
    // `caf\u{FFFD}.txt`, which no file on disk holds.
    let cases: [(&str, &[u8], Option<&str>); 2] = [
        ("latin-1", b"caf\xe9.txt", Some(NOT_UTF8)),
        ("a real U+FFFD", "fffd-\u{FFFD}.txt".as_bytes(), None),
    ];
    let repo = Repo::init_named("names");
    for (_, name, ..) in cases {
        fs::write(repo.root.join(OsStr::from_bytes(name)), "hola\n").expect("write");
    }
    repo.git(&["add", "-A"]);
    repo.commit("names");
    let oid = repo.git(&["rev-parse", "HEAD"]);
    for case @ (_, name, notice) in cases {
        let listed = String::from_utf8_lossy(name);
        let diff = file_diff(&repo.git, &repo.root, &oid, &listed, None).expect("diff");
        match &diff {
            &FileView::Notice(said) => assert_eq!(Some(said), notice, "{case:?}"),
            FileView::Texts { new, .. } => {
                assert_eq!((notice, new.as_str()), (None, "hola\n"), "{case:?}");
            }
            FileView::Excerpt { .. } => panic!("{case:?}: {diff:?}"),
        }
    }
}
