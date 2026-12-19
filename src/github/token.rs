//! The optional GitHub token: read-only, kept in the system keychain, never
//! in `settings.json`, logs or the accessibility tree.

use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use zeroize::{Zeroize, Zeroizing};

const KEYRING_SERVICE: &str = "io.github.don-linux.cthulhu-git";
const KEYRING_USER: &str = "github.com";
const GH_TIMEOUT: Duration = Duration::from_secs(5);
/// `gh auth token` is one line. The buffer is allocated up front so a
/// reallocation does not leave an unwiped copy of the token.
const GH_OUTPUT_CAP: usize = 64 * 1024;
const KEYCHAIN_TIMEOUT: Duration = Duration::from_secs(5);
/// A load can sit behind an unlock prompt. A save or a delete stays short,
/// so a stuck write does not pin the settings page.
const KEYCHAIN_LOAD_TIMEOUT: Duration = Duration::from_secs(45);

/// Fine-grained token form with Contents and Metadata read-only already
/// chosen (GitHub's documented template parameters).
pub const TOKEN_TEMPLATE_URL: &str = "https://github.com/settings/personal-access-tokens/new?name=Cthulhu+Git&description=Read-only+access+for+Cthulhu+Git&expires_in=90&contents=read";

/// A GitHub token. `Debug` does not print it.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    /// Trims pasted text. Refuses anything that cannot be a token: too short
    /// or long, or with spaces, control or non-ASCII characters inside.
    pub fn parse(input: &str) -> Option<Self> {
        let value = input.trim();
        let plausible = (20..=255).contains(&value.len())
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
        plausible.then(|| Self(value.to_owned()))
    }

    /// The secret itself, for the `Authorization` header of a request to
    /// `api.github.com`, the keychain and the GitHub Auth field. Never put it
    /// in a log, an error or the settings file.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(…)")
    }
}

impl Drop for Token {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

/// Why the keychain or GitHub CLI gave no token.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TokenError {
    /// No keychain or Secret Service to talk to. The token can still be used
    /// for this session.
    #[error("No system keychain is available ({0}).")]
    Unavailable(String),
    /// The keychain exists but did not answer: it is locked, or the call
    /// passed the deadline. A save that missed it is undone; a delete that
    /// missed it still runs when the keychain answers.
    #[error("The system keychain did not answer ({0}).")]
    Locked(String),
    #[error("The system keychain refused the request ({0}).")]
    Failed(String),
    #[error("GitHub CLI (gh) was not found.")]
    GhNotFound,
    #[error("Could not start GitHub CLI: {0}")]
    GhStart(String),
    #[error("GitHub CLI failed: {0}")]
    GhFailed(String),
    #[error("GitHub CLI did not answer in time.")]
    GhTimedOut,
    /// Not signed in, too old for `gh auth token`, or its own keychain
    /// failed: gh says which on stderr, which is not read.
    #[error("GitHub CLI gave no token. Sign in with gh auth login, or update gh.")]
    GhNoToken,
}

fn store_error(error: keyring::Error) -> TokenError {
    match error {
        keyring::Error::NoDefaultStore | keyring::Error::NotSupportedByStore(_) => {
            TokenError::Unavailable(error.to_string())
        }
        keyring::Error::NoStorageAccess(_) | keyring::Error::PlatformFailure(_) => {
            TokenError::Locked(error.to_string())
        }
        other => TokenError::Failed(other.to_string()),
    }
}

/// Where the token is kept. The app passes [`SystemKeychain`]; tests pass a
/// store in memory, so no test can reach the user's keychain. Only the
/// [`Keychain`] worker calls it.
pub trait SecretStore: Send + 'static {
    /// `None` when nothing is stored.
    fn get(&mut self) -> Result<Option<Zeroizing<String>>, TokenError>;
    /// Replaces what is stored.
    fn set(&mut self, secret: &str) -> Result<(), TokenError>;
    /// Removing a secret that is not there succeeds.
    fn delete(&mut self) -> Result<(), TokenError>;
}

/// The macOS keychain, Windows Credential Manager or Linux Secret Service.
/// Nothing touches the system store until the first request.
pub struct SystemKeychain;

impl SystemKeychain {
    fn entry() -> Result<keyring::Entry, TokenError> {
        keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(store_error)
    }
}

impl SecretStore for SystemKeychain {
    fn get(&mut self) -> Result<Option<Zeroizing<String>>, TokenError> {
        match Self::entry()?.get_password() {
            Ok(value) => Ok(Some(Zeroizing::new(value))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(store_error(error)),
        }
    }

    fn set(&mut self, secret: &str) -> Result<(), TokenError> {
        Self::entry()?.set_password(secret).map_err(store_error)
    }

    fn delete(&mut self) -> Result<(), TokenError> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(store_error(error)),
        }
    }
}

/// Runs every call to a [`SecretStore`] on one worker thread. The calls do
/// not accept a deadline, and a keychain may sit behind an unlock prompt, so
/// a caller waits only so long.
///
/// Each request is a generation. A caller that hits its deadline marks its
/// generation cancelled. The worker is the only thread that touches the
/// store, so a `set` that wakes up late cannot run after a newer delete, and
/// a cancelled save puts back whatever was stored before it. A delete or a
/// load is not cancelled: one past its deadline still runs, in order.
pub struct Keychain {
    /// `Err` says why the worker could not start.
    jobs: Result<Sender<Job>, TokenError>,
    book: Arc<Mutex<CommitBook>>,
    next_generation: AtomicU64,
}

impl Keychain {
    /// Starts the worker thread, the only one that touches `store`.
    pub fn new(mut store: impl SecretStore) -> Self {
        let (jobs, incoming) = mpsc::channel();
        let book = Arc::new(Mutex::new(CommitBook {
            cancelled: Vec::new(),
            committed: Vec::new(),
        }));
        let worker_book = Arc::clone(&book);
        let started = thread::Builder::new()
            .name("keychain".to_owned())
            .spawn(move || worker_loop(&mut store, &worker_book, &incoming));
        Self {
            jobs: started.map(|_| jobs).map_err(|error| {
                TokenError::Unavailable(format!("could not start the keychain worker: {error}"))
            }),
            book,
            next_generation: AtomicU64::new(1),
        }
    }

    /// Blocks on the keychain; call it off the UI thread. `None` when nothing
    /// is stored. A stored value that is not a token is an error, not
    /// "nothing stored", so the settings keep pointing at the keychain.
    pub fn load(&self) -> Result<Option<Token>, TokenError> {
        match self.dispatch(Kind::Load, KEYCHAIN_LOAD_TIMEOUT)? {
            KeychainReply::Loaded(result) => result,
            KeychainReply::Finished(_) => Err(wrong_reply()),
        }
    }

    /// Blocks on the keychain; call it off the UI thread. A save that misses
    /// its deadline is undone.
    pub fn save(&self, token: &Token) -> Result<(), TokenError> {
        self.finish(Kind::Save(token.clone()), KEYCHAIN_TIMEOUT)
    }

    /// Removing a token that is not there succeeds.
    pub fn delete(&self) -> Result<(), TokenError> {
        self.finish(Kind::Delete, KEYCHAIN_TIMEOUT)
    }

    fn finish(&self, kind: Kind, timeout: Duration) -> Result<(), TokenError> {
        match self.dispatch(kind, timeout)? {
            KeychainReply::Finished(result) => result,
            KeychainReply::Loaded(_) => Err(wrong_reply()),
        }
    }

    fn dispatch(&self, kind: Kind, timeout: Duration) -> Result<KeychainReply, TokenError> {
        let jobs = self.jobs.as_ref().map_err(Clone::clone)?;
        let generation = self.next_generation.fetch_add(1, Ordering::SeqCst);
        let (sender, receiver) = mpsc::channel();
        let job = Job {
            generation,
            kind,
            reply: sender,
        };
        if jobs.send(job).is_err() {
            return Err(worker_stopped());
        }
        match receiver.recv_timeout(timeout) {
            Ok(reply) => {
                take_generation(&mut lock(&self.book).committed, generation);
                Ok(reply)
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let committed = {
                    let mut book = lock(&self.book);
                    if take_generation(&mut book.committed, generation) {
                        true
                    } else {
                        book.cancelled.push(generation);
                        false
                    }
                };
                if committed {
                    receiver
                        .recv_timeout(Duration::from_secs(1))
                        .map_err(|_| worker_stopped())
                } else {
                    Err(TokenError::Locked(
                        "the keychain did not answer in time".to_owned(),
                    ))
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(worker_stopped()),
        }
    }
}

fn worker_stopped() -> TokenError {
    TokenError::Unavailable("the keychain worker stopped".to_owned())
}

fn wrong_reply() -> TokenError {
    TokenError::Failed("the keychain worker returned the wrong result".to_owned())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Ends when the [`Keychain`] is dropped, which disconnects `incoming`.
fn worker_loop(store: &mut impl SecretStore, book: &Mutex<CommitBook>, incoming: &Receiver<Job>) {
    while let Ok(job) = incoming.recv() {
        let Job {
            generation,
            kind,
            reply,
        } = job;
        let performed = match &kind {
            Kind::Load => Performed::Load(perform_load(store)),
            Kind::Save(token) => perform_save(store, book, generation, token),
            Kind::Delete => Performed::Delete(store.delete()),
        };
        let answer = settle(store, book, generation, performed);
        let _ = reply.send(answer);
    }
}

fn perform_load(store: &mut impl SecretStore) -> Result<Option<Token>, TokenError> {
    match store.get()? {
        Some(value) => Token::parse(&value)
            .map(Some)
            .ok_or_else(|| TokenError::Failed("the saved value is not a token".to_owned())),
        None => Ok(None),
    }
}

fn perform_save(
    store: &mut impl SecretStore,
    book: &Mutex<CommitBook>,
    generation: u64,
    token: &Token,
) -> Performed {
    let previous = match store.get() {
        Ok(value) => value,
        Err(error) => {
            return Performed::Save {
                result: Err(error),
                previous: None,
            };
        }
    };
    // The deadline already fired and nothing has been written. Skipping the
    // write leaves the previous secret where it was.
    if lock(book).cancelled.contains(&generation) {
        return Performed::Save {
            result: Err(discarded_error()),
            previous: None,
        };
    }
    Performed::Save {
        result: store.set(token.expose()),
        previous,
    }
}

fn settle(
    store: &mut impl SecretStore,
    book: &Mutex<CommitBook>,
    generation: u64,
    performed: Performed,
) -> KeychainReply {
    let cancelled = {
        let mut book = lock(book);
        if take_generation(&mut book.cancelled, generation) {
            true
        } else {
            book.committed.push(generation);
            false
        }
    };
    match performed {
        Performed::Load(result) => {
            if cancelled {
                KeychainReply::Loaded(Err(discarded_error()))
            } else {
                KeychainReply::Loaded(result)
            }
        }
        Performed::Save { result, previous } => {
            if cancelled {
                // The password may already have been replaced while the
                // prompt was up. Put the previous value back before any
                // newer save or delete runs.
                if result.is_ok() {
                    revert_save(store, previous);
                }
                KeychainReply::Finished(Err(discarded_error()))
            } else {
                KeychainReply::Finished(result)
            }
        }
        Performed::Delete(result) => {
            if cancelled {
                KeychainReply::Finished(Err(discarded_error()))
            } else {
                KeychainReply::Finished(result)
            }
        }
    }
}

fn discarded_error() -> TokenError {
    TokenError::Locked("the keychain result belonged to an older request".to_owned())
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the previous secret is owned here so its memory is wiped when this returns"
)]
fn revert_save(store: &mut impl SecretStore, previous: Option<Zeroizing<String>>) {
    let reverted = match &previous {
        Some(old) => store.set(old),
        None => store.delete(),
    };
    // The caller has already moved on. A newer queued request still runs
    // after this and is the value that sticks.
    let _ = reverted;
}

struct CommitBook {
    // A handful of in-flight generations.
    cancelled: Vec<u64>,
    committed: Vec<u64>,
}

fn take_generation(values: &mut Vec<u64>, generation: u64) -> bool {
    let Some(index) = values.iter().position(|value| *value == generation) else {
        return false;
    };
    values.swap_remove(index);
    true
}

enum Kind {
    Load,
    Save(Token),
    Delete,
}

struct Job {
    generation: u64,
    kind: Kind,
    reply: Sender<KeychainReply>,
}

enum Performed {
    Load(Result<Option<Token>, TokenError>),
    Save {
        result: Result<(), TokenError>,
        previous: Option<Zeroizing<String>>,
    },
    Delete(Result<(), TokenError>),
}

enum KeychainReply {
    Loaded(Result<Option<Token>, TokenError>),
    Finished(Result<(), TokenError>),
}

/// `GH_TOKEN`, then `GITHUB_TOKEN`, the names GitHub CLI reads. `read` is
/// `std::env::var_os` in the app.
pub fn token_from_env(
    read: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<(&'static str, Token)> {
    ["GH_TOKEN", "GITHUB_TOKEN"].into_iter().find_map(|name| {
        let raw = read(name)?.into_string().ok()?;
        // `Zeroizing` clears the environment value on both the parse failure
        // and the success path. `Token` keeps its own copy.
        let value = Zeroizing::new(raw);
        Token::parse(&value).map(|token| (name, token))
    })
}

/// Asks GitHub CLI for its github.com token (`gh auth token`). Only absolute
/// `PATH` entries and the usual install folders are searched. `env` is
/// `std::env::var_os` in the app.
pub fn gh_cli_token(env: impl Fn(&str) -> Option<std::ffi::OsString>) -> Result<Token, TokenError> {
    let cwd = std::env::current_dir().unwrap_or_default();
    let gh = find_gh(env, &cwd).ok_or(TokenError::GhNotFound)?;
    let mut bytes = run_with_timeout(
        #[expect(
            clippy::disallowed_methods,
            reason = "this program is not git; repository commands are built in git::exec"
        )]
        Command::new(&gh)
            .args(["auth", "token", "--hostname", "github.com"])
            .env("GH_PROMPT_DISABLED", "1")
            .env("NO_COLOR", "1"),
        GH_TIMEOUT,
    )?;
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    let token = Token::parse(&text);
    text.zeroize();
    bytes.zeroize();
    token.ok_or(TokenError::GhNoToken)
}

fn gh_name() -> &'static str {
    if cfg!(windows) { "gh.exe" } else { "gh" }
}

fn gh_fallbacks(env: impl Fn(&str) -> Option<std::ffi::OsString>) -> Vec<PathBuf> {
    let mut paths = if cfg!(windows) {
        env("ProgramFiles")
            .map_or_default(|dir| vec![PathBuf::from(dir).join("GitHub CLI").join("gh.exe")])
    } else {
        ["/opt/homebrew/bin/gh", "/usr/local/bin/gh", "/usr/bin/gh"]
            .into_iter()
            .map(PathBuf::from)
            .collect()
    };
    if let Some(home) = env("HOME").or_else(|| env("USERPROFILE")) {
        paths.push(
            PathBuf::from(home)
                .join(".local")
                .join("bin")
                .join(gh_name()),
        );
    }
    // A relative home or ProgramFiles would resolve against the current
    // directory, where a repository could plant its own gh.
    paths.retain(|path| path.is_absolute());
    paths
}

/// Relative `PATH` entries resolve against `cwd`, the folder the app was
/// started from, so a repository could plant its own `gh`; they are skipped.
/// A file without the execute bit is skipped too, so an earlier
/// non-executable does not hide `/usr/bin/gh`.
fn find_gh(env: impl Fn(&str) -> Option<std::ffi::OsString>, cwd: &Path) -> Option<PathBuf> {
    let path_var = env("PATH");
    path_var
        .iter()
        .flat_map(std::env::split_paths)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(gh_name()))
        .chain(gh_fallbacks(env))
        // Each candidate is looked up where the spawn would resolve it.
        .map(|path| cwd.join(path))
        .find(|path| crate::git::is_executable(path))
}

/// The stdout of a child that succeeded, empty for one that failed. The child
/// is killed when it runs past `timeout`.
fn run_with_timeout(command: &mut Command, timeout: Duration) -> Result<Vec<u8>, TokenError> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .spawn()
        .map_err(|error| TokenError::GhStart(error.to_string()))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| TokenError::GhFailed("its output was not captured".to_owned()))?;
    // A grandchild of gh may hold the pipe after gh exits, so the reader is
    // waited for only as long as the budget lasts, never joined. A buffer
    // sent after that is wiped with the channel. Joining the reader would
    // wait on that grandchild.
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = gh_output_buffer();
        let _ = (&mut stdout)
            .take(GH_OUTPUT_CAP as u64)
            .read_to_end(&mut bytes);
        let _ = sender.send(bytes);
    });
    let started = Instant::now();
    let success = loop {
        match crate::git::has_exited(&mut child) {
            Ok(true) => {
                let status = child
                    .wait()
                    .map_err(|error| TokenError::GhFailed(error.to_string()))?;
                break status.success();
            }
            Ok(false) if started.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                drop(receiver);
                return Err(TokenError::GhTimedOut);
            }
            Ok(false) => thread::sleep(Duration::from_millis(10)),
            // Something else reaped gh. Its pid may already name another
            // process, so it is not signaled.
            Err(error) => return Err(TokenError::GhFailed(error.to_string())),
        }
    };
    // A failed gh has no token to read. Waiting for its stdout is what pinned
    // the import when a grandchild kept the pipe open.
    if !success {
        return Ok(Vec::new());
    }
    let mut stdout = match receiver.recv_timeout(timeout.saturating_sub(started.elapsed())) {
        Ok(bytes) => bytes,
        Err(mpsc::RecvTimeoutError::Timeout) => return Err(TokenError::GhTimedOut),
        Err(mpsc::RecvTimeoutError::Disconnected) => Zeroizing::new(Vec::new()),
    };
    // Move the bytes out. `stdout`'s drop still wipes the wrapper; `gh_cli_token`
    // wipes this copy after parsing.
    Ok(std::mem::take(&mut *stdout))
}

/// Allocated before the read. `Vec::new()` grows by reallocating, and the
/// freed chunks still hold the token.
fn gh_output_buffer() -> Zeroizing<Vec<u8>> {
    Zeroizing::new(Vec::with_capacity(GH_OUTPUT_CAP))
}

#[cfg(test)]
mod tests {
    use std::sync::Condvar;

    use proptest::prelude::*;
    use proptest::string::string_regex;
    use proptest::test_runner::FileFailurePersistence;

    use super::*;

    #[test]
    fn gh_output_buffer_is_allocated_before_the_read() {
        assert!(gh_output_buffer().capacity() >= GH_OUTPUT_CAP);
    }

    #[test]
    fn parse_trims_and_refuses_what_cannot_be_a_token() {
        assert_eq!(
            Token::parse("  github_pat_11ABCDEFG0123456789_abcdef \n")
                .map(|token| token.expose().to_owned())
                .as_deref(),
            Some("github_pat_11ABCDEFG0123456789_abcdef")
        );
        for refused in [
            "",
            "short",
            "has space inside the token value",
            "ghp_\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}",
            "ghp_line\nbreak_inside_the_value",
        ] {
            assert!(Token::parse(refused).is_none(), "{refused:?}");
        }
        assert!(Token::parse(&"a".repeat(256)).is_none());
        let value = "a".repeat(20);
        let parsed = Token::parse(&format!(" \t{value}\n")).expect("trimmed");
        assert_eq!(parsed.expose(), value);
        assert!(!parsed.expose().chars().any(char::is_whitespace));
        assert_eq!(format!("{parsed:?}"), "Token(…)");
        assert!(!format!("{parsed:?}").contains(&value));
        assert!(!format!("{:?}", Some(parsed)).contains(&value));
        assert!(Token::parse(&"a".repeat(19)).is_none());
        assert!(Token::parse(&"a".repeat(255)).is_some());
        assert!(Token::parse(&"a".repeat(256)).is_none());
        assert!(Token::parse("ghp_token with a space inside").is_none());
    }

    #[test]
    fn the_template_link_asks_only_for_read_access() {
        assert!(
            TOKEN_TEMPLATE_URL
                .starts_with("https://github.com/settings/personal-access-tokens/new?")
        );
        assert!(TOKEN_TEMPLATE_URL.contains("contents=read"));
        assert!(!TOKEN_TEMPLATE_URL.contains("write"));
        assert!(!TOKEN_TEMPLATE_URL.contains("admin"));
    }

    /// The class of a system keychain failure picks the sentence the window
    /// shows, with the keychain's own reason inside it. Each row builds the
    /// error without asking any keychain. (case, the error, its class)
    #[test]
    fn a_keychain_failure_keeps_its_reason_in_the_right_sentence() {
        type Make = fn() -> keyring::Error;
        type Class = fn(String) -> TokenError;
        let cases: [(&str, Make, Class); 11] = [
            (
                "no keychain on this system",
                || keyring::Error::NoDefaultStore,
                TokenError::Unavailable,
            ),
            (
                "a store without that call",
                || keyring::Error::NotSupportedByStore("delete".to_owned()),
                TokenError::Unavailable,
            ),
            (
                "a locked store",
                || keyring::Error::NoStorageAccess(Box::new(std::io::Error::other("locked"))),
                TokenError::Locked,
            ),
            (
                "the platform failed",
                || keyring::Error::PlatformFailure(Box::new(std::io::Error::other("no D-Bus"))),
                TokenError::Locked,
            ),
            (
                "no entry to write over",
                || keyring::Error::NoEntry,
                TokenError::Failed,
            ),
            (
                "a value that is not UTF-8",
                || keyring::Error::BadEncoding(vec![0xff]),
                TokenError::Failed,
            ),
            (
                "a value the store cannot decode",
                || {
                    keyring::Error::BadDataFormat(
                        vec![0xff],
                        Box::new(std::io::Error::other("bad blob")),
                    )
                },
                TokenError::Failed,
            ),
            (
                "a damaged store",
                || keyring::Error::BadStoreFormat("bad header".to_owned()),
                TokenError::Failed,
            ),
            (
                "an attribute over the limit",
                || keyring::Error::TooLong("service".to_owned(), 64),
                TokenError::Failed,
            ),
            (
                "an invalid parameter",
                || keyring::Error::Invalid("user".to_owned(), "empty".to_owned()),
                TokenError::Failed,
            ),
            (
                "several matching entries",
                || keyring::Error::Ambiguous(Vec::new()),
                TokenError::Failed,
            ),
        ];
        for (case, make, class) in cases {
            assert_eq!(store_error(make()), class(make().to_string()), "{case:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn gh_is_found_only_on_absolute_path_entries() {
        use std::os::unix::fs::PermissionsExt;
        let plant = |gh: &Path, mode: u32| {
            std::fs::create_dir_all(gh.parent().expect("parent")).expect("dir");
            std::fs::write(gh, "#!/bin/sh\n").expect("write");
            std::fs::set_permissions(gh, std::fs::Permissions::from_mode(mode)).expect("chmod");
        };
        // A relative entry would resolve here: the folder the app was
        // started from, which may be a repository.
        let cwd = tempfile::TempDir::new().expect("cwd");
        plant(&cwd.path().join("relative/bin/gh"), 0o755);
        let dir = tempfile::TempDir::new().expect("temp dir");
        let gh = dir.path().join("gh");
        plant(&gh, 0o755);
        let path = std::env::join_paths([PathBuf::from("relative/bin"), dir.path().to_path_buf()])
            .expect("join");
        let only_path =
            |path: std::ffi::OsString| move |name: &str| (name == "PATH").then(|| path.clone());
        assert_eq!(find_gh(only_path(path), cwd.path()), Some(gh.clone()));

        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o644)).expect("chmod");
        let next = dir.path().join("later").join("gh");
        plant(&next, 0o755);
        let path = std::env::join_paths([
            PathBuf::from("relative/bin"),
            dir.path().to_path_buf(),
            dir.path().join("later"),
        ])
        .expect("join");
        assert_eq!(find_gh(only_path(path), cwd.path()), Some(next));

        let home = tempfile::TempDir::new().expect("home");
        let local = home.path().join(".local").join("bin").join("gh");
        plant(&local, 0o755);
        assert!(
            gh_fallbacks(|name| (name == "HOME").then(|| home.path().into()))
                .iter()
                .any(|path| path == &local),
            "the user-local gh install must be on the fallback list"
        );
        for home in ["rel", ""] {
            let fallbacks = gh_fallbacks(|name| (name == "HOME").then(|| home.into()));
            assert!(
                fallbacks.iter().all(|path| path.is_absolute()),
                "a relative home would run gh from the repository: {home:?} {fallbacks:?}"
            );
        }
    }

    /// Runs `work` on a thread. Ten seconds is the hang limit of the test,
    /// not a speed check.
    fn within_hang_limit<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let _ = sender.send(work());
        });
        receiver
            .recv_timeout(Duration::from_secs(10))
            .expect("the call hung")
    }

    /// A child that never answers is killed when the budget ends; one that
    /// answers hands back what it printed.
    #[test]
    fn a_hung_child_is_killed_after_the_timeout() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let pidfile = dir.path().join("pid");
        #[expect(
            clippy::disallowed_methods,
            reason = "this program is not git; repository commands are built in git::exec"
        )]
        let (mut hung, mut answers) = if cfg!(windows) {
            let mut hung = Command::new("ping");
            hung.args(["-n", "30", "127.0.0.1"]);
            let mut answers = Command::new("cmd");
            answers.args(["/C", "echo ghp_abcdefghijklmnopqrstuvwxyz"]);
            (hung, answers)
        } else {
            let mut hung = Command::new("/bin/sh");
            hung.arg("-c")
                .arg(format!("echo $$ > '{}'; exec sleep 30", pidfile.display()));
            let mut answers = Command::new("/bin/sh");
            answers.args(["-c", "printf ghp_abcdefghijklmnopqrstuvwxyz"]);
            (hung, answers)
        };
        let result =
            within_hang_limit(move || run_with_timeout(&mut hung, Duration::from_millis(500)));
        assert_eq!(result, Err(TokenError::GhTimedOut));
        #[cfg(unix)]
        {
            let pid = std::fs::read_to_string(&pidfile).expect("the child wrote its pid");
            let pid = rustix::process::Pid::from_raw(pid.trim().parse().expect("a pid"))
                .expect("a positive pid");
            assert!(
                rustix::process::test_kill_process(pid).is_err(),
                "the child that ran past its budget is still alive: {pid:?}"
            );
        }

        let out = within_hang_limit(move || {
            run_with_timeout(&mut answers, Duration::from_secs(5)).expect("ran")
        });
        assert_eq!(out.trim_ascii_end(), b"ghp_abcdefghijklmnopqrstuvwxyz");
        assert!(
            out.capacity() >= GH_OUTPUT_CAP,
            "gh's output went to a buffer that can grow: {}",
            out.capacity()
        );
    }

    /// A gh that fails gives no token, whatever it printed, and one that
    /// cannot start says so.
    #[cfg(unix)]
    #[test]
    fn only_a_gh_that_succeeds_gives_a_token() {
        const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz";
        let dir = tempfile::TempDir::new().expect("temp dir");
        // (gh's interpreter, what gh prints, its exit code, what the import
        // gives). Why gh could not start is the system's text, so it is not
        // compared.
        let cases = [
            (
                "/bin/sh",
                TOKEN,
                0,
                Ok(Token::parse(TOKEN).expect("a valid test token")),
            ),
            ("/bin/sh", TOKEN, 1, Err(TokenError::GhNoToken)),
            ("/bin/sh", "", 0, Err(TokenError::GhNoToken)),
            (
                "/nonexistent/sh",
                "",
                0,
                Err(TokenError::GhStart(String::new())),
            ),
        ];
        for case @ (interpreter, printed, code, expected) in &cases {
            let gh = dir.path().join("gh");
            let script = format!("#!{interpreter}\nprintf '%s' '{printed}'\nexit {code}\n");
            crate::git::test_executable::write_executable(&gh, &script);
            let path = dir.path().as_os_str().to_owned();
            let answer =
                gh_cli_token(|name| (name == "PATH").then(|| path.clone())).map_err(|error| {
                    match error {
                        TokenError::GhStart(_) => TokenError::GhStart(String::new()),
                        other => other,
                    }
                });
            assert_eq!(&answer, expected, "{case:?}");
        }
    }

    /// gh exits while a grandchild that left its process group still holds
    /// stdout. The import gives up when its budget ends instead of waiting
    /// for that grandchild. macOS `setsid` does not leave that pipe open, so
    /// the reproduction is Linux; the timeout itself is the same on every OS.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_grandchild_holding_stdout_does_not_pin_the_wait() {
        let dir = tempfile::TempDir::new().expect("temp");
        let pidfile = dir.path().join("pid");
        let script = format!(
            "setsid sh -c 'echo $$ > \"{}\"; exec sleep 30' &\nprintf '%s\\n' 'ghp_abcdefghijklmnopqrstuvwxyz0123456789'\n",
            pidfile.display()
        );
        #[expect(
            clippy::disallowed_methods,
            reason = "this program is not git; repository commands are built in git::exec"
        )]
        let mut command = Command::new("sh");
        command.arg("-c").arg(script);
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let _ = sender.send(run_with_timeout(&mut command, Duration::from_millis(400)));
        });
        // Ten seconds is the hang limit; the grandchild sleeps for thirty.
        let result = receiver.recv_timeout(Duration::from_secs(10));
        if let Ok(text) = std::fs::read_to_string(&pidfile) {
            #[expect(
                clippy::disallowed_methods,
                reason = "this program is not git; repository commands are built in git::exec"
            )]
            let _ = Command::new("kill").args(["-9", text.trim()]).status();
        }
        assert_eq!(
            result
                .expect("the wait was pinned by the grandchild")
                .expect_err("gh's answer came back although a grandchild still held stdout"),
            TokenError::GhTimedOut
        );
    }

    /// A store in memory with a log of every call, whose `set` can be held
    /// the way an unlock prompt holds it.
    #[derive(Clone, Default)]
    struct Prompted(Arc<(Mutex<Shelf>, Condvar)>);

    #[derive(Default)]
    struct Shelf {
        value: Option<String>,
        /// `get`, `set <value>` once the write lands, and `delete`.
        log: Vec<String>,
        held: bool,
        /// `set` calls waiting for the prompt.
        waiting: usize,
        /// Calls running now, and whether two ever ran at once.
        inside: usize,
        overlapped: bool,
    }

    impl Prompted {
        fn holding(value: Option<&str>) -> Self {
            let store = Self::default();
            let mut shelf = store.shelf();
            shelf.value = value.map(str::to_owned);
            shelf.held = true;
            drop(shelf);
            store
        }

        fn shelf(&self) -> MutexGuard<'_, Shelf> {
            lock(&self.0.0)
        }

        fn release(&self) {
            self.shelf().held = false;
            self.0.1.notify_all();
        }

        fn wait_until(&self, done: impl Fn(&Shelf) -> bool) {
            let (shelf, _) = self
                .0
                .1
                .wait_timeout_while(self.shelf(), Duration::from_secs(10), |shelf| !done(shelf))
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            assert!(done(&shelf), "the keychain worker hung: {:?}", shelf.log);
        }

        fn enter(&self, call: &str) -> MutexGuard<'_, Shelf> {
            let mut shelf = self.shelf();
            shelf.overlapped |= shelf.inside > 0;
            shelf.inside += 1;
            if call == "set" {
                shelf.waiting += 1;
                self.0.1.notify_all();
                while shelf.held {
                    shelf = self
                        .0
                        .1
                        .wait(shelf)
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                }
                shelf.waiting -= 1;
            }
            shelf
        }
    }

    impl Shelf {
        fn leave(&mut self, call: String) {
            self.log.push(call);
            self.inside -= 1;
        }
    }

    impl SecretStore for Prompted {
        fn get(&mut self) -> Result<Option<Zeroizing<String>>, TokenError> {
            let mut shelf = self.enter("get");
            let value = shelf.value.clone().map(Zeroizing::new);
            shelf.leave("get".to_owned());
            Ok(value)
        }

        fn set(&mut self, secret: &str) -> Result<(), TokenError> {
            let mut shelf = self.enter("set");
            shelf.value = Some(secret.to_owned());
            shelf.leave(format!("set {secret}"));
            Ok(())
        }

        fn delete(&mut self) -> Result<(), TokenError> {
            let mut shelf = self.enter("delete");
            shelf.value = None;
            shelf.leave("delete".to_owned());
            Ok(())
        }
    }

    const OLD: &str = "ghp_oldtokenvalue_abcdefghij";
    const NEW: &str = "ghp_newtokenvalue_abcdefghij";

    /// Starts a save that the held prompt makes miss its 500 ms deadline,
    /// and waits until the worker is inside `set`.
    fn late_save(store: &Prompted, keychain: &Arc<Keychain>) -> Result<(), TokenError> {
        let late = Arc::clone(keychain);
        let save = thread::spawn(move || {
            let token = Token::parse(NEW).expect("plausible token");
            late.finish(Kind::Save(token), Duration::from_millis(500))
        });
        store.wait_until(|shelf| shelf.waiting == 1);
        save.join().expect("save thread")
    }

    #[test]
    fn a_saved_token_loads_until_it_is_deleted() {
        let keychain = Keychain::new(Prompted::default());
        assert_eq!(keychain.load(), Ok(None));
        let token = Token::parse(NEW).expect("plausible token");
        keychain.save(&token).expect("save");
        assert_eq!(keychain.load(), Ok(Some(token)));
        keychain.delete().expect("delete");
        assert_eq!(keychain.load(), Ok(None));
    }

    /// A save that misses its deadline keeps nothing: one held inside `set`
    /// has its late write reverted, and one queued behind it never writes.
    #[test]
    fn a_timed_out_save_never_keeps_its_token() {
        const QUEUED: &str = "ghp_queuedtokenvalue_abcdefghij";
        for queued in [false, true] {
            let store = Prompted::holding(Some(OLD));
            let keychain = Arc::new(Keychain::new(store.clone()));
            let result = late_save(&store, &keychain);
            assert!(
                matches!(result, Err(TokenError::Locked(_))),
                "queued {queued}: a held set_password must surface the locked timeout, got {result:?}"
            );
            if queued {
                // The worker is still inside the held set, so this save waits
                // in the queue until its own deadline passes.
                let token = Token::parse(QUEUED).expect("plausible token");
                let result = keychain.finish(Kind::Save(token), Duration::from_millis(200));
                assert!(matches!(result, Err(TokenError::Locked(_))), "{result:?}");
            }
            store.release();
            let stored = keychain.load().expect("load");
            assert_eq!(
                stored.as_ref().map(Token::expose),
                Some(OLD),
                "queued {queued}: the generation that timed out must not keep the password it wrote late"
            );
            let log = &store.shelf().log;
            let late = log.iter().position(|call| *call == format!("set {NEW}"));
            let back = log.iter().rposition(|call| *call == format!("set {OLD}"));
            assert!(
                late.is_some_and(|late| back.is_some_and(|back| back > late)),
                "queued {queued}: the late set must land and then be reverted, log={log:?}"
            );
            assert!(
                !log.contains(&format!("set {QUEUED}")),
                "a save whose deadline passed before it started must not write, log={log:?}"
            );
        }
    }

    /// A keychain whose current value cannot be read, and that counts writes.
    struct Unreadable(Arc<std::sync::atomic::AtomicUsize>);

    impl SecretStore for Unreadable {
        fn get(&mut self) -> Result<Option<Zeroizing<String>>, TokenError> {
            Err(TokenError::Failed("cannot read".to_owned()))
        }

        fn set(&mut self, _secret: &str) -> Result<(), TokenError> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn delete(&mut self) -> Result<(), TokenError> {
            Ok(())
        }
    }

    #[test]
    fn a_save_does_not_write_when_the_stored_value_cannot_be_read() {
        let writes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let keychain = Keychain::new(Unreadable(Arc::clone(&writes)));
        let token = Token::parse(NEW).expect("plausible token");
        let result = keychain.save(&token);
        assert!(matches!(result, Err(TokenError::Failed(_))), "{result:?}");
        assert_eq!(
            writes.load(Ordering::SeqCst),
            0,
            "without the previous value a failed write could not be put back"
        );
    }

    /// A store that panics on every call, as a broken keychain backend could.
    /// It sends on its channel from a thread-local, which the worker thread
    /// destroys only after it has dropped its queue of requests.
    struct Panicking(Sender<()>);

    impl Panicking {
        fn crash(&self) -> ! {
            struct Gone(Sender<()>);
            impl Drop for Gone {
                fn drop(&mut self) {
                    let _ = self.0.send(());
                }
            }
            thread_local! {
                static GONE: std::cell::RefCell<Option<Gone>> =
                    const { std::cell::RefCell::new(None) };
            }
            GONE.with(|gone| *gone.borrow_mut() = Some(Gone(self.0.clone())));
            panic!("the keychain backend crashed");
        }
    }

    impl SecretStore for Panicking {
        fn get(&mut self) -> Result<Option<Zeroizing<String>>, TokenError> {
            self.crash()
        }

        fn set(&mut self, _secret: &str) -> Result<(), TokenError> {
            self.crash()
        }

        fn delete(&mut self) -> Result<(), TokenError> {
            self.crash()
        }
    }

    /// A store that panics takes the worker with it. The request it was
    /// running gets its answer at once, not at its deadline, and every later
    /// one is refused without waiting for a worker that is gone. Without a
    /// worker there is no keychain for this session, and the window says so.
    #[test]
    fn a_keychain_whose_store_panicked_says_its_worker_stopped() {
        type Call = fn(&Keychain) -> Result<(), TokenError>;
        let stopped = TokenError::Unavailable("the keychain worker stopped".to_owned());
        let (gone, worker_gone) = mpsc::channel();
        let keychain = Arc::new(Keychain::new(Panicking(gone)));
        let running = Arc::clone(&keychain);
        assert_eq!(
            within_hang_limit(move || running.load()),
            Err(stopped.clone()),
            "the load the store panicked in"
        );
        worker_gone
            .recv_timeout(Duration::from_secs(10))
            .expect("the keychain worker never ended");
        let calls: [(&str, Call); 3] = [
            ("a load", |keychain| keychain.load().map(drop)),
            ("a save", |keychain| {
                keychain.save(&Token::parse(NEW).expect("a valid test token"))
            }),
            ("a delete", Keychain::delete),
        ];
        for (case, call) in calls {
            assert_eq!(call(&keychain), Err(stopped.clone()), "{case:?}");
        }
    }

    #[test]
    fn a_late_save_does_not_overwrite_a_newer_delete() {
        let store = Prompted::holding(None);
        let keychain = Arc::new(Keychain::new(store.clone()));
        let save = late_save(&store, &keychain);
        assert!(matches!(save, Err(TokenError::Locked(_))), "got {save:?}");

        let (sender, receiver) = mpsc::channel();
        let newer = Arc::clone(&keychain);
        thread::spawn(move || {
            let _ = sender.send(newer.finish(Kind::Delete, Duration::from_secs(10)));
        });
        // The worker is still inside the held set, so the delete waits its
        // turn. Watching for a moment gives a delete that skips the queue
        // the time to reach the store.
        let early = receiver.recv_timeout(Duration::from_millis(200));
        assert!(
            early.is_err(),
            "the delete answered while the save before it was still running: {early:?}"
        );
        store.release();
        let deleted = receiver
            .recv_timeout(Duration::from_secs(10))
            .expect("the delete hung");
        assert_eq!(deleted, Ok(()));
        assert_eq!(
            keychain.load(),
            Ok(None),
            "the late set_password must not resurrect the token after delete"
        );
        let shelf = store.shelf();
        assert!(
            !shelf.overlapped,
            "two calls reached the keychain at once, log={:?}",
            shelf.log
        );
    }

    fn arb_token_input() -> impl Strategy<Value = String> {
        prop_oneof![
            3 => prop::collection::vec(any::<char>(), 0..=80).prop_map(|chars| chars.into_iter().collect()),
            2 => (string_regex("[A-Za-z0-9_-]{20,80}").unwrap(), any::<bool>()).prop_map(
                |(token, pad)| {
                    if pad {
                        format!(" \t{token}\r\n")
                    } else {
                        token
                    }
                }
            ),
            1 => string_regex("[A-Za-z0-9_-]{10,30} [A-Za-z0-9_-]{10,30}").unwrap(),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 64,
            failure_persistence: Some(Box::new(FileFailurePersistence::Off)),
            ..ProptestConfig::default()
        })]

        #[test]
        fn parse_accepts_only_the_token_alphabet(input in arb_token_input()) {
            let trimmed = input.trim();
            let plausible = (20..=255).contains(&trimmed.len())
                && trimmed
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
            match Token::parse(&input) {
                Some(parsed) => {
                    prop_assert!(plausible, "{trimmed:?}");
                    prop_assert_eq!(parsed.expose(), trimmed);
                    prop_assert!(parsed.expose().chars().all(|ch| !ch.is_whitespace()));
                    let debug = format!("{parsed:?}");
                    let wrapped = format!("Some({parsed:?})");
                    prop_assert_eq!(&debug, "Token(…)");
                    prop_assert!(!debug.contains(parsed.expose()));
                    prop_assert!(!wrapped.contains(trimmed));
                }
                None => prop_assert!(!plausible, "{trimmed:?}"),
            }
        }
    }
}
