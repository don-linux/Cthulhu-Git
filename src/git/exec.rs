use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use super::branches::Deletion;

/// `--no-optional-locks` needs Git 2.15.
const MIN_GIT_VERSION: (u32, u32, u32) = (2, 15, 0);

const VERSION_PREFIX: &str = "git version ";

/// Inherited `GIT_*` names that stay. Everything else starting with `GIT_` is
/// removed: a fixed list cannot cover `GIT_CONFIG_KEY_<n>` or `GIT_EXEC_PATH`.
/// `SSH_AUTH_SOCK`, `HOME`, and `PATH` are not `GIT_` names, so they stay too.
const KEPT_GIT_VARS: &[&str] = &[
    "GIT_SSH",
    "GIT_SSH_COMMAND",
    "GIT_SSH_VARIANT",
    "GIT_ASKPASS",
];

/// `true` for every inherited `GIT_*` name except `KEPT_GIT_VARS`: a fixed
/// list of dangerous names cannot cover `GIT_CONFIG_KEY_<n>` or the next
/// variable git adds.
pub fn inherited_git_var_is_cleared(name: &str) -> bool {
    name.get(..4)
        .is_some_and(|prefix| env_names_match(prefix, "GIT_"))
        && !KEPT_GIT_VARS.iter().any(|kept| env_names_match(kept, name))
}

/// Environment names compare as the platform does: without regard to case on
/// Windows, where Git for Windows reads `Git_Dir` as `GIT_DIR`, and exactly
/// elsewhere, where `git_dir` is another variable that git never reads.
pub fn env_names_match(left: &str, right: &str) -> bool {
    if cfg!(windows) {
        left.eq_ignore_ascii_case(right)
    } else {
        left == right
    }
}

/// `git --version` should be nearly instant. A candidate that does not answer
/// is skipped so one hung executable cannot hide a later, working git. An
/// action that finds no git asks again, so the limit leaves room for a loaded
/// machine.
const PROBE_TIMEOUT: Duration = Duration::from_secs(1);

/// Bound for a read, so a stalled filesystem cannot pin the worker forever.
/// Long enough for a large local history.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(60);

/// Bound for a write. Fetch and pull wait for a network, and a switch killed
/// halfway leaves the work tree half written, so it is longer than a read's.
pub(super) const WRITE_TIMEOUT: Duration = Duration::from_mins(3);

/// Bound for a commit. Its hooks may build or test the project first, and it
/// writes nothing until they end.
pub(super) const COMMIT_TIMEOUT: Duration = Duration::from_mins(10);

/// How long a git that is stopped has to remove its locks, such as
/// `.git/index.lock`, before it is killed.
#[cfg(unix)]
const STOP_GRACE: Duration = Duration::from_secs(1);

/// The first pause between two looks at whether git has ended. Most reads end
/// within two milliseconds, and opening a repository waits for several in a
/// row. Each pause doubles the one before, up to [`LONGEST_PAUSE`].
const FIRST_PAUSE: Duration = Duration::from_micros(250);

/// How late the end of a long command may be noticed.
const LONGEST_PAUSE: Duration = Duration::from_millis(5);

/// The logs, `for-each-ref` and `show` output this app reads stay far below
/// this; only the patch of a huge file can pass it. A larger stdout is
/// refused instead of being used as a path.
const MAX_GIT_OUTPUT: usize = 8 * 1024 * 1024;

/// What is kept of the output of a write that passed [`MAX_GIT_OUTPUT`]: its
/// end, where a hook says why it failed. The window shows it.
const KEPT_TAIL: usize = 16 * 1024;

/// What goes before that end.
const CUT_MARK: &str = "…\n";

/// A git executable that answered `--version` with a supported version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Git {
    pub path: PathBuf,
    pub version: GitVersion,
}

/// Parsed `git --version`. Only the leading dotted numbers are compared;
/// vendor suffixes such as `.windows.1` or `(Apple Git-154)` are kept in `raw`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GitVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub raw: String,
}

/// What a git child left. `stdout` stays bytes: paths and messages need not
/// be UTF-8. `stderr` is decoded lossily and trimmed. Each is capped at
/// 8 MiB: past that a read is an error, never a cut answer, and a write goes
/// on and keeps only the end.
#[derive(Debug)]
pub struct GitOutput {
    pub stdout: Vec<u8>,
    pub stderr: String,
    pub status: ExitStatus,
}

/// Why git gave no usable answer. The window shows these messages, so they
/// stay stable.
#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("{}", format_not_found(tried))]
    NotFound { tried: Vec<PathBuf> },
    /// Every candidate that might have worked let `--version` pass its limit.
    /// A first launch can do that while a scanner checks the binary.
    #[error(
        "Git did not answer in time ({}). It may still be starting: try again.",
        path_list(.0)
    )]
    NoAnswer(Vec<PathBuf>),
    /// Git is there and does not run: a missing library, or the macOS stub
    /// without the developer tools. Installing Git again may not fix it.
    #[error("Git at {0} could not be used: {1}")]
    Broken(PathBuf, #[source] Box<GitError>),
    #[error("CTHULHU_GIT is set to {0}, which is not an executable file.")]
    BadOverride(PathBuf),
    #[error(
        "Git {0} is too old; version {major}.{minor}.{patch} or newer is required.",
        major = MIN_GIT_VERSION.0,
        minor = MIN_GIT_VERSION.1,
        patch = MIN_GIT_VERSION.2
    )]
    TooOld(GitVersion),
    #[error("{0} is not a directory.")]
    NotADirectory(PathBuf),
    #[error("Could not open {0}: {1}")]
    UnreadableFolder(PathBuf, #[source] io::Error),
    /// macOS keeps the app out of a folder it protects, such as Desktop or
    /// Documents, after the user refused access.
    #[error(
        "macOS does not allow Cthulhu Git to open {0}. To allow it, open System Settings > \
         Privacy & Security > Files & Folders and turn on that folder for Cthulhu Git."
    )]
    AccessDenied(PathBuf),
    #[error("{0} is not inside a Git repository.")]
    NotARepository(PathBuf),
    #[error("{0} cannot be read (permission denied), so Git does not see a repository there.")]
    UnreadableGitDir(PathBuf),
    #[error("{0} holds Git's own files, not a working folder. Pick the folder that contains .git.")]
    InsideGitDir(PathBuf),
    #[error("{}", format_unsafe(.0))]
    UnsafeRepository(PathBuf),
    #[error("Could not run git: {0}")]
    Spawn(#[source] io::Error),
    #[error("{command} failed (timed out): git exceeded the time limit")]
    TimedOut { command: String },
    #[error("{command} was cancelled")]
    Cancelled { command: String },
    #[error("{command} failed (output limit): git output exceeded the limit")]
    OutputLimit { command: String },
    #[error("{command} failed (rejected): {stderr}")]
    Rejected { command: String, stderr: String },
    #[error("{command} failed ({status}){suffix}", suffix = stderr_suffix(stderr))]
    Command {
        command: String,
        status: ExitStatus,
        stderr: String,
    },
    /// The window asks instead of showing this.
    #[error("{} was not deleted: nobody agreed to it yet.", .0.name)]
    NotAgreed(Deletion),
}

fn path_list(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_not_found(tried: &[PathBuf]) -> String {
    let mut message = String::from(
        "Git was not found. Install Git or set CTHULHU_GIT to the full path of the git executable.",
    );
    if !tried.is_empty() {
        message.push_str(" Searched: ");
        message.push_str(&path_list(tried));
    }
    message
}

fn format_unsafe(path: &Path) -> String {
    format!(
        "Git refuses to open {0} because it is owned by another user. \
         If you trust it, run: git config --global --add safe.directory {1}",
        path.display(),
        shell_quote(&path.to_string_lossy())
    )
}

fn stderr_suffix(stderr: &str) -> String {
    if stderr.is_empty() {
        String::new()
    } else {
        format!(": {stderr}")
    }
}

/// Characters of what `git --version` said kept in its error, when it failed
/// or answered something else.
const VERSION_ECHO_CHARS: usize = 80;

/// The start of what a version probe printed. Home and Settings show it: it
/// is enough to recognize, and the rest may be megabytes.
fn echo_start(text: &str) -> String {
    let first = text.lines().next().unwrap_or_default().trim();
    let mut shown: String = first.chars().take(VERSION_ECHO_CHARS).collect();
    if shown.len() < first.len() {
        shown.push('…');
    }
    shown
}

pub(crate) fn rejected(command: &str, stderr: impl Into<String>) -> GitError {
    GitError::Rejected {
        command: command.to_owned(),
        stderr: stderr.into(),
    }
}

impl Git {
    /// Asks `path --version` and returns it without checking the version floor.
    pub(crate) fn probe(path: &Path) -> Result<Self, GitError> {
        let output = capture(
            command(path).arg("--version"),
            PROBE_TIMEOUT,
            "git --version",
            None,
            Purpose::Read,
        )?;
        if !output.status.success() {
            return Err(GitError::Command {
                command: "git --version".to_owned(),
                status: output.status,
                stderr: echo_start(&output.stderr),
            });
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let version = GitVersion::parse(&stdout).ok_or_else(|| {
            rejected(
                "git --version",
                format!("unrecognized version output: {}", echo_start(&stdout)),
            )
        })?;

        Ok(Self {
            path: path.to_path_buf(),
            version,
        })
    }

    /// Runs `git <args>` in `cwd` without a shell, bounded by `COMMAND_TIMEOUT`.
    ///
    /// `--no-optional-locks` skips locks a read does not need. A command that
    /// must write, such as pull, still takes its required locks. The user's
    /// environment is inherited (credential helpers, ssh-agent) except every
    /// `GIT_*` variable other than `KEPT_GIT_VARS`.
    pub fn run(&self, cwd: &Path, args: &[&str]) -> Result<GitOutput, GitError> {
        self.run_for(cwd, args, COMMAND_TIMEOUT)
    }

    /// Like [`Git::run`], with a caller-chosen limit.
    pub fn run_for(
        &self,
        cwd: &Path,
        args: &[&str],
        timeout: Duration,
    ) -> Result<GitOutput, GitError> {
        self.read(cwd, &[], args, timeout, &command_line(args))
    }

    /// A read with `settings` given to git as `-c`, which no error repeats:
    /// one names only the subcommand.
    pub(super) fn run_with(
        &self,
        cwd: &Path,
        settings: &[String],
        args: &[&str],
    ) -> Result<GitOutput, GitError> {
        self.read(cwd, settings, args, COMMAND_TIMEOUT, &subcommand(args))
    }

    fn read(
        &self,
        cwd: &Path,
        settings: &[String],
        args: &[&str],
        timeout: Duration,
        shown: &str,
    ) -> Result<GitOutput, GitError> {
        let mut command = command(&self.path);
        for setting in settings {
            command.args(["-c", setting]);
        }
        // Reading an object that a partial clone left out would connect, with
        // the repository's own `core.sshCommand`. Git before 2.45 does not
        // know this name, so no protocol is allowed either.
        let lazy = std::env::var_os("GIT_NO_LAZY_FETCH");
        if !lazy_fetch_allowed(lazy.as_deref()) {
            command.env("GIT_ALLOW_PROTOCOL", "");
        }
        if lazy.is_none() {
            command.env("GIT_NO_LAZY_FETCH", "1");
        }
        capture_in(command, cwd, args, timeout, shown, Purpose::Read)
    }

    /// Like [`Git::run`], but a non-zero exit becomes a typed [`GitError`].
    pub fn require_ok(&self, cwd: &Path, args: &[&str]) -> Result<GitOutput, GitError> {
        succeeded(cwd, args, self.run(cwd, args)?)
    }

    /// For the commands that write, and may connect: fetch, pull, and a
    /// switch, which downloads what a partial clone left out. Deleting a
    /// branch goes through here too, for the refusal below.
    ///
    /// They run the repository's hooks and `core.sshCommand`, so they refuse a
    /// repository with no `.git`. A clone can carry one as plain files, but
    /// git never checks out a path named `.git`. Git 2.38 and newer refuse it
    /// too, with `safe.bareRepository`. Reads stay without the check, so
    /// opening a bare repository still works.
    pub fn require_ok_online(&self, cwd: &Path, args: &[&str]) -> Result<GitOutput, GitError> {
        let output = self.write(cwd, args, WRITE_TIMEOUT, &command_line(args))?;
        succeeded(cwd, args, output)
    }

    /// A write to the index or the history, with the refusal of
    /// [`Git::require_ok_online`]. An error names only the subcommand: the
    /// rest may be hundreds of paths, or the user's message.
    pub(super) fn require_ok_staging(
        &self,
        cwd: &Path,
        args: &[&str],
        timeout: Duration,
    ) -> Result<GitOutput, GitError> {
        let output = self.write(cwd, args, timeout, &subcommand(args))?;
        if output.status.success() {
            return Ok(output);
        }
        // `git commit` says on stdout that there is nothing to commit.
        let said = if output.stderr.is_empty() {
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        } else {
            output.stderr
        };
        Err(classify_failure(cwd, &args[..1], output.status, &said))
    }

    fn write(
        &self,
        cwd: &Path,
        args: &[&str],
        timeout: Duration,
        shown: &str,
    ) -> Result<GitOutput, GitError> {
        if !has_git_folder(cwd) {
            return Err(rejected(
                &subcommand(args),
                "a repository without a .git folder is only read: a clone can carry one with its own hooks",
            ));
        }
        let mut command = command(&self.path);
        command.args(["-c", "safe.bareRepository=explicit"]);
        capture_in(command, cwd, args, timeout, shown, Purpose::Write)
    }
}

/// Stops the writes of one piece of work from another thread.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

thread_local! {
    /// The [`Cancel`] of the work this thread is doing.
    static CANCEL: std::cell::RefCell<Option<Cancel>> = const { std::cell::RefCell::new(None) };
}

impl Cancel {
    /// Stops the write under way as its time limit would, and refuses the
    /// ones after it.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    /// Runs `work` on this thread with its writes under this handle. Reads
    /// go on: after a write that was stopped they tell what it left.
    pub fn scope<T>(&self, work: impl FnOnce() -> T) -> T {
        struct Restore(Option<Cancel>);
        impl Drop for Restore {
            fn drop(&mut self) {
                CANCEL.set(self.0.take());
            }
        }
        let _restore = Restore(CANCEL.replace(Some(self.clone())));
        work()
    }
}

/// Whether `root` holds a `.git`, folder or file. A clone can carry a
/// repository as plain files, but git never checks out a path of that name.
pub(super) fn has_git_folder(root: &Path) -> bool {
    root.join(".git").symlink_metadata().is_ok()
}

fn command_line(args: &[&str]) -> String {
    format!("git {}", args.join(" "))
}

fn subcommand(args: &[&str]) -> String {
    command_line(&args[..args.len().min(1)])
}

/// Runs `command` with the hardened prefix and `args` in `cwd`. `shown` is
/// how an error names it.
fn capture_in(
    mut command: Command,
    cwd: &Path,
    args: &[&str],
    timeout: Duration,
    shown: &str,
    purpose: Purpose,
) -> Result<GitOutput, GitError> {
    capture(
        command
            .current_dir(cwd)
            .arg("--no-optional-locks")
            .arg("--no-pager")
            .arg("--no-replace-objects")
            // Empty, not `false`: Git 2.16–2.35 read the value as a hook
            // program and would run a command named `false` on every
            // index read. Empty turns fsmonitor off in every version.
            .args(["-c", "core.fsmonitor="])
            .args(["-c", "log.showSignature=false"])
            // Since 2.32 `-m` prints a merge the way this key says, and
            // `off` or `remerge` would show it with no files.
            .args(["-c", "log.diffMerges=separate"])
            .args(args),
        timeout,
        shown,
        Some(cwd),
        purpose,
    )
}

fn succeeded(cwd: &Path, args: &[&str], output: GitOutput) -> Result<GitOutput, GitError> {
    if output.status.success() {
        Ok(output)
    } else {
        Err(classify_failure(cwd, args, output.status, &output.stderr))
    }
}

/// Whether the user turned `GIT_NO_LAZY_FETCH` off, with a value git reads as
/// false: `false`, `no` or `off` in any case, or an integer that is zero as
/// `strtoimax` reads it (leading spaces, a sign, `0x`, a `k`, `m` or `g`
/// unit). Git reads an empty value as false too, which is also what it does
/// with no value at all: an empty one says no more than none, so it keeps the
/// protocols off, as none does. A value git cannot read at all makes it stop
/// anyway.
fn lazy_fetch_allowed(value: Option<&OsStr>) -> bool {
    let Some(value) = value.and_then(OsStr::to_str) else {
        return false;
    };
    if ["false", "no", "off"]
        .iter()
        .any(|off| value.eq_ignore_ascii_case(off))
    {
        return true;
    }
    let number = value.trim_start_matches([' ', '\t', '\n', '\x0B', '\x0C', '\r']);
    let number = number
        .trim_prefix(['+', '-'])
        .trim_suffix(['k', 'K', 'm', 'M', 'g', 'G']);
    let digits = number
        .strip_prefix("0x")
        .or_else(|| number.strip_prefix("0X"))
        .unwrap_or(number);
    !digits.is_empty() && digits.bytes().all(|digit| digit == b'0')
}

impl GitVersion {
    /// Parses the first line of `git --version`.
    pub fn parse(output: &str) -> Option<Self> {
        let raw = output
            .lines()
            .next()?
            .trim()
            .strip_prefix(VERSION_PREFIX)?
            .trim();

        let numeric_end = raw
            .find(|ch: char| !ch.is_ascii_digit() && ch != '.')
            .unwrap_or(raw.len());
        let numeric = raw[..numeric_end].trim_end_matches('.');

        let mut parts = numeric.split('.').map(|part| part.parse::<u32>().ok());
        let major = parts.next()??;
        let minor = parts.next().unwrap_or(Some(0))?;
        let patch = parts.next().unwrap_or(Some(0))?;

        Some(Self {
            major,
            minor,
            patch,
            raw: raw.to_owned(),
        })
    }

    pub fn numbers(&self) -> (u32, u32, u32) {
        (self.major, self.minor, self.patch)
    }

    /// At least 2.15.0, and not a pre-release of it such as `2.15.0-rc0`.
    pub fn is_supported(&self) -> bool {
        self.numbers() >= MIN_GIT_VERSION && !is_prerelease(&self.raw)
    }
}

/// `2.15.0-rc0` is not the 2.15.0 release that introduced `--no-optional-locks`.
/// Vendor suffixes (`.windows.1`, `.vfs.0.0`, `(Apple Git-154)`) are that release.
fn is_prerelease(raw: &str) -> bool {
    let rest = raw.trim_start_matches(|ch: char| ch.is_ascii_digit() || ch == '.');
    let rest = rest.to_ascii_lowercase();
    ["-rc", "-alpha", "-beta", "-pre"]
        .iter()
        .any(|marker| rest.starts_with(marker))
}

impl fmt::Display for GitVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

/// The PATH a git child gets: `path` without empty or relative entries, then
/// `extra_dirs_that_exist` that are not on it yet.
///
/// Git runs with the repository as its working directory, so an empty or
/// relative entry would find `ssh`, a credential helper or `gpg` inside the
/// repository. Entries already on `path` stay where they are, so a directory
/// the user put first still wins. Existence is the caller's decision: this
/// does not touch the filesystem.
fn git_child_path(path: &OsStr, extra_dirs_that_exist: &[PathBuf]) -> OsString {
    let mut dirs: Vec<PathBuf> = std::env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .collect();
    for extra in extra_dirs_that_exist {
        if !dirs.iter().any(|dir| dir == extra) {
            dirs.push(extra.clone());
        }
    }
    // A directory that contains the PATH separator cannot be joined. Returning
    // the raw parent would keep its relative entries. An empty result tells
    // [`apply_child_path`] to remove PATH instead.
    std::env::join_paths(dirs).unwrap_or_default()
}

const MACOS_HOMEBREW_BIN: &str = "/opt/homebrew/bin";
const MACOS_USR_LOCAL_BIN: &str = "/usr/local/bin";

/// Homebrew then `/usr/local`, limited to directories `exists` accepts.
///
/// The closure is injected so a test can pretend the directories are there
/// without creating `/opt/homebrew` on the host.
fn macos_gui_path_dirs(exists: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    [MACOS_HOMEBREW_BIN, MACOS_USR_LOCAL_BIN]
        .into_iter()
        .map(PathBuf::from)
        .filter(|dir| exists(dir))
        .collect()
}

/// Sets [`git_child_path`] on `command`. When nothing usable is left PATH is
/// removed: execvp treats an empty PATH as "search the working directory",
/// which is the repository.
fn apply_child_path(command: &mut Command, parent_path: Option<&OsStr>, extras: &[PathBuf]) {
    let path = git_child_path(parent_path.unwrap_or_default(), extras);
    if !path.is_empty() {
        command.env("PATH", path);
    } else if parent_path.is_some() {
        command.env_remove("PATH");
    }
}

/// The single place where git processes are built, so every invocation
/// (including `--version`) gets the same environment and window flags.
fn command(program: &Path) -> Command {
    #[expect(
        clippy::disallowed_methods,
        reason = "this function is the one git child builder; every other call is rejected so a command cannot skip the scrub"
    )]
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    // Remove inherited names before setting the ones this process owns.
    // `env_remove` after `env` would drop `GIT_TERMINAL_PROMPT` too.
    for (key, _) in std::env::vars_os() {
        if key.to_str().is_some_and(inherited_git_var_is_cleared) {
            command.env_remove(key);
        }
    }

    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_PAGER", "cat")
        // `.git/info/grafts` would hide history, as a replace ref would. Git
        // reads this name instead, and there is no such file.
        .env("GIT_GRAFT_FILE", "")
        // The "C" locale exists everywhere and keeps the stderr we match on in English.
        .env("LC_ALL", "C")
        .env("LANGUAGE", "C");

    // The sweep above drops it because it is not in KEPT_GIT_VARS. What the
    // user set stays, for a read and for a write.
    if let Some(value) = std::env::var_os("GIT_NO_LAZY_FETCH") {
        command.env("GIT_NO_LAZY_FETCH", value);
    }

    // ssh asks for a passphrase or about a new host on the terminal the app
    // was started from. Git runs in a group of its own there, so that read
    // stops ssh until the time limit. With this it asks through SSH_ASKPASS,
    // or fails at once.
    if std::env::var_os("SSH_ASKPASS_REQUIRE").is_none() {
        command.env("SSH_ASKPASS_REQUIRE", "force");
    }

    // Finder's PATH is `/usr/bin:/bin:/usr/sbin:/sbin`, which hides Homebrew
    // helpers such as `git-credential-manager` and a Homebrew `ssh`. Append
    // those directories on macOS only, after the user's entries.
    let extras = if cfg!(target_os = "macos") {
        macos_gui_path_dirs(std::path::Path::is_dir)
    } else {
        Vec::new()
    };
    apply_child_path(&mut command, std::env::var_os("PATH").as_deref(), &extras);

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // The child's pid becomes the process-group id, so a timeout can
        // signal git and the helpers it spawned (`ssh`, `git-remote-https`).
        command.process_group(0);
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    command
}

struct CappedRead {
    bytes: Vec<u8>,
    exceeded: bool,
    /// A read error is not EOF. Treating it as EOF would accept a partial
    /// `rev-parse` as a repository root.
    error: Option<io::Error>,
}

fn read_capped(mut reader: impl Read, limit: usize, exceeded_flag: &AtomicBool) -> CappedRead {
    let mut bytes = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        // A full buffer still reads once more: EOF there is output exactly at
        // the limit, and any byte is past it.
        let room = limit.saturating_sub(bytes.len());
        let read = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => {
                return CappedRead {
                    bytes,
                    exceeded: false,
                    error: Some(error),
                };
            }
        };
        if read > room {
            bytes.extend_from_slice(&buf[..room]);
            exceeded_flag.store(true, Ordering::Relaxed);
            return CappedRead {
                bytes,
                exceeded: true,
                error: None,
            };
        }
        bytes.extend_from_slice(&buf[..read]);
    }
    CappedRead {
        bytes,
        exceeded: false,
        error: None,
    }
}

/// What a command is run for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    /// Its answer is data: past the cap it is refused, since a part of it
    /// would be wrong.
    Read,
    /// Its output is what git and its hooks say. A test suite in a hook
    /// prints megabytes, and stopping git for that would forbid the commit,
    /// so only the end is kept. A [`Cancel`] stops it.
    Write,
}

/// Reads to the end. Past `limit`, only the last `tail` bytes or so are kept,
/// from the start of a line, after [`CUT_MARK`].
fn read_keeping_end(mut reader: impl Read, limit: usize, tail: usize) -> CappedRead {
    let mut bytes = Vec::new();
    let mut buf = [0u8; 8192];
    let mut cut = false;
    let mut error = None;
    loop {
        let read = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(failed) if failed.kind() == io::ErrorKind::Interrupted => continue,
            Err(failed) => {
                error = Some(failed);
                break;
            }
        };
        bytes.extend_from_slice(&buf[..read]);
        cut = cut || bytes.len() > limit;
        // Dropped in batches, so that each read does not move the rest.
        if cut && bytes.len() > tail * 2 {
            bytes.drain(..bytes.len() - tail);
        }
    }
    if cut {
        let end = &bytes[bytes.len().saturating_sub(tail)..];
        let end = match end.iter().position(|&byte| byte == b'\n') {
            Some(at) if at + 1 < end.len() => &end[at + 1..],
            _ => end,
        };
        bytes = [CUT_MARK.as_bytes(), end].concat();
    }
    CappedRead {
        bytes,
        exceeded: false,
        error,
    }
}

fn output_limit(command_name: &str) -> GitError {
    GitError::OutputLimit {
        command: command_name.to_owned(),
    }
}

/// `spawn` returns [`io::ErrorKind::NotFound`] when `current_dir` is missing,
/// the same kind as a missing executable. A missing git binary stays
/// [`GitError::Spawn`]. A program that exists, aimed at a workdir that is not
/// a directory, is [`GitError::NotADirectory`], and at one that may not be
/// entered, [`GitError::UnreadableFolder`].
fn classify_spawn_error(command: &Command, error: io::Error, workdir: Option<&Path>) -> GitError {
    let Some(dir) = workdir.filter(|_| Path::new(command.get_program()).exists()) else {
        return GitError::Spawn(error);
    };
    match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory if !dir.is_dir() => {
            GitError::NotADirectory(dir.to_path_buf())
        }
        // Reaching `.` needs the same permission as entering the folder.
        io::ErrorKind::PermissionDenied if dir.join(".").metadata().is_err() => {
            unreadable_folder(dir, error)
        }
        _ => GitError::Spawn(error),
    }
}

/// The error for a folder that is there and cannot be opened.
pub(super) fn unreadable_folder(dir: &Path, error: io::Error) -> GitError {
    if is_access_denied(cfg!(target_os = "macos"), &error) {
        GitError::AccessDenied(dir.to_path_buf())
    } else {
        GitError::UnreadableFolder(dir.to_path_buf(), error)
    }
}

/// macOS answers EPERM ("Operation not permitted") for a folder its privacy
/// settings protect. The folder's own permissions answer EACCES.
pub(super) fn is_access_denied(mac: bool, error: &io::Error) -> bool {
    const EPERM: i32 = 1;
    mac && error.raw_os_error() == Some(EPERM)
}

/// How long to let a reader finish once git has exited. A ceiling, not a
/// delay: a reader that already has EOF returns at once. A loaded machine can
/// take hundreds of milliseconds to schedule that thread, and a finished
/// `git log` must not be reported as abandoned. A process that keeps both
/// pipes open costs it four times, twice per pipe: before and after git's
/// group is stopped.
const READER_BUDGET: Duration = Duration::from_secs(2);

fn capture(
    command: &mut Command,
    timeout: Duration,
    command_name: &str,
    workdir: Option<&Path>,
    purpose: Purpose,
) -> Result<GitOutput, GitError> {
    let cancel = match purpose {
        Purpose::Write => CANCEL.with_borrow(Clone::clone),
        Purpose::Read => None,
    };
    let cancelled = || cancel.as_ref().is_some_and(Cancel::is_cancelled);
    let gave_up = || GitError::Cancelled {
        command: command_name.to_owned(),
    };
    if cancelled() {
        return Err(gave_up());
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => return Err(classify_spawn_error(command, error, workdir)),
    };
    let pid = child.id();
    // Assigned before the pipes are read so a helper git starts is already
    // in the job. Create or assign failure leaves `taskkill` as the fallback.
    #[cfg(windows)]
    let mut job = super::reap::GitJob::assign(&child);
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| GitError::Spawn(io::Error::other("git stdout was not piped")))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| GitError::Spawn(io::Error::other("git stderr was not piped")))?;
    let exceeded = Arc::new(AtomicBool::new(false));
    let stdout = read_on_a_thread(stdout, &exceeded, purpose);
    let stderr = read_on_a_thread(stderr, &exceeded, purpose);

    let started = Instant::now();
    let mut pause = FIRST_PAUSE;
    loop {
        if exceeded.load(Ordering::Relaxed) {
            stop_group(
                pid,
                &mut child,
                #[cfg(windows)]
                &mut job,
            );
            return Err(output_limit(command_name));
        }
        match has_exited(&mut child) {
            Ok(true) => break,
            Ok(false) if cancelled() || started.elapsed() >= timeout => {
                end_group(
                    pid,
                    &mut child,
                    workdir.is_some(),
                    #[cfg(windows)]
                    &mut job,
                );
                return Err(if cancelled() {
                    gave_up()
                } else {
                    GitError::TimedOut {
                        command: command_name.to_owned(),
                    }
                });
            }
            Ok(false) => {
                thread::sleep(pause);
                pause = (pause * 2).min(LONGEST_PAUSE);
            }
            // The pid may no longer be git's. Do not signal it.
            Err(error) => return Err(GitError::Spawn(error)),
        }
    }

    let (stdout, stderr) = finish_both(
        &stdout,
        &stderr,
        pid,
        #[cfg(windows)]
        &mut job,
    );
    // A helper that left git's group, such as ssh's ControlPersist master,
    // may keep stderr open after git has exited. stdout reached its end, so
    // a git that succeeded is taken without the rest of its stderr; a failed
    // one is not, since its stderr is what says why.
    let stderr_held = stderr.is_none();
    let stderr = stderr.unwrap_or(CappedRead {
        bytes: Vec::new(),
        exceeded: false,
        error: None,
    });
    let failure = match stdout.error.or(stderr.error) {
        Some(error) => Some(GitError::Spawn(error)),
        None => (stdout.exceeded || stderr.exceeded).then(|| output_limit(command_name)),
    };
    if let Some(failure) = failure {
        // git is not reaped yet, so its pid still names its group.
        stop_leftovers(
            pid,
            #[cfg(windows)]
            &mut job,
        );
        let _ = child.wait();
        return Err(failure);
    }
    // What git left running with both pipes closed is not stopped: a job a
    // hook put in the background, or the credential cache's daemon. Dropping
    // the Windows job without killing it is what lets that happen.
    let status = child.wait().map_err(GitError::Spawn)?;
    if stderr_held && !status.success() {
        return Err(GitError::Spawn(abandoned_reader_error()));
    }

    Ok(GitOutput {
        stdout: stdout.bytes,
        stderr: said_by_git(&String::from_utf8_lossy(&stderr.bytes)),
        status,
    })
}

/// Whether `child` (git, or `gh` for the token import) has exited. On Unix
/// it is left unreaped (`WNOWAIT`), so its pid and its group's id stay its
/// own until `wait` reaps it.
///
/// An interrupted wait is retried. With `WNOHANG` the only other failure is
/// ECHILD: something else reaped the child, so its pid may already name
/// another process. After an error the caller returns without signaling.
pub(crate) fn has_exited(child: &mut Child) -> io::Result<bool> {
    #[cfg(unix)]
    {
        use rustix::io::retry_on_intr;
        use rustix::process::{Pid, WaitId, WaitIdOptions, waitid};
        let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
        let pid = Pid::from_child(&*child);
        Ok(retry_on_intr(|| waitid(WaitId::Pid(pid), options))?.is_some())
    }
    #[cfg(not(unix))]
    {
        // Windows keeps the pid while the `Child` holds its handle.
        Ok(child.try_wait()?.is_some())
    }
}

fn read_on_a_thread(
    reader: impl Read + Send + 'static,
    exceeded: &Arc<AtomicBool>,
    purpose: Purpose,
) -> Receiver<CappedRead> {
    let (tx, rx) = mpsc::channel();
    let exceeded = Arc::clone(exceeded);
    thread::spawn(move || {
        let _ = tx.send(match purpose {
            Purpose::Read => read_capped(reader, MAX_GIT_OUTPUT, &exceeded),
            Purpose::Write => read_keeping_end(reader, MAX_GIT_OUTPUT, KEPT_TAIL),
        });
    });
    rx
}

/// What git said on stderr, without the warning that the empty
/// `GIT_GRAFT_FILE` of [`command`] gets out of it on Windows, where opening a
/// file with no name is more than a missing file.
fn said_by_git(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .filter(|line| !line.starts_with("warning: unable to access '': "))
        .collect();
    lines.join("\n").trim().to_owned()
}

/// Both reads, once git has exited. stderr is `None` when something outside
/// git's group still holds it; a stdout held that way is an error, because
/// the output would be cut short.
fn finish_both(
    stdout: &Receiver<CappedRead>,
    stderr: &Receiver<CappedRead>,
    pid: u32,
    #[cfg(windows)] job: &mut super::reap::GitJob,
) -> (CappedRead, Option<CappedRead>) {
    let finished = |reader: &Receiver<CappedRead>| reader.recv_timeout(READER_BUDGET).ok();
    let (mut out, mut err) = (finished(stdout), finished(stderr));
    if out.is_none() || err.is_none() {
        // git has exited and is not reaped yet. A grandchild still holds a
        // pipe. `setsid` may have moved it out of the group; the group
        // itself is stopped while git's pid still names that group.
        stop_leftovers(
            pid,
            #[cfg(windows)]
            job,
        );
        out = out.or_else(|| finished(stdout));
        err = err.or_else(|| finished(stderr));
    }
    (out.unwrap_or_else(reader_abandoned), err)
}

/// Stop helpers that outlived git while a pipe is still open, or that git
/// left after a failed read. Unix signals the group. Windows closes the job
/// when one was assigned, and otherwise walks the tree with `taskkill`.
fn stop_leftovers(pid: u32, #[cfg(windows)] job: &mut super::reap::GitJob) {
    #[cfg(unix)]
    {
        super::reap::kill_group(pid);
    }
    #[cfg(windows)]
    {
        if !job.kill() {
            super::reap::reap_process_tree(pid);
        }
    }
}

fn reader_abandoned() -> CappedRead {
    CappedRead {
        bytes: Vec::new(),
        exceeded: false,
        error: Some(abandoned_reader_error()),
    }
}

fn abandoned_reader_error() -> io::Error {
    io::Error::other("git output reader did not finish")
}

/// [`stop_group`] for a git that is cut short. In a repository (`in_repo`)
/// Unix first asks with SIGTERM, on which git removes its locks: killed at
/// once, it leaves them behind and every later write fails. A version probe
/// holds none. Windows has no such request for a process without a console.
fn end_group(
    pid: u32,
    child: &mut Child,
    in_repo: bool,
    #[cfg(windows)] job: &mut super::reap::GitJob,
) {
    #[cfg(unix)]
    if in_repo {
        super::reap::end_tree(
            pid,
            Vec::new(),
            super::reap::Ending::Terminate,
            STOP_GRACE,
            || {},
        );
        reap(child, Duration::from_millis(50));
        return;
    }
    #[cfg(not(unix))]
    let _ = in_repo;
    stop_group(
        pid,
        child,
        #[cfg(windows)]
        job,
    );
}

/// Kill the child with what it started, then briefly `try_wait` the direct
/// child. `wait` is not used: a process stuck
/// in uninterruptible I/O would pin the caller, which is the stall this
/// timeout exists to bound.
fn stop_group(pid: u32, child: &mut Child, #[cfg(windows)] job: &mut super::reap::GitJob) {
    #[cfg(windows)]
    {
        if !job.kill() {
            super::reap::reap_process_tree(pid);
        }
        // The job or `taskkill` may have missed git itself. End it even so.
        let _ = child.kill();
    }
    #[cfg(unix)]
    {
        super::reap::reap_process_tree(pid);
    }
    reap(child, Duration::from_millis(50));
}

pub(super) fn reap(child: &mut Child, budget: Duration) {
    let started = Instant::now();
    while started.elapsed() < budget {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => return,
            Ok(None) => thread::sleep(Duration::from_millis(5)),
        }
    }
}

pub(crate) fn classify_failure(
    cwd: &Path,
    args: &[&str],
    status: ExitStatus,
    stderr: &str,
) -> GitError {
    if is_not_a_repository_message(stderr) {
        return GitError::NotARepository(cwd.to_path_buf());
    }

    if stderr.contains("detected dubious ownership") {
        // ssh forwards a server's stderr without a `remote:` prefix. Git names
        // the folder it found walking up from `cwd`, so any other path,
        // including `*`, did not come from git.
        let path = dubious_ownership_path(stderr)
            .filter(|path| encloses(path, cwd))
            .unwrap_or_else(|| cwd.to_path_buf());
        return GitError::UnsafeRepository(path);
    }

    GitError::Command {
        command: format!("git {}", args.join(" ")),
        status,
        stderr: stderr.to_owned(),
    }
}

/// The primary fatal, not a path or a sentence that merely contains the words.
/// Newer git reports a `.git` file whose `gitdir:` target is missing as
/// "gitfile does not point to a valid repository" instead of "not a git repository".
fn is_not_a_repository_message(stderr: &str) -> bool {
    stderr.lines().any(|line| {
        let line = line.trim_start().to_ascii_lowercase();
        line.starts_with("fatal: not a git repository")
            || line.starts_with("fatal: gitfile does not point to a valid repository")
    })
}

/// Path from git's "safe.directory" hint when it is present, otherwise from
/// `repository at '<path>'`, which closes on the last quote of its line. An
/// embedded apostrophe is kept: the hint uses shell quoting (`'\''`).
fn dubious_ownership_path(stderr: &str) -> Option<PathBuf> {
    if let Some(path) = safe_directory_suggestion(stderr)
        && !path.as_os_str().is_empty()
    {
        return Some(path);
    }

    let (_, rest) = stderr.split_once("repository at '")?;
    let line = rest.split('\n').next()?.trim_end_matches('\r');
    if line.starts_with('\'') {
        return None;
    }
    // The line does not start with the quote, so the path before its last
    // one is not empty.
    let end = line.rfind('\'')?;
    Some(PathBuf::from(&line[..end]))
}

fn safe_directory_suggestion(stderr: &str) -> Option<PathBuf> {
    let (_, after) = stderr.split_once("safe.directory ")?;
    let token = after.trim_start();
    if let Some(quoted) = token.strip_prefix('\'') {
        return unquote_shell_single(quoted).map(PathBuf::from);
    }
    let end = token
        .find(|ch: char| ch.is_whitespace())
        .unwrap_or(token.len());
    Some(PathBuf::from(&token[..end]))
}

/// Decodes the rest of a single-quoted shell word, after its opening quote.
/// `'\''` is an embedded apostrophe. Extra text after the closing quote is
/// ignored.
fn unquote_shell_single(quoted: &str) -> Option<String> {
    let mut chars = quoted.chars().peekable();
    let mut out = String::new();
    while let Some(ch) = chars.next() {
        if ch != '\'' {
            out.push(ch);
            continue;
        }
        if chars.peek() == Some(&'\\') {
            chars.next();
            if chars.next() != Some('\'') || chars.next() != Some('\'') {
                return None;
            }
            out.push('\'');
            continue;
        }
        return Some(out);
    }
    None
}

/// Whether `dir` is absolute and is `cwd` or one of its ancestors, as written
/// or once both resolve. Git reports the real path, which differs from `cwd`
/// under a symlink such as macOS `/tmp`.
fn encloses(dir: &Path, cwd: &Path) -> bool {
    dir.is_absolute()
        && (cwd.starts_with(dir)
            || matches!(
                (dunce::canonicalize(dir), dunce::canonicalize(cwd)),
                (Ok(dir), Ok(cwd)) if cwd.starts_with(&dir)
            ))
}

/// One shell word, quoted as git quotes its own hint (`sq_quote_buf_pretty`):
/// bare when every character is an ASCII letter, a digit or one of
/// `+,-./:=@_^`. `cmd.exe` keeps single quotes as part of the word, so a
/// quoted `C:/x/repo` would add an entry that never matches.
fn shell_quote(text: &str) -> String {
    if text
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || "+,-./:=@_^".contains(ch))
    {
        return text.to_owned();
    }
    shell_single_quote(text)
}

fn shell_single_quote(text: &str) -> String {
    let mut quoted = String::from("'");
    for ch in text.chars() {
        if ch == '\'' {
            quoted.push_str("'\\''");
        } else {
            quoted.push(ch);
        }
    }
    quoted.push('\'');
    quoted
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// `unix` is absolute on Unix. Windows needs a drive or `is_absolute` is false
    /// and a real ancestor is rejected.
    fn host_abs(unix: &str) -> String {
        if cfg!(windows) {
            format!("C:{unix}")
        } else {
            unix.to_owned()
        }
    }

    pub(in crate::git) fn status_raw(raw: i32) -> ExitStatus {
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            ExitStatus::from_raw(raw)
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::ExitStatusExt;
            ExitStatus::from_raw(raw as u32)
        }
    }

    fn version(output: &str) -> GitVersion {
        GitVersion::parse(output).expect("parsable version")
    }

    #[test]
    fn parses_plain_version() {
        let parsed = version("git version 2.43.0\n");
        assert_eq!(parsed.numbers(), (2, 43, 0));
        assert_eq!(parsed.raw, "2.43.0");
    }

    #[test]
    fn parses_windows_suffix() {
        for (output, raw, numbers) in [
            (
                "git version 2.43.0.windows.1",
                "2.43.0.windows.1",
                (2, 43, 0),
            ),
            ("git version 2.39.2.vfs.0.0\n", "2.39.2.vfs.0.0", (2, 39, 2)),
            ("git version 2.43.0\r\n", "2.43.0", (2, 43, 0)),
        ] {
            let parsed = version(output);
            assert_eq!(parsed.numbers(), numbers, "{output:?}");
            assert_eq!(parsed.raw, raw, "{output:?}");
            assert!(parsed.is_supported(), "{output:?}");
        }
    }

    #[test]
    fn apple_suffix_is_not_read_as_a_version_component() {
        let parsed = version("git version 2.39.5 (Apple Git-154)\n");
        assert_eq!(parsed.numbers(), (2, 39, 5));
        assert_eq!(parsed.raw, "2.39.5 (Apple Git-154)");
        assert!(parsed.is_supported());
        assert!(!version("git version 2.14.3 (Apple Git-1)").is_supported());
    }

    #[test]
    fn rejects_empty_headerless_and_non_numeric() {
        for output in [
            "",
            "\0",
            "git version ",
            "git version \0",
            "git version\n",
            "version 2.43.0",
            "git version abc",
            "git version .1.2",
            "git version 2..1",
        ] {
            assert_eq!(GitVersion::parse(output), None, "{output:?}");
        }
    }

    #[test]
    fn overflowing_component_is_rejected_not_skipped() {
        assert_eq!(GitVersion::parse("git version 2.99999999999.0"), None);
    }

    #[test]
    fn release_candidate_does_not_meet_the_floor() {
        let parsed = version("git version 2.15.0-rc0\n");
        assert_eq!(parsed.numbers(), (2, 15, 0));
        assert!(!parsed.is_supported());
        assert!(version("git version 2.43.0.windows.1").is_supported());
    }

    #[test]
    fn not_a_repository_is_read_from_the_fatal_line_only() {
        let cwd = Path::new("/tmp/plain");
        for (stderr, not_a_repository) in [
            (
                "fatal: not a git repository (or any of the parent directories): .git",
                true,
            ),
            // Git 2.15 writes a capital.
            (
                "fatal: Not a git repository (or any of the parent directories): .git",
                true,
            ),
            (
                "fatal: gitfile does not point to a valid repository: /tmp/plain/.git",
                true,
            ),
            (
                "fatal: cannot change to 'not a git repository': No such file or directory",
                false,
            ),
        ] {
            let error = classify_failure(cwd, &["rev-parse"], status_raw(128), stderr);
            let as_expected = match &error {
                GitError::NotARepository(path) => not_a_repository && path == cwd,
                GitError::Command { .. } => !not_a_repository,
                _ => false,
            };
            assert!(as_expected, "{stderr:?}: {error:?}");
        }
    }

    #[test]
    fn version_floor_is_2_15() {
        for supported in [
            "2.15.0",
            "2.15",
            // A trailing dot after a short version is not an empty component.
            "2.15.",
            "2.15.0.0",
            "2.15.0.windows.1",
            "2.16.0\0windows",
            "2.43.0",
            "3.0.0",
        ] {
            assert!(
                version(&format!("git version {supported}")).is_supported(),
                "{supported:?}"
            );
        }
        for old in ["2.14.3", "1.9.1", "2", "2.", "2.9.9"] {
            assert!(
                !version(&format!("git version {old}")).is_supported(),
                "{old:?}"
            );
        }
    }

    /// An apostrophe in the path is escaped in git's suggested command as `'\''`.
    /// Git names the real folder, also when the command ran in it through a
    /// link, as macOS `/tmp` is one.
    #[test]
    fn dubious_ownership_reports_repository_root() {
        // Creating a link needs a privilege on Windows.
        #[cfg(unix)]
        let tmp = tempfile::TempDir::with_prefix("cthulhu-dubious-").expect("temp dir");
        #[cfg(unix)]
        let linked = {
            let real = tmp.path().join("real");
            std::fs::create_dir_all(real.join("sub")).expect("real folder");
            std::os::unix::fs::symlink(&real, tmp.path().join("link")).expect("link");
            let root = dunce::canonicalize(&real)
                .expect("canonical real folder")
                .display()
                .to_string();
            let cwd = tmp.path().join("link").join("sub").display().to_string();
            // Git quotes its hint as `shell_quote` does; the folder offered
            // is what this case is about.
            let quoted = shell_quote(&root);
            Some((cwd, root, quoted))
        };
        #[cfg(not(unix))]
        let linked = None;
        // (where the command ran, the root, as git's suggested command quotes it)
        let cases = [
            (
                host_abs("/srv/shared/repo/sub"),
                host_abs("/srv/shared/repo"),
                host_abs("/srv/shared/repo"),
            ),
            (
                host_abs("/srv/o'brien/repo/sub"),
                host_abs("/srv/o'brien/repo"),
                format!("'{}'", host_abs("/srv/o'\\''brien/repo")),
            ),
            // Git writes the folder raw after "repository at", so a line break
            // in it cuts that line; only the quoted hint names the whole root.
            (
                host_abs("/srv/a\nb/repo/sub"),
                host_abs("/srv/a\nb/repo"),
                format!("'{}'", host_abs("/srv/a\nb/repo")),
            ),
        ];
        for (cwd, root, quoted) in cases.into_iter().chain(linked) {
            let suggested = format!("git config --global --add safe.directory {quoted}");
            let stderr = format!(
                "fatal: detected dubious ownership in repository at '{root}'\n\
                 To add an exception for this directory, call:\n\n\
                 \t{suggested}"
            );
            let error = classify_failure(Path::new(&cwd), &["rev-parse"], status_raw(128), &stderr);
            let GitError::UnsafeRepository(path) = &error else {
                panic!("{root}: expected UnsafeRepository, got {error:?}");
            };
            assert_eq!(path, Path::new(&root), "{root}");
            assert!(error.to_string().contains(&suggested), "{root}: {error}");
        }
    }

    #[test]
    fn other_failures_keep_command_status_and_stderr() {
        let status = status_raw(9);
        // (what git wrote to stderr, how the message ends)
        for case @ (stderr, suffix) in [("", ""), ("fatal: bad config", ": fatal: bad config")] {
            let args = ["status", "--porcelain=v2"];
            let error = classify_failure(Path::new("/repo"), &args, status, stderr);
            assert!(
                matches!(error, GitError::Command { .. }),
                "{case:?}: {error:?}"
            );
            assert_eq!(
                error.to_string(),
                format!("git status --porcelain=v2 failed ({status}){suffix}"),
                "{case:?}"
            );
        }
    }

    #[test]
    fn a_dubious_path_outside_cwd_is_not_offered() {
        let root = host_abs("/home/u/repo");
        let sub = host_abs("/home/u/repo/sub");
        let etc = host_abs("/etc");
        let parent = host_abs("/home/u");
        let at =
            |path: &str| format!("fatal: detected dubious ownership in repository at '{path}'");
        // (where the command ran, what git wrote). Each offers the root.
        let cases = [
            (
                &root,
                format!(
                    "{}\n\tgit config --global --add safe.directory '*'",
                    at(&etc)
                ),
            ),
            // No hint: the path git names is outside the folder the command ran in.
            (&root, at(&etc)),
            // Empty quotes are not a path.
            (&root, at("")),
            // Git closes its quote and escapes an apostrophe as `'\''`. A
            // hint that does neither names no folder, not even the parent it
            // starts with; the root git names on its own line is offered.
            (
                &sub,
                format!(
                    "{}\n\tgit config --global --add safe.directory '{parent}'\\x'",
                    at(&root)
                ),
            ),
            (
                &sub,
                format!(
                    "{}\n\tgit config --global --add safe.directory '{parent}",
                    at(&root)
                ),
            ),
        ];
        for case @ (cwd, stderr) in &cases {
            let error = classify_failure(Path::new(cwd), &["fetch"], status_raw(128), stderr);
            let GitError::UnsafeRepository(path) = &error else {
                panic!("{case:?}: expected UnsafeRepository, got {error:?}");
            };
            assert_eq!(path, Path::new(&root), "{case:?}");
            let rendered = error.to_string();
            assert!(
                rendered.contains(&format!("safe.directory {root}")),
                "{case:?}: {rendered}"
            );
            assert!(
                !rendered.contains("safe.directory '*'"),
                "{case:?}: {rendered}"
            );
            assert!(
                !rendered.contains(&format!("safe.directory {etc}")),
                "{case:?}: {rendered}"
            );
        }
    }

    #[test]
    fn safe_directory_is_quoted_only_when_the_path_needs_it() {
        let plain = classify_failure(
            Path::new("C:/x/repo"),
            &["status"],
            status_raw(128),
            "fatal: detected dubious ownership in repository at 'C:/x/repo'",
        );
        assert!(
            plain.to_string().contains("safe.directory C:/x/repo"),
            "{plain}"
        );
        let quoted = classify_failure(
            Path::new("/srv/café"),
            &["status"],
            status_raw(128),
            "fatal: detected dubious ownership in repository at '/srv/café'",
        );
        assert!(
            quoted.to_string().contains("safe.directory '/srv/café'"),
            "{quoted}"
        );
    }

    #[test]
    fn a_read_error_is_not_an_empty_success() {
        /// One byte, then `kind`, then one more byte and EOF.
        struct ThenError {
            step: usize,
            kind: io::ErrorKind,
        }
        impl Read for ThenError {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.step += 1;
                match self.step {
                    1 => {
                        buf[0] = b'x';
                        Ok(1)
                    }
                    2 => Err(io::Error::new(self.kind, "mid-read")),
                    3 => {
                        buf[0] = b'y';
                        Ok(1)
                    }
                    _ => Ok(0),
                }
            }
        }
        // (case, the error, bytes read, the read failed). A signal that
        // interrupts a read is retried; any other error ends it.
        let cases = [
            ("a read that fails", io::ErrorKind::Other, &b"x"[..], true),
            (
                "a signal mid-read",
                io::ErrorKind::Interrupted,
                &b"xy"[..],
                false,
            ),
        ];
        for case @ (_, kind, bytes, failed) in cases {
            let flag = AtomicBool::new(false);
            let read = read_capped(ThenError { step: 0, kind }, 64, &flag);
            assert_eq!(read.bytes, bytes, "{case:?}");
            assert_eq!(
                read.error.is_some(),
                failed,
                "{case:?}: a mid-read error must not look like EOF"
            );
            assert!(!read.exceeded, "{case:?}");
            assert!(!flag.load(Ordering::Relaxed), "{case:?}");
        }
    }

    #[test]
    fn output_over_the_cap_is_cut_at_the_cap_and_flagged() {
        // (limit, the chunks the reader hands out, bytes kept, exceeded)
        const CASES: &[(usize, &[usize], usize, bool)] = &[
            (10, &[], 0, false),
            (10, &[4], 4, false),
            (10, &[10], 10, false),
            (10, &[4, 6], 10, false),
            (10, &[10, 1], 10, true),
            (10, &[4, 4, 4], 10, true),
            (10, &[11], 10, true),
            (0, &[1], 0, true),
        ];
        struct Chunks(std::iter::Copied<std::slice::Iter<'static, usize>>);
        impl Read for Chunks {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                let Some(size) = self.0.next() else {
                    return Ok(0);
                };
                buf[..size].fill(b'x');
                Ok(size)
            }
        }
        for &(limit, chunks, kept, exceeded) in CASES {
            let flag = AtomicBool::new(false);
            let reader = Chunks(chunks.iter().copied());
            let read = read_capped(reader, limit, &flag);
            let case = format!("limit {limit}, chunks {chunks:?}");
            assert_eq!(read.bytes.len(), kept, "{case}");
            assert_eq!(read.exceeded, exceeded, "{case}");
            assert_eq!(flag.load(Ordering::Relaxed), exceeded, "{case}");
            assert!(read.error.is_none(), "{case}");
        }
    }

    #[test]
    fn output_of_a_write_over_the_cap_keeps_its_end() {
        let long = "line\n".repeat(10_000);
        // (case, output, what is kept with a cap of 20 and a tail of 12)
        let cases = [
            ("nothing", "", String::new()),
            (
                "at the cap",
                "12345678901234567890",
                "12345678901234567890".to_owned(),
            ),
            (
                "whole lines",
                "first line\nsecond\nthird\nfourth\n",
                "…\nfourth\n".to_owned(),
            ),
            (
                "one long line",
                "abcdefghijklmnopqrstuvwxyz",
                "…\nopqrstuvwxyz".to_owned(),
            ),
            ("many reads", long.as_str(), "…\nline\nline\n".to_owned()),
        ];
        for case @ (_, output, kept) in &cases {
            let read = read_keeping_end(output.as_bytes(), 20, 12);
            assert_eq!(String::from_utf8_lossy(&read.bytes), *kept, "{:?}", case.0);
            assert!(!read.exceeded && read.error.is_none(), "{:?}", case.0);
        }
    }

    #[test]
    fn kept_git_variables_are_ssh_and_askpass_only() {
        for cleared in [
            "GIT_DIR",
            "GIT_EXEC_PATH",
            "GIT_CONFIG_COUNT",
            "GIT_CONFIG_KEY_0",
            "GIT_CONFIG_PARAMETERS",
            "GIT_CONFIG_GLOBAL",
            "GIT_CONFIG_SYSTEM",
            "GIT_GRAFT_FILE",
            "GIT_TRACE",
            "GIT_TRACE2",
            "GIT_TRACE2_EVENT",
        ] {
            assert!(inherited_git_var_is_cleared(cleared), "{cleared}");
        }
        for other_case in ["Git_Dir", "git_work_tree"] {
            assert_eq!(
                inherited_git_var_is_cleared(other_case),
                cfg!(windows),
                "{other_case}"
            );
        }
        for kept in [
            "GIT_SSH",
            "GIT_SSH_COMMAND",
            "GIT_SSH_VARIANT",
            "GIT_ASKPASS",
            "git_ssh_command",
            "GITHUB_TOKEN",
            "SSH_AUTH_SOCK",
            "PATH",
            "HOME",
            "GH_TOKEN",
        ] {
            assert!(!inherited_git_var_is_cleared(kept), "{kept}");
        }
    }

    #[test]
    fn error_messages_name_the_override_variable() {
        let error = GitError::BadOverride(PathBuf::from("/nope"));
        assert_eq!(
            error.to_string(),
            format!(
                "{} is set to /nope, which is not an executable file.",
                crate::git::OVERRIDE_VAR
            )
        );
    }

    /// An absolute directory on this host: `/usr/bin`, or `C:/usr/bin` on Windows.
    fn abs(dir: &str) -> String {
        if cfg!(windows) {
            format!("C:{dir}")
        } else {
            dir.to_owned()
        }
    }

    fn joined(dirs: &[String]) -> OsString {
        std::env::join_paths(dirs).expect("PATH")
    }

    #[test]
    fn git_child_path_drops_relative_entries_and_appends_missing_extras() {
        let [usr, bin, custom, brew] = ["/usr/bin", "/bin", "/custom/bin", "/brew/bin"].map(abs);
        let homebrew = macos_gui_path_dirs(|_| true);
        let [brew_dir, local_dir] = [MACOS_HOMEBREW_BIN, MACOS_USR_LOCAL_BIN].map(String::from);
        for (parent, extras, expected) in [
            // Finder's PATH gains Homebrew after the user's entries.
            (
                vec![usr.clone(), bin.clone()],
                homebrew.clone(),
                vec![usr.clone(), bin.clone(), brew_dir, local_dir],
            ),
            // An entry already on PATH keeps its place.
            (
                vec![custom.clone(), brew.clone(), usr.clone()],
                vec![PathBuf::from(&brew)],
                vec![custom, brew.clone(), usr.clone()],
            ),
            // Empty and relative entries would resolve inside the repository.
            (
                vec![
                    usr.clone(),
                    String::new(),
                    "./bin".to_owned(),
                    "bin".to_owned(),
                    bin.clone(),
                ],
                vec![PathBuf::from(&brew)],
                vec![usr.clone(), bin.clone(), brew.clone()],
            ),
            (vec![String::new()], vec![PathBuf::from(&brew)], vec![brew]),
            (vec![".".to_owned(), usr.clone()], Vec::new(), vec![usr]),
        ] {
            let path = git_child_path(&joined(&parent), &extras);
            assert_eq!(
                std::env::split_paths(&path).collect::<Vec<_>>(),
                expected.iter().map(PathBuf::from).collect::<Vec<_>>(),
                "{parent:?} + {extras:?}"
            );
        }
    }

    #[test]
    fn the_child_path_keeps_only_absolute_entries_and_is_never_empty() {
        let usr = abs("/usr/bin");
        let brew = [PathBuf::from(abs("/brew/bin"))];
        let clean = joined(std::slice::from_ref(&usr));
        let dirty = joined(&[".".to_owned(), usr.clone()]);
        let with_brew = joined(&[usr.clone(), abs("/brew/bin")]);
        let only_relative = joined(&[".".to_owned(), String::new()]);
        let empty = OsString::new();
        // Unix refuses `:` in a PATH entry. Windows quotes `;` and refuses `"`.
        let unjoinable = OsString::from(if cfg!(windows) { r#"C:\a"b"# } else { "/a:b" });
        // The PATH the child sees: the parent's, unless the command sets or removes it.
        for (parent, extras, expected) in [
            (Some(&clean), &[][..], Some(clean.clone())),
            (None, &[][..], None),
            (Some(&dirty), &[][..], Some(clean.clone())),
            (Some(&only_relative), &[][..], None),
            (Some(&empty), &[][..], None),
            (Some(&clean), &brew[..], Some(with_brew)),
            (None, &brew[..], Some(joined(&[abs("/brew/bin")]))),
            // A PATH that cannot be joined is removed, never kept unfiltered.
            (Some(&clean), &[PathBuf::from(&unjoinable)][..], None),
        ] {
            #[expect(
                clippy::disallowed_methods,
                reason = "built only to read the PATH apply_child_path sets; never spawned"
            )]
            let mut command = Command::new("git");
            apply_child_path(&mut command, parent.map(OsString::as_os_str), extras);
            let seen = match command.get_envs().find(|(key, _)| *key == "PATH") {
                Some((_, value)) => value.map(OsStr::to_os_string),
                None => parent.cloned(),
            };
            assert_eq!(seen, expected, "{parent:?} + {extras:?}");
        }
    }

    /// No credential prompt on the terminal the app was started from, which
    /// would hold a fetch until its time limit.
    #[test]
    fn a_git_child_never_prompts_on_the_terminal() {
        let built = command(Path::new("git"));
        let prompt = built
            .get_envs()
            .find(|(key, _)| *key == "GIT_TERMINAL_PROMPT")
            .and_then(|(_, value)| value);
        assert_eq!(prompt, Some(OsStr::new("0")));
    }
}
