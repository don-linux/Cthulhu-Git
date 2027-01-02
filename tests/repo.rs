//! `inspect`, history, branches, remotes and what was pushed to them, the
//! glance, the hover and the patch, fetch, pull and switch against real
//! temporary repositories and the system git.

#[path = "common/mod.rs"]
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use cthulhu_git::git::{
    Branch, CommitFile, CommitStats, Divergence, FileView, GitError, Head, HistoryGraph, Person,
    Remote, RepoInfo, SHORT_OID_LEN, Upstream, branch_graph, branches, commit_hover, count_commits,
    fetch, file_diff, glance, head_commit_oid, inspect, is_on_remote, latest_commit, pull_ff_only,
    remotes, switch_branch,
};

type Fixture = common::TempRepo;

impl Fixture {
    fn new() -> Self {
        Self::in_scratch("cthulhu-repo-", "cthulhu-demo")
    }

    fn init() -> Self {
        Self::new().on_main(&["init"])
    }

    fn with_commit() -> Self {
        let fixture = Self::init();
        fixture.write("README.md", "Ph'nglui mglw'nafh\n");
        fixture.git(&["add", "README.md"]);
        fixture.git(&["commit", "-m", "Awaken"]);
        fixture
    }

    fn write(&self, relative: &str, contents: &str) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("parent dir");
        fs::write(path, contents).expect("write");
    }

    /// `git args` in this repository, isolated from the user's config.
    fn command(&self, args: &[&str]) -> Command {
        let mut command = common::git_command(&self.git.path, self.tmp.path(), &self.root);
        command.args(args);
        command
    }

    fn git(&self, args: &[&str]) -> String {
        common::trimmed_stdout(common::git_output(&mut self.command(args), args))
    }

    /// A clone of this repository, with `main` tracking it.
    fn clone_local(&self) -> Self {
        let local = Self::in_scratch("cthulhu-pull-", "local");
        let origin = self.root.to_str().expect("utf8 origin");
        self.git(&[
            "clone",
            "--",
            origin,
            local.root.to_str().expect("utf8 local"),
        ]);
        // Without an identity a pull that merged or rebased would stop before writing anything, and pass.
        local.git(&["config", "user.name", "cthulhu"]);
        local.git(&["config", "user.email", "cthulhu@example.invalid"]);
        local
    }

    fn canonical_root(&self) -> PathBuf {
        dunce::canonicalize(&self.root).expect("canonical root")
    }

    fn inspect_at(&self, path: &Path) -> Result<RepoInfo, GitError> {
        inspect(&self.git, path)
    }

    fn inspect(&self) -> RepoInfo {
        self.inspect_at(&self.root).expect("inspect")
    }

    /// What the window reads first when it opens this repository.
    fn open_branches(&self) -> (RepoInfo, Vec<Branch>) {
        let info = self.inspect();
        let listed = branches(&self.git, &info.root, &info.head).expect("branches");
        (info, listed)
    }

    fn commit(&self, message: &str) {
        self.git(&["commit", "--allow-empty", "-m", message]);
    }

    fn commit_at(&self, message: &str, date: &str) {
        let args = ["commit", "--allow-empty", "-m", message];
        let mut command = self.command(&args);
        command
            .env("GIT_AUTHOR_DATE", date)
            .env("GIT_COMMITTER_DATE", date);
        common::git_output(&mut command, &args);
    }

    fn history(&self, limit: usize) -> HistoryGraph {
        let info = self.inspect();
        common::opened_history(&self.git, &info.root, &info.head, limit).expect("history")
    }
}

/// Both sides of a change, whole.
fn texts(old: &str, new: &str) -> FileView {
    FileView::Texts {
        old: old.to_owned(),
        new: new.to_owned(),
    }
}

#[test]
fn pull_fast_forwards_a_branch_behind_its_upstream() {
    let origin = Fixture::with_commit();
    let local = origin.clone_local();
    origin.write("README.md", "origin moved\n");
    origin.git(&["commit", "-am", "origin"]);

    pull_ff_only(&local.git, &local.root).expect("fast-forward pull");
    let tip = origin.git(&["rev-parse", "HEAD"]);
    for name in ["HEAD", "origin/main"] {
        assert_eq!(local.git(&["rev-parse", name]), tip, "{name:?}");
    }
}

#[test]
fn fetch_updates_the_tracking_ref_git_names_as_upstream() {
    let origin = Fixture::with_commit();
    origin.git(&["branch", "other"]);
    let local = origin.clone_local();
    // `%(upstream:short)` is now `team/origin/main`: splitting it at the first
    // `/` would fetch from a remote called `team`.
    local.git(&["remote", "rename", "origin", "team/origin"]);
    // git's upstream is the first `merge` value; `--get` would read the last.
    local.git(&["config", "--add", "branch.main.merge", "refs/heads/other"]);
    origin.commit("origin ahead");

    fetch(&local.git, &local.root, "main").expect("fetch");
    assert_eq!(
        local.git(&["rev-parse", "refs/remotes/team/origin/main"]),
        origin.git(&["rev-parse", "main"])
    );

    // A branch with no upstream, or a local one, has nothing to fetch: the
    // client says so instead of running a fetch.
    local.git(&["branch", "lonely"]);
    local.git(&["branch", "--track", "local", "main"]);
    for branch in ["lonely", "local"] {
        let error = fetch(&local.git, &local.root, branch).expect_err(branch);
        assert!(
            matches!(&error, GitError::Rejected { command, .. } if command == "git fetch"),
            "{branch:?}: {error:?}"
        );
    }
}

#[test]
fn divergent_pull_with_rebase_config_does_not_rewrite_head() {
    let origin = Fixture::init();
    origin.write("README.md", "base\n");
    origin.git(&["add", "README.md"]);
    origin.git(&["commit", "-m", "base"]);

    let local = origin.clone_local();
    origin.write("README.md", "origin moved\n");
    origin.git(&["add", "README.md"]);
    origin.git(&["commit", "-m", "origin"]);
    local.write("README.md", "local moved\n");
    local.git(&["add", "README.md"]);
    local.git(&["commit", "-m", "local"]);
    local.git(&["config", "pull.rebase", "true"]);
    local.git(&["config", "branch.main.rebase", "true"]);

    let head = local.git(&["rev-parse", "HEAD"]);
    let error = pull_ff_only(&local.git, &local.root).expect_err("divergent pull");
    assert!(
        matches!(error, GitError::Command { .. }),
        "pull must fail without rewriting, got {error:?}"
    );
    assert_eq!(local.git(&["rev-parse", "HEAD"]), head);
    let git_dir = local.root.join(".git");
    assert!(!git_dir.join("rebase-merge").exists());
    assert!(!git_dir.join("rebase-apply").exists());
    assert!(!git_dir.join("MERGE_HEAD").exists());
}

/// A merge with an unresolved conflict, or a rebase stopped on one, still
/// opens and reads its history. Pull and switch fail with git's own error
/// and leave HEAD where it was.
#[test]
fn a_half_finished_merge_or_rebase_opens_and_does_not_move() {
    // (the command that stops halfway, what it leaves in .git)
    let cases = [
        (["merge", "--no-edit", "other"], "MERGE_HEAD"),
        (["rebase", "--merge", "other"], "rebase-merge"),
    ];
    for case @ (stop, marker) in cases {
        let local = Fixture::with_commit().clone_local();
        local.git(&["checkout", "-b", "other"]);
        local.write("README.md", "other\n");
        local.git(&["commit", "-am", "other"]);
        local.git(&["checkout", "main"]);
        local.write("README.md", "main\n");
        local.git(&["commit", "-am", "main"]);
        let stopped = local.command(&stop).output().expect("run git");
        assert!(!stopped.status.success(), "{case:?}: git did not stop");
        assert!(local.root.join(".git").join(marker).exists(), "{case:?}");
        let head = local.git(&["rev-parse", "HEAD"]);

        let (info, _) = local.open_branches();
        latest_commit(&local.git, &info.root, &info.head).expect("latest commit");
        assert!(!local.history(10).rows.is_empty(), "{case:?}: no history");
        for (command, result) in [
            (
                "switch",
                switch_branch(&local.git, &local.root, "other").map(drop),
            ),
            ("pull", pull_ff_only(&local.git, &local.root)),
        ] {
            assert!(
                matches!(&result, Err(GitError::Command { stderr, .. }) if !stderr.is_empty()),
                "{case:?} {command}: {result:?}"
            );
        }
        assert_eq!(local.git(&["rev-parse", "HEAD"]), head, "{case:?}");
        assert!(local.root.join(".git").join(marker).exists(), "{case:?}");
    }
}

#[test]
fn branch_repository_reports_name_root_and_branch() {
    let fixture = Fixture::with_commit();
    let info = fixture.inspect();
    assert_eq!(info.name, "cthulhu-demo");
    assert_eq!(info.root, fixture.canonical_root());
    assert_eq!(info.head, Head::Branch("main".to_owned()));
}

#[test]
fn branch_names_with_slashes_are_kept() {
    let fixture = Fixture::with_commit();
    fixture.git(&["checkout", "-b", "feature/necronomicon"]);
    assert_eq!(
        fixture.inspect().head,
        Head::Branch("feature/necronomicon".to_owned())
    );
}

#[test]
fn detached_head_reports_short_oid() {
    let fixture = Fixture::with_commit();
    let oid = fixture.git(&["rev-parse", "HEAD"]);
    fixture.git(&["checkout", "--detach", "HEAD"]);
    assert_eq!(
        fixture.inspect().head,
        Head::Detached {
            short_oid: oid[..SHORT_OID_LEN].to_owned()
        }
    );
}

#[test]
fn empty_repository_is_unborn() {
    let fixture = Fixture::init();
    assert_eq!(fixture.inspect().head, Head::Unborn("main".to_owned()));
}

#[test]
fn subdirectory_resolves_the_parent_root() {
    let fixture = Fixture::with_commit();
    fixture.write("docs/rlyeh/guide.md", "# Guide\n");
    let info = fixture
        .inspect_at(&fixture.root.join("docs/rlyeh"))
        .expect("inspect subdirectory");
    assert_eq!(info.root, fixture.canonical_root());
    assert_eq!(info.name, "cthulhu-demo");
}

/// A folder with no work tree says which folder to pick instead.
#[test]
fn a_folder_without_a_work_tree_is_not_opened() {
    let plain = Fixture::new();
    let repo = Fixture::with_commit();
    let separate = Fixture::new();
    let gitdir = separate.tmp.path().join("separate.git");
    let gitdir = gitdir.to_str().expect("utf-8 temp path");
    separate.git(&["init", "--separate-git-dir", gitdir]);
    // (folder, git's own files, words of the message)
    let cases = [
        (plain.root.clone(), false, "is not inside a Git repository"),
        (
            repo.root.join(".git"),
            true,
            "Pick the folder that contains .git",
        ),
        (
            repo.root.join(".git/refs"),
            true,
            "Pick the folder that contains .git",
        ),
        (
            PathBuf::from(gitdir),
            true,
            "Pick the folder that contains .git",
        ),
    ];
    for case @ (folder, inside_git_dir, words) in &cases {
        let error = repo.inspect_at(folder).expect_err("opened");
        let kind_ok = if *inside_git_dir {
            matches!(error, GitError::InsideGitDir(_))
        } else {
            matches!(error, GitError::NotARepository(_))
        };
        assert!(kind_ok, "{case:?}: {error:?}");
        assert!(error.to_string().contains(words), "{case:?}: {error}");
    }
}

/// A deleted recent repository is the common missing path.
#[test]
fn file_or_missing_path_is_not_a_directory() {
    let fixture = Fixture::new();
    fixture.write("notes.txt", "The stars are right\n");
    for case in ["notes.txt", "does-not-exist"] {
        let path = fixture.root.join(case);
        let error = fixture.inspect_at(&path).expect_err(case);
        assert!(
            matches!(&error, GitError::NotADirectory(got) if *got == path),
            "{case:?}: {error:?}"
        );
    }
}

#[test]
fn history_lists_newest_first_with_full_oid() {
    let fixture = Fixture::with_commit();
    fixture.commit("Dream in R'lyeh");
    fixture.commit("Rise from the sea\n\nThe body is not part of the summary.");
    let head = fixture.git(&["rev-parse", "HEAD"]);

    let history = fixture.history(100);
    let summaries: Vec<_> = history
        .rows
        .iter()
        .map(|commit| commit.summary.as_str())
        .collect();
    assert_eq!(
        summaries,
        ["Rise from the sea", "Dream in R'lyeh", "Awaken"]
    );
    assert!(!history.truncated);

    let latest = history.rows.first().expect("latest commit");
    assert_eq!(latest.oid, head);
}

#[test]
fn history_is_truncated_at_the_limit() {
    let fixture = Fixture::with_commit();
    fixture.commit("Second");
    fixture.commit("Third");

    let history = fixture.history(2);
    assert_eq!(history.rows.len(), 2);
    assert!(history.truncated);
    assert_eq!(history.rows[0].summary, "Third");

    assert!(!fixture.history(3).truncated);
}

#[test]
fn history_follows_a_detached_head() {
    let fixture = Fixture::with_commit();
    fixture.commit("Second");
    fixture.git(&["checkout", "--detach", "HEAD~1"]);
    let summaries: Vec<_> = fixture
        .history(10)
        .rows
        .into_iter()
        .map(|commit| commit.summary)
        .collect();
    assert_eq!(summaries, ["Awaken"]);
}

#[test]
fn empty_repository_has_empty_history() {
    let fixture = Fixture::init();
    assert_eq!(fixture.history(10), HistoryGraph::default());
}

#[test]
fn unborn_repository_lists_its_branch_and_has_no_commit_detail() {
    let fixture = Fixture::init();
    let (info, listed) = fixture.open_branches();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "main");
    assert!(listed[0].current);
    assert_eq!(listed[0].oid, None);
    assert_eq!(listed[0].committer_time, None);
    assert_eq!(listed[0].upstream, Upstream::None);
    assert_eq!(
        latest_commit(&fixture.git, &info.root, &info.head).expect("detail"),
        None
    );
}

#[test]
fn branches_report_their_tips_and_ahead_behind() {
    let fixture = Fixture::with_commit();
    fixture.git(&["branch", "feature"]);
    fixture.git(&["checkout", "feature"]);
    fixture.commit("Second\n\nThe body is not part of the summary.");
    fixture.git(&["branch", "--set-upstream-to=main"]);

    let (info, listed) = fixture.open_branches();
    assert_eq!(listed.len(), 2);

    let feature = &listed[0];
    assert_eq!(feature.name, "feature");
    assert!(feature.current);
    assert_eq!(
        feature.upstream,
        Upstream::Tracking {
            name: "main".to_owned(),
            remote: false,
            ahead: 1,
            behind: 0,
        }
    );

    let main = &listed[1];
    assert_eq!(main.name, "main");
    assert!(!main.current);
    assert_eq!(main.upstream, Upstream::None);
    for (branch, commits) in [(feature, 2), (main, 1)] {
        let oid = branch.oid.as_deref().expect("a tip");
        let counted = count_commits(&fixture.git, &info.root, oid);
        assert_eq!(counted.expect("count"), commits, "{}", branch.name);
    }
    assert!(feature.committer_time.is_some());
    assert!(main.committer_time.is_some());

    let detail = latest_commit(&fixture.git, &info.root, &info.head)
        .expect("detail")
        .expect("commit");
    assert_eq!(detail.oid, fixture.git(&["rev-parse", "HEAD"]));
    assert_eq!(detail.author.name, "cthulhu");
    assert_eq!(detail.author.email, "cthulhu@example.invalid");
    assert_eq!(detail.co_authors, [] as [cthulhu_git::git::Person; 0]);
    assert!(
        detail
            .message
            .starts_with("Second\n\nThe body is not part of the summary."),
        "{:?}",
        detail.message
    );
    let expected_date = fixture.git(&[
        "log",
        "-1",
        "--date=format-local:%Y-%m-%d %H:%M",
        "--format=%ad",
    ]);
    assert_eq!(detail.authored_at, expected_date);
}

/// Many tips counted together have the counts git gives each one alone.
#[test]
fn tips_counted_together_match_git_rev_list_count() {
    // (parents by number, from 1; seconds after the first). Commit 6 is
    // dated before its parents, 7 joins three, 8 starts another history.
    const HISTORY: [(&[usize], u32); 10] = [
        (&[], 100),
        (&[1], 200),
        (&[1], 300),
        (&[2, 3], 400),
        (&[3], 500),
        (&[4, 5], 50),
        (&[6, 5, 2], 600),
        (&[], 700),
        (&[7, 8], 800),
        (&[8], 900),
    ];
    let fixture = Fixture::init();
    let mut stream = Vec::new();
    for (index, (parents, seconds)) in HISTORY.iter().enumerate() {
        let mark = index + 1;
        stream.push(format!(
            "commit refs/heads/c{mark}\nmark :{mark}\ncommitter cthulhu <c@example.invalid> {} +0000\ndata 1\nc",
            1_700_000_000 + seconds
        ));
        for (nth, parent) in parents.iter().enumerate() {
            let how = if nth == 0 { "from" } else { "merge" };
            stream.push(format!("{how} :{parent}"));
        }
    }
    stream.push(String::new());
    fixture.fast_import(stream.join("\n").as_bytes());
    let tips: Vec<String> = fixture
        .git(&["for-each-ref", "--format=%(objectname)", "refs/heads"])
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(tips.len(), HISTORY.len());
    let cut = fixture.git(&["rev-parse", "c4"]);

    // (case, the commit a shallow clone stops at)
    for case @ (_, shallow) in [("whole", None), ("shallow", Some(cut.as_str()))] {
        if let Some(shallow) = shallow {
            fs::write(fixture.root.join(".git/shallow"), format!("{shallow}\n"))
                .expect("shallow file");
        }
        let mut counted = Vec::new();
        cthulhu_git::git::count_each(&fixture.git, &fixture.root, &tips, |oid, count| {
            counted.push((oid.to_owned(), count.expect("a count").to_string()));
            true
        });
        let expected: Vec<(String, String)> = tips
            .iter()
            .map(|tip| (tip.clone(), fixture.git(&["rev-list", "--count", tip])))
            .collect();
        assert_eq!(counted, expected, "{case:?}");
    }
}

#[test]
fn graph_and_latest_commit_read_co_author_trailers() {
    let fixture = Fixture::with_commit();
    fixture.commit(
        "Seal the vault\n\nCo-authored-by: Body Mention <body@miskatonic.test>\n\
         opens a body paragraph, which is not the trailer block.\n\n\
         Co-authored-by: Ada Voss <ada@miskatonic.test>\n\
         Co-authored-by: cthulhu <old-address@example.invalid>\n\
         Co-authored-by: Ada Voss <ADA@miskatonic.test>",
    );

    let info = fixture.inspect();
    let graph = fixture.history(10);
    let sealed = graph
        .rows
        .iter()
        .find(|row| row.summary == "Seal the vault")
        .expect("sealed row");
    assert_eq!(sealed.author.name, "cthulhu");
    assert_eq!(sealed.author.email, "cthulhu@example.invalid");
    assert_eq!(sealed.author.aliases, ["old-address@example.invalid"]);
    assert_eq!(
        sealed.co_authors,
        [Person::new("Ada Voss", "ada@miskatonic.test")]
    );
    let awaken = graph
        .rows
        .iter()
        .find(|row| row.summary == "Awaken")
        .expect("awaken row");
    assert_eq!(awaken.co_authors, [] as [cthulhu_git::git::Person; 0]);
    assert_eq!(awaken.author.aliases, [] as [std::string::String; 0]);

    let detail = latest_commit(&fixture.git, &info.root, &info.head)
        .expect("detail")
        .expect("commit");
    assert_eq!(detail.co_authors, sealed.co_authors);
    assert_eq!(detail.author, sealed.author);
}

#[test]
fn commit_hover_reads_the_message_dates_and_short_stat() {
    let fixture = Fixture::with_commit();
    fixture.write(
        "README.md",
        "Ph'nglui mglw'nafh\nCthulhu R'lyeh\nwgah'nagl fhtagn\n",
    );
    fixture.write("notes/one.md", "one\n");
    fixture.git(&["add", "-A"]);
    fixture.git(&[
        "commit",
        "-m",
        "Chant\n\nLonger body.\n\nCo-authored-by: Ada Voss <ada@miskatonic.test>",
    ]);
    let info = fixture.inspect();
    let oid = fixture.git(&["rev-parse", "HEAD"]);
    let hover = commit_hover(&fixture.git, &info.root, &oid).expect("hover");
    assert_eq!(hover.oid, oid);
    assert_eq!(hover.author.name, "cthulhu");
    assert_eq!(
        hover.co_authors,
        [Person::new("Ada Voss", "ada@miskatonic.test")]
    );
    assert!(hover.message.starts_with("Chant\n\nLonger body."));
    assert!(!hover.message.ends_with('\n'));
    assert_eq!(
        hover.stats,
        Some(CommitStats {
            files: 2,
            insertions: 3,
            deletions: 0,
        })
    );
    let unix: i64 = fixture
        .git(&["log", "-1", "--format=%at"])
        .parse()
        .expect("unix");
    assert_eq!(hover.authored_unix, unix);

    let empty_oid = {
        fixture.commit("Nothing changes");
        fixture.git(&["rev-parse", "HEAD"])
    };
    let empty = commit_hover(&fixture.git, &info.root, &empty_oid).expect("empty commit");
    assert_eq!(empty.stats, None);

    // An option-shaped hash must never reach git: `--output` writes a file.
    let written = info.root.join("written");
    let option = format!("--output={}", written.display());
    assert!(commit_hover(&fixture.git, &info.root, &option).is_err());
    assert!(file_diff(&fixture.git, &info.root, &option, "README.md", None).is_err());
    assert!(!written.exists(), "git show ran with {option}");
}

#[test]
fn commit_hover_reads_a_root_commit_a_merge_and_an_annotated_tag() {
    let fixture = Fixture::with_commit();
    // A user's `log.showRoot=false` must not hide the root commit's files
    // or its patch.
    fixture.git(&["config", "log.showRoot", "false"]);
    let info = fixture.inspect();
    let root = fixture.git(&["rev-parse", "HEAD"]);
    fixture.git(&["tag", "-a", "v1,0", "-m", "annotated", &root]);

    let hover = commit_hover(&fixture.git, &info.root, &root).expect("root");
    assert_eq!(hover.tags, ["v1,0".to_owned()]);
    // A tag lookup that fails leaves the hover without its tags, not without
    // the commit.
    #[cfg(unix)]
    {
        let wrapper = fixture.tmp.path().join("tagless-git");
        common::write_executable(
            &wrapper,
            &format!(
                "#!/bin/sh\n\
                 case \" $* \" in\n\
                 *\" for-each-ref \"*) echo 'fatal: refs unreadable' >&2; exit 128 ;;\n\
                 esac\n\
                 exec {} \"$@\"\n",
                common::sh_quote(&fixture.git.path)
            ),
        );
        let git = cthulhu_git::git::Git {
            path: wrapper,
            version: fixture.git.version.clone(),
        };
        let tagless = commit_hover(&git, &info.root, &root).expect("a hover without tags");
        assert_eq!(tagless.oid, root);
        assert_eq!(tagless.tags, [] as [String; 0]);
    }
    assert_eq!(
        hover.files,
        [CommitFile {
            path: "README.md".to_owned(),
            previous: None,
            insertions: Some(1),
            deletions: Some(0),
        }]
    );
    let diff = file_diff(&fixture.git, &info.root, &root, "README.md", None).expect("patch");
    assert_eq!(diff, texts("", "Ph'nglui mglw'nafh\n"));

    fixture.git(&["checkout", "-b", "topic"]);
    fixture.write("topic.txt", "from the topic\n");
    fixture.git(&["add", "topic.txt"]);
    fixture.git(&["commit", "-m", "topic work"]);
    fixture.git(&["checkout", "main"]);
    fixture.git(&["merge", "--no-ff", "-m", "Merge topic", "topic"]);
    let merge = fixture.git(&["rev-parse", "HEAD"]);
    // `off` would hide a merge's files, and `combined` the lines of its patch.
    for shown in ["separate", "off", "combined"] {
        fixture.git(&["config", "log.diffMerges", shown]);
        let merged = commit_hover(&fixture.git, &info.root, &merge).expect("merge");
        assert!(
            merged.files.iter().any(|file| file.path == "topic.txt"),
            "{shown:?}: {:?}",
            merged.files
        );
        assert!(
            merged.stats.is_some_and(|stats| stats.files >= 1),
            "{shown:?}"
        );
        assert_eq!(merged.tags, [] as [std::string::String; 0], "{shown:?}");
        let diff = file_diff(&fixture.git, &info.root, &merge, "topic.txt", None).expect("patch");
        assert_eq!(diff, texts("", "from the topic\n"), "{shown:?}");
    }
}

#[test]
fn remotes_are_listed_in_config_order() {
    let fixture = Fixture::with_commit();
    let info = fixture.inspect();
    assert_eq!(
        remotes(&fixture.git, &info.root).expect("none"),
        [] as [cthulhu_git::git::Remote; 0]
    );

    fixture.git(&[
        "remote",
        "add",
        "origin",
        "git@github.com:don-linux/Cthulhu-Git.git",
    ]);
    fixture.git(&[
        "remote",
        "add",
        "my.fork",
        "https://github.com/someone/fork.git",
    ]);
    let listed = remotes(&fixture.git, &info.root).expect("remotes");
    assert_eq!(
        listed,
        [
            Remote {
                name: "origin".to_owned(),
                url: "git@github.com:don-linux/Cthulhu-Git.git".to_owned(),
            },
            Remote {
                name: "my.fork".to_owned(),
                url: "https://github.com/someone/fork.git".to_owned(),
            },
        ]
    );

    // A config git cannot read is an error, not a repository without remotes.
    let config = info.root.join(".git").join("config");
    let mut text = fs::read_to_string(&config).expect("config");
    text.push_str("not a config line\n");
    fs::write(&config, text).expect("broken config");
    let error = remotes(&fixture.git, &info.root).expect_err("a broken config");
    assert!(matches!(error, GitError::Command { .. }), "{error:?}");
}

/// What the window goes by to link a commit to GitHub.
#[test]
fn a_commit_is_on_a_remote_once_one_of_its_branches_reaches_it() {
    let origin = Fixture::with_commit();
    let cloned = origin.git(&["rev-parse", "HEAD"]);
    let local = origin.clone_local();
    // Nothing was pushed to this one, whatever its name starts with.
    let url = origin.root.to_str().expect("utf8 origin");
    local.git(&["remote", "add", "origin-too", url]);
    local.commit("not pushed");
    let new = local.git(&["rev-parse", "HEAD"]);
    let on = |oid: &str, remote: &str| {
        is_on_remote(&local.git, &local.root, oid, remote).expect("is_on_remote")
    };
    for case @ (oid, remote, expected) in [
        (&cloned, "origin", true),
        (&new, "origin", false),
        (&cloned, "origin-too", false),
    ] {
        assert_eq!(on(oid, remote), expected, "{case:?}");
    }

    // On a branch that is not the upstream of `main`, and no longer its tip.
    local.commit("pushed after it");
    local.git(&["push", "origin", "main:topic"]);
    for case @ (remote, expected) in [("origin", true), ("origin-too", false)] {
        assert_eq!(on(&new, remote), expected, "after the push: {case:?}");
    }

    for refused in ["--all", "main", ""] {
        let answer = is_on_remote(&local.git, &local.root, refused, "origin");
        assert!(
            matches!(answer, Err(GitError::Rejected { .. })),
            "{refused:?}: {answer:?}"
        );
    }
}

#[test]
fn graph_authors_follow_the_mailmap() {
    let fixture = Fixture::with_commit();
    fixture.write(
        ".mailmap",
        "Great Old One <great@rlyeh.test> cthulhu <cthulhu@example.invalid>\n",
    );
    let graph = fixture.history(10);
    assert_eq!(graph.rows[0].author.name, "Great Old One");
    assert_eq!(graph.rows[0].author.email, "great@rlyeh.test");
    // The recorded address stays as an alias, for avatars and for folding.
    assert_eq!(graph.rows[0].author.aliases, ["cthulhu@example.invalid"]);

    fixture.commit("Rise\n\nCo-authored-by: cthulhu <cthulhu@example.invalid>");
    let graph = fixture.history(10);
    let risen = graph
        .rows
        .iter()
        .find(|row| row.summary == "Rise")
        .expect("rise row");
    assert!(
        risen.co_authors.is_empty(),
        "the mailmapped author is not their own co-author: {:?}",
        risen.co_authors
    );
}

#[test]
fn graph_shows_where_a_branch_leaves_main() {
    let fixture = Fixture::init();
    fixture.commit_at("Awaken", "2020-01-01T00:00:00");
    fixture.git(&["checkout", "-b", "feature"]);
    fixture.commit_at("Feature", "2020-01-02T00:00:00");
    fixture.git(&["checkout", "main"]);
    fixture.commit_at("On main", "2020-01-03T00:00:00");

    let (info, listed) = fixture.open_branches();
    let tips = common::sidebar_tips(&listed, |_| true, None);
    let graph = branch_graph(&fixture.git, &info.root, &tips, 100).expect("graph");

    let main = graph
        .rows
        .iter()
        .find(|row| row.branches.iter().any(|branch| branch.name == "main"))
        .expect("main tip");
    let feature = graph
        .rows
        .iter()
        .find(|row| row.branches.iter().any(|branch| branch.name == "feature"))
        .expect("feature tip");
    assert_eq!(main.oid, fixture.git(&["rev-parse", "main"]));
    assert_eq!(main.commit_lane, 0);
    assert_eq!(main.commit_color, 0);
    assert_eq!(feature.oid, fixture.git(&["rev-parse", "feature"]));
    assert_eq!(feature.commit_lane, 1);
    assert_eq!(feature.commit_color, 2);
    assert!(
        feature
            .traces
            .iter()
            .any(|trace| trace.from_lane.is_none() && trace.to_lane == Some(0))
    );

    let feature_at = graph
        .rows
        .iter()
        .position(|row| row.summary == "Feature")
        .expect("feature row");
    assert_eq!(graph.rows[feature_at + 1].summary, "Awaken");
    assert_eq!(graph.rows[feature_at + 1].commit_lane, 0);
    assert_eq!(
        graph.rows[feature_at + 1].branches,
        [] as [cthulhu_git::git::GraphBranch; 0]
    );

    let limited = branch_graph(&fixture.git, &info.root, &tips, 1).expect("limited graph");
    assert!(limited.truncated);
    assert_eq!(limited.rows.len(), 1);
    assert_eq!(limited.rows[0].summary, "On main");

    let empty = branch_graph(&fixture.git, &info.root, &[], 10).expect("no tips");
    assert_eq!(empty.rows, [] as [cthulhu_git::git::GraphRow; 0]);
}

#[test]
fn a_newer_feature_joins_main_instead_of_taking_its_lane() {
    let fixture = Fixture::init();
    fixture.commit_at("Base", "2020-01-01T00:00:00");
    fixture.git(&["branch", "feature"]);
    fixture.commit_at("On main", "2020-01-02T00:00:00");
    fixture.git(&["checkout", "feature"]);
    fixture.commit_at("On feature", "2020-01-03T00:00:00");
    fixture.git(&["checkout", "main"]);

    let (info, listed) = fixture.open_branches();
    let feature_time = listed
        .iter()
        .find(|branch| branch.name == "feature")
        .and_then(|branch| branch.committer_time);
    let main_time = listed
        .iter()
        .find(|branch| branch.name == "main")
        .and_then(|branch| branch.committer_time);
    assert!(feature_time > main_time);

    let tips = common::sidebar_tips(&listed, |_| true, None);
    assert!(
        tips.iter()
            .any(|tip| tip.name == "main" && tip.principal && tip.color == 0)
    );
    let graph = branch_graph(&fixture.git, &info.root, &tips, 20).expect("graph");
    let main_row = graph
        .rows
        .iter()
        .find(|row| row.branches.iter().any(|branch| branch.name == "main"))
        .expect("main");
    let feature_row = graph
        .rows
        .iter()
        .find(|row| row.branches.iter().any(|branch| branch.name == "feature"))
        .expect("feature");
    assert_eq!(main_row.commit_lane, 0);
    assert_eq!(main_row.commit_color, 0);
    assert_eq!(feature_row.commit_lane, 1);
    assert_ne!(feature_row.commit_color, 0);

    let base = graph
        .rows
        .iter()
        .find(|row| row.summary == "Base")
        .expect("base");
    assert_eq!(base.commit_lane, 0);
    assert_eq!(base.commit_color, 0);
    assert!(base.traces.iter().any(|trace| {
        trace.from_lane == Some(feature_row.commit_lane) && trace.to_lane.is_none()
    }));
}

#[test]
fn detached_head_stays_on_the_graph() {
    let fixture = Fixture::with_commit();
    fixture.commit("Second");
    fixture.git(&["checkout", "--detach", "HEAD~1"]);

    let (info, listed) = fixture.open_branches();
    assert!(listed.iter().all(|branch| !branch.current));
    let head = head_commit_oid(&fixture.git, &info.root).expect("head oid");
    assert_eq!(head, fixture.git(&["rev-parse", "HEAD"]));
    let tips = common::sidebar_tips(&listed, |_| true, Some(&head));
    // main is still checked, so it keeps the blue lane. Detached HEAD stays
    // on the graph beside it.
    assert!(
        tips.iter()
            .any(|tip| tip.name == "main" && tip.principal && tip.color == 0)
    );
    assert!(
        tips.iter()
            .any(|tip| tip.name == "HEAD" && !tip.principal && tip.current)
    );
    let graph = branch_graph(&fixture.git, &info.root, &tips, 10).expect("graph");
    assert!(
        graph
            .rows
            .iter()
            .any(|row| row.branches.iter().any(|branch| branch.name == "main"))
    );
    assert!(
        graph
            .rows
            .iter()
            .any(|row| row.branches.iter().any(|branch| branch.name == "HEAD"))
    );
}

const CHILD_TARGET_VAR: &str = "CTHULHU_TEST_INSPECT_TARGET";

/// Re-runs this test binary with `GIT_DIR` set in the child only, so the
/// test process environment is never mutated.
#[test]
fn inherited_git_dir_does_not_redirect_inspection() {
    let target = Fixture::with_commit();
    target.git(&["checkout", "-b", "feature/necronomicon"]);
    let decoy = Fixture::with_commit();
    decoy.git(&["checkout", "-b", "decoy"]);

    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    let output = Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "child_inspects_target_from_env",
            "--include-ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_TARGET_VAR, &target.root)
        .env("GIT_DIR", decoy.root.join(".git"))
        .env("GIT_WORK_TREE", &decoy.root)
        .output()
        .expect("spawn child test");

    common::child::assert_child_ok(&output, "inherited GIT_DIR");
}

#[test]
#[ignore = "helper run by inherited_git_dir_does_not_redirect_inspection"]
fn child_inspects_target_from_env() {
    let Some(target) = std::env::var_os(CHILD_TARGET_VAR) else {
        return;
    };
    assert!(
        std::env::var_os("GIT_DIR").is_some(),
        "parent must set GIT_DIR"
    );

    let target = Path::new(&target);
    let root = dunce::canonicalize(target).expect("canonical");
    common::assert_opens(target, &root, "feature/necronomicon");
}

#[test]
fn glance_reads_the_branch_the_subject_and_the_divergence() {
    let repo = Fixture::init();
    repo.commit("base");
    repo.git(&["checkout", "-b", "feature"]);
    repo.commit("feature work");
    repo.git(&["checkout", "main"]);
    repo.commit("main tip");
    repo.git(&["checkout", "feature"]);
    repo.git(&["branch", "--set-upstream-to=main"]);

    let glance = glance(&repo.git, &repo.root).expect("glance");
    assert_eq!(glance.head, Head::Branch("feature".to_owned()));
    let latest = glance.latest.expect("commit");
    assert_eq!(latest.subject, "feature work");
    assert!(
        is_local_stamp(&latest.when),
        "when {:?} is not YYYY-MM-DD HH:MM",
        latest.when
    );
    assert_eq!(
        glance.upstream,
        Some(Divergence {
            ahead: 1,
            behind: 1
        })
    );
}

#[test]
fn glance_on_an_unborn_branch_has_no_commit_or_upstream() {
    let repo = Fixture::init();
    let glance = glance(&repo.git, &repo.root).expect("glance");
    assert_eq!(glance.head, Head::Unborn("main".to_owned()));
    assert!(glance.latest.is_none());
    assert!(glance.upstream.is_none());
}

#[test]
fn glance_without_an_upstream_leaves_that_line_empty() {
    let repo = Fixture::with_commit();
    let glance = glance(&repo.git, &repo.root).expect("glance");
    assert_eq!(glance.head, Head::Branch("main".to_owned()));
    assert_eq!(glance.latest.expect("commit").subject, "Awaken");
    assert!(glance.upstream.is_none());
}

/// `%(refname:short)` prints `heads/v1` and `heads/HEAD` when those names are
/// ambiguous, and git refuses a revision that is also the name of a file in
/// the work tree unless `--` follows it. The repository must still open,
/// under the real branch names, and Home must still count the divergence.
#[test]
fn a_branch_whose_name_or_hash_is_also_a_tag_head_or_file_still_opens() {
    let repo = Fixture::with_commit();
    repo.git(&["tag", "v1"]);
    repo.git(&["branch", "v1"]);
    // `git branch HEAD` refuses the name. The ref can still exist.
    repo.git(&["update-ref", "refs/heads/HEAD", "HEAD"]);
    repo.git(&["branch", "tracked"]);
    repo.git(&["branch", "--set-upstream-to=tracked"]);
    let tip = repo.git(&["rev-parse", "HEAD"]);
    for name in [tip.as_str(), "HEAD...@{upstream}"] {
        repo.write(name, "a file, not a revision\n");
    }
    assert_eq!(
        glance(&repo.git, &repo.root).expect("glance").upstream,
        Some(Divergence {
            ahead: 0,
            behind: 0
        })
    );

    let (info, listed) = repo.open_branches();
    let names: Vec<&str> = listed.iter().map(|branch| branch.name.as_str()).collect();
    assert!(names.contains(&"main"), "{names:?}");
    assert!(names.contains(&"v1"), "{names:?}");
    assert!(names.contains(&"HEAD"), "{names:?}");
    assert!(names.iter().all(|name| !name.contains('/')), "{names:?}");

    let oid = repo.git(&["rev-parse", "HEAD"]);
    let hover = commit_hover(&repo.git, &info.root, &oid).expect("hover");
    assert!(hover.tags.iter().any(|tag| tag == "v1"), "{:?}", hover.tags);
    assert!(
        hover.tags.iter().all(|tag| !tag.starts_with("tags/")),
        "{:?}",
        hover.tags
    );
}

/// The patch of one file holds that file's lines and no other file's.
#[test]
fn a_file_patch_holds_only_that_files_lines() {
    let repo = Fixture::init();
    repo.write("old.txt", "one\ntwo\n");
    repo.git(&["add", "old.txt"]);
    repo.git(&["commit", "-m", "add"]);
    repo.git(&["mv", "old.txt", "new.txt"]);
    repo.write("new.txt", "one\nthree\n");
    repo.git(&["add", "new.txt"]);
    repo.git(&["commit", "-m", "rename"]);
    let renamed = repo.git(&["rev-parse", "HEAD"]);
    repo.write("fx", "a\nb\n");
    repo.git(&["add", "fx"]);
    repo.git(&["commit", "-m", "file"]);
    repo.git(&["rm", "-q", "fx"]);
    repo.write("fx/y", "y1\ny2\n");
    repo.git(&["add", "fx/y"]);
    repo.git(&["commit", "-m", "folder"]);
    let foldered = repo.git(&["rev-parse", "HEAD"]);
    let lines: Vec<_> = (1..=40).map(|line| line.to_string()).collect();
    let forty = format!("{}\n", lines.join("\n"));
    repo.write("mv", &forty);
    repo.git(&["add", "mv"]);
    repo.git(&["commit", "-m", "file to move"]);
    repo.git(&["rm", "-q", "mv"]);
    repo.write("mv/mv", &forty.replace("\n40\n", "\nforty\n"));
    repo.git(&["add", "mv/mv"]);
    repo.git(&["commit", "-m", "into its own folder"]);
    let moved_in = repo.git(&["rev-parse", "HEAD"]);
    repo.write("big", &forty);
    repo.git(&["add", "big"]);
    repo.git(&["commit", "-m", "big file"]);
    repo.git(&["mv", "big", "moved"]);
    repo.write("moved", &forty.replace("\n20\n", "\ntwenty\n"));
    repo.git(&["add", "moved"]);
    repo.git(&["commit", "-m", "rename big"]);
    let renamed_big = repo.git(&["rev-parse", "HEAD"]);
    // With copies on, git lists a copy as a rename of its source unless told
    // to look for renames only.
    repo.git(&["config", "diff.renames", "copies"]);
    repo.write("base", &forty);
    repo.git(&["add", "base"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("clone", &forty);
    repo.write("base", &format!("{forty}extra\n"));
    repo.git(&["add", "base", "clone"]);
    repo.git(&["commit", "-m", "copy"]);
    let copied = repo.git(&["rev-parse", "HEAD"]);
    let info = repo.inspect();
    let clone_previous = commit_hover(&repo.git, &info.root, &copied)
        .expect("hover")
        .files
        .into_iter()
        .find(|file| file.path == "clone")
        .expect("clone is listed")
        .previous;
    repo.git(&["config", "diff.renames", "false"]);
    let moved_previous = commit_hover(&repo.git, &info.root, &renamed_big)
        .expect("hover")
        .files
        .into_iter()
        .find(|file| file.path == "moved")
        .expect("moved is listed")
        .previous;
    assert_eq!(
        moved_previous.as_deref(),
        Some("big"),
        "the hover lists a rename whatever diff.renames says"
    );

    let (last_changed, middle_changed) = (
        forty.replace("\n40\n", "\nforty\n"),
        forty.replace("\n20\n", "\ntwenty\n"),
    );
    // (case, diff.renames, commit, path, previous, old text, new text)
    let cases = [
        (
            "the new path alone is a brand new file",
            "copies",
            &renamed,
            "new.txt",
            None,
            "",
            "one\nthree\n",
        ),
        (
            "a rename includes the old path",
            "copies",
            &renamed,
            "new.txt",
            Some("old.txt"),
            "one\ntwo\n",
            "one\nthree\n",
        ),
        (
            "a file a folder replaced",
            "copies",
            &foldered,
            "fx",
            None,
            "a\nb\n",
            "",
        ),
        (
            "a file in the folder that replaced a file",
            "copies",
            &foldered,
            "fx/y",
            None,
            "",
            "y1\ny2\n",
        ),
        (
            "a copy, with the previous path the hover listed",
            "copies",
            &copied,
            "clone",
            clone_previous.as_deref(),
            "",
            &forty,
        ),
        (
            "a file renamed into a folder of its own name",
            "copies",
            &moved_in,
            "mv/mv",
            Some("mv"),
            &forty,
            &last_changed,
        ),
        (
            "a rename the hover listed, with renames off in the config",
            "false",
            &renamed_big,
            "moved",
            moved_previous.as_deref(),
            &forty,
            &middle_changed,
        ),
    ];
    for (case, renames, oid, path, previous, old, new) in cases {
        repo.git(&["config", "diff.renames", renames]);
        let view = file_diff(&repo.git, &info.root, oid, path, previous).expect(case);
        assert_eq!(view, texts(old, new), "{case:?}");
    }
}

/// A file too long to compare whole still shows its change, with a few lines
/// around it.
#[test]
fn a_file_too_long_to_compare_whole_comes_as_an_excerpt() {
    let repo = Fixture::init();
    // (case, file before the change; the change adds a last line)
    let cases = [
        ("too many lines", "short\n".repeat(50_001)),
        (
            "too many bytes",
            format!("{}\n", "x".repeat(99)).repeat(90_000),
        ),
        (
            "a line too long to lay out",
            format!("{}\n", "y".repeat(20_000)),
        ),
    ];
    for (case, before) in cases {
        repo.write("long.txt", &before);
        repo.git(&["add", "long.txt"]);
        repo.commit("before");
        repo.write("long.txt", &format!("{before}the change\n"));
        repo.git(&["add", "long.txt"]);
        repo.commit("after");
        let oid = repo.git(&["rev-parse", "HEAD"]);
        let view = file_diff(&repo.git, &repo.root, &oid, "long.txt", None).expect(case);
        let FileView::Excerpt { old, new, .. } = view else {
            panic!("{case:?}: compared whole");
        };
        assert_eq!(new, format!("{old}the change\n"), "{case:?}");
        assert!(old.starts_with("@@ -"), "{case:?}: it does not say where");
        assert!(old.lines().count() < 10, "{case:?}: more than an excerpt");
    }
}

/// A submodule has no lines to show: its patch names it as one, whatever
/// `diff.submodule` asks git to print. One that `.gitmodules` asks to ignore
/// is listed like any other.
#[test]
fn a_submodule_change_is_named() {
    let repo = Fixture::init();
    repo.write(
        ".gitmodules",
        "[submodule \"module\"]\n\tpath = module\n\turl = ./module\n\tignore = all\n",
    );
    repo.git(&["add", ".gitmodules"]);
    repo.git(&["commit", "-m", "file"]);
    let point_at = |oid: &str, message: &str| {
        let entry = format!("160000,{oid},module");
        repo.git(&["update-index", "--add", "--cacheinfo", &entry]);
        repo.git(&["commit", "-m", message]);
        repo.git(&["rev-parse", "HEAD"])
    };
    let added = point_at(&repo.git(&["rev-parse", "HEAD"]), "add a submodule");
    let moved = point_at(&added, "move the submodule");
    repo.git(&["rm", "-q", "--cached", "module"]);
    repo.write("module/file.txt", "copied in\n");
    repo.git(&["add", "module/file.txt"]);
    repo.git(&["commit", "-m", "a folder in place of the submodule"]);
    let replaced = repo.git(&["rev-parse", "HEAD"]);
    let info = repo.inspect();

    let cases = [
        ("a submodule added", &added),
        ("a submodule moved to another commit", &moved),
        ("a submodule a folder replaced", &replaced),
    ];
    for format in ["short", "log", "diff"] {
        repo.git(&["config", "diff.submodule", format]);
        for (case, oid) in cases {
            let hover = commit_hover(&repo.git, &info.root, oid).expect(case);
            assert!(
                hover.files.iter().any(|file| file.path == "module"),
                "{case:?}: {:?}",
                hover.files
            );
            let diff = file_diff(&repo.git, &info.root, oid, "module", None).expect(case);
            assert_eq!(
                diff,
                FileView::Notice("Submodule update."),
                "{case:?} with diff.submodule={format}"
            );
        }
    }
}

fn is_local_stamp(stamp: &str) -> bool {
    let bytes = stamp.as_bytes();
    bytes.len() == 16
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b' '
        && bytes[13] == b':'
}
