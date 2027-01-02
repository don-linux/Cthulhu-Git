//! The optional GitHub token behind the GitHub Auth settings page.
//!
//! Keychain reads and writes, `gh auth token` and the `GET /user` check all
//! run on a worker thread: each can block, and a keychain may show a prompt.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use cthulhu_git::github::{
    self, ApiError, GitHubUser, Keychain, RateLimit, Token, TokenError, Transport,
};
use cthulhu_git::settings::Settings;
use eframe::egui::{Context, Id, TextEdit};
use zeroize::Zeroize;

/// The token field, so its undo history can be cleared.
pub fn token_field_id() -> Id {
    Id::unique("settings-github-token")
}

/// Where the token lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored {
    None,
    /// The settings say the keychain holds one, and it has not given it: the
    /// read is running, or it failed.
    Unread,
    Keychain,
    /// No keychain could take it: it is forgotten when the app closes. `older`
    /// when the keychain may still hold one that was saved before.
    Session {
        older: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Info(String),
    Error(String),
}

enum Outcome {
    Loaded(Result<Option<Token>, TokenError>),
    /// `None` when the keychain was not asked: the settings cannot be written,
    /// so the flag that would send the next launch there is lost.
    Saved(Token, Option<Result<(), TokenError>>),
    /// `None` when the keychain was not asked.
    Removed(Option<Result<(), TokenError>>),
    Verified(Result<(GitHubUser, RateLimit), ApiError>),
    Imported(Result<Token, TokenError>),
    /// Verify found that another window had removed the token, and sent
    /// nothing.
    RemovedElsewhere,
}

/// Whether the settings in `file` say that no token is in the keychain any
/// more. A file that cannot be read says nothing.
fn cleared_in(file: &Path) -> bool {
    Settings::load_from(file).is_ok_and(|settings| !settings.github_token_in_keyring)
}

/// What the app must do after [`GitHubAuth::poll`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Hand this token (or none) to the avatar resolver.
    Token(Option<Token>),
    /// Store `github_token_in_keyring` in the settings.
    InKeychain(bool),
}

pub struct GitHubAuth {
    token: Option<Token>,
    stored: Stored,
    /// The text field. Never logged, and masked in the accessibility tree.
    pub draft: String,
    notice: Option<Notice>,
    user: Option<String>,
    rate: Option<RateLimit>,
    task: Option<Receiver<Outcome>>,
    /// Verify goes through it.
    transport: Arc<dyn Transport>,
    env: Arc<Env>,
    keychain: Arc<Keychain>,
    /// The settings file that says the keychain holds a token. Another window
    /// that removes the token clears that there.
    flag_file: Option<PathBuf>,
}

/// Reads `GH_TOKEN` and `GITHUB_TOKEN`, and the variables that say where
/// Import looks for `gh`. Import reads them on its worker thread.
type Env = dyn Fn(&str) -> Option<OsString> + Send + Sync;

impl GitHubAuth {
    /// The app passes `UreqTransport`, a call to `std::env::var_os` and the
    /// system keychain.
    pub fn new(
        transport: Arc<dyn Transport>,
        env: impl Fn(&str) -> Option<OsString> + Send + Sync + 'static,
        keychain: Keychain,
    ) -> Self {
        Self {
            token: None,
            stored: Stored::None,
            draft: String::new(),
            notice: None,
            user: None,
            rate: None,
            task: None,
            transport,
            env: Arc::new(env),
            keychain: Arc::new(keychain),
            flag_file: None,
        }
    }

    pub fn stored(&self) -> Stored {
        self.stored
    }

    pub fn has_token(&self) -> bool {
        self.token.is_some()
    }

    pub fn busy(&self) -> bool {
        self.task.is_some()
    }

    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }

    pub fn user(&self) -> Option<&str> {
        self.user.as_deref()
    }

    pub fn rate(&self) -> Option<RateLimit> {
        self.rate
    }

    fn run(&mut self, ctx: &Context, work: impl FnOnce() -> Outcome + Send + 'static) {
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = sender.send(work());
            ctx.request_repaint();
        });
        self.task = Some(receiver);
    }

    /// Reads the token saved by an earlier session.
    pub fn load(&mut self, ctx: &Context) {
        self.stored = Stored::Unread;
        self.notice = None;
        let keychain = Arc::clone(&self.keychain);
        self.run(ctx, move || Outcome::Loaded(keychain.load()));
    }

    /// Saves the pasted token. Something that cannot be a token is refused
    /// before anything leaves the field. When `persist` is false the settings
    /// file could not be read, so the keychain flag would not be written and
    /// the next launch would never look there.
    pub fn save_draft(&mut self, ctx: &Context, persist: bool) {
        let Some(token) = Token::parse(&self.draft) else {
            self.notice = Some(Notice::Error(
                "That does not look like a GitHub token. Paste the whole value, without spaces."
                    .to_owned(),
            ));
            return;
        };
        self.forget_draft(ctx);
        let keychain = Arc::clone(&self.keychain);
        self.run(ctx, move || {
            let result = persist.then(|| keychain.save(&token));
            Outcome::Saved(token, result)
        });
    }

    /// A token kept for this session only is dropped without asking the
    /// keychain: none was written there, and what an earlier session saved
    /// may be unknown, when the settings could not be read.
    pub fn remove(&mut self, ctx: &Context) {
        self.forget_draft(ctx);
        let session_only = self.stored == (Stored::Session { older: false });
        let keychain = Arc::clone(&self.keychain);
        self.run(ctx, move || {
            Outcome::Removed((!session_only).then(|| keychain.delete()))
        });
    }

    /// Wipes the typed text in place, then drops the field's undo history,
    /// where egui keeps earlier versions of the text. Buffers the field left
    /// behind as it grew are not reached.
    fn forget_draft(&mut self, ctx: &Context) {
        // Overwrite the bytes, then drop the length. Replacing the `String`
        // frees the allocation with the token still in it.
        self.draft.zeroize();
        if let Some(mut state) = TextEdit::load_state(ctx, token_field_id()) {
            state.clear_undoer();
            state.store(ctx, token_field_id());
        }
    }

    /// `file` is the settings file, which says that the keychain holds a
    /// token for as long as one is there. `None` when it may not say so.
    pub fn follow(&mut self, file: Option<&Path>) {
        let shared = !matches!(self.stored, Stored::None | Stored::Session { older: false });
        let file = file.filter(|_| shared);
        if self.flag_file.as_deref() != file {
            self.flag_file = file.map(Path::to_path_buf);
        }
    }

    /// Stops using a token that another window removed. A running task is
    /// left to end: the caller asks again then.
    pub fn drop_if_removed_elsewhere(&mut self) -> Vec<Change> {
        if self.busy() || !self.flag_file.as_deref().is_some_and(cleared_in) {
            return Vec::new();
        }
        self.removed_elsewhere()
    }

    fn removed_elsewhere(&mut self) -> Vec<Change> {
        self.flag_file = None;
        match self.stored {
            Stored::None | Stored::Session { older: false } => Vec::new(),
            Stored::Session { older: true } => {
                self.stored = Stored::Session { older: false };
                Vec::new()
            }
            Stored::Unread | Stored::Keychain => {
                self.token = None;
                self.user = None;
                self.rate = None;
                self.stored = Stored::None;
                self.notice = Some(Notice::Info(
                    "The token was removed in another window.".to_owned(),
                ));
                vec![Change::Token(None)]
            }
        }
    }

    /// Without the token in hand, asks the keychain for it again: its prompt
    /// may have been dismissed.
    pub fn verify(&mut self, ctx: &Context) {
        let flag_file = self
            .flag_file
            .clone()
            .filter(|_| matches!(self.stored, Stored::Unread | Stored::Keychain));
        let gone = move || flag_file.as_deref().is_some_and(cleared_in);
        let Some(token) = self.token.clone() else {
            if self.stored == Stored::Unread {
                if gone() {
                    self.run(ctx, || Outcome::RemovedElsewhere);
                } else {
                    self.load(ctx);
                }
            }
            return;
        };
        self.notice = Some(Notice::Info("Checking the token with GitHub…".to_owned()));
        let transport = Arc::clone(&self.transport);
        self.run(ctx, move || {
            if gone() {
                return Outcome::RemovedElsewhere;
            }
            let now = super::now_unix();
            Outcome::Verified(github::authenticated_user(&*transport, &token, now))
        });
    }

    pub fn import_gh(&mut self, ctx: &Context) {
        self.notice = Some(Notice::Info("Asking GitHub CLI…".to_owned()));
        let env = Arc::clone(&self.env);
        self.run(ctx, move || Outcome::Imported(github::gh_cli_token(&*env)));
    }

    /// Whether `GH_TOKEN` or `GITHUB_TOKEN` holds a token, for the button.
    pub fn has_env_token(&self) -> bool {
        github::token_from_env(&*self.env).is_some()
    }

    /// Fills the field from `GH_TOKEN` or `GITHUB_TOKEN`. Saving stays the
    /// user's choice.
    pub fn use_env(&mut self) {
        if let Some((name, token)) = github::token_from_env(&*self.env) {
            self.fill_draft(&token);
            self.notice = Some(Notice::Info(format!(
                "Filled from {name}. Press Save to keep it."
            )));
        }
    }

    /// Puts `token` in the field. The old text is wiped first and room is made
    /// before the copy, so no buffer that held part of the token is freed
    /// unwiped.
    fn fill_draft(&mut self, token: &Token) {
        self.draft.zeroize();
        self.draft.reserve(token.expose().len());
        self.draft.push_str(token.expose());
    }

    pub fn poll(&mut self, ctx: &Context) -> Vec<Change> {
        let Some(receiver) = &self.task else {
            return Vec::new();
        };
        let outcome = match receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Empty) => return Vec::new(),
            Err(TryRecvError::Disconnected) => {
                self.task = None;
                self.notice = Some(Notice::Error(
                    "The request stopped unexpectedly.".to_owned(),
                ));
                return Vec::new();
            }
        };
        self.task = None;
        let mut changes = Vec::new();
        match outcome {
            Outcome::Loaded(Ok(Some(token))) => {
                self.token = Some(token.clone());
                self.stored = Stored::Keychain;
                changes.push(Change::Token(Some(token)));
            }
            Outcome::Loaded(Ok(None)) => {
                self.stored = Stored::None;
                self.notice = Some(Notice::Info(
                    "The saved token is no longer in the keychain.".to_owned(),
                ));
                changes.push(Change::InKeychain(false));
            }
            Outcome::Loaded(Err(error)) => {
                self.notice = Some(Notice::Error(format!(
                    "Could not read the saved token. {error}"
                )));
            }
            Outcome::Saved(token, result) => {
                self.token = Some(token.clone());
                self.user = None;
                self.rate = None;
                changes.push(Change::Token(Some(token)));
                match result {
                    Some(Ok(())) => {
                        self.stored = Stored::Keychain;
                        changes.push(Change::InKeychain(true));
                        // The file learns of this token only after this.
                        self.flag_file = None;
                        self.verify(ctx);
                    }
                    // The flag is left alone: a token saved earlier may
                    // still be in the keychain for the next launch. This one
                    // is not, even after a timeout: the keychain worker puts
                    // the previous value back if the write lands late.
                    Some(Err(error)) => {
                        self.stored = self.for_this_session();
                        self.notice = Some(Notice::Error(format!(
                            "{error} The token is used until Cthulhu Git closes, and is not saved."
                        )));
                    }
                    None => {
                        self.stored = self.for_this_session();
                        self.notice = Some(Notice::Error(
                            "The settings could not be read at startup, so the token is used \
                             until Cthulhu Git closes, and is not saved."
                                .to_owned(),
                        ));
                    }
                }
            }
            Outcome::Removed(result) => {
                self.token = None;
                self.user = None;
                self.rate = None;
                changes.push(Change::Token(None));
                match result {
                    Some(Ok(())) => {
                        self.stored = Stored::None;
                        changes.push(Change::InKeychain(false));
                        self.notice = Some(Notice::Info("The token was removed.".to_owned()));
                    }
                    // Only this session had it. The flag is left alone: it
                    // may point to a token an earlier session saved.
                    None => {
                        self.stored = Stored::None;
                        self.notice = Some(Notice::Info("The token was removed.".to_owned()));
                    }
                    // The secret may still be in the keychain, or a delete
                    // that timed out may remove it later. Keeping the flag
                    // lets the next launch find out.
                    Some(Err(error)) => {
                        self.stored = Stored::Keychain;
                        self.notice = Some(Notice::Error(format!(
                            "The token is no longer used, but the keychain could not delete it. {error}"
                        )));
                    }
                }
            }
            Outcome::Verified(Ok((user, rate))) => {
                self.notice = None;
                self.user = Some(user.login);
                self.rate = Some(rate);
            }
            Outcome::Verified(Err(error)) => {
                self.user = None;
                self.notice = Some(Notice::Error(match error {
                    ApiError::Unauthorized => {
                        "GitHub rejected this token. It may be expired or revoked.".to_owned()
                    }
                    other => format!("Could not check the token: {other}."),
                }));
            }
            Outcome::RemovedElsewhere => changes.extend(self.removed_elsewhere()),
            Outcome::Imported(Ok(token)) => {
                self.fill_draft(&token);
                self.notice = Some(Notice::Info(
                    "Filled from GitHub CLI. Press Save to keep it.".to_owned(),
                ));
            }
            Outcome::Imported(Err(error)) => {
                self.notice = Some(Notice::Error(error.to_string()));
            }
        }
        changes
    }

    fn for_this_session(&self) -> Stored {
        Stored::Session {
            older: !matches!(self.stored, Stored::None | Stored::Session { older: false }),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::ui::test_support::Offline;
    use cthulhu_git::github::{HttpError, HttpResponse, SecretStore};
    use eframe::egui::Context;
    use zeroize::Zeroizing;

    /// Polls until the worker has answered, for up to 5 s, and returns every
    /// change it reported meanwhile.
    fn settle(auth: &mut GitHubAuth, ctx: &Context) -> Vec<Change> {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut changes = Vec::new();
        while auth.busy() && Instant::now() < deadline {
            changes.extend(auth.poll(ctx));
            thread::sleep(Duration::from_millis(10));
        }
        changes
    }

    const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz";

    /// The keychain of the interface tests: a value in memory, never the
    /// user's keychain.
    pub(crate) fn memory_keychain() -> Keychain {
        #[derive(Default)]
        struct Memory(Option<String>);
        impl SecretStore for Memory {
            fn get(&mut self) -> Result<Option<Zeroizing<String>>, TokenError> {
                Ok(self.0.clone().map(Zeroizing::new))
            }
            fn set(&mut self, secret: &str) -> Result<(), TokenError> {
                self.0 = Some(secret.to_owned());
                Ok(())
            }
            fn delete(&mut self) -> Result<(), TokenError> {
                self.0 = None;
                Ok(())
            }
        }
        Keychain::new(Memory::default())
    }

    /// A keychain with fixed answers to a read and to a delete.
    pub(crate) fn keychain_that_answers(
        read: Result<Option<&'static str>, TokenError>,
        delete: Result<(), TokenError>,
    ) -> Keychain {
        struct Fixed(
            Result<Option<&'static str>, TokenError>,
            Result<(), TokenError>,
        );
        impl SecretStore for Fixed {
            fn get(&mut self) -> Result<Option<Zeroizing<String>>, TokenError> {
                let token = self.0.clone()?;
                Ok(token.map(|token| Zeroizing::new(token.to_owned())))
            }
            fn set(&mut self, _: &str) -> Result<(), TokenError> {
                Ok(())
            }
            fn delete(&mut self) -> Result<(), TokenError> {
                self.1.clone()
            }
        }
        Keychain::new(Fixed(read, delete))
    }

    pub(crate) fn offline() -> GitHubAuth {
        GitHubAuth::new(Arc::new(Offline), |_| None, memory_keychain())
    }

    /// Answers every request as `GET /user` for Ada, and records each URL
    /// with the `Authorization` header it carried.
    #[derive(Default)]
    struct UserEndpoint {
        requests: Mutex<Vec<(String, Option<String>)>>,
    }

    impl Transport for UserEndpoint {
        fn get_once(
            &self,
            url: &str,
            headers: &[(&str, String)],
        ) -> Result<HttpResponse, HttpError> {
            let authorization = headers
                .iter()
                .find(|(name, _)| *name == "Authorization")
                .map(|(_, value)| value.clone());
            self.requests
                .lock()
                .expect("requests")
                .push((url.to_owned(), authorization));
            Ok(HttpResponse {
                status: 200,
                headers: vec![
                    ("x-ratelimit-limit".to_owned(), "5000".to_owned()),
                    ("x-ratelimit-remaining".to_owned(), "4999".to_owned()),
                ],
                body: br#"{"login":"ada"}"#.to_vec(),
            })
        }
    }

    /// The token reaches only `api.github.com`, and Save checks it once. The
    /// page then names the account and the requests it has left.
    #[test]
    fn a_saved_token_is_verified_once_against_the_user_endpoint() {
        let ctx = Context::default();
        let api = Arc::new(UserEndpoint::default());
        let (sender, receiver) = mpsc::channel();
        sender
            .send(Outcome::Saved(
                Token::parse(TOKEN).expect("a valid test token"),
                Some(Ok(())),
            ))
            .expect("send");
        let mut auth = GitHubAuth {
            task: Some(receiver),
            ..GitHubAuth::new(
                Arc::clone(&api) as Arc<dyn Transport>,
                |_| None,
                memory_keychain(),
            )
        };
        let changes = auth.poll(&ctx);
        assert!(changes.contains(&Change::InKeychain(true)), "{changes:?}");
        settle(&mut auth, &ctx);
        assert_eq!(auth.user(), Some("ada"), "notice {:?}", auth.notice());
        assert_eq!(
            auth.rate().map(|rate| (rate.remaining, rate.limit)),
            Some((Some(4999), Some(5000)))
        );
        assert_eq!(
            *api.requests.lock().expect("requests"),
            [(
                "https://api.github.com/user".to_owned(),
                Some(format!("Bearer {TOKEN}"))
            )]
        );
    }

    /// The button reads GitHub CLI's names, `GH_TOKEN` first, and offers
    /// only a value that is a token. Saving stays the user's choice.
    #[test]
    fn the_token_from_the_environment_fills_the_field() {
        type Env = fn(&str) -> Option<OsString>;
        let rows: [(&str, Env, Option<&str>); 5] = [
            ("nothing set", |_| None, None),
            (
                "GH_TOKEN",
                |name| (name == "GH_TOKEN").then(|| TOKEN.into()),
                Some("GH_TOKEN"),
            ),
            (
                "GITHUB_TOKEN",
                |name| (name == "GITHUB_TOKEN").then(|| TOKEN.into()),
                Some("GITHUB_TOKEN"),
            ),
            (
                "both: GH_TOKEN wins",
                |name| {
                    Some(
                        if name == "GH_TOKEN" {
                            TOKEN
                        } else {
                            "ghp_zyxwvutsrqponmlkjihgfedcba"
                        }
                        .into(),
                    )
                },
                Some("GH_TOKEN"),
            ),
            (
                "a value that is not a token",
                |_| Some("hunter2".into()),
                None,
            ),
        ];
        for (case, env, from) in rows {
            let mut auth = GitHubAuth::new(Arc::new(Offline), env, memory_keychain());
            assert_eq!(auth.has_env_token(), from.is_some(), "{case:?}");
            auth.use_env();
            assert_eq!(auth.draft, from.map_or("", |_| TOKEN), "{case:?}");
            let notice = from
                .map(|name| Notice::Info(format!("Filled from {name}. Press Save to keep it.")));
            assert_eq!(auth.notice(), notice.as_ref(), "{case:?}");
            assert!(
                auth.user().is_none(),
                "{case:?}: nothing is saved or checked"
            );
        }
    }

    /// Only a delete that worked clears `github_token_in_keyring`: after a
    /// failed one the next launch checks the keychain again.
    #[test]
    fn a_delete_clears_the_keychain_flag_only_when_it_worked() {
        let ctx = Context::default();
        let locked = TokenError::Locked("locked".to_owned());
        let unavailable = TokenError::Unavailable("no store".to_owned());
        let removed = Notice::Info("The token was removed.".to_owned());
        let kept = |error: &TokenError| {
            Notice::Error(format!(
                "The token is no longer used, but the keychain could not delete it. {error}"
            ))
        };
        // (case, where the token was, keychain answer, where it is left, notice)
        let rows = [
            (
                "deleted",
                Stored::Keychain,
                Some(Ok(())),
                Stored::None,
                removed.clone(),
            ),
            (
                "locked",
                Stored::Keychain,
                Some(Err(locked.clone())),
                Stored::Keychain,
                kept(&locked),
            ),
            (
                "saved before, and the keychain is gone",
                Stored::Keychain,
                Some(Err(unavailable.clone())),
                Stored::Keychain,
                kept(&unavailable),
            ),
            (
                "kept for this session only: the keychain is not asked",
                Stored::Session { older: false },
                None,
                Stored::None,
                removed,
            ),
            (
                "not saved, over one that was",
                Stored::Session { older: true },
                Some(Err(unavailable.clone())),
                Stored::Keychain,
                kept(&unavailable),
            ),
        ];
        for (case, before, result, stored, notice) in rows {
            let deleted = matches!(result, Some(Ok(())));
            let (sender, receiver) = mpsc::channel();
            sender.send(Outcome::Removed(result)).expect("send");
            let mut auth = GitHubAuth {
                token: Some(Token::parse(TOKEN).expect("a valid test token")),
                stored: before,
                task: Some(receiver),
                ..offline()
            };
            let changes = auth.poll(&ctx);
            assert!(!auth.has_token(), "{case:?}");
            assert!(
                changes.contains(&Change::Token(None)),
                "{case:?}: {changes:?}"
            );
            assert_eq!(
                changes.contains(&Change::InKeychain(false)),
                deleted,
                "{case:?}: {changes:?}"
            );
            assert_eq!(auth.stored(), stored, "{case:?}");
            assert_eq!(auth.notice(), Some(&notice), "{case:?}");
        }
    }

    /// A token kept for this session only was never written to the keychain,
    /// and with settings that could not be read, nobody knows what an
    /// earlier session saved there: removing it leaves the keychain alone.
    #[test]
    fn removing_a_token_kept_for_this_session_leaves_the_saved_one() {
        const SAVED: &str = "ghp_savedbyanearliersessionXXXXXXXXXXXXX";
        let ctx = Context::default();
        let keychain = Arc::new(memory_keychain());
        keychain
            .save(&Token::parse(SAVED).expect("a valid test token"))
            .expect("an earlier session saved it");
        let mut auth = GitHubAuth {
            token: Some(Token::parse(TOKEN).expect("a valid test token")),
            stored: Stored::Session { older: false },
            keychain: Arc::clone(&keychain),
            ..offline()
        };
        auth.remove(&ctx);
        let changes = settle(&mut auth, &ctx);
        assert!(!auth.has_token());
        assert_eq!(auth.stored(), Stored::None);
        assert!(!changes.contains(&Change::InKeychain(false)), "{changes:?}");
        let kept = keychain.load().expect("load").expect("the saved token");
        assert_eq!(kept.expose(), SAVED);
    }

    /// A keychain that does not answer is not an empty one, and neither is
    /// one holding something that is not a token, such as a value another
    /// program wrote. (what it answers, where the token is after the read)
    #[test]
    fn a_saved_token_the_keychain_does_not_give_is_unread() {
        let ctx = Context::default();
        for case @ (answer, stored) in &[
            (Ok(Some(TOKEN)), Stored::Keychain),
            (Ok(None), Stored::None),
            (Err(TokenError::Locked("locked".to_owned())), Stored::Unread),
            (Ok(Some("not a token")), Stored::Unread),
        ] {
            let keychain = keychain_that_answers(answer.clone(), Ok(()));
            let mut auth = GitHubAuth::new(Arc::new(Offline), |_| None, keychain);
            auth.load(&ctx);
            assert_eq!(auth.stored(), Stored::Unread, "{case:?}: while it reads");
            settle(&mut auth, &ctx);
            assert_eq!(auth.stored(), *stored, "{case:?}: {:?}", auth.notice());
        }
    }

    /// Verify is how a dismissed keychain prompt is asked for again without
    /// restarting: the other buttons replace the token or remove it.
    #[test]
    fn verify_asks_again_for_a_token_the_keychain_did_not_give() {
        struct UnlockedLater {
            asked: bool,
        }
        impl SecretStore for UnlockedLater {
            fn get(&mut self) -> Result<Option<Zeroizing<String>>, TokenError> {
                if std::mem::replace(&mut self.asked, true) {
                    Ok(Some(Zeroizing::new(TOKEN.to_owned())))
                } else {
                    Err(TokenError::Locked("dismissed".to_owned()))
                }
            }
            fn set(&mut self, _: &str) -> Result<(), TokenError> {
                Ok(())
            }
            fn delete(&mut self) -> Result<(), TokenError> {
                Ok(())
            }
        }
        let ctx = Context::default();
        let keychain = Keychain::new(UnlockedLater { asked: false });
        let mut auth = GitHubAuth::new(Arc::new(Offline), |_| None, keychain);
        auth.load(&ctx);
        settle(&mut auth, &ctx);
        assert_eq!(auth.stored(), Stored::Unread);
        assert!(auth.notice().is_some(), "the first read failed in silence");
        auth.verify(&ctx);
        settle(&mut auth, &ctx);
        assert_eq!(auth.stored(), Stored::Keychain);
        assert!(auth.has_token());
        assert_eq!(auth.notice(), None, "the failure is over");
    }

    /// A token check that fails says why, and names no account.
    #[test]
    fn a_failed_check_says_why() {
        let ctx = Context::default();
        let cases = [
            (
                ApiError::Unauthorized,
                "GitHub rejected this token. It may be expired or revoked.",
            ),
            (
                ApiError::RateLimited { until: None },
                "Could not check the token: GitHub's rate limit was reached.",
            ),
            (
                ApiError::Status(502),
                "Could not check the token: GitHub answered 502.",
            ),
            (
                ApiError::Forbidden,
                "Could not check the token: GitHub refused the request.",
            ),
            (
                ApiError::Malformed,
                "Could not check the token: GitHub sent an unexpected answer.",
            ),
            // A 404, 409 or 422 from the token check names no repository and
            // no commit.
            (
                ApiError::NotFound,
                "Could not check the token: GitHub did not find what was asked for.",
            ),
            (
                ApiError::UnknownCommit,
                "Could not check the token: GitHub could not process the request.",
            ),
            (
                ApiError::Http(github::HttpError::TimedOut),
                "Could not check the token: the request timed out.",
            ),
            (
                ApiError::Http(github::HttpError::TooManyRedirects),
                "Could not check the token: too many redirects.",
            ),
            (
                ApiError::Http(github::HttpError::Connect),
                "Could not check the token: could not connect.",
            ),
            (
                ApiError::Http(github::HttpError::Tls("bad certificate".to_owned())),
                "Could not check the token: the TLS handshake failed: bad certificate.",
            ),
            (
                ApiError::Http(github::HttpError::TooLarge),
                "Could not check the token: the response is larger than the limit.",
            ),
            (
                ApiError::Http(github::HttpError::Transport(
                    "redirect without a location".to_owned(),
                )),
                "Could not check the token: redirect without a location.",
            ),
        ];
        for case @ (error, shown) in &cases {
            let (sender, receiver) = mpsc::channel();
            sender
                .send(Outcome::Verified(Err(error.clone())))
                .expect("send");
            let mut auth = GitHubAuth {
                task: Some(receiver),
                ..offline()
            };
            auth.poll(&ctx);
            assert_eq!(
                auth.notice(),
                Some(&Notice::Error((*shown).to_owned())),
                "{case:?}"
            );
            assert_eq!(auth.user(), None, "{case:?}");
        }
    }

    /// A failed save, a timed-out one too, says the token is not saved and
    /// leaves the keychain flag alone: the keychain worker puts the previous
    /// value back if the write lands late. One saved before is not forgotten.
    #[test]
    fn a_failed_save_says_the_token_is_not_saved_and_keeps_the_flag() {
        let ctx = Context::default();
        let unavailable = || TokenError::Unavailable("no keychain".to_owned());
        let older = |older| Stored::Session { older };
        // (why the save failed, where the token was, whether one saved before
        // may still be in the keychain)
        for (error, before, kept) in [
            (
                TokenError::Locked("the keychain did not answer in time".to_owned()),
                Stored::Keychain,
                true,
            ),
            (
                TokenError::Locked("the collection is locked".to_owned()),
                older(true),
                true,
            ),
            (
                TokenError::Failed("refused".to_owned()),
                Stored::None,
                false,
            ),
            (unavailable(), Stored::Unread, true),
            (unavailable(), older(false), false),
        ] {
            let (sender, receiver) = mpsc::channel();
            sender
                .send(Outcome::Saved(
                    Token::parse(TOKEN).expect("a valid test token"),
                    Some(Err(error.clone())),
                ))
                .expect("send");
            let mut auth = GitHubAuth {
                task: Some(receiver),
                stored: before,
                ..offline()
            };
            let changes = auth.poll(&ctx);
            let Some(Notice::Error(notice)) = auth.notice() else {
                panic!(
                    "{error:?}: expected an error notice, got {:?}",
                    auth.notice()
                );
            };
            assert!(notice.contains("not saved"), "{error:?}: {notice}");
            assert_eq!(auth.stored(), older(kept), "{error:?} after {before:?}");
            assert!(
                changes
                    .iter()
                    .any(|change| matches!(change, Change::Token(Some(_)))),
                "{error:?}: {changes:?}"
            );
            assert!(
                !changes
                    .iter()
                    .any(|change| matches!(change, Change::InKeychain(false))),
                "{error:?}: a failed save must not clear github_token_in_keyring, got {changes:?}"
            );
        }
    }

    #[test]
    fn an_unreadable_settings_file_does_not_claim_the_keychain() {
        let ctx = Context::default();
        let mut auth = GitHubAuth {
            draft: TOKEN.to_owned(),
            ..offline()
        };
        auth.save_draft(&ctx, false);
        let changes = settle(&mut auth, &ctx);
        assert_eq!(auth.stored(), Stored::Session { older: false });
        let Some(Notice::Error(text)) = auth.notice() else {
            panic!("expected an error notice, got {:?}", auth.notice());
        };
        assert!(
            text.contains("not saved"),
            "the page would say the token is in the system keychain: {text}"
        );
        assert!(
            changes
                .iter()
                .any(|change| matches!(change, Change::Token(Some(_))))
        );
        assert!(
            !changes
                .iter()
                .any(|change| matches!(change, Change::InKeychain(_))),
            "the keychain flag cannot be written, got {changes:?}"
        );
    }
}
