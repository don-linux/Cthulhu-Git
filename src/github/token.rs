//! The optional GitHub token: read-only, kept in the system keychain, never
//! in `settings.json`, logs or the accessibility tree.

use std::ffi::OsString;
use std::fmt;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

use zeroize::Zeroizing;

const KEYRING_SERVICE: &str = "io.github.don-linux.cthulhu-git";
const KEYRING_USER: &str = "github.com";
const KEYCHAIN_TIMEOUT: Duration = Duration::from_secs(5);
/// A read may wait while someone answers the keychain's unlock prompt. It runs
/// off the UI thread and changes nothing when it gives up, unlike a save.
const KEYCHAIN_LOAD_TIMEOUT: Duration = Duration::from_secs(45);

/// Fine-grained token form with Contents and Metadata read-only already
/// chosen (GitHub's documented template parameters).
pub const TOKEN_TEMPLATE_URL: &str = "https://github.com/settings/personal-access-tokens/new?name=Cthulhu+Git&description=Read-only+access+for+Cthulhu+Git&expires_in=90&contents=read";

/// A GitHub token. `Debug` does not print it, and its memory is wiped when
/// it is dropped.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(Zeroizing<String>);

impl Token {
    /// Trims pasted text. Refuses anything that cannot be a token: too short
    /// or long, or with spaces, control or non-ASCII characters inside.
    pub fn parse(input: &str) -> Option<Self> {
        let value = input.trim();
        let plausible = (20..=255).contains(&value.len())
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
        plausible.then(|| Self(Zeroizing::new(value.to_owned())))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(…)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TokenStoreError {
    /// No keychain or Secret Service to talk to. The token can still be used
    /// for this session.
    #[error("No system keychain is available ({0}).")]
    Unavailable(String),
    /// The keychain exists but did not answer: it is locked, or the call
    /// passed the deadline. A late save leaves the stored token in place; a
    /// late delete still lands.
    #[error("The system keychain did not answer ({0}).")]
    Locked(String),
    #[error("The system keychain refused the request ({0}).")]
    Failed(String),
}

fn store_error(error: &keyring::Error) -> TokenStoreError {
    match error {
        keyring::Error::NoDefaultStore | keyring::Error::NotSupportedByStore(_) => {
            TokenStoreError::Unavailable(error.to_string())
        }
        keyring::Error::NoStorageAccess(_) | keyring::Error::PlatformFailure(_) => {
            TokenStoreError::Locked(error.to_string())
        }
        other => TokenStoreError::Failed(other.to_string()),
    }
}

/// A poisoned lock only means a thread panicked while it held the lock; what
/// it guards is whole. The bin has its own copy in `ui/mod.rs`: the lib and
/// the bin share no private helper.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The token's entry in a credential store, reached through one worker thread.
///
/// Every call runs on that thread in the order it was made, so a save that
/// wakes up late cannot land after a newer delete. A load waits at most
/// `load_timeout`, a save or a delete `timeout`. A save past it is cancelled: one not written yet is skipped,
/// and one written late puts back the value it replaced, because its caller
/// was told the token is not saved. A delete or a load past it still runs
/// when its turn comes.
pub struct Keychain {
    jobs: Result<Sender<Job>, TokenStoreError>,
    timeout: Duration,
    load_timeout: Duration,
}

impl Keychain {
    /// Starts the worker. `open` builds the entry on it, because opening a
    /// native store can block (the Secret Service answers over D-Bus).
    pub fn new(
        open: impl FnOnce() -> Result<keyring::Entry, TokenStoreError> + Send + 'static,
        timeout: Duration,
        load_timeout: Duration,
    ) -> Self {
        let (sender, receiver) = mpsc::channel();
        let jobs = thread::Builder::new()
            .name("keychain".to_owned())
            .spawn(move || work(open().as_ref(), &receiver))
            .map(|_| sender)
            .map_err(|error| {
                TokenStoreError::Unavailable(format!(
                    "could not start the keychain worker: {error}"
                ))
            });
        Self {
            jobs,
            timeout,
            load_timeout,
        }
    }

    /// Blocks; call it off the UI thread. `None` when nothing is stored. A
    /// stored value that is not a token is an error, not "nothing stored", so
    /// the settings keep pointing at the keychain.
    pub fn load(&self) -> Result<Option<Token>, TokenStoreError> {
        self.call(Job::Load, self.load_timeout)
    }

    pub fn save(&self, token: &Token) -> Result<(), TokenStoreError> {
        let token = token.clone();
        self.call(|ticket| Job::Save(token, ticket), self.timeout)
            .map(|_| ())
    }

    /// Removing a token that is not there succeeds.
    pub fn delete(&self) -> Result<(), TokenStoreError> {
        self.call(Job::Delete, self.timeout).map(|_| ())
    }

    fn call(
        &self,
        job: impl FnOnce(Ticket) -> Job,
        timeout: Duration,
    ) -> Result<Option<Token>, TokenStoreError> {
        let jobs = self.jobs.as_ref().map_err(Clone::clone)?;
        let state = Arc::new(Mutex::new(State::Waiting));
        let (reply, answer) = mpsc::channel();
        jobs.send(job(Ticket {
            state: Arc::clone(&state),
            reply,
        }))
        .map_err(|_| worker_stopped())?;
        match answer.recv_timeout(timeout) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => {
                let mut state = lock(&state);
                if *state == State::Answered {
                    // Answered as the deadline passed; the reply is in the channel.
                    drop(state);
                    return answer.try_recv().map_err(|_| worker_stopped())?;
                }
                *state = State::Cancelled;
                Err(TokenStoreError::Locked(
                    "the keychain did not answer in time".to_owned(),
                ))
            }
            Err(RecvTimeoutError::Disconnected) => Err(worker_stopped()),
        }
    }
}

fn worker_stopped() -> TokenStoreError {
    TokenStoreError::Unavailable("the keychain worker stopped".to_owned())
}

type Reply = Result<Option<Token>, TokenStoreError>;

enum Job {
    Load(Ticket),
    Save(Token, Ticket),
    Delete(Ticket),
}

/// What the caller and the worker share for one call.
struct Ticket {
    state: Arc<Mutex<State>>,
    reply: Sender<Reply>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Waiting,
    Answered,
    Cancelled,
}

impl Ticket {
    fn cancelled(&self) -> bool {
        *lock(&self.state) == State::Cancelled
    }

    /// Sends `result` unless the caller gave up. `false` when it did.
    fn answer(&self, result: Reply) -> bool {
        let mut state = lock(&self.state);
        if *state == State::Cancelled {
            return false;
        }
        *state = State::Answered;
        let _ = self.reply.send(result);
        true
    }
}

fn work(entry: Result<&keyring::Entry, &TokenStoreError>, jobs: &Receiver<Job>) {
    for job in jobs {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                let (Job::Load(ticket) | Job::Save(_, ticket) | Job::Delete(ticket)) = job;
                ticket.answer(Err(error.clone()));
                continue;
            }
        };
        match job {
            Job::Load(ticket) => {
                ticket.answer(read(entry).and_then(|stored| {
                    stored
                        .map(|value| {
                            Token::parse(&value).ok_or_else(|| {
                                TokenStoreError::Failed("the saved value is not a token".to_owned())
                            })
                        })
                        .transpose()
                }));
            }
            Job::Save(token, ticket) => save(entry, &token, &ticket),
            Job::Delete(ticket) => {
                ticket.answer(delete(entry).map(|()| None));
            }
        }
    }
}

fn save(entry: &keyring::Entry, token: &Token, ticket: &Ticket) {
    let previous = match read(entry) {
        Ok(previous) => previous,
        Err(error) => {
            ticket.answer(Err(error));
            return;
        }
    };
    // The deadline passed before anything was written: leave the entry as it is.
    if ticket.cancelled() {
        return;
    }
    let written = entry
        .set_password(token.expose())
        .map_err(|error| store_error(&error));
    let landed = written.is_ok();
    if !ticket.answer(written.map(|()| None)) && landed {
        undo_save(entry, previous.as_deref().map(String::as_str));
    }
}

/// Puts back what a cancelled save replaced. When there was nothing, or that
/// fails, the new token is deleted, since its caller was told it is not saved.
fn undo_save(entry: &keyring::Entry, previous: Option<&str>) {
    let restored = previous.is_some_and(|old| entry.set_password(old).is_ok());
    if !restored {
        let _ = entry.delete_credential();
    }
}

fn read(entry: &keyring::Entry) -> Result<Option<Zeroizing<String>>, TokenStoreError> {
    match entry.get_password() {
        Ok(value) => Ok(Some(Zeroizing::new(value))),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(store_error(&error)),
    }
}

fn delete(entry: &keyring::Entry) -> Result<(), TokenStoreError> {
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(store_error(&error)),
    }
}

/// The system keychain, opened the first time a token is loaded, saved or
/// removed.
pub fn system_keychain() -> &'static Keychain {
    static SYSTEM: OnceLock<Keychain> = OnceLock::new();
    SYSTEM.get_or_init(|| {
        // keyring opens the platform's store on the first entry: macOS
        // Keychain, Windows Credential Manager or the Secret Service.
        let open = || {
            keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|error| store_error(&error))
        };
        Keychain::new(open, KEYCHAIN_TIMEOUT, KEYCHAIN_LOAD_TIMEOUT)
    })
}

/// The variables GitHub CLI reads a token from, in the order it tries them:
/// `GH_TOKEN` wins.
pub const TOKEN_VARS: [&str; 2] = ["GH_TOKEN", "GITHUB_TOKEN"];

/// The first of [`TOKEN_VARS`] that holds a token, from the environment `var`
/// reads.
///
/// The copy read here is not wiped: the environment holds the same value for
/// the life of the process.
pub fn token_from_env(var: impl Fn(&str) -> Option<OsString>) -> Option<(&'static str, Token)> {
    TOKEN_VARS.into_iter().find_map(|name| {
        let value = var(name)?;
        Token::parse(value.to_str()?).map(|token| (name, token))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_never_prints_the_token() {
        let token = parsed_token("ghp_supersecretvalue1234567890");
        assert_eq!(format!("{token:?}"), "Token(…)");
        assert!(!format!("{:?}", Some(token)).contains("supersecret"));
    }

    /// An interior newline is refused: the token becomes a header value.
    #[test]
    fn parse_trims_and_refuses_what_cannot_be_a_token() {
        let shortest = "a".repeat(20);
        let longest = "a".repeat(255);
        for (input, expected) in [
            (
                "  github_pat_11ABCDEFG0123456789_abcdef \n".to_owned(),
                Some("github_pat_11ABCDEFG0123456789_abcdef"),
            ),
            (format!(" \t{shortest}\n"), Some(shortest.as_str())),
            (
                "ghs_dash-and_underscore-01".to_owned(),
                Some("ghs_dash-and_underscore-01"),
            ),
            (longest.clone(), Some(longest.as_str())),
            ("a".repeat(19), None),
            ("a".repeat(256), None),
            (String::new(), None),
            ("short".to_owned(), None),
            ("has space inside the token value".to_owned(), None),
            ("ghp_line\nbreak_inside_the_value".to_owned(), None),
            (format!("ghp_{}", "\u{e9}".repeat(10)), None),
        ] {
            let parsed = Token::parse(&input);
            assert_eq!(parsed.as_ref().map(Token::expose), expected, "{input:?}");
        }
    }

    /// `GH_TOKEN` wins, as in GitHub CLI; a value that cannot be a token is
    /// passed over.
    #[test]
    fn the_environment_token_is_gh_token_then_github_token() {
        const CLASSIC: &str = "ghp_abcdefghijklmnopqrstuvwxyz";
        const FINE: &str = "github_pat_11ABCDEFG0123456789_abcdef";
        // (GH_TOKEN, GITHUB_TOKEN, the variable used and its token)
        let cases = [
            (Some(CLASSIC), Some(FINE), Some(("GH_TOKEN", CLASSIC))),
            (None, Some(FINE), Some(("GITHUB_TOKEN", FINE))),
            (
                Some("not a token"),
                Some(FINE),
                Some(("GITHUB_TOKEN", FINE)),
            ),
            (None, None, None),
        ];
        for (gh_token, github_token, expected) in cases {
            let var = |name: &str| match name {
                "GH_TOKEN" => gh_token.map(OsString::from),
                "GITHUB_TOKEN" => github_token.map(OsString::from),
                _ => None,
            };
            let found = token_from_env(var);
            let found = found.as_ref().map(|(name, token)| (*name, token.expose()));
            assert_eq!(found, expected, "{gh_token:?}, {github_token:?}");
        }
    }

    /// Every parameter but the token's name, description and lifetime is a
    /// permission, and the only one is reading contents.
    #[test]
    fn the_template_link_asks_only_for_read_access() {
        let (form, query) = TOKEN_TEMPLATE_URL.split_once('?').expect("query");
        assert_eq!(
            form,
            "https://github.com/settings/personal-access-tokens/new"
        );
        let permissions: Vec<&str> = query
            .split('&')
            .filter(|pair| {
                !matches!(
                    pair.split('=').next(),
                    Some("name" | "description" | "expires_in")
                )
            })
            .collect();
        assert_eq!(permissions, ["contents=read"]);
    }

    fn parsed_token(value: &str) -> Token {
        Token::parse(value).expect("plausible token")
    }

    /// The token's entry in a fresh in-memory store. Entries built from one
    /// mock store share the credential, so a test can reach the worker's.
    fn mock_entry() -> (keyring::Entry, keyring_core::Entry) {
        let store: Arc<keyring_core::CredentialStore> =
            keyring_core::mock::Store::new().expect("mock store");
        let entry = || keyring_core::Entry::new_in_store(&store, KEYRING_SERVICE, KEYRING_USER);
        let worker = keyring::Entry {
            inner: entry().expect("entry"),
        };
        (worker, entry().expect("entry"))
    }

    fn mock_keychain() -> (Keychain, keyring_core::Entry) {
        let (worker, test) = mock_entry();
        (
            Keychain::new(move || Ok(worker), KEYCHAIN_TIMEOUT, KEYCHAIN_TIMEOUT),
            test,
        )
    }

    #[test]
    fn keychain_saves_loads_and_deletes_in_its_store() {
        let (keychain, shared) = mock_keychain();
        assert!(keychain.load().expect("empty store").is_none());
        let token = parsed_token("ghp_abcdefghijklmnopqrstuvwxyz");
        keychain.save(&token).expect("save");
        let stored = keychain.load().expect("load").expect("stored");
        assert_eq!(stored.expose(), token.expose());
        keychain.delete().expect("delete");
        assert!(keychain.load().expect("load after delete").is_none());
        keychain.delete().expect("deleting nothing succeeds");

        shared
            .set_password("not a token")
            .expect("plant a bad value");
        assert!(matches!(keychain.load(), Err(TokenStoreError::Failed(_))));
    }

    #[test]
    fn store_errors_say_whether_the_keychain_is_missing_locked_or_refusing() {
        let (keychain, shared) = mock_keychain();
        let cred: &keyring_core::mock::Cred = shared.as_any().downcast_ref().expect("mock cred");
        let failure = || -> keyring_core::error::PlatformError { "denied".into() };
        for (error, expected) in [
            (keyring_core::Error::NoStorageAccess(failure()), "Locked"),
            (keyring_core::Error::PlatformFailure(failure()), "Locked"),
            (
                keyring_core::Error::NotSupportedByStore("x".to_owned()),
                "Unavailable",
            ),
            (
                keyring_core::Error::Invalid("a".to_owned(), "b".to_owned()),
                "Failed",
            ),
        ] {
            let case = format!("{error:?}");
            cred.set_error(error);
            let got = match keychain.load() {
                Err(TokenStoreError::Locked(_)) => "Locked",
                Err(TokenStoreError::Unavailable(_)) => "Unavailable",
                Err(TokenStoreError::Failed(_)) => "Failed",
                Ok(_) => "Ok",
            };
            assert_eq!(got, expected, "{case}");
        }
    }

    /// Blocks writes while closed, and reads too with `holds_reads`, and
    /// records every write, so a test can hold a save past its deadline at
    /// either step and then see what landed. With `refuse_rewrite`, every
    /// write after the first fails.
    #[derive(Default)]
    struct Gate {
        closed: Mutex<bool>,
        opened: std::sync::Condvar,
        writes: Mutex<Vec<String>>,
        holds_reads: bool,
        refuse_rewrite: bool,
    }

    impl Gate {
        fn set_closed(&self, closed: bool) {
            *lock(&self.closed) = closed;
            self.opened.notify_all();
        }

        fn pass(&self) {
            let mut closed = lock(&self.closed);
            while *closed {
                closed = self
                    .opened
                    .wait(closed)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        }
    }

    struct GatedCred {
        inner: keyring_core::Entry,
        gate: Arc<Gate>,
    }

    impl keyring_core::api::CredentialApi for GatedCred {
        fn set_secret(&self, secret: &[u8]) -> keyring_core::Result<()> {
            self.gate.pass();
            let mut writes = lock(&self.gate.writes);
            if self.gate.refuse_rewrite && !writes.is_empty() {
                return Err(keyring_core::Error::PlatformFailure("refused".into()));
            }
            writes.push(String::from_utf8_lossy(secret).into_owned());
            drop(writes);
            self.inner.set_secret(secret)
        }

        fn get_secret(&self) -> keyring_core::Result<Vec<u8>> {
            if self.gate.holds_reads {
                self.gate.pass();
            }
            self.inner.get_secret()
        }

        fn delete_credential(&self) -> keyring_core::Result<()> {
            lock(&self.gate.writes).push("delete".to_owned());
            self.inner.delete_credential()
        }

        fn get_credential(&self) -> keyring_core::Result<Option<Arc<keyring_core::Credential>>> {
            Ok(None)
        }

        fn get_specifiers(&self) -> Option<(String, String)> {
            self.inner.get_specifiers()
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    const SAVE_LIMIT: Duration = Duration::from_millis(500);

    /// A keychain whose saves block while the gate is closed, holding `old`.
    fn gated_keychain(
        old: &Token,
        holds_reads: bool,
        refuse_rewrite: bool,
    ) -> (Keychain, Arc<Gate>) {
        let gate = Arc::new(Gate {
            holds_reads,
            refuse_rewrite,
            ..Gate::default()
        });
        let (_, inner) = mock_entry();
        inner.set_password(old.expose()).expect("seed");
        let cred = GatedCred {
            inner,
            gate: Arc::clone(&gate),
        };
        let worker = keyring::Entry {
            inner: keyring_core::Entry::new_with_credential(Arc::new(cred)),
        };
        let keychain = Keychain::new(move || Ok(worker), SAVE_LIMIT, KEYCHAIN_LOAD_TIMEOUT);
        (keychain, gate)
    }

    /// Its caller was told the token is not saved, so the new token never
    /// stays: a save still reading is never written, a late write is replaced
    /// by the old value, or the entry is emptied when that is refused. A
    /// delete queued behind the held save, whose caller gave up too, still
    /// runs after the undo.
    #[test]
    fn a_save_past_its_deadline_never_stays() {
        let old = parsed_token("ghp_oldtokenvalue_abcdefghij");
        let new = parsed_token("ghp_newtokenvalue_abcdefghij");
        let (old_value, new_value) = (old.expose(), new.expose());
        // (holds reads, refuses a rewrite, then a delete, what is kept, every write)
        #[rustfmt::skip]
        let cases = [
            (true, false, false, Some(old_value), vec![]),
            (false, false, false, Some(old_value), vec![new_value, old_value]),
            (false, true, false, None, vec![new_value, "delete"]),
            (false, false, true, None, vec![new_value, old_value, "delete"]),
        ];
        for (holds_reads, refuse_rewrite, then_delete, kept, writes) in cases {
            let case = (holds_reads, refuse_rewrite, then_delete);
            let (keychain, gate) = gated_keychain(&old, holds_reads, refuse_rewrite);
            gate.set_closed(true);
            assert!(
                matches!(keychain.save(&new), Err(TokenStoreError::Locked(_))),
                "{case:?}: a save held past its deadline must report the keychain as not answering"
            );
            if then_delete {
                let deleted = keychain.delete();
                assert!(
                    matches!(deleted, Err(TokenStoreError::Locked(_))),
                    "{case:?}"
                );
            }
            gate.set_closed(false);
            // Calls run in order, so this load waits for the late write and its undo.
            let stored = keychain.load().expect("load");
            assert_eq!(stored.as_ref().map(Token::expose), kept, "{case:?}");
            assert_eq!(*lock(&gate.writes), writes, "{case:?}");
        }
    }

    /// A load held past a save's deadline still answers, as one waiting on
    /// an unlock prompt does.
    #[test]
    fn a_load_outlasts_the_save_deadline() {
        let old = parsed_token("ghp_oldtokenvalue_abcdefghij");
        let (keychain, gate) = gated_keychain(&old, true, false);
        gate.set_closed(true);
        let opener = Arc::clone(&gate);
        let opener = thread::spawn(move || {
            thread::sleep(SAVE_LIMIT * 2);
            opener.set_closed(false);
        });
        let stored = keychain.load().expect("load");
        assert_eq!(stored.as_ref().map(Token::expose), Some(old.expose()));
        opener.join().expect("opener");
    }
}
