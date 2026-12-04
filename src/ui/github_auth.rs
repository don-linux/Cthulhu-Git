//! The optional GitHub token behind the GitHub Auth settings page.
//!
//! Keychain reads and writes, `gh auth token` and the `GET /user` check all
//! run on a worker thread: each can block, and a keychain may show a prompt.

use std::ffi::OsString;
use std::sync::Arc;

use cthulhu_git::github::{
    self, ApiError, GhError, GitHubUser, Keychain, RateLimit, Token, TokenStoreError, Transport,
};
use eframe::egui::{Context, Id, TextEdit};
use zeroize::Zeroize;

use super::clock;
use super::task::{Task, take_finished};

/// The token field, so its undo history can be cleared.
pub fn token_field_id() -> Id {
    Id::unique("settings-github-token")
}

/// Where the token in use lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored {
    None,
    Keychain,
    /// No keychain could take it: it is forgotten when the app closes.
    Session,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Info(String),
    Error(String),
}

enum Outcome {
    Loaded(Result<Option<Token>, TokenStoreError>),
    Saved(Token, Result<(), TokenStoreError>),
    /// Saved for this session only: the settings cannot be written, so the
    /// next launch would never look in the keychain.
    Kept(Token),
    Removed(Result<(), TokenStoreError>),
    Verified(Result<(GitHubUser, RateLimit), ApiError>),
    Imported(Result<Token, GhError>),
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
    /// Carries the `GET /user` check.
    transport: Arc<dyn Transport>,
    /// Called on the worker, so the system keychain is opened only when a
    /// token is loaded, saved or removed.
    keychain: fn() -> &'static Keychain,
    /// Reads the environment: `GH_TOKEN`, `GITHUB_TOKEN`, and where `gh` is.
    env: fn(&str) -> Option<OsString>,
    /// The settings can be written. When they cannot, the flag that sends the
    /// next launch to the keychain is lost, so a token is not put there.
    persist: bool,
    token: Option<Token>,
    stored: Stored,
    /// The text field. Never logged, and masked in the accessibility tree.
    pub draft: String,
    notice: Option<Notice>,
    /// Who GitHub says the token belongs to, and its limits then.
    account: Option<(String, RateLimit)>,
    task: Option<Task<Outcome>>,
}

impl GitHubAuth {
    pub fn new(
        transport: Arc<dyn Transport>,
        keychain: fn() -> &'static Keychain,
        env: fn(&str) -> Option<OsString>,
        persist: bool,
    ) -> Self {
        Self {
            transport,
            keychain,
            env,
            persist,
            token: None,
            stored: Stored::None,
            draft: String::new(),
            notice: None,
            account: None,
            task: None,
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

    pub fn account(&self) -> Option<(&str, RateLimit)> {
        self.account
            .as_ref()
            .map(|(login, rate)| (login.as_str(), *rate))
    }

    /// `GH_TOKEN` or `GITHUB_TOKEN` holds a token.
    pub fn env_has_token(&self) -> bool {
        github::token_from_env(self.env).is_some()
    }

    fn run(&mut self, ctx: &Context, work: impl FnOnce() -> Outcome + Send + 'static) {
        self.task = Some(Task::spawn(ctx, work));
    }

    /// Reads the token saved by an earlier session.
    pub fn load(&mut self, ctx: &Context) {
        let keychain = self.keychain;
        self.run(ctx, move || Outcome::Loaded(keychain().load()));
    }

    /// Saves the pasted token. Something that cannot be a token is refused
    /// before anything leaves the field.
    pub fn save_draft(&mut self, ctx: &Context) {
        let Some(token) = Token::parse(&self.draft) else {
            self.notice = Some(Notice::Error(
                "That does not look like a GitHub token. Paste the whole value, without spaces."
                    .to_owned(),
            ));
            return;
        };
        self.forget_draft(ctx);
        if !self.persist {
            self.run(ctx, move || Outcome::Kept(token));
            return;
        }
        let keychain = self.keychain;
        self.run(ctx, move || {
            let result = keychain().save(&token);
            Outcome::Saved(token, result)
        });
    }

    pub fn remove(&mut self, ctx: &Context) {
        self.forget_draft(ctx);
        let keychain = self.keychain;
        self.run(ctx, move || Outcome::Removed(keychain().delete()));
    }

    /// Overwrites the typed text before its allocation is freed, and drops the
    /// field's undo history, where egui keeps earlier versions of the text.
    ///
    /// Copies this cannot reach stay in freed memory: the buffers the field
    /// outgrew while the token was typed or pasted, and egui's text layouts.
    fn forget_draft(&mut self, ctx: &Context) {
        self.draft.zeroize();
        self.draft = String::new();
        if let Some(mut state) = TextEdit::load_state(ctx, token_field_id()) {
            state.clear_undoer();
            state.store(ctx, token_field_id());
        }
    }

    pub fn verify(&mut self, ctx: &Context) {
        let Some(token) = self.token.clone() else {
            return;
        };
        self.notice = Some(Notice::Info("Checking the token with GitHub…".to_owned()));
        let transport = Arc::clone(&self.transport);
        self.run(ctx, move || {
            Outcome::Verified(github::authenticated_user(
                transport.as_ref(),
                &token,
                clock::now_unix(),
            ))
        });
    }

    pub fn import_gh(&mut self, ctx: &Context) {
        self.notice = Some(Notice::Info("Asking GitHub CLI…".to_owned()));
        let env = self.env;
        self.run(ctx, move || Outcome::Imported(github::gh_cli_token(env)));
    }

    /// Fills the field from `GH_TOKEN` or `GITHUB_TOKEN`. Saving stays the
    /// user's choice.
    pub fn use_env(&mut self) {
        if let Some((name, token)) = github::token_from_env(self.env) {
            token.expose().clone_into(&mut self.draft);
            self.notice = Some(Notice::Info(format!(
                "Filled from {name}. Press Save to keep it."
            )));
        }
    }

    pub fn poll(&mut self, ctx: &Context) -> Vec<Change> {
        let Some((_, done)) = take_finished(&mut self.task, |task| task) else {
            return Vec::new();
        };
        let Ok(outcome) = done else {
            self.notice = Some(Notice::Error(
                "The request stopped unexpectedly.".to_owned(),
            ));
            return Vec::new();
        };
        let mut changes = Vec::new();
        match outcome {
            Outcome::Loaded(Ok(Some(token))) => {
                self.token = Some(token.clone());
                self.stored = Stored::Keychain;
                changes.push(Change::Token(Some(token)));
            }
            Outcome::Loaded(Ok(None)) => {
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
                self.account = None;
                changes.push(Change::Token(Some(token)));
                match result {
                    Ok(()) => {
                        self.stored = Stored::Keychain;
                        changes.push(Change::InKeychain(true));
                        self.verify(ctx);
                    }
                    // The flag is left alone: a token saved earlier may
                    // still be in the keychain for the next launch. This one
                    // is not, even after a timeout: the keychain worker puts
                    // the previous value back if the write lands late.
                    Err(error) => {
                        self.stored = Stored::Session;
                        self.notice = Some(Notice::Error(format!(
                            "{error} The token is used until Cthulhu Git closes, and is not saved."
                        )));
                    }
                }
            }
            Outcome::Kept(token) => {
                self.token = Some(token.clone());
                self.account = None;
                self.stored = Stored::Session;
                changes.push(Change::Token(Some(token)));
                self.notice = Some(Notice::Error(
                    "The settings could not be read at startup, so the token is used until \
                     Cthulhu Git closes, and is not saved."
                        .to_owned(),
                ));
            }
            Outcome::Removed(result) => {
                self.token = None;
                self.account = None;
                changes.push(Change::Token(None));
                match result {
                    Ok(()) => {
                        self.stored = Stored::None;
                        changes.push(Change::InKeychain(false));
                        self.notice = Some(Notice::Info("The token was removed.".to_owned()));
                    }
                    // The secret is still in the keychain. Clearing the flag
                    // would make the next launch skip it.
                    Err(error) => {
                        self.stored = Stored::Keychain;
                        self.notice = Some(Notice::Error(format!(
                            "The token is no longer used, but the keychain could not delete it. {error}"
                        )));
                    }
                }
            }
            Outcome::Verified(Ok((user, rate))) => {
                self.notice = None;
                self.account = Some((user.login, rate));
            }
            Outcome::Verified(Err(error)) => {
                self.account = None;
                self.notice = Some(Notice::Error(match error {
                    ApiError::Unauthorized => {
                        "GitHub rejected this token. It may be expired or revoked.".to_owned()
                    }
                    other => format!("Could not check the token: {other}."),
                }));
            }
            Outcome::Imported(Ok(token)) => {
                token.expose().clone_into(&mut self.draft);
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
}

/// Test constructors of the private state, compiled out of the app.
#[cfg(test)]
impl GitHubAuth {
    /// Offline, with a token GitHub confirmed for `login`.
    pub fn verified(login: &str) -> Self {
        let token = Token::parse("ghp_abcdefghijklmnopqrstuvwxyz").expect("token");
        Self {
            token: Some(token),
            stored: Stored::Keychain,
            account: Some((login.to_owned(), RateLimit::default())),
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_support::{FakeTransport, no_keychain};
    use cthulhu_git::github::HttpResponse;
    use eframe::egui::Context;

    /// What a row starts: an answer as the worker hands it back, or a call
    /// that reaches the missing keychain.
    enum Start {
        Answer(Outcome),
        Load,
        Save,
        /// A save while the settings cannot be written.
        Keep,
        Remove,
    }

    /// A saved token is checked with GitHub. A keychain write that failed
    /// leaves `github_token_in_keyring` alone: a token may still be there for
    /// the next launch. A save that timed out is not kept either: the
    /// keychain worker puts the previous value back if the write lands late.
    #[test]
    fn each_answer_sets_the_flag_the_token_and_the_notice() {
        let token = || Token::parse("ghp_abcdefghijklmnopqrstuvwxyz").expect("token");
        let handed = || Change::Token(Some(token()));
        let saved = |result| Start::Answer(Outcome::Saved(token(), result));
        let locked = |why: &str| saved(Err(TokenStoreError::Locked(why.to_owned())));
        let github = Arc::new(FakeTransport::new(Ok(HttpResponse {
            status: 200,
            headers: vec![("x-ratelimit-remaining".to_owned(), "4999".to_owned())],
            body: br#"{"login":"cthulhu"}"#.to_vec(),
        })));
        let rate = RateLimit {
            remaining: Some(4999),
            ..RateLimit::default()
        };
        // (case, start, where the token lives after, changes, account, error notice)
        #[rustfmt::skip]
        let cases = [
            ("saved, then checked", saved(Ok(())), Stored::Keychain,
                vec![handed(), Change::InKeychain(true)], Some(("cthulhu", rate)), None),
            ("load", Start::Load, Stored::Keychain,
                vec![], None, Some("Could not read the saved token.")),
            ("remove", Start::Remove, Stored::Keychain,
                vec![Change::Token(None)], None, Some("could not delete")),
            ("save", Start::Save, Stored::Session,
                vec![handed()], None, Some("not saved")),
            // The keychain is not asked: the flag that finds it next launch is lost.
            ("save without settings", Start::Keep, Stored::Session,
                vec![handed()], None, Some("could not be read at startup")),
            ("save timed out", locked("the keychain did not answer in time"), Stored::Session,
                vec![handed()], None, Some("not saved")),
            ("save locked", locked("the collection is locked"), Stored::Session,
                vec![handed()], None, Some("not saved")),
            ("save refused", saved(Err(TokenStoreError::Failed("refused".into()))), Stored::Session,
                vec![handed()], None, Some("not saved")),
        ];
        let ctx = Context::default();
        for (case, start, stored, expected, account, notice) in cases {
            let mut auth = GitHubAuth {
                token: Some(token()),
                stored: Stored::Keychain,
                draft: token().expose().to_owned(),
                persist: !matches!(start, Start::Keep),
                ..GitHubAuth::new(
                    Arc::clone(&github) as Arc<dyn Transport>,
                    no_keychain,
                    |_| None,
                    true,
                )
            };
            let wipes = matches!(start, Start::Save | Start::Keep | Start::Remove);
            match start {
                Start::Answer(outcome) => auth.run(&ctx, move || outcome),
                Start::Load => auth.load(&ctx),
                Start::Save | Start::Keep => auth.save_draft(&ctx),
                Start::Remove => auth.remove(&ctx),
            }
            let mut changes = Vec::new();
            for _ in 0..500 {
                changes.extend(auth.poll(&ctx));
                if !auth.busy() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(!auth.busy(), "{case}: the worker did not answer");
            assert_eq!(changes, expected, "{case}");
            if let Some(Change::Token(handed)) = changes.first() {
                assert_eq!(auth.has_token(), handed.is_some(), "{case}: the token kept");
            }
            assert_eq!(auth.draft.is_empty(), wipes, "{case}: the typed token");
            assert_eq!(auth.stored(), stored, "{case}");
            assert_eq!(auth.account(), account, "{case}");
            match (auth.notice(), notice) {
                (None, None) => {}
                (Some(Notice::Error(text)), Some(part)) => {
                    assert!(text.contains(part), "{case}: {text}");
                }
                (shown, _) => panic!("{case}: expected an error with {notice:?}, got {shown:?}"),
            }
        }
        assert_eq!(
            *github.urls.lock().expect("urls"),
            ["https://api.github.com/user"],
            "only the saved token was checked, once"
        );
    }

    /// Settings offers the `GH_TOKEN` button only when the environment holds
    /// a token, and the button only fills the field: saving stays the user's
    /// choice.
    #[test]
    fn a_token_in_the_environment_only_fills_the_field() {
        const FROM_ENV: &str = "ghp_fromtheenvironment0123456789";
        let nothing = Ok(HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: Vec::new(),
        });
        for holds in [false, true] {
            let env: fn(&str) -> Option<OsString> = if holds {
                |name| (name == "GITHUB_TOKEN").then(|| FROM_ENV.into())
            } else {
                |_| None
            };
            let transport = Arc::new(FakeTransport::new(nothing.clone()));
            let mut auth = GitHubAuth::new(transport, no_keychain, env, true);
            assert_eq!(auth.env_has_token(), holds);
            auth.use_env();
            assert_eq!(auth.draft, if holds { FROM_ENV } else { "" });
            assert!(
                !auth.busy() && !auth.has_token(),
                "{holds}: saved or checked"
            );
            let filled = Notice::Info("Filled from GITHUB_TOKEN. Press Save to keep it.".into());
            assert_eq!(auth.notice(), holds.then_some(&filled));
        }
    }
}
