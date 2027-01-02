//! The read-only git boundary.
//!
//! Opening a repository must not execute the filters, hooks or textconv of
//! that repository, must not hide the real history, and must reject unbounded
//! or ambiguous git output. The history graph is a later
//! `branch_graph` log (`--max-count`, not `log -1`) and is held to the same
//! rules. Tests do not change this process's environment or working directory.
//! Inherited variables are applied only to a child re-exec of this binary.

#[path = "common/mod.rs"]
mod common;

use std::env;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime};

use cthulhu_git::git::{
    Change, DiscoverInputs, FileView, Git, GitError, GraphTip, Head, OVERRIDE_VAR, RepoInfo,
    Snapshot, Touched, WorkSide, branch_graph, branches, commit, commit_hover, count_commits,
    delete_branch, discover_with, fetch, file_diff, glance, head_commit_oid, inspect, is_on_remote,
    pull_ff_only, stage, stage_all, switch_branch, unstage, unstage_all, work_diff, work_status,
};
use tempfile::TempDir;

const CHILD_TEST: &str = "child_opens_repo_under_hostile_git_variables";
const CHILD_TARGET: &str = "CTHULHU_CHILD_TARGET";
const CHILD_ROOT: &str = "CTHULHU_CHILD_ROOT";
const CHILD_BRANCH: &str = "CTHULHU_CHILD_BRANCH";
const CHILD_HISTORY: &str = "CTHULHU_CHILD_HISTORY";
const CHILD_REQUIRED: &str = "CTHULHU_CHILD_REQUIRED";
const CHILD_SENTINEL: &str = "CTHULHU_CHILD_SENTINEL";
#[cfg(unix)]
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
# One shared fake git. Sidecar files next to the invoked launcher select behavior.
# Windows starts git.exe, which sets CTHULHU_FAKE_SELF to that launcher.
# The quoting test sets this and a PATH that hides the real git; printf is a builtin.
self=${CTHULHU_FAKE_SELF:-$0}
if [ -n "${CTHULHU_FAKE_ARGV_LOG-}" ]; then
  printf '%s\0' "$@" > "$CTHULHU_FAKE_ARGV_LOG"
  exit 0
fi
mode=$(cat "$self.mode" 2>/dev/null || echo version)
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
        # The producer records its own Windows pid before it writes, so a
        # kill that lands as soon as the cap is hit still leaves the file.
        { echo $(cat /proc/$$/winpid 2>/dev/null || echo $$) > "$self.producer"; dd if=/dev/zero bs=1048576 count=32 2>/dev/null | tr '\0' 'A'; } &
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
    echo $(cat /proc/$!/winpid 2>/dev/null || echo $!) > "$self.writer"
    exit 0
    ;;
  fail-stderr)
    if [ "$1" = "--version" ]; then
      echo "git version 2.43.0"
      exit 0
    fi
    if [ -f "$self.stderr" ]; then
      cat "$self.stderr" >&2
    fi
    if [ -f "$self.exit" ]; then
      exit "$(cat "$self.exit")"
    fi
    exit 128
    ;;
  record-argv)
    if [ ! -f "$self.log" ]; then
      echo "missing argv log sidecar" >&2
      exit 1
    fi
    log=$(cat "$self.log")
    printf '%s\0' "$@" > "$log"
    exit 0
    ;;
  record-command)
    if [ "$1" = "--version" ]; then
      echo "git version 2.43.0"
      exit 0
    fi
    if [ ! -f "$self.log" ]; then
      echo "missing argv log sidecar" >&2
      exit 1
    fi
    log=$(cat "$self.log")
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
          echo for-each-ref >> "$self.invocations"
          cat "$self.refs"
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
    read=$(cat "$self.read")
    case " $* " in
      *" $read "*)
        cat "$self.stdout"
        exit 0
        ;;
    esac
    exec "$(cat "$self.real")" "$@"
    ;;
  *)
    echo "unknown fake git mode: $mode" >&2
    exit 1
    ;;
esac
"#;

/// Git for Windows and its `sh` both accept `/`. A backslash in a config
/// value or a hook body is an escape, so every path that git or the script
/// reads is written with `/`.
fn git_path(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

fn sh_path(path: &Path) -> String {
    common::sh_quote(Path::new(&git_path(path)))
}

fn sidecar(link: &Path, suffix: &str) -> PathBuf {
    let mut name = link.file_name().expect("fake git name").to_os_string();
    name.push(suffix);
    link.with_file_name(name)
}

fn link_fake(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).expect("fake git dir");
    #[cfg(unix)]
    {
        let path = dir.join(name);
        symlink(
            common::shared_script("cthulhu-git-security-fake-git.sh", FAKE_GIT_SCRIPT),
            &path,
        )
        .expect("symlink fake git");
        path
    }
    #[cfg(windows)]
    {
        plant_windows_fake(dir, name)
    }
}

/// Windows cannot run the shell script or a symlink. The same body lives in
/// `fake-git.sh`; the native launcher answers `--version` and hands every
/// other call to Git's `sh.exe`.
#[cfg(windows)]
fn plant_windows_fake(dir: &Path, name: &str) -> PathBuf {
    common::fake_git::plant_script(dir, &format!("{name}.exe"), "fake-git.sh", FAKE_GIT_SCRIPT)
}

/// A git that drops `GIT_NO_LAZY_FETCH`, so a read of a partial clone may
/// connect. Unix runs the script; Windows starts a native launcher that
/// hands it to Git's `sh.exe`.
fn plant_old_git(dir: &Path, real: &Path) -> PathBuf {
    let body = format!(
        "#!/bin/sh\nunset GIT_NO_LAZY_FETCH\nexec {} \"$@\"\n",
        sh_path(real)
    );
    #[cfg(unix)]
    {
        let path = dir.join("old-git");
        common::write_executable(&path, &body);
        path
    }
    #[cfg(windows)]
    {
        common::fake_git::plant_script(dir, "old-git.exe", "old-git.sh", &body)
    }
}

fn write_mode(link: &Path, mode: &str) {
    fs::write(sidecar(link, ".mode"), mode).expect("write fake git mode");
}

fn probe_fake(path: &Path) -> Git {
    let inputs = DiscoverInputs {
        override_path: Some(path.to_path_buf().into()),
        path_var: None,
        exe_name: if cfg!(windows) { "git.exe" } else { "git" },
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
    common::write_executable(&script, &format!("#!/bin/sh\ntouch {}\n", sh_path(&marker)));
    fixture.git(&["config", "--local", key, &git_path(&script)]);
    marker
}

/// `git args` in `root` through [`common::isolate`], with no pager and no stdin.
fn repo_git(git: &Git, scratch: &Path, root: &Path, args: &[&str]) -> String {
    let mut command = common::git_command(&git.path, scratch, root);
    command.stdin(Stdio::null()).arg("--no-pager").args(args);
    common::trimmed_stdout(common::git_output(&mut command, args))
}

fn make_stat_dirty(path: &Path) {
    // Windows refuses `set_modified` on a handle opened read-only.
    let file = fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("tracked file");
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
        common::canonical(&self.root)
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
    let root = common::canonical(check.target);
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

#[cfg(unix)]
fn dubious_stderr(path: &str) -> String {
    format!("fatal: detected dubious ownership in repository at '{path}'\n")
}

#[cfg(unix)]
fn inspect_fake_stderr_at(dir: &Path, repo: &Path, stderr: &str) -> GitError {
    let fake = link_fake(dir, "fake-git");
    write_mode(&fake, "fail-stderr");
    fs::write(sidecar(&fake, ".stderr"), stderr).expect("stderr fixture");
    fs::write(sidecar(&fake, ".exit"), "128\n").expect("exit fixture");
    let git = probe_fake(&fake);
    fs::create_dir_all(repo).expect("workdir");
    inspect(&git, repo).expect_err("fake git must fail the open")
}

#[cfg(unix)]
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
fn opening_and_history_never_run_a_repo_clean_filter() {
    let fixture = Fixture::with_tracked_commit();
    let marker = plant_poke(&fixture, "filter.evil.clean", "clean-filter");
    fixture.write(".gitattributes", "* filter=evil\n");
    make_stat_dirty(&fixture.root.join("tracked.txt"));
    open_and_keep_history(&fixture, &marker, "filter.evil.clean");
    assert_git_itself_runs_it(&fixture, &marker, &["status"]);
}

#[test]
fn opening_and_history_never_run_repo_hooks() {
    let fixture = Fixture::with_tracked_commit();
    let marker = fixture.marker("hooks-ran");
    let hooks = fixture.tmp.path().join("hooks");
    let body = format!("#!/bin/sh\ntouch {}\n", sh_path(&marker));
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
    fixture.git(&["config", "--local", "core.hooksPath", &git_path(&hooks)]);
    open_and_keep_history(&fixture, &marker, "core.hooksPath");
    let hooks_path = format!("core.hooksPath={}", git_path(&hooks));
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
    let extra = [("GIT_SHALLOW_FILE", git_path(&shallow))];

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

#[cfg(unix)]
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

#[cfg(unix)]
#[test]
fn unsafe_repository_suggestion_pastes_as_one_shell_word() {
    let tmp = TempDir::with_prefix("cthulhu-git-security-quote-").expect("temp dir");
    let path = format!("{}/o'reilly", tmp.path().display());
    let marker = tmp.path().join("injection-marker");
    assert_dubious_path_is_quoted(&path, &marker, tmp.path());
}

/// Each shell of Windows stores exactly the folder that was offered, and runs
/// nothing that its name holds.
#[cfg(windows)]
#[test]
fn unsafe_repository_suggestion_pastes_as_one_word_on_windows() {
    use std::os::windows::process::CommandExt;

    const ANY: &str = "If you trust it, run: ";
    const SOME: &str = "If you trust it, run in PowerShell or Git Bash: ";
    // (the folder, the value stored)
    const CASES: [(&str, &str); 9] = [
        (r"C:\src\repo", "C:/src/repo"),
        ("C:/src/o'brien", "C:/src/o'brien"),
        (
            "C:/src/x\u{2019};mkdir pwned;\u{2019}y",
            "C:/src/x\u{2019};mkdir pwned;\u{2019}y",
        ),
        ("C:/src/x';mkdir pwned;'y", "C:/src/x';mkdir pwned;'y"),
        ("C:/src/a&mkdir pwned&b", "C:/src/a&mkdir pwned&b"),
        (
            "C:/src/(1) [2] {3} #4,5;6=7+8@9^0~",
            "C:/src/(1) [2] {3} #4,5;6=7+8@9^0~",
        ),
        ("C:/src/café", "C:/src/café"),
        (
            r"\\server\share\my repo",
            "%(prefix)///server/share/my repo",
        ),
        (
            r"\\server\c$\$(mkdir pwned) `mkdir pwned`",
            "%(prefix)///server/c$/$(mkdir pwned) `mkdir pwned`",
        ),
    ];
    let git = Git::discover().expect("system git");
    // `safe.directory` and `GIT_CONFIG_GLOBAL` came with these.
    if git.version.numbers() < (2, 36, 0) {
        return;
    }
    let tmp = TempDir::with_prefix("cthulhu-git-security-quote-").expect("temp dir");
    let system32 = PathBuf::from(env::var_os("SystemRoot").expect("SystemRoot")).join("System32");
    let bash = git
        .path
        .ancestors()
        .map(|folder| folder.join(r"bin\bash.exe"))
        .find(|bash| bash.is_file());
    let path = env::join_paths(
        git.path
            .parent()
            .map(Path::to_path_buf)
            .into_iter()
            .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default())),
    )
    .expect("PATH");

    let shells = [
        (
            "PowerShell",
            Some(system32.join(r"WindowsPowerShell\v1.0\powershell.exe")),
        ),
        ("cmd", Some(system32.join("cmd.exe"))),
        ("Git Bash", bash),
    ];
    for (shell, program) in shells {
        let Some(program) = program else { continue };
        let config = tmp.path().join("global.gitconfig");
        fs::write(&config, "").expect("empty config");
        let mut script = String::new();
        let mut expected = Vec::new();
        for (folder, value) in CASES {
            let message = GitError::UnsafeRepository(PathBuf::from(folder)).to_string();
            let command = match (message.split_once(ANY), message.split_once(SOME)) {
                (Some((_, command)), _) => command,
                (None, Some((_, command))) if shell != "cmd" => command,
                (None, Some(_)) => continue,
                (None, None) => panic!("{folder:?}: no command in {message}"),
            };
            script.push_str(command);
            script.push('\n');
            expected.push(value);
        }
        #[expect(
            clippy::disallowed_methods,
            reason = "this program is not git; it is the shell the command is pasted into"
        )]
        let mut command = Command::new(program);
        match shell {
            "PowerShell" => command.args(["-NoProfile", "-NonInteractive", "-Command", &script]),
            // One line, as pasted. `/S` keeps the quotes inside.
            "cmd" => command.raw_arg(format!(
                "/D /S /C \"{}\"",
                script.trim_end().replace('\n', " & ")
            )),
            _ => command.args(["--noprofile", "--norc", "-c", &script]),
        };
        let output = command
            .current_dir(tmp.path())
            .env("PATH", &path)
            .env("HOME", tmp.path())
            .env("GIT_CONFIG_GLOBAL", &config)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("GIT_CONFIG_PARAMETERS")
            .env_remove("GIT_CONFIG_COUNT")
            .stdin(Stdio::null())
            .output()
            .expect("run the shell");
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(!tmp.path().join("pwned").exists(), "{shell}: {script}");
        let args = ["config", "--file", "global.gitconfig", "-z", "--get-all"];
        let mut read = common::git_command(&git.path, tmp.path(), tmp.path());
        let stored = common::git_output(read.args(args).arg("safe.directory"), &args).stdout;
        let stored = String::from_utf8(stored).expect("UTF-8");
        let stored: Vec<&str> = stored.split_terminator('\0').collect();
        assert_eq!(stored, expected, "{shell}: {said}\n{script}");
    }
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
            call: |git, root, oid| count_commits(git, root, oid).map(drop),
            named: "git rev-list --count",
        },
        Garbled {
            case: "whether a commit was pushed",
            detached: false,
            read: "rev-list --max-count=1",
            printed: GARBAGE,
            call: |git, root, oid| is_on_remote(git, root, oid, "origin").map(drop),
            named: "git rev-list --max-count=1",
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
        sh_path(marker)
    );
    common::write_executable(path, &body);
}

fn write_stripping_clean(path: &Path, marker: &Path) {
    let quoted = sh_path(marker);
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
        sh_path(log),
        sh_path(marker)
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
        let expected = [SWITCH_EXEC_PREFIX, &["switch", "--no-guess", "--", name]].concat();
        assert_eq!(recorded_argv(&argv_log), expected, "{name:?}");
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

    let origin_path = common::canonical(&origin.root);
    let evil_path = common::canonical(&evil.root);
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
    local.git(&["config", "--local", "include.path", &git_path(&included)]);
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
        &git_path(&fixture.tmp.path().join("clean.sh")),
    ]);
    fixture.git(&[
        "config",
        "--local",
        "filter.evil.smudge",
        &git_path(&fixture.tmp.path().join("smudge.sh")),
    ]);
    fixture.git(&["config", "--local", "core.hooksPath", &git_path(&hooks)]);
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
            sh_path(&marker)
        ),
    );
    let script_arg = git_path(&script);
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
    assert_eq!(
        diff,
        FileView::Texts {
            old: String::new(),
            new: "hello\n".to_owned(),
        }
    );
    // Control: git's own `show` runs the repository's textconv, so the
    // missing marker above is the client's doing.
    fixture.git(&["show", "HEAD"]);
    assert!(
        marker.exists(),
        "control: git show did not run the textconv"
    );
}

/// Everything the window asks about the work tree: the list, and each half of
/// every change in it.
fn read_work_tree(git: &Git, root: &Path) -> Result<Vec<Change>, GitError> {
    let changes = work_status(git, root)?;
    for change in &changes {
        for side in [WorkSide::Staged, WorkSide::Unstaged] {
            work_diff(git, root, change, side)?;
        }
    }
    Ok(changes)
}

/// Comparing the work tree with the index is where git runs the filters a
/// repository names, and `git status` runs them in each submodule too. None
/// of it may run because the window looked.
#[test]
fn reading_the_work_tree_never_runs_code_of_the_repository() {
    // (config key, attribute that names it, a git command that runs it)
    let traps: [(&str, &str, Option<&[&str]>); 9] = [
        ("filter.evil.clean", "* filter=evil", Some(&["status"])),
        ("filter.evil.process", "* filter=evil", Some(&["status"])),
        (
            "filter.Two Words.v1.clean",
            "[attr]mine filter=Two\n* filter=evil",
            None,
        ),
        ("diff.evil.textconv", "* diff=evil", Some(&["diff"])),
        ("diff.evil.command", "* diff=evil", Some(&["diff"])),
        ("diff.external", "", Some(&["diff"])),
        // `isolate` turns it off for the control.
        ("core.fsmonitor", "", None),
        ("core.pager", "", None),
        ("core.sshCommand", "", None),
    ];
    for (key, attributes, control) in traps {
        let fixture = Fixture::with_two_commits();
        fixture.write("staged.txt", "one\n");
        fixture.git(&["add", "staged.txt"]);
        let marker = plant_poke(&fixture, key, "ran");
        let info = fixture.root.join(".git/info");
        fs::create_dir_all(&info).expect("info");
        fs::write(info.join("attributes"), format!("{attributes}\n")).expect("attributes");
        fixture.git(&["config", "filter.evil.required", "true"]);
        fixture.write("tracked.txt", "three\n");
        fixture.write("untracked.txt", "new\n");
        make_stat_dirty(&fixture.root.join("staged.txt"));

        let listed = read_work_tree(&fixture.git, &fixture.root)
            .unwrap_or_else(|error| panic!("{key:?}: {error}"));

        assert_did_not_run(&marker, key);
        let paths: Vec<&str> = listed.iter().map(|change| change.path.as_str()).collect();
        assert_eq!(
            paths,
            ["staged.txt", "tracked.txt", "untracked.txt"],
            "{key:?}"
        );
        if let Some(args) = control {
            // The trap fails as a filter; what counts is that it ran.
            let mut command =
                common::git_command(&fixture.git.path, fixture.tmp.path(), &fixture.root);
            let output = command.args(args).output().expect("control git");
            assert!(marker.exists(), "control: {key:?} is not armed: {output:?}");
        }
    }
}

/// git splits a `-c` at its first `=`, so a filter with one in its name
/// cannot be turned off. The read is refused instead of running it.
#[test]
fn a_filter_that_cannot_be_turned_off_is_refused() {
    let fixture = Fixture::with_tracked_commit();
    let marker = plant_poke(&fixture, "filter.a=b.clean", "ran");
    fixture.write(".gitattributes", "* filter=a=b\n");
    make_stat_dirty(&fixture.root.join("tracked.txt"));

    let refused = work_status(&fixture.git, &fixture.root);

    assert_did_not_run(&marker, "filter.a=b.clean");
    let error = refused.expect_err("the filter cannot be turned off");
    assert!(error.to_string().contains("a=b"), "{error}");
}

/// `git status` looks inside each submodule, with that repository's own
/// filters, which the config of this one does not name.
#[test]
fn reading_the_work_tree_does_not_enter_a_submodule() {
    let fixture = Fixture::with_tracked_commit();
    let inner = fixture.root.join("inner");
    fs::create_dir(&inner).expect("folder");
    common::init_main(&fixture.git.path, fixture.tmp.path(), &inner, &["init"]);
    let git_inside = |args: &[&str]| repo_git(&fixture.git, fixture.tmp.path(), &inner, args);
    fs::write(inner.join("file.txt"), "one\n").expect("write");
    git_inside(&["add", "file.txt"]);
    git_inside(&["commit", "-m", "inner"]);
    fixture.git(&["add", "inner"]);
    fixture.git(&["commit", "-m", "submodule"]);
    let marker = fixture.marker("ran");
    let script = fixture.tmp.path().join("inner.sh");
    common::write_executable(&script, &format!("#!/bin/sh\ntouch {}\n", sh_path(&marker)));
    git_inside(&["config", "filter.evil.clean", &git_path(&script)]);
    fs::write(inner.join(".gitattributes"), "* filter=evil\n").expect("write");
    make_stat_dirty(&inner.join("file.txt"));

    let listed = read_work_tree(&fixture.git, &fixture.root).expect("read");

    assert_did_not_run(&marker, "a submodule's filter");
    assert_eq!(listed, []);
    assert_git_itself_runs_it(&fixture, &marker, &["status"]);
}

/// A read that refreshes the index writes it, and holds its lock against a
/// git in the user's terminal.
#[test]
fn reading_the_work_tree_does_not_write_the_index() {
    let fixture = Fixture::with_two_commits();
    fixture.write("changed.txt", "one\n");
    fixture.git(&["add", "changed.txt"]);
    fixture.write("changed.txt", "two\n");
    make_stat_dirty(&fixture.root.join("tracked.txt"));
    let index = fixture.root.join(".git/index");
    let before = fs::read(&index).expect("index");
    read_work_tree(&fixture.git, &fixture.root).expect("read");
    assert_eq!(fs::read(&index).expect("index"), before, "a read wrote it");
    fixture.git(&["status"]);
    assert_ne!(
        fs::read(&index).expect("index"),
        before,
        "control: git status had nothing to refresh"
    );
}

/// A partial clone leaves objects out, and git downloads one that a read
/// needs: over ssh it runs the `core.sshCommand` of the repository. The
/// wrapper drops `GIT_NO_LAZY_FETCH`, which git before 2.45 does not know.
#[test]
fn reading_a_partial_clone_never_runs_its_ssh_command() {
    let fixture = Fixture::with_tracked_commit();
    let oid = fixture.git(&["rev-parse", "HEAD"]);
    let blob = fixture.git(&["rev-parse", "HEAD:tracked.txt"]);
    let (folder, name) = blob.split_at(2);
    fs::remove_file(fixture.root.join(".git/objects").join(folder).join(name))
        .expect("leave the blob out");
    let marker = fixture.marker("ssh-ran");
    let ssh = fixture.tmp.path().join("ssh.sh");
    let body = format!("#!/bin/sh\ntouch {}\nexit 1\n", sh_path(&marker));
    common::write_executable(&ssh, &body);
    let ssh = git_path(&ssh);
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
    let old_git = plant_old_git(fixture.tmp.path(), &fixture.git.path);
    let git = Git {
        path: old_git.clone(),
        version: fixture.git.version.clone(),
    };

    let hover = commit_hover(&git, &fixture.root, &oid);
    let diff = file_diff(&git, &fixture.root, &oid, "tracked.txt", None);
    fixture.write("tracked.txt", "two\n");
    let work = read_work_tree(&git, &fixture.root);

    assert!(!marker.exists(), "a read ran the repository's ssh command");
    assert!(hover.is_err() && diff.is_err(), "{hover:?} {diff:?}");
    assert!(work.is_err(), "{work:?}");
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
    let fixture = Fixture::with_tracked_commit();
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
    let trap = format!("#!/bin/sh\ntouch {}\nexit 1\n", sh_path(&marker));
    let ssh = fixture.tmp.path().join("ssh.sh");
    common::write_executable(&ssh, &trap);
    for hook in ["post-checkout", "pre-commit", "post-index-change"] {
        common::write_executable(&planted.join("hooks").join(hook), &trap);
    }
    for (key, value) in [
        ("branch.main.remote", "origin"),
        ("branch.main.merge", "refs/heads/main"),
        ("remote.origin.url", "ssh://host.invalid/repo"),
        ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
        ("core.sshCommand", &git_path(&ssh)),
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

    let snapshot = Snapshot::take(&fixture.git, &fixture.root).expect("snapshot");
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
        // It is not asked what changed: its filters are its own.
        let listed = work_status(&fixture.git, &planted).expect("nothing to list");
        assert_eq!(listed, [], "core.bare={bare}");
        let change = Change::new("tracked.txt", *b" M");
        let mut touched = Touched::default();
        touched.add_all(std::slice::from_ref(&change));
        let shown = work_diff(&fixture.git, &planted, &change, WorkSide::Unstaged);
        // "linked" was left by the switch above.
        let Err(GitError::NotAgreed(deletion)) =
            delete_branch(&fixture.git, &planted, "linked", None)
        else {
            panic!("core.bare={bare}: a deletion nobody agreed to");
        };
        let writes = [
            ("show a change", shown.map(drop)),
            ("stage", stage(&fixture.git, &planted, &change)),
            ("stage all", stage_all(&fixture.git, &planted)),
            ("unstage", unstage(&fixture.git, &planted, &change)),
            ("unstage all", unstage_all(&fixture.git, &planted)),
            ("snapshot", Snapshot::take(&fixture.git, &planted).map(drop)),
            (
                "restore",
                snapshot.restore(&fixture.git, &planted, &touched),
            ),
            (
                "commit",
                commit(&fixture.git, &planted, "planted").map(drop),
            ),
            ("fetch", fetch(&fixture.git, &planted, "main")),
            ("pull", pull_ff_only(&fixture.git, &planted)),
            (
                "switch",
                switch_branch(&fixture.git, &planted, "linked").map(drop),
            ),
            (
                "delete a branch",
                delete_branch(&fixture.git, &planted, "linked", Some(&deletion)).map(drop),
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

/// Opening a repository lists its branches, and there can be hundreds: a git
/// for each one would make it wait on all of them.
#[test]
fn branches_are_listed_by_one_git() {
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
    assert!(
        listed
            .iter()
            .any(|branch| branch.name == "empty" && branch.oid.is_none()),
        "{listed:?}"
    );

    let log = fs::read_to_string(sidecar(&link, ".invocations")).expect("read invocations");
    assert_eq!(log, "for-each-ref\n");
}
