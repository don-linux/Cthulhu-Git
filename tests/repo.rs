//! `inspect` against real temporary repositories and the system git.

#[path = "common/mod.rs"]
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use cthulhu_git::git::{
    CommitFile, CommitStats, DiffKind, Divergence, Git, GitError, GraphCandidate, GraphTip, Head,
    HistoryGraph, Person, Remote, RepoInfo, SHORT_OID_LEN, Upstream, branch_graph, branches,
    commit_hover, file_diff, glance, graph_tips, head_commit_oid, inspect, latest_commit,
    pull_ff_only, remotes, switch_branch,
};
use tempfile::TempDir;

struct Fixture {
    tmp: TempDir,
    root: PathBuf,
    git: Git,
}

impl Fixture {
    fn new() -> Self {
        let git = common::hermetic_git();
        let tmp = TempDir::with_prefix("cthulhu-repo-").expect("temp dir");
        let root = tmp.path().join("cthulhu-demo");
        fs::create_dir(&root).expect("repo dir");
        Self { tmp, root, git }
    }

    fn init() -> Self {
        let fixture = Self::new();
        fixture.git(&["init"]);
        fixture.git(&["symbolic-ref", "HEAD", "refs/heads/main"]);
        fixture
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
        #[expect(
            clippy::disallowed_methods,
            reason = "this program is not git; repository commands are built in git::exec"
        )]
        let mut command = Command::new(&self.git.path);
        command
            .current_dir(&self.root)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE");
        without_user_git_config(&mut command, self.tmp.path());
        command.args(args);
        command
    }

    fn git(&self, args: &[&str]) -> String {
        let output = self.command(args).output().expect("run git");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout)
            .expect("utf8")
            .trim()
            .to_owned()
    }

    /// A clone of this repository, with `main` tracking it.
    fn clone_local(&self) -> Self {
        let tmp = TempDir::with_prefix("cthulhu-pull-").expect("temp dir");
        let root = tmp.path().join("local");
        let origin = self.root.to_str().expect("utf8 origin");
        let local = root.to_str().expect("utf8 local");
        let cloned = self
            .command(&["clone", "--", origin, local])
            .output()
            .expect("clone");
        assert!(
            cloned.status.success(),
            "clone failed: {}",
            String::from_utf8_lossy(&cloned.stderr)
        );
        let local = Self {
            tmp,
            root,
            git: self.git.clone(),
        };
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

    fn commit(&self, message: &str) {
        self.git(&["commit", "--allow-empty", "-m", message]);
    }

    fn commit_at(&self, message: &str, date: &str) {
        #[expect(
            clippy::disallowed_methods,
            reason = "this program is not git; repository commands are built in git::exec"
        )]
        let mut command = Command::new(&self.git.path);
        command
            .current_dir(&self.root)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE");
        without_user_git_config(&mut command, self.tmp.path());
        command
            .env("GIT_AUTHOR_DATE", date)
            .env("GIT_COMMITTER_DATE", date)
            .args(["commit", "--allow-empty", "-m", message]);
        let output = command.output().expect("run git");
        assert!(
            output.status.success(),
            "commit {message:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn history(&self, limit: usize) -> HistoryGraph {
        let info = self.inspect();
        let listed = branches(&self.git, &info.root, &info.head).expect("branches");
        let candidates: Vec<GraphCandidate<'_>> = listed
            .iter()
            .map(|branch| GraphCandidate {
                name: &branch.name,
                oid: branch.oid.as_deref(),
                current: branch.current,
                committer_time: branch.committer_time,
                checked: branch.current,
            })
            .collect();
        let detached = match &info.head {
            Head::Detached { .. } => Some(head_commit_oid(&self.git, &info.root).expect("head")),
            _ => None,
        };
        let tips = graph_tips(&candidates, detached.as_deref());
        branch_graph(&self.git, &info.root, &tips, limit).expect("graph")
    }
}

fn without_user_git_config(command: &mut Command, scratch: &Path) {
    common::isolate(command, scratch);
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

        let info = local.inspect();
        branches(&local.git, &info.root, &info.head).expect("branches");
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
    assert_eq!(&latest.oid[..SHORT_OID_LEN], &head[..SHORT_OID_LEN]);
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
    let info = fixture.inspect();
    let listed = branches(&fixture.git, &info.root, &info.head).expect("branches");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "main");
    assert!(listed[0].current);
    assert_eq!(listed[0].commit_count, 0);
    assert_eq!(listed[0].oid, None);
    assert_eq!(listed[0].committer_time, None);
    assert_eq!(listed[0].upstream, Upstream::None);
    assert_eq!(
        latest_commit(&fixture.git, &info.root, &info.head).expect("detail"),
        None
    );
}

#[test]
fn branches_report_commit_counts_and_ahead_behind() {
    let fixture = Fixture::with_commit();
    fixture.git(&["branch", "feature"]);
    fixture.git(&["checkout", "feature"]);
    fixture.commit("Second\n\nThe body is not part of the summary.");
    fixture.git(&["branch", "--set-upstream-to=main"]);

    let info = fixture.inspect();
    let listed = branches(&fixture.git, &info.root, &info.head).expect("branches");
    assert_eq!(listed.len(), 2);

    let feature = &listed[0];
    assert_eq!(feature.name, "feature");
    assert!(feature.current);
    assert_eq!(feature.commit_count, 2);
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
    assert_eq!(main.commit_count, 1);
    assert_eq!(main.upstream, Upstream::None);
    assert!(feature.oid.is_some());
    assert_ne!(feature.oid, main.oid);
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
    let listed = branches(&fixture.git, &info.root, &info.head).expect("branches");
    let graph = branch_graph(&fixture.git, &info.root, &tips_of(&listed), 10).expect("graph");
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
    assert!(
        diff.lines
            .iter()
            .any(|line| line.kind == DiffKind::Added && line.text.contains("Ph'nglui")),
        "{diff:?}"
    );

    fixture.git(&["checkout", "-b", "topic"]);
    fixture.write("topic.txt", "from the topic\n");
    fixture.git(&["add", "topic.txt"]);
    fixture.git(&["commit", "-m", "topic work"]);
    fixture.git(&["checkout", "main"]);
    fixture.git(&["merge", "--no-ff", "-m", "Merge topic", "topic"]);
    let merge = fixture.git(&["rev-parse", "HEAD"]);
    let merged = commit_hover(&fixture.git, &info.root, &merge).expect("merge");
    assert!(
        merged.files.iter().any(|file| file.path == "topic.txt"),
        "{:?}",
        merged.files
    );
    assert!(merged.stats.is_some_and(|stats| stats.files >= 1));
    assert_eq!(merged.tags, [] as [std::string::String; 0]);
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
}

#[test]
fn graph_authors_follow_the_mailmap() {
    let fixture = Fixture::with_commit();
    fixture.write(
        ".mailmap",
        "Great Old One <great@rlyeh.test> cthulhu <cthulhu@example.invalid>\n",
    );
    let info = fixture.inspect();
    let listed = branches(&fixture.git, &info.root, &info.head).expect("branches");
    let graph = branch_graph(&fixture.git, &info.root, &tips_of(&listed), 10).expect("graph");
    assert_eq!(graph.rows[0].author.name, "Great Old One");
    assert_eq!(graph.rows[0].author.email, "great@rlyeh.test");
    // The recorded address stays as an alias, for avatars and for folding.
    assert_eq!(graph.rows[0].author.aliases, ["cthulhu@example.invalid"]);

    fixture.commit("Rise\n\nCo-authored-by: cthulhu <cthulhu@example.invalid>");
    let listed = branches(&fixture.git, &info.root, &info.head).expect("branches");
    let graph = branch_graph(&fixture.git, &info.root, &tips_of(&listed), 10).expect("graph");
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

fn tips_of(listed: &[cthulhu_git::git::Branch]) -> Vec<GraphTip> {
    let candidates: Vec<GraphCandidate<'_>> = listed
        .iter()
        .map(|branch| GraphCandidate {
            name: branch.name.as_str(),
            oid: branch.oid.as_deref(),
            current: branch.current,
            committer_time: branch.committer_time,
            checked: true,
        })
        .collect();
    graph_tips(&candidates, None)
}

#[test]
fn graph_shows_where_a_branch_leaves_main() {
    let fixture = Fixture::init();
    fixture.commit_at("Awaken", "2020-01-01T00:00:00");
    fixture.git(&["checkout", "-b", "feature"]);
    fixture.commit_at("Feature", "2020-01-02T00:00:00");
    fixture.git(&["checkout", "main"]);
    fixture.commit_at("On main", "2020-01-03T00:00:00");

    let info = fixture.inspect();
    let listed = branches(&fixture.git, &info.root, &info.head).expect("branches");
    let tips = tips_of(&listed);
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

    let info = fixture.inspect();
    let listed = branches(&fixture.git, &info.root, &info.head).expect("branches");
    let feature_time = listed
        .iter()
        .find(|branch| branch.name == "feature")
        .and_then(|branch| branch.committer_time);
    let main_time = listed
        .iter()
        .find(|branch| branch.name == "main")
        .and_then(|branch| branch.committer_time);
    assert!(feature_time > main_time);

    let tips = tips_of(&listed);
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

    let info = fixture.inspect();
    let listed = branches(&fixture.git, &info.root, &info.head).expect("branches");
    assert!(listed.iter().all(|branch| !branch.current));
    let head = head_commit_oid(&fixture.git, &info.root).expect("head oid");
    assert_eq!(head, fixture.git(&["rev-parse", "HEAD"]));
    let candidates: Vec<GraphCandidate<'_>> = listed
        .iter()
        .map(|branch| GraphCandidate {
            name: branch.name.as_str(),
            oid: branch.oid.as_deref(),
            current: branch.current,
            committer_time: branch.committer_time,
            checked: true,
        })
        .collect();
    let tips = graph_tips(&candidates, Some(head.as_str()));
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

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "child failed:\n{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("1 passed"), "child did not run:\n{stdout}");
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

    let git = common::hermetic_git();
    let info = inspect(&git, Path::new(&target)).expect("inspect target");
    assert_eq!(info.root, dunce::canonicalize(&target).expect("canonical"));
    assert_eq!(info.head, Head::Branch("feature/necronomicon".to_owned()));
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
/// ambiguous. The repository must still open, under the real branch names.
#[test]
fn a_branch_that_shares_its_name_with_a_tag_or_head_still_opens() {
    let repo = Fixture::with_commit();
    repo.git(&["tag", "v1"]);
    repo.git(&["branch", "v1"]);
    // `git branch HEAD` refuses the name. The ref can still exist.
    repo.git(&["update-ref", "refs/heads/HEAD", "HEAD"]);

    let info = repo.inspect();
    let listed = branches(&repo.git, &info.root, &info.head).expect("branches");
    let names: Vec<&str> = listed.iter().map(|branch| branch.name.as_str()).collect();
    assert!(names.contains(&"main"), "{names:?}");
    assert!(names.contains(&"v1"), "{names:?}");
    assert!(names.contains(&"HEAD"), "{names:?}");
    assert!(names.iter().all(|name| !name.contains('/')), "{names:?}");
    let v1 = listed
        .iter()
        .find(|branch| branch.name == "v1")
        .expect("v1");
    assert!(v1.commit_count >= 1, "{v1:?}");

    let oid = repo.git(&["rev-parse", "HEAD"]);
    let hover = commit_hover(&repo.git, &info.root, &oid).expect("hover");
    assert!(hover.tags.iter().any(|tag| tag == "v1"), "{:?}", hover.tags);
    assert!(
        hover.tags.iter().all(|tag| !tag.starts_with("tags/")),
        "{:?}",
        hover.tags
    );
}

/// A clone can track a bare repository that carries its own hook. Fetch must
/// refuse that folder instead of running the hook.
#[cfg(unix)]
#[test]
fn fetch_refuses_a_bare_repository_and_does_not_run_its_hook() {
    use cthulhu_git::git::fetch;
    use std::os::unix::fs::PermissionsExt;

    let origin = Fixture::with_commit();
    let bare = origin.tmp.path().join("vendored.git");
    origin.git(&[
        "clone",
        "--bare",
        "--",
        origin.root.to_str().expect("utf8"),
        bare.to_str().expect("utf8"),
    ]);
    for (key, value) in [
        ("branch.main.remote", "origin"),
        ("branch.main.merge", "refs/heads/main"),
        ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
    ] {
        #[expect(
            clippy::disallowed_methods,
            reason = "this program is not git; repository commands are built in git::exec"
        )]
        let mut command = Command::new(&origin.git.path);
        command.current_dir(&bare);
        without_user_git_config(&mut command, origin.tmp.path());
        command.args(["config", key, value]);
        let output = command.output().expect("config");
        assert!(output.status.success(), "{key}");
    }
    let marker = origin.tmp.path().join("hook-ran");
    let hook = bare.join("hooks/reference-transaction");
    fs::write(&hook, format!("#!/bin/sh\ntouch {}\n", marker.display())).expect("hook");
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).expect("chmod");

    let refused = fetch(&origin.git, &bare, "main");
    assert!(
        refused.is_err(),
        "fetch accepted a bare repository: {refused:?}"
    );
    assert!(!marker.exists(), "the bare repository's hook ran");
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
    // With copies on, git lists a copy as a rename of its source unless told
    // to look for renames only.
    repo.git(&["config", "diff.renames", "copies"]);
    let forty = (1..=40)
        .map(|line| line.to_string())
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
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

    let cases = [
        (
            "the new path alone is a brand new file",
            &renamed,
            "new.txt",
            None,
            (DiffKind::Added, "three"),
            (DiffKind::Removed, "two"),
        ),
        (
            "a rename includes the old path",
            &renamed,
            "new.txt",
            Some("old.txt"),
            (DiffKind::Removed, "two"),
            (DiffKind::Added, "two"),
        ),
        (
            "a file a folder replaced",
            &foldered,
            "fx",
            None,
            (DiffKind::Removed, "a"),
            (DiffKind::Added, "y1"),
        ),
        (
            "a file in the folder that replaced a file",
            &foldered,
            "fx/y",
            None,
            (DiffKind::Added, "y1"),
            (DiffKind::Removed, "a"),
        ),
        (
            "a copy, with the previous path the hover listed",
            &copied,
            "clone",
            clone_previous.as_deref(),
            (DiffKind::Added, "40"),
            (DiffKind::Added, "extra"),
        ),
    ];
    for (case, oid, path, previous, shown, hidden) in cases {
        let diff = file_diff(&repo.git, &info.root, oid, path, previous).expect(case);
        let has = |(kind, text): (DiffKind, &str)| {
            diff.lines
                .iter()
                .any(|line| line.kind == kind && line.text == text)
        };
        assert!(has(shown), "{case:?}: {shown:?} is missing from {diff:?}");
        assert!(!has(hidden), "{case:?}: {hidden:?} is in {diff:?}");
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
