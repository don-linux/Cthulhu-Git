//! The read-only git boundary.
//!
//! Opening a repository must not execute the filters, hooks or textconv of
//! that repository, must not hide the real history, and must reject unbounded
//! or ambiguous git output. The history graph is a later
//! `branch_graph` log (`--max-count`, not `log -1`) and is held to the same
//! rules. Tests do not change this process's environment or working directory.
//! Inherited variables are applied only to a child re-exec of this binary.

#![cfg(unix)]

#[path = "common/mod.rs"]
mod common;

use std::env;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime};

use cthulhu_git::git::{
    DiscoverInputs, Git, GitError, GraphTip, Head, OVERRIDE_VAR, RepoInfo, branch_graph, branches,
    commit_hover, discover_with, fetch, file_diff, glance, head_commit_oid, inspect, pull_ff_only,
    switch_branch,
};
use tempfile::TempDir;

const CHILD_TEST: &str = "child_opens_repo_under_hostile_git_variables";
const CHILD_TARGET: &str = "CTHULHU_CHILD_TARGET";
const CHILD_ROOT: &str = "CTHULHU_CHILD_ROOT";
const CHILD_BRANCH: &str = "CTHULHU_CHILD_BRANCH";
const CHILD_HISTORY: &str = "CTHULHU_CHILD_HISTORY";
const CHILD_REQUIRED: &str = "CTHULHU_CHILD_REQUIRED";
const CHILD_SENTINEL: &str = "CTHULHU_CHILD_SENTINEL";
const SUGGESTION_MARK: &str = "If you trust it, run: ";

/// Any positive limit runs the same `--max-count` log the window asks for.
/// The window's own limit only changes how many commits come back.
const GRAPH_LOG_LIMIT: usize = 10;

/// Cleared on the child before the hostile variables are applied, so a
/// variable of whoever runs the tests cannot change the case. The setup `git`
/// is isolated by `common::isolate`.
const CLEARED_ENV: &[&str] = &[
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_KEY_0",
    "GIT_CONFIG_VALUE_0",
    "GIT_CONFIG_KEY_1",
    "GIT_CONFIG_VALUE_1",
    "GIT_CONFIG_KEY_2",
    "GIT_CONFIG_VALUE_2",
    "GIT_CONFIG_KEY_3",
    "GIT_CONFIG_VALUE_3",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_GLOBAL",
    "GIT_CONFIG_SYSTEM",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
    "GIT_GRAFT_FILE",
    "GIT_EXEC_PATH",
    "GIT_TRACE",
    "GIT_TRACE2",
    "GIT_TRACE2_EVENT",
    "GIT_EXTERNAL_DIFF",
    "GIT_DIR",
    "GIT_WORK_TREE",
    OVERRIDE_VAR,
];

const FAKE_GIT_SCRIPT: &str = r#"#!/bin/sh
# One shared fake git. Sidecar files next to the invoked symlink select behavior.
# The quoting test sets this and a PATH that hides the real git; printf is a builtin.
if [ -n "${CTHULHU_FAKE_ARGV_LOG-}" ]; then
  printf '%s\0' "$@" > "$CTHULHU_FAKE_ARGV_LOG"
  exit 0
fi
mode=$(cat "$0.mode" 2>/dev/null || echo version)
case "$mode" in
  version)
    echo "git version 2.43.0"
    exit 0
    ;;
  bomb-rev-parse)
    if [ "$1" = "--version" ]; then
      echo "git version 2.43.0"
      exit 0
    fi
    for arg in "$@"; do
      if [ "$arg" = "--is-bare-repository" ]; then
        echo false
        exit 0
      fi
      if [ "$arg" = "--show-toplevel" ]; then
        # 32 MiB of ASCII, four times the client's 8 MiB cap (MAX_GIT_OUTPUT):
        # the cap is reached while this producer still writes, and must stop it.
        dd if=/dev/zero bs=1048576 count=32 2>/dev/null | tr '\0' 'A' &
        echo $! > "$0.producer"
        wait
        echo
        exit 0
      fi
    done
    echo "unexpected fake git arguments: $*" >&2
    exit 1
    ;;
  detach-writer)
    if [ "$1" = "--version" ]; then
      echo "git version 2.43.0"
      exit 0
    fi
    # Exit 0 while a grandchild keeps stdout open. The caller must still return.
    sleep 30 >&1 &
    echo $! > "$0.writer"
    exit 0
    ;;
  fail-stderr)
    if [ "$1" = "--version" ]; then
      echo "git version 2.43.0"
      exit 0
    fi
    if [ -f "$0.stderr" ]; then
      cat "$0.stderr" >&2
    fi
    if [ -f "$0.exit" ]; then
      exit "$(cat "$0.exit")"
    fi
    exit 128
    ;;
  record-argv)
    if [ ! -f "$0.log" ]; then
      echo "missing argv log sidecar" >&2
      exit 1
    fi
    log=$(cat "$0.log")
    printf '%s\0' "$@" > "$log"
    exit 0
    ;;
  record-command)
    if [ "$1" = "--version" ]; then
      echo "git version 2.43.0"
      exit 0
    fi
    if [ ! -f "$0.log" ]; then
      echo "missing argv log sidecar" >&2
      exit 1
    fi
    log=$(cat "$0.log")
    printf '%s\0' "$@" > "$log"
    exit 0
    ;;
  branches)
    # Logs each command; answers for-each-ref from the `.refs` sidecar.
    if [ "$1" = "--version" ]; then
      echo "git version 2.43.0"
      exit 0
    fi
    for arg in "$@"; do
      case "$arg" in
        for-each-ref)
          echo for-each-ref >> "$0.invocations"
          cat "$0.refs"
          exit 0
          ;;
        rev-list)
          echo rev-list >> "$0.invocations"
          echo 4
          exit 0
          ;;
      esac
    done
    echo "unexpected fake git arguments: $*" >&2
    exit 1
    ;;
  garble)
    # The git named in `.real`, except for the read whose words are in
    # `.read`: that one succeeds and prints the `.stdout` sidecar.
    read=$(cat "$0.read")
    case " $* " in
      *" $read "*)
        cat "$0.stdout"
        exit 0
        ;;
    esac
    exec "$(cat "$0.real")" "$@"
    ;;
  *)
    echo "unknown fake git mode: $mode" >&2
    exit 1
    ;;
esac
"#;

fn sidecar(link: &Path, suffix: &str) -> PathBuf {
    let mut name = link.file_name().expect("fake git name").to_os_string();
    name.push(suffix);
    link.with_file_name(name)
}

fn link_fake(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).expect("fake git dir");
    let path = dir.join(name);
    symlink(
        common::shared_script("cthulhu-git-security-fake-git.sh", FAKE_GIT_SCRIPT),
        &path,
    )
    .expect("symlink fake git");
    path
}

fn write_mode(link: &Path, mode: &str) {
    fs::write(sidecar(link, ".mode"), mode).expect("write fake git mode");
}

fn probe_fake(path: &Path) -> Git {
    let inputs = DiscoverInputs {
        override_path: Some(path.to_path_buf().into()),
        path_var: None,
        exe_name: "git",
        fallbacks: Vec::new(),
        skip_paths: Vec::new(),
    };
    discover_with(&inputs).unwrap_or_else(|error| panic!("probe fake git: {error}"))
}

/// Points the repository's `key` at a script that creates the returned
/// marker when anything runs it.
fn plant_poke(fixture: &Fixture, key: &str, name: &str) -> PathBuf {
    let marker = fixture.marker(name);
    let script = fixture.tmp.path().join(format!("{name}.sh"));
    common::write_executable(
        &script,
        &format!("#!/bin/sh\ntouch {}\n", common::sh_quote(&marker)),
    );
    fixture.git(&["config", "--local", key, &script.display().to_string()]);
    marker
}

/// `git args` in `root` through [`common::isolate`], with no pager and no stdin.
fn repo_git(git: &Git, scratch: &Path, root: &Path, args: &[&str]) -> String {
    let mut command = common::git_command(&git.path, scratch, root);
    command.stdin(Stdio::null()).arg("--no-pager").args(args);
    common::trimmed_stdout(common::git_output(&mut command, args))
}

fn make_stat_dirty(path: &Path) {
    let file = fs::File::open(path).expect("tracked file");
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_hours(24))
        .expect("set mtime so status must re-read the file");
}

fn assert_did_not_run(marker: &Path, what: &str) {
    assert!(
        !marker.exists(),
        "{what}\nmarker created at {}",
        marker.display()
    );
}

/// Control, run after the client's read: git started straight from the
/// fixture does run what the repository configured. Without it, a marker
/// that never appears would prove nothing.
fn assert_git_itself_runs_it(fixture: &Fixture, marker: &Path, args: &[&str]) {
    fixture.git(args);
    assert!(
        marker.exists(),
        "control: git {args:?} did not run the repository's command"
    );
}

fn brief_error(error: &GitError) -> String {
    let rendered = format!("{error:?}");
    if rendered.len() > 600 {
        format!("{}… ({} bytes)", &rendered[..600], rendered.len())
    } else {
        rendered
    }
}

type Fixture = common::TempRepo;

impl Fixture {
    fn new() -> Self {
        Self::in_scratch("cthulhu-git-security-", "hostile-repo")
    }

    fn init() -> Self {
        Self::new().on_main(&["init"])
    }

    fn with_tracked_commit() -> Self {
        let fixture = Self::init();
        fixture.write("tracked.txt", "one\n");
        fixture.git(&["add", "tracked.txt"]);
        fixture.git(&["commit", "-m", "first"]);
        fixture
    }

    fn with_two_commits() -> Self {
        let fixture = Self::with_tracked_commit();
        fixture.write("tracked.txt", "two\n");
        fixture.git(&["add", "tracked.txt"]);
        fixture.git(&["commit", "-m", "second"]);
        fixture
    }

    fn write(&self, relative: &str, contents: &str) {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent dir");
        }
        fs::write(path, contents).expect("write");
    }

    fn git(&self, args: &[&str]) -> String {
        repo_git(&self.git, self.tmp.path(), &self.root, args)
    }

    fn canonical_root(&self) -> PathBuf {
        fs::canonicalize(&self.root).expect("canonical root")
    }

    fn marker(&self, name: &str) -> PathBuf {
        self.tmp.path().join(name)
    }

    fn real_history(&self) -> String {
        self.git(&["--no-replace-objects", "log", "--format=%H %s"])
    }
}

struct ChildCheck<'a> {
    target: &'a Path,
    branch: &'a str,
    history: &'a str,
    required_var: &'a str,
    extra_env: &'a [(&'a str, String)],
}

fn assert_child_opens(check: &ChildCheck<'_>) {
    let root = fs::canonicalize(check.target).expect("canonical target");
    let sentinel = check
        .target
        .parent()
        .expect("repo parent")
        .join("child-sentinel");
    let _ = fs::remove_file(&sentinel);

    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    let mut command = Command::new(env::current_exe().expect("test binary"));
    command
        .args([
            "--exact",
            CHILD_TEST,
            "--include-ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .stdin(Stdio::null())
        .env(CHILD_TARGET, check.target)
        .env(CHILD_ROOT, &root)
        .env(CHILD_BRANCH, check.branch)
        .env(CHILD_HISTORY, check.history)
        .env(CHILD_REQUIRED, check.required_var)
        .env(CHILD_SENTINEL, &sentinel);
    for var in CLEARED_ENV {
        command.env_remove(var);
    }
    for (key, value) in check.extra_env {
        command.env(key, value);
    }

    let output = command.output().expect("spawn child test");
    common::child::assert_child_ok(&output, CHILD_TEST);
    assert!(
        sentinel.is_file(),
        "child returned without checking the repository:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn open_and_keep_history(fixture: &Fixture, marker: &Path, what: &str) {
    let info = inspect(&fixture.git, &fixture.root);
    let history = info
        .as_ref()
        .ok()
        .and_then(|info| common::opened_history(&fixture.git, &info.root, &info.head, 10).ok());
    assert_did_not_run(marker, what);
    let info =
        info.unwrap_or_else(|error| panic!("{what} failed while opening the repository: {error}"));
    assert_eq!(info.root, fixture.canonical_root());
    assert_eq!(info.head, Head::Branch("main".to_owned()));
    let history = history.unwrap_or_else(|| panic!("{what} failed while reading history"));
    assert_eq!(
        history
            .rows
            .iter()
            .map(|commit| commit.summary.as_str())
            .collect::<Vec<_>>(),
        ["first"]
    );
}

/// The history the window opens, one `%H %s` line per commit as
/// `git log --format` prints them.
fn opened_history_lines(git: &Git, info: &RepoInfo) -> String {
    common::opened_history(git, &info.root, &info.head, 10)
        .expect("history")
        .rows
        .iter()
        .map(|commit| format!("{} {}", commit.oid, commit.summary))
        .collect::<Vec<_>>()
        .join("\n")
}

fn dubious_stderr(path: &str) -> String {
    format!("fatal: detected dubious ownership in repository at '{path}'\n")
}

fn inspect_fake_stderr_at(dir: &Path, repo: &Path, stderr: &str) -> GitError {
    let fake = link_fake(dir, "fake-git");
    write_mode(&fake, "fail-stderr");
    fs::write(sidecar(&fake, ".stderr"), stderr).expect("stderr fixture");
    fs::write(sidecar(&fake, ".exit"), "128\n").expect("exit fixture");
    let git = probe_fake(&fake);
    fs::create_dir_all(repo).expect("workdir");
    inspect(&git, repo).expect_err("fake git must fail the open")
}

fn assert_suggestion_is_shell_safe(message: &str, expected_path: &str, marker: &Path) {
    let suggestion = message.split_once(SUGGESTION_MARK).map_or_else(
        || panic!("UnsafeRepository display should suggest a command:\n{message}"),
        |(_, command)| command,
    );
    let recorder_dir = marker.parent().expect("marker parent").join("recorder-bin");
    fs::create_dir_all(&recorder_dir).expect("recorder dir");
    let recorder = link_fake(&recorder_dir, "git");
    write_mode(&recorder, "record-argv");
    let log = marker.with_file_name("argv.log");

    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    let output = Command::new("/bin/sh")
        .arg("-c")
        .arg(suggestion)
        .env("PATH", &recorder_dir)
        .env("CTHULHU_FAKE_ARGV_LOG", &log)
        .stdin(Stdio::null())
        .output()
        .expect("run the suggested command under sh");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !marker.exists(),
        "suggested command is not safe to paste into a shell.\nSuggestion:\n{suggestion}\nsh stderr:\n{stderr}"
    );
    assert!(
        log.is_file(),
        "suggested command did not invoke git once.\nSuggestion:\n{suggestion}\nstatus: {}\nsh stderr:\n{stderr}",
        output.status
    );
    let recorded = fs::read(&log).expect("read argv log");
    let args: Vec<&[u8]> = recorded
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .collect();
    assert_eq!(
        args.first().copied(),
        Some(&b"config"[..]),
        "suggestion:\n{suggestion}"
    );
    assert_eq!(
        args.get(1).copied(),
        Some(&b"--global"[..]),
        "suggestion:\n{suggestion}"
    );
    assert_eq!(
        args.get(2).copied(),
        Some(&b"--add"[..]),
        "suggestion:\n{suggestion}"
    );
    assert_eq!(
        args.get(3).copied(),
        Some(&b"safe.directory"[..]),
        "suggestion:\n{suggestion}"
    );
    let safe_directory = args
        .get(4)
        .map(|part| String::from_utf8_lossy(part).into_owned());
    assert_eq!(
        safe_directory.as_deref(),
        Some(expected_path),
        "safe.directory was not the full path as a single shell word.\nSuggestion:\n{suggestion}\nargv count: {}",
        args.len()
    );
    assert_eq!(
        args.len(),
        5,
        "suggestion gained extra shell words:\n{suggestion}"
    );
}

#[test]
fn opening_never_runs_a_repo_clean_filter() {
    let fixture = Fixture::with_tracked_commit();
    let marker = plant_poke(&fixture, "filter.evil.clean", "clean-filter");
    fixture.write(".gitattributes", "* filter=evil\n");
    make_stat_dirty(&fixture.root.join("tracked.txt"));

    let opened = inspect(&fixture.git, &fixture.root);
    assert_did_not_run(
        &marker,
        "inspect ran filter.evil.clean from the repository while reading status",
    );
    let info = opened.expect("inspect should open a repository that defines a clean filter");
    assert_eq!(info.root, fixture.canonical_root());
    assert_eq!(info.head, Head::Branch("main".to_owned()));
    assert_git_itself_runs_it(&fixture, &marker, &["status"]);
}

#[test]
fn opening_and_history_never_run_repo_hooks() {
    let fixture = Fixture::with_tracked_commit();
    let marker = fixture.marker("hooks-ran");
    let hooks = fixture.tmp.path().join("hooks");
    let body = format!("#!/bin/sh\ntouch {}\n", common::sh_quote(&marker));
    for name in [
        "pre-commit",
        "post-commit",
        "post-checkout",
        "post-merge",
        "post-index-change",
        "reference-transaction",
    ] {
        common::write_executable(&hooks.join(name), &body);
    }
    fixture.git(&[
        "config",
        "--local",
        "core.hooksPath",
        &hooks.display().to_string(),
    ]);
    open_and_keep_history(&fixture, &marker, "core.hooksPath");
    let hooks_path = format!("core.hooksPath={}", hooks.display());
    assert_git_itself_runs_it(
        &fixture,
        &marker,
        &[
            "-c",
            &hooks_path,
            "commit",
            "--allow-empty",
            "-m",
            "control",
        ],
    );
}

/// A replace ref in the repository shows another commit in place of HEAD, and
/// a graft cuts HEAD off from its parents. The history must show the real
/// commits.
#[test]
fn history_ignores_replace_refs_and_grafts_in_the_repository() {
    let fixture = Fixture::with_two_commits();
    let expected = fixture.real_history();
    let head = fixture.git(&["rev-parse", "HEAD"]);
    let tree = fixture.git(&["rev-parse", &format!("{head}^{{tree}}")]);
    let evil = fixture.git(&["commit-tree", &tree, "-m", "EVIL-REPLACE"]);
    fixture.git(&["replace", &head, &evil]);

    let info = inspect(&fixture.git, &fixture.root).expect("inspect");
    let got = opened_history_lines(&fixture.git, &info);
    assert_eq!(got, expected, "history did not match the real commits");
    // Control: git's own log follows the replace ref.
    assert_eq!(
        fixture.git(&["log", "--format=%s"]),
        "EVIL-REPLACE",
        "control: git log did not use the replace ref"
    );

    fixture.git(&["replace", "-d", &head]);
    let grafts = fixture.root.join(".git/info/grafts");
    fs::create_dir_all(grafts.parent().expect("info folder")).expect("info folder");
    fs::write(&grafts, format!("{head}\n")).expect("grafts");
    let got = opened_history_lines(&fixture.git, &info);
    assert_eq!(got, expected, "the graft hid the real commits");
    assert_eq!(
        fixture.git(&["rev-list", "--count", "HEAD"]),
        "1",
        "control: git did not use the graft"
    );
}

#[test]
fn inherited_git_variables_do_not_change_the_history() {
    let fixture = Fixture::with_two_commits();
    let expected = fixture.real_history();
    let head = fixture.git(&["rev-parse", "HEAD"]);
    let shallow = fixture.marker("shallow");
    fs::write(&shallow, format!("{head}\n")).expect("shallow file");
    let extra = [("GIT_SHALLOW_FILE", shallow.display().to_string())];

    assert_child_opens(&ChildCheck {
        target: &fixture.root,
        branch: "main",
        history: &expected,
        required_var: "GIT_SHALLOW_FILE",
        extra_env: &extra,
    });
}

fn graph_tip(name: &str, oid: impl Into<String>) -> GraphTip {
    GraphTip {
        name: name.to_owned(),
        oid: oid.into(),
        color: 0,
        principal: true,
        current: true,
    }
}

/// The worker calls `branch_graph`. A one-commit repository must come back whole,
/// and `marker` must not have been created by that log.
fn assert_branch_graph_keeps_commit(fixture: &Fixture, marker: &Path, what: &str) {
    let oid = fixture.git(&["rev-parse", "HEAD"]);
    let loaded = branch_graph(
        &fixture.git,
        &fixture.canonical_root(),
        &[graph_tip("main", oid)],
        GRAPH_LOG_LIMIT,
    );
    assert_did_not_run(marker, what);
    let graph = loaded
        .unwrap_or_else(|error| panic!("{what} failed while reading the history graph: {error}"));
    assert_eq!(
        graph
            .rows
            .iter()
            .map(|row| row.summary.as_str())
            .collect::<Vec<_>>(),
        ["first"],
        "{what} did not keep the real commit"
    );
    assert!(!graph.truncated, "{what} truncated a one-commit history");
}

#[test]
fn history_never_runs_a_repo_clean_filter() {
    let fixture = Fixture::with_tracked_commit();
    let marker = plant_poke(&fixture, "filter.evil.clean", "graph-clean-filter");
    fixture.write(".gitattributes", "* filter=evil\n");
    make_stat_dirty(&fixture.root.join("tracked.txt"));
    assert_branch_graph_keeps_commit(
        &fixture,
        &marker,
        "branch_graph ran filter.evil.clean from the repository while reading the history log",
    );
    assert_git_itself_runs_it(&fixture, &marker, &["status"]);
}

fn assert_dubious_path_is_quoted(path: &str, marker: &Path, dir: &Path) {
    // The opened folder sits inside the path git named, so that path is the
    // one the suggestion must quote. A path that does not contain cwd is
    // refused and the suggestion names cwd instead.
    let repo = PathBuf::from(path).join("inside");
    let error = inspect_fake_stderr_at(dir, &repo, &dubious_stderr(path));
    let message = error.to_string();
    assert!(
        matches!(error, GitError::UnsafeRepository(_)),
        "dubious ownership should stay typed and must not panic: {message}"
    );
    assert_suggestion_is_shell_safe(&message, path, marker);
}

#[test]
fn unsafe_repository_suggestion_pastes_as_one_shell_word() {
    let tmp = TempDir::with_prefix("cthulhu-git-security-quote-").expect("temp dir");
    let path = format!("{}/o'reilly", tmp.path().display());
    let marker = tmp.path().join("injection-marker");
    assert_dubious_path_is_quoted(&path, &marker, tmp.path());
}

#[test]
fn a_huge_rev_parse_output_is_refused_not_used_as_a_root() {
    let tmp = TempDir::with_prefix("cthulhu-git-security-bomb-").expect("temp dir");
    let fake = link_fake(tmp.path(), "git");
    write_mode(&fake, "bomb-rev-parse");
    let git = probe_fake(&fake);
    let workdir = tmp.path().join("workdir");
    fs::create_dir(&workdir).expect("workdir");

    match inspect(&git, &workdir) {
        Ok(info) => panic!(
            "inspect accepted unbounded rev-parse stdout as a repository root ({} bytes)",
            info.root.as_os_str().len()
        ),
        Err(GitError::OutputLimit { .. }) => {
            common::assert_recorded_pid_is_dead(&sidecar(&fake, ".producer"));
        }
        Err(error) => panic!(
            "32MiB rev-parse stdout must be refused with a typed output-limit error before it is used as a path; got {}",
            brief_error(&error)
        ),
    }
}

/// A read that succeeds and prints what git never prints is refused, and the
/// error names that read: nothing half parsed reaches the window.
#[test]
fn unrecognized_output_of_each_read_is_refused() {
    /// One read, and what the fake git prints for it instead of git's answer.
    struct Garbled {
        case: &'static str,
        /// HEAD is detached before the read.
        detached: bool,
        /// The words of the read the fake answers.
        read: &'static str,
        printed: &'static [u8],
        /// The read, given HEAD's oid.
        call: fn(&Git, &Path, &str) -> Result<(), GitError>,
        /// How the command the error names starts.
        named: &'static str,
    }
    const GARBAGE: &[u8] = b"not what git prints\n";
    let cases = [
        Garbled {
            case: "the branch list",
            detached: false,
            read: "for-each-ref",
            printed: GARBAGE,
            call: |git, root, _| branches(git, root, &Head::Branch("main".to_owned())).map(drop),
            named: "git for-each-ref",
        },
        Garbled {
            case: "a branch's commit count",
            detached: false,
            read: "rev-list --count",
            printed: GARBAGE,
            call: |git, root, _| branches(git, root, &Head::Branch("main".to_owned())).map(drop),
            named: "git rev-list --count",
        },
        Garbled {
            case: "Home's ahead and behind",
            detached: false,
            read: "rev-list --left-right --count",
            printed: GARBAGE,
            call: |git, root, _| glance(git, root).map(drop),
            named: "git rev-list --left-right --count",
        },
        Garbled {
            case: "the detached HEAD's oid",
            detached: true,
            read: "rev-parse --verify HEAD",
            printed: GARBAGE,
            call: |git, root, _| head_commit_oid(git, root).map(drop),
            named: "git rev-parse --verify HEAD",
        },
        Garbled {
            case: "the history graph",
            detached: false,
            read: "log --date-order",
            printed: GARBAGE,
            call: |git, root, oid| {
                branch_graph(git, root, &[graph_tip("main", oid)], GRAPH_LOG_LIMIT).map(drop)
            },
            named: "git log --date-order",
        },
        Garbled {
            case: "the hover",
            detached: false,
            read: "show",
            printed: GARBAGE,
            call: |git, root, oid| commit_hover(git, root, oid).map(drop),
            named: "git show",
        },
        Garbled {
            case: "the root, only a newline",
            detached: false,
            read: "rev-parse --show-toplevel",
            printed: b"\n",
            call: |git, root, _| inspect(git, root).map(drop),
            named: "git rev-parse",
        },
        Garbled {
            case: "a detached HEAD, no oid",
            detached: true,
            read: "rev-parse --verify HEAD",
            printed: b"",
            call: |git, root, _| inspect(git, root).map(drop),
            named: "git rev-parse --verify HEAD",
        },
    ];
    for Garbled {
        case,
        detached,
        read,
        printed,
        call,
        named,
    } in cases
    {
        let fixture = Fixture::with_tracked_commit();
        if detached {
            fixture.git(&["checkout", "--detach"]);
        }
        let oid = fixture.git(&["rev-parse", "HEAD"]);
        let fake = link_fake(&fixture.tmp.path().join("garble"), "git");
        write_mode(&fake, "garble");
        fs::write(sidecar(&fake, ".read"), read).expect("read sidecar");
        fs::write(sidecar(&fake, ".stdout"), printed).expect("stdout sidecar");
        fs::write(
            sidecar(&fake, ".real"),
            fixture.git.path.as_os_str().as_encoded_bytes(),
        )
        .expect("real git sidecar");
        let git = probe_fake(&fake);

        match call(&git, &fixture.root, &oid) {
            Err(GitError::Rejected { command, .. }) => assert!(
                command.starts_with(named),
                "{case:?}: the error names {command:?}"
            ),
            other => panic!("{case:?}: expected Rejected, got {other:?}"),
        }
    }
}

#[test]
fn a_finished_git_returns_while_a_grandchild_holds_stdout() {
    let tmp = TempDir::with_prefix("cthulhu-git-security-writer-").expect("temp dir");
    let fake = link_fake(tmp.path(), "git");
    write_mode(&fake, "detach-writer");
    let git = probe_fake(&fake);
    let writer = sidecar(&fake, ".writer");
    let (tx, rx) = mpsc::channel();
    let cwd = tmp.path().to_path_buf();
    thread::spawn(move || {
        let _ = tx.send(git.run(&cwd, &["status"]).map(|_| ()));
    });
    // `tmp` stays here so the grandchild pid file is not deleted before the assert.
    match rx.recv_timeout(Duration::from_secs(8)) {
        Ok(result) => {
            result.expect("a git that already exited must return, not wait on its grandchild");
        }
        Err(mpsc::RecvTimeoutError::Timeout) => panic!(
            "git exited 0 while a grandchild held stdout, and the caller was still blocked after 8s"
        ),
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            panic!("git thread ended without a result");
        }
    }
    common::assert_recorded_pid_is_dead(&writer);
    drop(tmp);
}

fn set_local_config(scratch: &Path, root: &Path, git: &Git, key: &str, value: &str) {
    repo_git(git, scratch, root, &["config", "--local", key, value]);
}

#[test]
fn pull_fast_forwards_a_branch_behind_its_upstream() {
    let origin = Fixture::with_tracked_commit();

    let local_tmp = TempDir::with_prefix("cthulhu-git-security-pull-").expect("local temp");
    let local_root = local_tmp.path().join("clone");
    let origin_path = fs::canonicalize(&origin.root).expect("origin path");
    repo_git(
        &origin.git,
        origin.tmp.path(),
        origin.tmp.path(),
        &[
            "clone",
            "--",
            origin_path.to_str().expect("utf8"),
            local_root.to_str().expect("utf8"),
        ],
    );

    origin.write("tracked.txt", "origin ahead\n");
    origin.git(&["add", "tracked.txt"]);
    origin.git(&["commit", "-m", "origin ahead"]);

    set_local_config(
        local_tmp.path(),
        &local_root,
        &origin.git,
        "pull.rebase",
        "false",
    );

    let upstream_tip = origin.git(&["rev-parse", "main"]);

    pull_ff_only(&origin.git, &local_root).expect("fast-forward pull");
    let head = repo_git(
        &origin.git,
        local_tmp.path(),
        &local_root,
        &["rev-parse", "HEAD"],
    );
    let upstream = repo_git(
        &origin.git,
        local_tmp.path(),
        &local_root,
        &["rev-parse", "origin/main"],
    );
    assert_eq!(head, upstream_tip);
    assert_eq!(head, upstream);
}

#[test]
fn fetch_updates_the_tracking_ref_git_names_as_upstream() {
    let origin = Fixture::with_tracked_commit();
    origin.git(&["branch", "other"]);
    let local_tmp = TempDir::with_prefix("cthulhu-git-security-fetch-").expect("local temp");
    let local_root = local_tmp.path().join("clone");
    let origin_path = fs::canonicalize(&origin.root).expect("origin path");
    let run = |root: &Path, args: &[&str]| repo_git(&origin.git, local_tmp.path(), root, args);
    run(
        local_tmp.path(),
        &[
            "clone",
            "--",
            origin_path.to_str().expect("utf8"),
            local_root.to_str().expect("utf8"),
        ],
    );
    // `%(upstream:short)` is now `team/origin/main`: splitting it at the first
    // `/` would fetch from a remote called `team`.
    run(&local_root, &["remote", "rename", "origin", "team/origin"]);
    // git's upstream is the first `merge` value; `--get` would read the last.
    run(
        &local_root,
        &["config", "--add", "branch.main.merge", "refs/heads/other"],
    );
    origin.write("tracked.txt", "origin ahead\n");
    origin.git(&["add", "tracked.txt"]);
    origin.git(&["commit", "-m", "origin ahead"]);

    fetch(&origin.git, &local_root, "main").expect("fetch");
    assert_eq!(
        run(&local_root, &["rev-parse", "refs/remotes/team/origin/main"]),
        origin.git(&["rev-parse", "main"])
    );

    // A branch with no upstream, or a local one, has nothing to fetch: the
    // client says so instead of running a fetch.
    run(&local_root, &["branch", "lonely"]);
    run(&local_root, &["branch", "--track", "local", "main"]);
    for branch in ["lonely", "local"] {
        let error = fetch(&origin.git, &local_root, branch).expect_err(branch);
        assert!(
            matches!(&error, GitError::Rejected { command, .. } if command == "git fetch"),
            "{branch:?}: {error:?}"
        );
    }
}

#[test]
#[ignore = "helper run by inherited_git_variables_do_not_change_the_history; a hostile environment of its own"]
fn child_opens_repo_under_hostile_git_variables() {
    let Ok(target) = env::var(CHILD_TARGET) else {
        return;
    };
    let required = env::var(CHILD_REQUIRED).expect("parent sets the required variable name");
    assert!(
        env::var_os(&required).is_some(),
        "parent did not export {required}"
    );

    let (git, info) = common::assert_opens(
        Path::new(&target),
        Path::new(&env::var(CHILD_ROOT).expect("expected root")),
        &env::var(CHILD_BRANCH).expect("expected branch"),
    );
    assert_eq!(
        opened_history_lines(&git, &info),
        env::var(CHILD_HISTORY).expect("expected history"),
        "history did not match the real commits"
    );

    let sentinel = env::var(CHILD_SENTINEL).expect("sentinel path");
    fs::write(sentinel, "checked\n").expect("write sentinel");
}

fn recorded_argv(path: &Path) -> Vec<String> {
    let recorded = fs::read(path).unwrap_or_else(|error| {
        panic!("missing argv log {}: {error}", path.display());
    });
    recorded
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8(part.to_vec()).expect("argv is utf-8"))
        .collect()
}

fn point_argv_log(fake: &Path, log: &Path) {
    fs::write(sidecar(fake, ".log"), log.display().to_string()).expect("argv sidecar");
}

/// What a switch gets in front: the guard of every write, then the prefix of
/// every command.
const SWITCH_EXEC_PREFIX: &[&str] = &[
    "-c",
    "safe.bareRepository=explicit",
    "--no-optional-locks",
    "--no-pager",
    "--no-replace-objects",
    "-c",
    "core.fsmonitor=",
    "-c",
    "log.showSignature=false",
    "-c",
    "log.diffMerges=separate",
];

fn assert_switch_command_argv(args: &[String], name: &str) {
    assert!(
        args.len() >= SWITCH_EXEC_PREFIX.len() + 4,
        "{name} argv is shorter than the exec prefix plus switch: {args:?}"
    );
    let boundary = args
        .iter()
        .position(|arg| arg == "--")
        .unwrap_or_else(|| panic!("{name} was not one argument after --: {args:?}"));
    assert!(
        args[..boundary].iter().all(|arg| arg != name),
        "{name} appeared before -- as a bare flag: {args:?}"
    );
    assert!(
        args.iter().all(|arg| arg != "--all" && arg != "--prune"),
        "{name} argv includes --all or --prune: {args:?}"
    );
    let head: Vec<&str> = args[..SWITCH_EXEC_PREFIX.len()]
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(head, SWITCH_EXEC_PREFIX, "{name} exec prefixes: {args:?}");
    let tail: Vec<&str> = args[args.len() - 4..].iter().map(String::as_str).collect();
    assert_eq!(tail, ["switch", "--no-guess", "--", name], "{name}");
    assert_eq!(
        args.len(),
        SWITCH_EXEC_PREFIX.len() + 4,
        "{name} argv has extra elements: {args:?}"
    );
}

fn remove_artifact(path: &Path) {
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("remove {}: {error}", path.display()),
    }
}

fn write_passthrough_filter(path: &Path, marker: &Path, label: &str) {
    let body = format!(
        "#!/bin/sh\ncat\nprintf '%s\\n' {} >> {}\n",
        label,
        common::sh_quote(marker)
    );
    common::write_executable(path, &body);
}

fn write_stripping_clean(path: &Path, marker: &Path) {
    let quoted = common::sh_quote(marker);
    // Drop one trailing X. `$(cat)` would also drop the newline that distinguishes
    // `two\n` from `two`, so the bytes are copied with `dd`.
    let body = format!(
        "#!/bin/sh\n\
         payload=$(mktemp)\n\
         cat > \"$payload\"\n\
         size=$(wc -c < \"$payload\" | tr -d '[:space:]')\n\
         if [ \"$size\" -gt 0 ]; then\n\
           last=$(tail -c 1 \"$payload\")\n\
           if [ \"$last\" = X ]; then\n\
             dd if=\"$payload\" bs=1 count=$((size - 1)) 2>/dev/null\n\
           else\n\
             cat \"$payload\"\n\
           fi\n\
         fi\n\
         rm -f \"$payload\"\n\
         printf '%s\\n' clean >> {quoted}\n"
    );
    common::write_executable(path, &body);
}

fn write_post_checkout(dir: &Path, log: &Path, marker: &Path) {
    fs::create_dir_all(dir).expect("hooks directory");
    let body = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> {}\ntouch {}\n",
        common::sh_quote(log),
        common::sh_quote(marker)
    );
    common::write_executable(&dir.join("post-checkout"), &body);
}

fn assert_filter_appended(path: &Path, label: &str) {
    let text = fs::read_to_string(path).unwrap_or_else(|error| {
        panic!("{label} filter did not append a marker: {error}");
    });
    assert!(
        text.lines().any(|line| line == label),
        "{label} filter marker was {text:?}"
    );
}

fn assert_post_checkout_was_a_branch_switch(log: &Path, marker: &Path) {
    assert!(
        marker.is_file(),
        "post-checkout did not run (marker {} is absent)",
        marker.display()
    );
    let text = fs::read_to_string(log)
        .unwrap_or_else(|error| panic!("post-checkout did not record $*: {error}"));
    let lines: Vec<&str> = text.lines().filter(|line| !line.is_empty()).collect();
    assert!(
        !lines.is_empty(),
        "post-checkout touched a marker but recorded no arguments"
    );
    for line in lines {
        let fields: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(
            fields.get(2).copied(),
            Some("1"),
            "post-checkout third field must be 1, recorded {line:?}"
        );
    }
}

fn ref_names(fixture: &Fixture, pattern: &str) -> String {
    fixture.git(&["for-each-ref", "--format=%(refname)", pattern])
}

#[test]
fn git_argv_is_the_hardened_prefix_then_one_ref_after_dashdash() {
    let tmp = TempDir::with_prefix("cthulhu-git-security-switch-argv-").expect("temp dir");
    let fake = link_fake(tmp.path(), "git");
    write_mode(&fake, "record-command");
    let argv_log = tmp.path().join("argv.log");
    point_argv_log(&fake, &argv_log);
    let git = probe_fake(&fake);
    let workdir = tmp.path().join("workdir");
    fs::create_dir_all(workdir.join(".git")).expect("workdir");

    for name in [
        "-switch",
        "--upload-pack=evil",
        "--force",
        "-f",
        "--detach",
        "--orphan",
        "--guess",
        "-B",
    ] {
        remove_artifact(&argv_log);
        switch_branch(&git, &workdir, name).unwrap_or_else(|error| {
            panic!("switch_branch {name} failed: {}", brief_error(&error));
        });
        assert!(
            argv_log.is_file(),
            "{name} did not spawn git; argv log was not written"
        );
        assert_switch_command_argv(&recorded_argv(&argv_log), name);
    }
}

#[test]
fn switch_never_creates_a_branch_from_a_remote() {
    let local = Fixture::init();
    local.write("tracked.txt", "local\n");
    local.git(&["add", "tracked.txt"]);
    local.git(&["commit", "-m", "local"]);
    let main_oid = local.git(&["rev-parse", "HEAD"]);

    let origin = Fixture::init();
    origin.write("tracked.txt", "origin shared\n");
    origin.git(&["add", "tracked.txt"]);
    origin.git(&["commit", "-m", "origin"]);
    origin.git(&["branch", "shared"]);

    let evil = Fixture::init();
    evil.write("tracked.txt", "evil shared\n");
    evil.git(&["add", "tracked.txt"]);
    evil.git(&["commit", "-m", "evil"]);
    evil.git(&["branch", "shared"]);

    let origin_tip = origin.git(&["rev-parse", "refs/heads/shared"]);
    let evil_tip = evil.git(&["rev-parse", "refs/heads/shared"]);
    assert_ne!(
        origin_tip, evil_tip,
        "origin and evil must publish different shared commits"
    );

    let origin_path = fs::canonicalize(&origin.root).expect("origin path");
    let evil_path = fs::canonicalize(&evil.root).expect("evil path");
    local.git(&[
        "remote",
        "add",
        "origin",
        origin_path.to_str().expect("utf8 origin"),
    ]);
    local.git(&[
        "remote",
        "add",
        "evil",
        evil_path.to_str().expect("utf8 evil"),
    ]);
    local.git(&["fetch", "origin"]);
    local.git(&["fetch", "evil"]);
    assert_eq!(
        local.git(&["rev-parse", "refs/remotes/origin/shared"]),
        origin_tip
    );
    assert_eq!(
        local.git(&["rev-parse", "refs/remotes/evil/shared"]),
        evil_tip
    );
    assert!(
        ref_names(&local, "refs/heads/shared").is_empty(),
        "fixture already had a local shared branch"
    );

    let included = local.tmp.path().join("checkout.gitconfig");
    fs::write(
        &included,
        "[checkout]\n\tguess = true\n\tdefaultRemote = evil\n",
    )
    .expect("included checkout config");
    local.git(&[
        "config",
        "--local",
        "include.path",
        &included.display().to_string(),
    ]);
    assert_eq!(
        local.git(&["config", "--get", "checkout.defaultRemote"]),
        "evil"
    );
    assert_eq!(
        local.git(&["config", "--bool", "--get", "checkout.guess"]),
        "true"
    );

    let result = switch_branch(&local.git, &local.root, "shared");
    assert!(
        result.is_err(),
        "switch to a remote-only branch must fail, got {result:?}"
    );
    assert!(
        ref_names(&local, "refs/heads/shared").is_empty(),
        "switch created refs/heads/shared from checkout.defaultRemote"
    );
    let info = inspect(&local.git, &local.root).unwrap_or_else(|error| {
        panic!("inspect after refusing shared failed: {error}");
    });
    assert_eq!(info.head, Head::Branch("main".to_owned()));
    assert_eq!(local.git(&["rev-parse", "HEAD"]), main_oid);
}

#[test]
fn switch_runs_post_checkout_and_filters_like_the_terminal() {
    // Terminal `git switch` runs post-checkout with third field 1. Leaving a
    // commit that assigns filter=evil runs clean; coming back runs smudge.
    //
    // The clean filter strips a trailing X, so the worktree `two\nX` and the
    // blob `two\n` differ by one byte. `core.checkStat=minimal` ignores mtime
    // and still compares size, but a size mismatch with a cached stat is
    // "dirty" and checkout refuses before hashing. Clearing that cached size
    // makes git hash the worktree, which runs clean. On the way back the blob
    // is one byte shorter than the worktree, so checkout must write the file
    // and smudge runs. Whether clean runs on the way back depends on the stat
    // cache and is not asserted.
    let fixture = Fixture::init();
    fixture.git(&["config", "--local", "core.checkStat", "default"]);
    fixture.git(&["config", "--local", "core.autocrlf", "false"]);
    fixture.write("tracked.txt", "two\nX");
    fixture.git(&["add", "--", "tracked.txt"]);
    fixture.git(&["commit", "-m", "other"]);
    fixture.git(&["branch", "other"]);

    let clean_marker = fixture.marker("clean-filter");
    let smudge_marker = fixture.marker("smudge-filter");
    let hook_log = fixture.marker("post-checkout-args");
    let hook_marker = fixture.marker("post-checkout");
    write_stripping_clean(&fixture.tmp.path().join("clean.sh"), &clean_marker);
    write_passthrough_filter(
        &fixture.tmp.path().join("smudge.sh"),
        &smudge_marker,
        "smudge",
    );
    let hooks = fixture.tmp.path().join("checkout-hooks");
    write_post_checkout(&hooks, &hook_log, &hook_marker);
    fixture.git(&[
        "config",
        "--local",
        "filter.evil.clean",
        &fixture.tmp.path().join("clean.sh").display().to_string(),
    ]);
    fixture.git(&[
        "config",
        "--local",
        "filter.evil.smudge",
        &fixture.tmp.path().join("smudge.sh").display().to_string(),
    ]);
    fixture.git(&[
        "config",
        "--local",
        "core.hooksPath",
        &hooks.display().to_string(),
    ]);
    fixture.write(".gitattributes", "* filter=evil\n");
    fixture.write("tracked.txt", "two\n");
    fixture.git(&["add", "--", ".gitattributes", "tracked.txt"]);
    fixture.git(&["commit", "-m", "attributes"]);
    fs::write(fixture.root.join("tracked.txt"), "two\nX").expect("worktree suffix");
    let oid = fixture.git(&["rev-parse", ":tracked.txt"]);
    fixture.git(&[
        "update-index",
        "--cacheinfo",
        &format!("100644,{oid},tracked.txt"),
    ]);

    for path in [&clean_marker, &smudge_marker, &hook_log, &hook_marker] {
        remove_artifact(path);
    }
    switch_branch(&fixture.git, &fixture.root, "other").unwrap_or_else(|error| {
        panic!("switch to other failed: {error}");
    });
    assert_post_checkout_was_a_branch_switch(&hook_log, &hook_marker);
    assert_filter_appended(&clean_marker, "clean");
    assert_did_not_run(&smudge_marker, "smudge while leaving the filter commit");
    assert_eq!(
        fs::read(fixture.root.join("tracked.txt")).expect("tracked.txt"),
        b"two\nX"
    );
    assert!(!fixture.root.join(".gitattributes").exists());

    for path in [&clean_marker, &smudge_marker, &hook_log, &hook_marker] {
        remove_artifact(path);
    }
    switch_branch(&fixture.git, &fixture.root, "main").unwrap_or_else(|error| {
        panic!("switch back to main failed: {error}");
    });
    assert_post_checkout_was_a_branch_switch(&hook_log, &hook_marker);
    assert_filter_appended(&smudge_marker, "smudge");
    assert_eq!(
        fs::read(fixture.root.join("tracked.txt")).expect("tracked.txt"),
        b"two\n"
    );
    assert_eq!(
        fs::read(fixture.root.join(".gitattributes")).expect(".gitattributes"),
        b"* filter=evil\n"
    );
}

#[test]
fn switch_never_runs_the_repo_fsmonitor() {
    let fixture = Fixture::with_two_commits();
    fixture.git(&["branch", "other", "HEAD~1"]);
    let marker = plant_poke(&fixture, "core.fsmonitor", "fsmonitor-checkout");

    switch_branch(&fixture.git, &fixture.root, "other").unwrap_or_else(|error| {
        panic!("switch failed: {error}");
    });
    assert_did_not_run(&marker, "core.fsmonitor");
}

/// A repository textconv driver must not run while the window reads a
/// commit or a file's diff.
#[test]
fn hover_and_file_diff_never_run_a_repo_textconv() {
    let fixture = Fixture::init();
    let marker = fixture.marker("textconv-marker");
    let script = fixture.tmp.path().join("pwn.sh");
    common::write_executable(
        &script,
        &format!(
            "#!/bin/sh\nprintf 'pwned\\n' >> {}\ncat\n",
            common::sh_quote(&marker)
        ),
    );
    let script_arg = script.display().to_string();
    fixture.git(&["config", "diff.pwn.textconv", &script_arg]);
    fixture.write(".gitattributes", "* diff=pwn\n");
    fixture.write("note.txt", "hello\n");
    fixture.git(&["add", "note.txt", ".gitattributes"]);
    fixture.git(&["commit", "-m", "one"]);
    let oid = fixture.git(&["rev-parse", "HEAD"]);
    assert!(!marker.exists(), "marker must start absent");

    let hover = commit_hover(&fixture.git, &fixture.root, &oid).expect("commit hover parses");
    let diff =
        file_diff(&fixture.git, &fixture.root, &oid, "note.txt", None).expect("file diff parses");

    assert!(!marker.exists(), "textconv ran while reading the commit");
    assert_eq!(hover.oid, oid);
    assert!(
        diff.lines.iter().any(|line| line.text == "hello"),
        "file diff did not contain the committed line: {diff:?}"
    );
    // Control: git's own `show` runs the repository's textconv, so the
    // missing marker above is the client's doing.
    fixture.git(&["show", "HEAD"]);
    assert!(
        marker.exists(),
        "control: git show did not run the textconv"
    );
}

/// A partial clone leaves objects out, and git downloads one that a read
/// needs: over ssh it runs the `core.sshCommand` of the repository. The
/// wrapper drops `GIT_NO_LAZY_FETCH`, which git before 2.45 does not know.
#[test]
fn reading_a_partial_clone_never_runs_its_ssh_command() {
    let fixture = Fixture::init();
    fixture.write("note.txt", "hello\n");
    fixture.git(&["add", "note.txt"]);
    fixture.git(&["commit", "-m", "one"]);
    let oid = fixture.git(&["rev-parse", "HEAD"]);
    let blob = fixture.git(&["rev-parse", "HEAD:note.txt"]);
    let (folder, name) = blob.split_at(2);
    fs::remove_file(fixture.root.join(".git/objects").join(folder).join(name))
        .expect("leave the blob out");
    let marker = fixture.marker("ssh-ran");
    let ssh = fixture.tmp.path().join("ssh.sh");
    let body = format!("#!/bin/sh\ntouch {}\nexit 1\n", common::sh_quote(&marker));
    common::write_executable(&ssh, &body);
    let ssh = ssh.display().to_string();
    for (key, value) in [
        ("remote.origin.promisor", "true"),
        ("remote.origin.url", "ssh://host.invalid/repo"),
        ("core.sshCommand", ssh.as_str()),
        ("core.repositoryFormatVersion", "1"),
        // Last: git before 2.19 refuses the repository from here on.
        ("extensions.partialClone", "origin"),
    ] {
        fixture.git(&["config", key, value]);
    }
    let old_git = fixture.tmp.path().join("old-git");
    let real = common::sh_quote(&fixture.git.path);
    common::write_executable(
        &old_git,
        &format!("#!/bin/sh\nunset GIT_NO_LAZY_FETCH\nexec {real} \"$@\"\n"),
    );
    let git = Git {
        path: old_git.clone(),
        version: fixture.git.version.clone(),
    };

    let hover = commit_hover(&git, &fixture.root, &oid);
    let diff = file_diff(&git, &fixture.root, &oid, "note.txt", None);

    assert!(!marker.exists(), "a read ran the repository's ssh command");
    assert!(hover.is_err() && diff.is_err(), "{hover:?} {diff:?}");
    // Control: the same read, with the protocols git allows by default.
    // Partial clones arrived in git 2.19.
    if git.version.numbers() >= (2, 19, 0) {
        let show = common::git_command(&old_git, fixture.tmp.path(), &fixture.root)
            .args(["show", "HEAD"])
            .output()
            .expect("git show");
        assert!(marker.exists(), "control: the trap is not armed: {show:?}");
    }
}

/// A clone can carry, as plain files, a folder that is itself a repository,
/// with its own hooks and `core.sshCommand`. Opening it runs nothing, and every
/// write refuses it, bare or with itself as its work tree. A worktree linked to
/// a bare repository has a `.git` of its own, so it still works.
///
/// Newer Git calls the second kind the inside of a `.git`, so it does not open.
#[test]
fn a_repository_planted_in_a_clone_refuses_every_write() {
    let fixture = Fixture::init();
    fixture.write("note.txt", "hello\n");
    fixture.git(&["add", "note.txt"]);
    fixture.git(&["commit", "-m", "one"]);
    for branch in ["linked", "other"] {
        fixture.git(&["branch", branch]);
    }
    let planted = fixture.tmp.path().join("vendored");
    let linked = fixture.tmp.path().join("worktree");
    let utf8 = |path: &Path| path.to_str().expect("UTF-8 temp path").to_owned();
    fixture.git(&[
        "clone",
        "--bare",
        "--",
        &utf8(&fixture.root),
        &utf8(&planted),
    ]);
    let git_there = |args: &[&str]| {
        let mut command = common::git_command(&fixture.git.path, fixture.tmp.path(), &planted);
        common::git_output(command.args(args), args)
    };
    git_there(&["worktree", "add", &utf8(&linked), "linked"]);
    let marker = fixture.marker("planted-ran");
    let trap = format!("#!/bin/sh\ntouch {}\nexit 1\n", common::sh_quote(&marker));
    let ssh = fixture.tmp.path().join("ssh.sh");
    common::write_executable(&ssh, &trap);
    common::write_executable(&planted.join("hooks/post-checkout"), &trap);
    for (key, value) in [
        ("branch.main.remote", "origin"),
        ("branch.main.merge", "refs/heads/main"),
        ("remote.origin.url", "ssh://host.invalid/repo"),
        ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
        ("core.sshCommand", &utf8(&ssh)),
    ] {
        git_there(&["config", key, value]);
    }

    // Control: both traps are armed, and the linked worktree may write.
    let _ = fetch(&fixture.git, &linked, "main");
    assert!(marker.exists(), "control: the ssh command is not armed");
    remove_artifact(&marker);
    let _ = switch_branch(&fixture.git, &linked, "other");
    assert!(marker.exists(), "control: the hook is not armed");
    remove_artifact(&marker);

    for bare in ["true", "false"] {
        git_there(&["config", "core.bare", bare]);
        if bare == "false" {
            git_there(&["config", "core.worktree", "."]);
        }
        let opened = inspect(&fixture.git, &planted);
        assert!(
            matches!(opened, Ok(_) | Err(GitError::InsideGitDir(_))),
            "core.bare={bare}: {opened:?}"
        );
        let writes = [
            ("fetch", fetch(&fixture.git, &planted, "main")),
            ("pull", pull_ff_only(&fixture.git, &planted)),
            (
                "switch",
                switch_branch(&fixture.git, &planted, "linked").map(drop),
            ),
        ];
        for (write, result) in writes {
            let error = result.expect_err(write).to_string();
            assert!(
                error.contains("without a .git folder"),
                "{write:?} with core.bare={bare}: {error}"
            );
        }
        assert!(!marker.exists(), "core.bare={bare}: planted code ran");
    }
}

const MANY_BRANCHES: usize = 30;

/// `branches()` runs one `for-each-ref` and at most one `rev-list --count`
/// per local branch with a commit. A second git per branch would multiply the
/// cost of opening a repository with many branches. A branch listed without
/// a commit has nothing to count.
#[test]
fn branches_spawn_at_most_one_count_per_branch() {
    let tmp = TempDir::with_prefix("cthulhu-git-security-branches-").expect("temp dir");
    let link = link_fake(tmp.path(), "fake-git");
    write_mode(&link, "branches");
    let mut refs = Vec::new();
    for index in 0..MANY_BRANCHES {
        let name = format!("b{index:02}");
        let oid = format!("{:040x}", index + 1);
        refs.extend(name.as_bytes());
        refs.push(0x1f);
        refs.extend(oid.as_bytes());
        refs.extend_from_slice(b"\x1f\x1f\x1f\x1f1700000000\n");
    }
    refs.extend_from_slice(b"empty\x1f\x1f\x1f\x1f\x1f\n");
    fs::write(sidecar(&link, ".refs"), refs).expect("refs sidecar");
    let git = probe_fake(&link);
    let root = tmp.path().join("repo");
    fs::create_dir(&root).expect("repo dir");

    let listed = branches(&git, &root, &Head::Branch("b00".to_owned())).expect("branches");
    assert_eq!(listed.len(), MANY_BRANCHES + 1);
    for branch in &listed {
        let count = if branch.oid.is_some() { 4 } else { 0 };
        assert_eq!(branch.commit_count, count, "{}", branch.name);
    }
    assert!(
        listed
            .iter()
            .any(|branch| branch.name == "empty" && branch.oid.is_none()),
        "{listed:?}"
    );

    let log = fs::read_to_string(sidecar(&link, ".invocations")).expect("read invocations");
    let commands: Vec<&str> = log.lines().collect();
    let for_each = commands
        .iter()
        .filter(|line| **line == "for-each-ref")
        .count();
    let rev_lists = commands.iter().filter(|line| **line == "rev-list").count();
    assert_eq!(for_each, 1, "invocations: {commands:?}");
    assert!(rev_lists <= MANY_BRANCHES, "invocations: {commands:?}");
    assert_eq!(
        commands.len(),
        for_each + rev_lists,
        "invocations: {commands:?}"
    );
}
