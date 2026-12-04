//! Which avatar URLs to try for a person, best first.
//!
//! Modeled on VS Code's GitHub extension: no-reply addresses need no API
//! call, then one listing of up to 100 commits maps addresses and commits to
//! accounts, then one commit per remaining author is asked about. Gravatar
//! comes last.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::avatar_url::{direct_avatar_url, gravatar_url, sized};
use super::client::{ApiError, CommitAccounts, MAX_PAGE, RateLimit, commit_accounts};
use super::http::Transport;
use super::remote::GitHubRepo;
use super::token::Token;

/// Minimum wait after a rate-limit answer without a reset time.
const DEFAULT_PAUSE_SECS: u64 = 600;
/// The longest pause a rate-limit answer can set. The reset comes from a
/// header: a date far ahead would stop the API for the whole session, and
/// the avatar workers add the wait to `Instant::now()`, which panics past
/// what an `Instant` can hold.
const MAX_PAUSE_SECS: u64 = 24 * 60 * 60;
/// A listing that failed for a passing reason (a timeout, a 500) is tried
/// again for the next person, this many times in all.
const WARM_ATTEMPTS: u8 = 3;

/// The repository a person was seen in, so the API can be asked about them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoContext {
    pub repo: GitHubRepo,
    /// Newest commit on screen. The warm-up lists from there.
    pub head: String,
}

#[derive(Debug, Clone, Copy)]
pub struct AvatarQuery<'a> {
    /// Normalized addresses, primary first ([`crate::git::Person::emails`]).
    pub emails: &'a [String],
    pub repo: Option<&'a RepoContext>,
    /// A commit this person authored, for the one-by-one lookup.
    pub authored: Option<&'a str>,
}

/// The URLs to try, and whether the API could still add one later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidates {
    pub urls: Vec<String>,
    /// The API was paused or failed for a passing reason. When none of
    /// `urls` has a picture, try again later instead of remembering a miss.
    pub provisional: bool,
    /// Unix seconds when the API may be asked again, if it is paused.
    pub retry_at: Option<u64>,
}

/// What the resolver learned that the settings page shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApiStatus {
    pub rate: Option<RateLimit>,
    /// GitHub answered 401 with the token. Requests continue without it.
    pub token_rejected: bool,
    /// Unix seconds until which the API is not asked.
    pub paused_until: Option<u64>,
}

#[derive(Default)]
struct RepoState {
    warmed: bool,
    warm_attempts: u8,
    unavailable: bool,
    /// Address to avatar; `None` when GitHub links no account to it.
    known: HashMap<String, Option<String>>,
    /// Commit to its author's avatar, from every listing.
    by_commit: HashMap<String, Option<String>>,
    asked: HashSet<String>,
}

enum Answer {
    Found(String),
    /// GitHub has nothing more to say about this person.
    Settled,
    /// Paused or failed for now; it may answer later.
    Later,
}

pub struct AvatarResolver {
    transport: Arc<dyn Transport>,
    token: Option<Token>,
    status: ApiStatus,
    repos: HashMap<GitHubRepo, RepoState>,
}

impl AvatarResolver {
    pub fn new(transport: Arc<dyn Transport>) -> Self {
        Self {
            transport,
            token: None,
            status: ApiStatus::default(),
            repos: HashMap::new(),
        }
    }

    pub fn transport(&self) -> Arc<dyn Transport> {
        Arc::clone(&self.transport)
    }

    /// Forgets what the API said, like VS Code does when the session changes:
    /// a private repository may now be readable.
    pub fn set_token(&mut self, token: Option<Token>) {
        self.token = token;
        self.status = ApiStatus::default();
        self.repos.clear();
    }

    pub fn status(&self) -> &ApiStatus {
        &self.status
    }

    /// URLs to try in order, and whether the answer may improve later. May
    /// block on the GitHub API; `now` is Unix seconds.
    pub fn resolve(&mut self, query: &AvatarQuery<'_>, now: u64) -> Candidates {
        let mut urls = Vec::new();
        let mut push = |url: String| {
            if !urls.contains(&url) {
                urls.push(url);
            }
        };
        let direct: Vec<String> = query
            .emails
            .iter()
            .filter_map(|email| direct_avatar_url(email))
            .collect();
        let had_direct = !direct.is_empty();
        direct.into_iter().for_each(&mut push);
        let mut provisional = false;
        if !had_direct && let Some(context) = query.repo {
            match self.ask_api(context, query.emails, query.authored, now) {
                Answer::Found(url) => push(url),
                Answer::Settled => {}
                Answer::Later => provisional = true,
            }
        }
        for email in query.emails {
            push(gravatar_url(email));
        }
        Candidates {
            urls,
            provisional,
            retry_at: self.paused_until(now),
        }
    }

    /// When the API may be asked again, while it is paused.
    fn paused_until(&self, now: u64) -> Option<u64> {
        self.status.paused_until.filter(|until| *until > now)
    }

    fn ask_api(
        &mut self,
        context: &RepoContext,
        emails: &[String],
        authored: Option<&str>,
        now: u64,
    ) -> Answer {
        let Some(primary) = emails.first() else {
            return Answer::Settled;
        };
        let repo = &context.repo;
        if let Some(answer) = self.lookup(repo, emails) {
            return answer;
        }
        if self.state(repo).unavailable {
            return Answer::Settled;
        }
        if self.paused_until(now).is_some() {
            return Answer::Later;
        }

        if !self.state(repo).warmed {
            let mut listed = self.ask(repo, Some(&context.head), MAX_PAGE, now);
            if matches!(listed, Err(ApiError::UnknownCommit)) {
                // The newest commit was never pushed: list the default branch.
                listed = self.ask(repo, None, MAX_PAGE, now);
            }
            let state = self.state(repo);
            state.warm_attempts = state.warm_attempts.saturating_add(1);
            match &listed {
                Ok(_) => state.warmed = true,
                Err(_) if state.unavailable || state.warm_attempts >= WARM_ATTEMPTS => {
                    state.warmed = true;
                }
                Err(_) => return Answer::Later,
            }
            if let Ok(accounts) = listed {
                self.learn(repo, &accounts);
            }
            if let Some(answer) = self.lookup(repo, emails) {
                return answer;
            }
        }

        let Some(authored) = authored.filter(|oid| !oid.is_empty()) else {
            return Answer::Settled;
        };
        if !self.state(repo).by_commit.contains_key(authored) {
            if self.state(repo).unavailable || self.state(repo).asked.contains(primary) {
                return Answer::Settled;
            }
            if self.paused_until(now).is_some() {
                return Answer::Later;
            }
            match self.ask(repo, Some(authored), 1, now) {
                Ok(accounts) => self.learn(repo, &accounts),
                Err(ApiError::UnknownCommit | ApiError::Forbidden) => {}
                Err(_) => return Answer::Later,
            }
            self.state(repo).asked.insert(primary.clone());
        }
        // `.mailmap` may have rewritten the address git shows, so the listed
        // commit's own author is this person whatever address GitHub saw.
        let Some(avatar) = self.state(repo).by_commit.get(authored).cloned() else {
            return Answer::Settled;
        };
        let answer = avatar
            .as_deref()
            .map_or(Answer::Settled, |url| Answer::Found(sized(url)));
        self.state(repo).known.insert(primary.clone(), avatar);
        answer
    }

    fn state(&mut self, repo: &GitHubRepo) -> &mut RepoState {
        self.repos.entry(repo.clone()).or_default()
    }

    /// What GitHub already said about these addresses: an avatar, or none
    /// for any of them. `None` when that is not known yet.
    fn lookup(&mut self, repo: &GitHubRepo, emails: &[String]) -> Option<Answer> {
        let state = self.state(repo);
        let mut all_unlinked = true;
        for email in emails {
            match state.known.get(email) {
                Some(Some(url)) => return Some(Answer::Found(sized(url))),
                Some(None) => {}
                None => all_unlinked = false,
            }
        }
        all_unlinked.then_some(Answer::Settled)
    }

    fn learn(&mut self, repo: &GitHubRepo, accounts: &CommitAccounts) {
        let state = self.state(repo);
        for (oid, account) in &accounts.authors {
            state
                .by_commit
                .insert(oid.clone(), account.avatar_url.clone());
        }
        let all = accounts
            .authors
            .iter()
            .map(|(_, account)| account)
            .chain(&accounts.committers);
        for account in all {
            let entry = state.known.entry(account.email.clone()).or_insert(None);
            if entry.is_none() {
                entry.clone_from(&account.avatar_url);
            }
        }
    }

    fn ask(
        &mut self,
        repo: &GitHubRepo,
        sha: Option<&str>,
        per_page: u32,
        now: u64,
    ) -> Result<CommitAccounts, ApiError> {
        let mut result = commit_accounts(
            self.transport.as_ref(),
            self.token.as_ref(),
            repo,
            sha,
            per_page,
            now,
        );
        if matches!(result, Err(ApiError::Unauthorized)) && self.token.is_some() {
            self.token = None;
            self.status.token_rejected = true;
            result = commit_accounts(self.transport.as_ref(), None, repo, sha, per_page, now);
        }
        let pause = |until: Option<u64>| {
            let until = until.unwrap_or(now.saturating_add(DEFAULT_PAUSE_SECS));
            Some(until.min(now.saturating_add(MAX_PAUSE_SECS)))
        };
        match &result {
            Ok((_, rate)) => {
                self.status.rate = Some(*rate);
                if rate.remaining == Some(0) {
                    self.status.paused_until = pause(rate.reset_at);
                }
            }
            Err(ApiError::RateLimited { until }) => {
                self.status.paused_until = pause(*until);
            }
            Err(ApiError::NotFound | ApiError::Forbidden | ApiError::Unauthorized) => {
                self.state(repo).unavailable = true;
            }
            Err(_) => {}
        }
        result.map(|(accounts, _)| accounts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{
        FakeTransport, NOW, ask, auth_value, commit_json, list_url, resolver,
    };

    fn listing(commits: &[String]) -> Vec<u8> {
        format!("[{}]", commits.join(",")).into_bytes()
    }

    /// An address that gives its avatar away goes straight to the avatar
    /// host, with Gravatar second, and the API is not asked about it.
    #[test]
    fn noreply_and_known_agents_skip_the_api() {
        const EMAIL: &str = "194445529+don-linux@users.noreply.github.com";
        let fake = Arc::new(FakeTransport::default());
        let urls = ask(&mut resolver(&fake), EMAIL, Some("aaa111"), NOW).urls;
        let direct = "https://avatars.githubusercontent.com/u/194445529?s=96";
        assert_eq!(urls, [direct.to_owned(), gravatar_url(EMAIL)]);
        assert_eq!(fake.urls(), [] as [String; 0]);
    }

    #[test]
    fn one_listing_answers_every_author_on_it() {
        let fake = Arc::new(FakeTransport::default());
        fake.reply(
            &list_url(100, Some("aaa111")),
            200,
            &[("x-ratelimit-remaining", "59"), ("x-ratelimit-limit", "60")],
            &listing(&[
                commit_json(
                    "aaa111",
                    "fernando@example.com",
                    Some("https://avatars.githubusercontent.com/u/194445529?v=4"),
                ),
                commit_json("bbb222", "ghost@example.com", None),
                // An address keeps the first avatar listed for it.
                commit_json(
                    "ccc333",
                    "fernando@example.com",
                    Some("https://avatars.githubusercontent.com/u/1?v=4"),
                ),
            ]),
        );
        let mut resolver = resolver(&fake);
        // Answered by address: no commit of their own to look up.
        let urls = ask(&mut resolver, "fernando@example.com", None, NOW).urls;
        assert_eq!(
            urls[0],
            "https://avatars.githubusercontent.com/u/194445529?v=4&s=96"
        );
        // GitHub already said this address has no account: no second request.
        let urls = ask(&mut resolver, "ghost@example.com", Some("bbb222"), NOW).urls;
        assert_eq!(urls.len(), 1);
        assert!(urls[0].starts_with("https://gravatar.com/"));
        assert_eq!(fake.urls().len(), 1);
        assert_eq!(
            resolver.status().rate.and_then(|rate| rate.remaining),
            Some(59)
        );
    }

    /// A case's name, each reply (URL, status and body), and every request made.
    type Mailmap<'a> = (&'a str, &'a [(&'a str, u16, &'a [u8])], &'a [&'a str]);

    /// A commit answers its author even when `.mailmap` changed the address
    /// the history shows: from the listing when the commit is on it, else
    /// from one request about it, here after an unpushed head made the
    /// listing fall back to the default branch. Before a commit of their own
    /// is known, the person costs nothing past the listing.
    #[test]
    fn a_commit_answers_its_mailmapped_author_from_the_listing_or_one_request() {
        const EMAIL: &str = "mailmapped@example.com";
        let (warm, default, one) = (
            list_url(100, Some("aaa111")),
            list_url(100, None),
            list_url(1, Some("ccc333")),
        );
        let ccc333 = listing(&[commit_json(
            "ccc333",
            "raw-address@example.com",
            Some("https://avatars.githubusercontent.com/u/7?v=4"),
        )]);
        let (warm, default, one, ccc333) = (
            warm.as_str(),
            default.as_str(),
            one.as_str(),
            ccc333.as_slice(),
        );
        let cases: [Mailmap<'_>; 3] = [
            ("listed", &[(warm, 200, ccc333)], &[warm]),
            (
                "unpushed",
                &[
                    (warm, 422, b"{}"),
                    (default, 200, b"[]"),
                    (one, 200, ccc333),
                ],
                &[warm, default, one],
            ),
            (
                "unpushed, answered 404 as GitHub does",
                &[
                    (warm, 404, b"{}"),
                    (default, 200, b"[]"),
                    (one, 200, ccc333),
                ],
                &[warm, default, one],
            ),
        ];
        for (case, replies, requests) in cases {
            let fake = Arc::new(FakeTransport::default());
            for (url, status, body) in replies {
                fake.reply(url, *status, &[], body);
            }
            let mut resolver = resolver(&fake);
            let urls = ask(&mut resolver, EMAIL, None, NOW).urls;
            assert_eq!(urls, [gravatar_url(EMAIL)], "{case}");
            // Asked once: the second answer comes from what was learned.
            for _ in 0..2 {
                let urls = ask(&mut resolver, EMAIL, Some("ccc333"), NOW).urls;
                let avatar = "https://avatars.githubusercontent.com/u/7?v=4&s=96";
                assert_eq!(urls[0], avatar, "{case}");
            }
            assert_eq!(fake.urls(), requests, "{case}");
        }
    }

    /// While paused only Gravatar is offered and nothing is requested; the
    /// answer says when to retry, and is provisional only for a person seen
    /// in a repository. At the reset the listing is tried again first, then
    /// the one commit.
    #[test]
    fn a_rate_limit_pauses_the_api_until_the_reset() {
        const EMAIL: &str = "person@example.com";
        let fake = Arc::new(FakeTransport::default());
        let warm = list_url(100, Some("aaa111"));
        let reset = 1_800_003_600u64;
        fake.reply(
            &warm,
            403,
            &[
                ("x-ratelimit-remaining", "0"),
                ("x-ratelimit-reset", &reset.to_string()),
            ],
            b"{}",
        );
        let one = list_url(1, Some("bbb222"));
        fake.reply(
            &one,
            200,
            &[("x-ratelimit-remaining", "20")],
            &listing(&[commit_json(
                "bbb222",
                EMAIL,
                Some("https://avatars.githubusercontent.com/u/8?v=4"),
            )]),
        );
        let mut resolver = resolver(&fake);
        let answer = ask(&mut resolver, EMAIL, Some("bbb222"), NOW);
        assert_eq!(answer.urls, [gravatar_url(EMAIL)]);
        assert_eq!((answer.provisional, answer.retry_at), (true, Some(reset)));
        assert_eq!(resolver.status().paused_until, Some(reset));
        let alone = AvatarQuery {
            emails: &[EMAIL.to_owned()],
            repo: None,
            authored: None,
        };
        assert!(!resolver.resolve(&alone, NOW).provisional);
        ask(&mut resolver, EMAIL, Some("bbb222"), reset - 1);
        assert_eq!(fake.urls(), std::slice::from_ref(&warm));

        fake.reply(&warm, 200, &[("x-ratelimit-remaining", "21")], b"[]");
        let urls = ask(&mut resolver, EMAIL, Some("bbb222"), reset).urls;
        assert_eq!(
            urls[0],
            "https://avatars.githubusercontent.com/u/8?v=4&s=96"
        );
        assert_eq!(fake.urls(), [warm.clone(), warm.clone(), one]);

        // A reset far ahead, from either header, pauses for a day at most.
        let never = u64::MAX.to_string();
        for (status, headers) in [
            (
                403,
                [
                    ("x-ratelimit-remaining", "0"),
                    ("x-ratelimit-reset", &never),
                ],
            ),
            (429, [("retry-after", &never), ("x-other", "")]),
            (
                200,
                [
                    ("x-ratelimit-remaining", "0"),
                    ("x-ratelimit-reset", "4000000000000"),
                ],
            ),
        ] {
            let fake = Arc::new(FakeTransport::default());
            fake.reply(&warm, status, &headers, b"[]");
            let mut paused = crate::test_support::resolver(&fake);
            ask(&mut paused, EMAIL, Some("bbb222"), NOW);
            let until = paused.status().paused_until;
            assert_eq!(until, Some(NOW + MAX_PAUSE_SECS), "{headers:?}");
        }
    }

    /// A new token, or none, forgets the learned accounts, the status and
    /// a pause, and the next listing carries the new token. A token GitHub
    /// rejects is dropped and the listing asked again without it.
    #[test]
    fn set_token_starts_over() {
        let fake = Arc::new(FakeTransport::default());
        let warm = list_url(100, Some("aaa111"));
        let avatar = |id: u32| format!("https://avatars.githubusercontent.com/u/{id}?v=4");
        let learned = |id: u32| {
            listing(&[commit_json(
                "aaa111",
                "person@example.com",
                Some(&avatar(id)),
            )])
        };
        fake.reply(
            &warm,
            200,
            &[("x-ratelimit-remaining", "40"), ("x-ratelimit-limit", "60")],
            &learned(1),
        );
        let mut resolver = resolver(&fake);
        let urls = ask(&mut resolver, "person@example.com", Some("aaa111"), NOW).urls;
        assert_eq!(urls[0], format!("{}&s=96", avatar(1)));
        assert_eq!(
            resolver.status().rate.and_then(|rate| rate.remaining),
            Some(40)
        );

        let fresh = Token::parse("ghp_brand_new_token_value_012345").expect("token");
        resolver.set_token(Some(fresh.clone()));
        assert_eq!(resolver.status(), &ApiStatus::default());
        fake.reply(
            &warm,
            403,
            &[
                ("x-ratelimit-remaining", "0"),
                ("x-ratelimit-reset", "1800003600"),
            ],
            b"{}",
        );
        ask(&mut resolver, "person@example.com", Some("aaa111"), NOW);
        assert_eq!(resolver.status().paused_until, Some(1_800_003_600));

        let revoked = Token::parse("ghp_revoked_token_0000000000").expect("token");
        resolver.set_token(Some(revoked.clone()));
        fake.reply(&warm, 401, &[], b"{}");
        ask(&mut resolver, "person@example.com", Some("aaa111"), NOW);
        assert!(resolver.status().token_rejected);

        resolver.set_token(None);
        assert_eq!(resolver.status(), &ApiStatus::default());
        fake.reply(&warm, 200, &[("x-ratelimit-remaining", "7")], &learned(2));
        let urls = ask(&mut resolver, "person@example.com", Some("aaa111"), NOW).urls;
        assert_eq!(urls[0], format!("{}&s=96", avatar(2)));

        let requests = fake.requests.lock().expect("requests");
        let auth: Vec<_> = requests
            .iter()
            .map(|(_, headers)| auth_value(headers))
            .collect();
        let [fresh, revoked] = [fresh, revoked].map(|token| format!("Bearer {}", token.expose()));
        assert_eq!(auth, [None, Some(&*fresh), Some(&*revoked), None, None]);
    }

    /// A listing that answered without the person (no commit of their own,
    /// an empty commit id) or for a private repository without a token is
    /// asked once for everyone; the private one twice, because GitHub answers
    /// a commit it lacks with the same 404 and only the default branch's
    /// listing tells them apart. One that failed for now (a 500) is asked
    /// again for the next person, and the answer is provisional. Neither
    /// leads to a per-commit call.
    #[test]
    fn a_listing_is_asked_once_unless_it_failed_for_now() {
        // (listing status, the commit each person authored, provisional,
        // requests for two people)
        for (status, authored, provisional, requests) in [
            (200, None, false, 1),
            (200, Some(""), false, 1),
            (404, Some("eee555"), false, 2),
            (500, Some("fff666"), true, 2),
        ] {
            let case = (status, authored);
            let fake = Arc::new(FakeTransport::default());
            for sha in [Some("aaa111"), None] {
                fake.reply(&list_url(100, sha), status, &[], b"[]");
            }
            let mut resolver = resolver(&fake);
            for email in ["a@example.com", "b@example.com"] {
                let answer = ask(&mut resolver, email, authored, NOW);
                assert_eq!(answer.provisional, provisional, "{case:?} {email}");
            }
            assert_eq!(fake.urls().len(), requests, "{case:?}");
        }
    }
}
