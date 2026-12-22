//! Which avatar URLs to try for a person, best first.
//!
//! Modeled on VS Code's GitHub extension: no-reply addresses need no API
//! call, then one listing of up to 100 commits maps addresses and commits to
//! accounts, then one commit per remaining author is asked about. Gravatar
//! comes last.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::avatar_url::{direct_avatar_url, gravatar_url, sized};
use super::client::{ApiError, CommitAccounts, RateLimit, commit_accounts};
use super::http::{HttpError, Transport};
use super::remote::GitHubRepo;
use super::token::Token;

/// Minimum wait after a rate-limit answer without a reset time.
const DEFAULT_PAUSE_SECS: u64 = 600;
/// The longest wait a reset time can ask for: the header comes from the
/// network, and a reset years away would stop the API until a restart.
const MAX_PAUSE_SECS: u64 = 24 * 60 * 60;
/// A listing that failed for a passing reason, such as a 500, is tried again
/// for the next person, this many times in all.
const WARM_ATTEMPTS: u8 = 3;
/// How long an API that cannot be reached is left alone. Lookups ask it one at
/// a time, so with a firewall that drops the request each author would keep
/// everyone else's picture waiting for its whole timeout.
const UNREACHABLE_SECS: u64 = 120;

/// The repository a person was seen in, so the API can be asked about them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoContext {
    pub repo: GitHubRepo,
    /// Newest commit on screen. The warm-up lists from there.
    pub head: String,
}

/// One person whose picture is wanted.
#[derive(Debug, Clone, Copy)]
pub struct AvatarQuery<'a> {
    /// Normalized addresses, primary first ([`crate::git::Person::emails`]).
    pub emails: &'a [String],
    /// The GitHub repository they were seen in, if any.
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
    /// Nothing said whether this person has an account: there is no GitHub
    /// repository, or the API does not show it, or it has no commit of theirs.
    /// Another repository or commit may tell, so a miss is not final.
    pub undecided: bool,
    /// Unix seconds when the API may be asked again, if it is paused.
    pub retry_at: Option<u64>,
}

/// What the resolver learned that the settings page shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApiStatus {
    /// The last rate limit the API reported.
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
    /// GitHub links no account to this person.
    Settled,
    /// See [`Candidates::undecided`].
    Undecided,
    /// Paused or failed for now; it may answer later.
    Later,
}

/// Turns a person into avatar URLs to try ([`AvatarResolver::resolve`]),
/// remembering per repository what the GitHub API said about each address
/// and commit.
pub struct AvatarResolver {
    transport: Arc<dyn Transport>,
    token: Option<Token>,
    status: ApiStatus,
    /// Unix seconds; see [`UNREACHABLE_SECS`]. Not in `status`: the settings
    /// page calls that pause a rate limit.
    unreachable_until: u64,
    repos: HashMap<GitHubRepo, RepoState>,
}

impl AvatarResolver {
    pub fn new(transport: Arc<dyn Transport>) -> Self {
        Self {
            transport,
            token: None,
            status: ApiStatus::default(),
            unreachable_until: 0,
            repos: HashMap::new(),
        }
    }

    /// The transport the API is asked through; the window downloads the
    /// pictures with it too.
    pub fn transport(&self) -> Arc<dyn Transport> {
        Arc::clone(&self.transport)
    }

    /// Forgets what the API said, like VS Code does when the session changes:
    /// a private repository may now be readable.
    pub fn set_token(&mut self, token: Option<Token>) {
        self.token = token;
        self.status = ApiStatus::default();
        self.unreachable_until = 0;
        self.repos.clear();
    }

    pub fn status(&self) -> &ApiStatus {
        &self.status
    }

    /// URLs to try in order, and whether the answer may improve later. May
    /// block on the GitHub API; `now` is Unix seconds. `may_ask` is checked
    /// before each request to the API: one lookup can send several, and a
    /// `false` leaves the answer provisional.
    pub fn resolve(
        &mut self,
        query: &AvatarQuery<'_>,
        now: u64,
        may_ask: &dyn Fn() -> bool,
    ) -> Candidates {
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
        let answer = match query.repo {
            // The address names its account: the API could add nothing.
            _ if had_direct => Answer::Settled,
            Some(context) => self.ask_api(context, query.emails, query.authored, now, may_ask),
            None => Answer::Undecided,
        };
        let provisional = matches!(answer, Answer::Later);
        let undecided = matches!(answer, Answer::Undecided);
        if let Answer::Found(url) = answer {
            push(url);
        }
        for email in query.emails {
            push(gravatar_url(email));
        }
        Candidates {
            urls,
            provisional,
            undecided,
            retry_at: self.status.paused_until.filter(|until| *until > now),
        }
    }

    fn paused(&self, now: u64) -> bool {
        now < self.unreachable_until || self.status.paused_until.is_some_and(|until| now < until)
    }

    fn ask_api(
        &mut self,
        context: &RepoContext,
        emails: &[String],
        authored: Option<&str>,
        now: u64,
        may_ask: &dyn Fn() -> bool,
    ) -> Answer {
        let Some(primary) = emails.first() else {
            return Answer::Settled;
        };
        let repo = &context.repo;
        if let Some(found) = self.lookup(repo, emails) {
            return found.map_or(Answer::Settled, Answer::Found);
        }
        if self.state(repo).unavailable {
            return Answer::Undecided;
        }
        if self.paused(now) {
            return Answer::Later;
        }

        if !self.state(repo).warmed {
            let Some(mut listed) = self.ask(repo, Some(&context.head), 100, now, may_ask) else {
                return Answer::Later;
            };
            if matches!(listed, Err(ApiError::UnknownCommit)) {
                // The newest commit was never pushed: list the default branch.
                let Some(default_branch) = self.ask(repo, None, 100, now, may_ask) else {
                    return Answer::Later;
                };
                listed = default_branch;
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
            if let Some(found) = self.lookup(repo, emails) {
                return found.map_or(Answer::Settled, Answer::Found);
            }
        }

        let Some(authored) = authored.filter(|oid| !oid.is_empty()) else {
            return Answer::Undecided;
        };
        if let Some(avatar) = self.state(repo).by_commit.get(authored).cloned() {
            self.state(repo)
                .known
                .insert(primary.clone(), avatar.clone());
            return avatar.map_or(Answer::Settled, |url| Answer::Found(sized(&url)));
        }
        if self.state(repo).unavailable || self.state(repo).asked.contains(primary) {
            return Answer::Undecided;
        }
        if self.paused(now) {
            return Answer::Later;
        }
        let accounts = match self.ask(repo, Some(authored), 1, now, may_ask) {
            Some(Ok(accounts)) => accounts,
            Some(Err(ApiError::UnknownCommit | ApiError::NotFound | ApiError::Forbidden)) => {
                self.state(repo).asked.insert(primary.clone());
                return Answer::Undecided;
            }
            Some(Err(_)) | None => return Answer::Later,
        };
        self.state(repo).asked.insert(primary.clone());
        self.learn(repo, &accounts);
        // `.mailmap` may have rewritten the address git shows, so the listed
        // commit's own author is this person whatever address GitHub saw.
        let Some(avatar) = self.state(repo).by_commit.get(authored).cloned() else {
            return Answer::Undecided;
        };
        self.state(repo)
            .known
            .insert(primary.clone(), avatar.clone());
        avatar.map_or(Answer::Settled, |url| Answer::Found(sized(&url)))
    }

    fn state(&mut self, repo: &GitHubRepo) -> &mut RepoState {
        self.repos.entry(repo.clone()).or_default()
    }

    /// `Some(Some(url))` when an address has an avatar, `Some(None)` when
    /// GitHub already said none of them has one, `None` when unknown.
    #[expect(
        clippy::option_option,
        reason = "an address with no avatar, an address not asked yet, and a found URL are three answers"
    )]
    fn lookup(&mut self, repo: &GitHubRepo, emails: &[String]) -> Option<Option<String>> {
        let state = self.state(repo);
        let mut all_unlinked = !emails.is_empty();
        for email in emails {
            match state.known.get(email) {
                Some(Some(url)) => return Some(Some(sized(url))),
                Some(None) => {}
                None => all_unlinked = false,
            }
        }
        all_unlinked.then_some(None)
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

    fn pause_until(now: u64, until: Option<u64>) -> u64 {
        let until = until.unwrap_or(now.saturating_add(DEFAULT_PAUSE_SECS));
        until.min(now.saturating_add(MAX_PAUSE_SECS))
    }

    /// `None` when `may_ask` stopped a request before it went out.
    fn ask(
        &mut self,
        repo: &GitHubRepo,
        sha: Option<&str>,
        per_page: u32,
        now: u64,
        may_ask: &dyn Fn() -> bool,
    ) -> Option<Result<CommitAccounts, ApiError>> {
        if !may_ask() {
            return None;
        }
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
            if !may_ask() {
                return None;
            }
            result = commit_accounts(self.transport.as_ref(), None, repo, sha, per_page, now);
        }
        match &result {
            Ok((_, rate)) => {
                self.status.rate = Some(*rate);
                if rate.remaining == Some(0) {
                    self.status.paused_until = Some(Self::pause_until(now, rate.reset_at));
                }
            }
            Err(ApiError::RateLimited { until }) => {
                self.status.paused_until = Some(Self::pause_until(now, *until));
            }
            Err(ApiError::NotFound | ApiError::Forbidden | ApiError::Unauthorized) => {
                self.state(repo).unavailable = true;
            }
            Err(ApiError::Http(HttpError::TimedOut | HttpError::Connect)) => {
                self.unreachable_until = now.saturating_add(UNREACHABLE_SECS);
            }
            Err(_) => {}
        }
        Some(result.map(|(accounts, _)| accounts))
    }
}

#[cfg(test)]
mod tests {
    use super::super::http::fake::{FakeTransport, auth_value, token};
    use super::*;

    const NOW: u64 = 1_800_000_000;
    const LIST: &str = "https://api.github.com/repos/don-linux/Cthulhu-Git/commits";

    fn context() -> RepoContext {
        RepoContext {
            repo: GitHubRepo {
                owner: "don-linux".to_owned(),
                name: "Cthulhu-Git".to_owned(),
            },
            head: "aaa111".to_owned(),
        }
    }

    fn commit_json(sha: &str, email: &str, avatar: Option<&str>) -> String {
        let author = avatar.map_or_else(
            || "null".to_owned(),
            |url| format!(r#"{{"avatar_url": "{url}"}}"#),
        );
        format!(
            r#"{{"sha": "{sha}", "commit": {{"author": {{"email": "{email}"}}, "committer": null}},
                "author": {author}, "committer": null}}"#
        )
    }

    /// A resolver over a fake network that has no reply yet.
    fn resolver() -> (Arc<FakeTransport>, AvatarResolver) {
        let fake = Arc::new(FakeTransport::default());
        let resolver = AvatarResolver::new(Arc::clone(&fake) as Arc<dyn Transport>);
        (fake, resolver)
    }

    fn emails(list: &[&str]) -> Vec<String> {
        list.iter().map(|email| (*email).to_owned()).collect()
    }

    /// What `resolver` answers at `now` for one address seen in [`context`].
    fn ask(
        resolver: &mut AvatarResolver,
        email: &str,
        authored: Option<&str>,
        now: u64,
    ) -> Candidates {
        let query = AvatarQuery {
            emails: &emails(&[email]),
            repo: Some(&context()),
            authored,
        };
        resolver.resolve(&query, now, &|| true)
    }

    fn list_url(per_page: u32, sha: Option<&str>) -> String {
        let mut url = format!("{LIST}?per_page={per_page}");
        if let Some(sha) = sha {
            url.push_str("&sha=");
            url.push_str(sha);
        }
        url
    }

    /// An address that names its account needs no API call, and two
    /// addresses of one account, a login renamed, give its picture once.
    /// (case, the person's addresses, the URLs before Gravatar's)
    #[test]
    fn noreply_and_known_agents_skip_the_api() {
        const CASES: &[(&str, &[&str], &[&str])] = &[
            (
                "a known agent",
                &["cursoragent@cursor.com"],
                &["https://avatars.githubusercontent.com/u/199161495?s=96"],
            ),
            (
                "one account under a renamed login",
                &[
                    "7+new-login@users.noreply.github.com",
                    "7+old-login@users.noreply.github.com",
                ],
                &["https://avatars.githubusercontent.com/u/7?s=96"],
            ),
        ];
        for case @ &(_, addresses, direct) in CASES {
            let (fake, mut resolver) = resolver();
            let query = AvatarQuery {
                emails: &emails(addresses),
                repo: Some(&context()),
                authored: Some("aaa111"),
            };
            let urls = resolver.resolve(&query, NOW, &|| true).urls;
            let expected: Vec<String> = direct
                .iter()
                .map(|url| (*url).to_owned())
                .chain(addresses.iter().map(|address| gravatar_url(address)))
                .collect();
            assert_eq!(urls, expected, "{case:?}");
            assert_eq!(fake.urls(), Vec::<String>::new(), "{case:?}");
        }
    }

    #[test]
    fn one_listing_answers_every_author_on_it() {
        let (fake, mut resolver) = resolver();
        // The last commit lists a linked address again without its account:
        // the picture it already has is kept.
        let body = format!(
            "[{}, {}, {}]",
            commit_json(
                "aaa111",
                "fernando@example.com",
                Some("https://avatars.githubusercontent.com/u/194445529?v=4")
            ),
            commit_json("bbb222", "ghost@example.com", None),
            commit_json("ddd444", "fernando@example.com", None)
        );
        fake.reply(
            &list_url(100, Some("aaa111")),
            200,
            &[("x-ratelimit-remaining", "59"), ("x-ratelimit-limit", "60")],
            body.as_bytes(),
        );
        let urls = ask(&mut resolver, "fernando@example.com", Some("aaa111"), NOW).urls;
        assert_eq!(
            urls[0],
            "https://avatars.githubusercontent.com/u/194445529?v=4&s=96"
        );
        // What the listing said about an address answers for a commit it did
        // not list, with no second request. (case, email, first URL, URLs)
        let cases = [
            (
                "a linked address",
                "fernando@example.com",
                "https://avatars.githubusercontent.com/u/194445529?v=4&s=96",
                2,
            ),
            (
                "an address with no account",
                "ghost@example.com",
                "https://gravatar.com/",
                1,
            ),
        ];
        for case @ (_, email, first, count) in cases {
            let urls = ask(&mut resolver, email, Some("ccc333"), NOW).urls;
            assert!(urls[0].starts_with(first), "{case:?}: {urls:?}");
            assert_eq!(urls.len(), count, "{case:?}: {urls:?}");
        }
        assert_eq!(fake.urls().len(), 1);
        assert_eq!(
            resolver.status().rate.and_then(|rate| rate.remaining),
            Some(59)
        );
    }

    /// `.mailmap` may hide the address GitHub saw, so the author of the
    /// commit the person wrote answers for them. GitHub answers 404 or 422
    /// for a head that was never pushed. That is not a missing repository:
    /// the default branch is listed, then that one commit is asked.
    #[test]
    fn a_mailmapped_author_is_found_through_their_commit() {
        let commit = format!(
            "[{}]",
            commit_json(
                "ccc333",
                "raw-address@example.com",
                Some("https://avatars.githubusercontent.com/u/7?v=4")
            )
        );
        // The head listing's answer, then how many requests two lookups make.
        let rows: [(&str, u16, &str, usize); 3] = [
            ("the head listing has the commit", 200, &commit, 1),
            ("an unpushed head, 422", 422, "{}", 3),
            (
                "an unpushed head, 404",
                404,
                r#"{"message":"Not Found"}"#,
                3,
            ),
        ];
        for (case, status, body, requests) in rows {
            let (fake, mut resolver) = resolver();
            fake.reply(&list_url(100, Some("aaa111")), status, &[], body.as_bytes());
            fake.reply(&list_url(100, None), 200, &[], b"[]");
            fake.reply(&list_url(1, Some("ccc333")), 200, &[], commit.as_bytes());
            let urls = ask(&mut resolver, "mailmapped@example.com", Some("ccc333"), NOW).urls;
            assert_eq!(
                urls[0], "https://avatars.githubusercontent.com/u/7?v=4&s=96",
                "{case:?}"
            );
            // Asked once per address.
            ask(&mut resolver, "mailmapped@example.com", Some("ccc333"), NOW);
            assert_eq!(fake.urls().len(), requests, "{case:?}");
            assert!(!resolver.status().token_rejected, "{case:?}");
        }
    }

    /// After the listing, the commit a person wrote is asked about once.
    /// GitHub not having it, refusing it, or listing it without an author
    /// settles the person; a server error leaves them to be asked again.
    #[test]
    fn a_commit_lookup_settles_the_person_unless_it_failed_for_now() {
        // (case, the commit lookup's status and body, whether the answer may
        // still improve, requests after two lookups)
        const CASES: &[(&str, u16, &str, bool, usize)] = &[
            ("GitHub does not have it, 422", 422, "{}", false, 2),
            (
                "GitHub does not have it, 404",
                404,
                r#"{"message":"Not Found"}"#,
                false,
                2,
            ),
            ("the repository refuses, 403", 403, "{}", false, 2),
            ("the listing names no such commit", 200, "[]", false, 2),
            ("a server error", 500, "{}", true, 3),
        ];
        for case @ &(_, status, body, provisional, requests) in CASES {
            let (fake, mut resolver) = resolver();
            fake.reply(&list_url(100, Some("aaa111")), 200, &[], b"[]");
            fake.reply(&list_url(1, Some("ccc333")), status, &[], body.as_bytes());
            for _ in 0..2 {
                let answer = ask(&mut resolver, "someone@example.com", Some("ccc333"), NOW);
                assert_eq!(
                    answer.urls,
                    [gravatar_url("someone@example.com")],
                    "{case:?}"
                );
                assert_eq!(answer.provisional, provisional, "{case:?}");
            }
            assert_eq!(fake.urls().len(), requests, "{case:?}");
        }
    }

    #[test]
    fn a_rejected_token_is_dropped_and_the_request_retried_without_it() {
        let (fake, mut resolver) = resolver();
        fake.reply(&list_url(100, Some("aaa111")), 401, &[], b"{}");
        resolver.set_token(Some(
            Token::parse("ghp_revoked_token_0000000000").expect("a valid test token"),
        ));
        ask(&mut resolver, "someone@example.com", None, NOW);
        assert!(resolver.status().token_rejected);
        let other = RepoContext {
            repo: GitHubRepo {
                owner: "octo".to_owned(),
                name: "other".to_owned(),
            },
            head: "bbb222".to_owned(),
        };
        resolver.resolve(
            &AvatarQuery {
                emails: &emails(&["someone@example.com"]),
                repo: Some(&other),
                authored: None,
            },
            NOW,
            &|| true,
        );
        let requests = fake.requests.lock().unwrap();
        assert_eq!(requests.len(), 3);
        let has_auth = |index: usize| {
            requests[index]
                .1
                .iter()
                .any(|(name, _)| name == "Authorization")
        };
        assert!(has_auth(0));
        assert!(!has_auth(1));
        assert!(
            !has_auth(2),
            "the next repository was asked with the token GitHub rejected"
        );
    }

    #[test]
    fn a_listing_that_fails_for_now_is_tried_again_for_the_next_person() {
        let (fake, mut resolver) = resolver();
        let list = list_url(100, Some("aaa111"));
        fake.reply(&list, 500, &[], b"{}");
        let answer = ask(&mut resolver, "first@example.com", Some("fff666"), NOW);
        assert!(answer.provisional, "a 500 is not a final answer");
        assert_eq!(
            fake.urls(),
            std::slice::from_ref(&list),
            "no per-commit call after a failed listing"
        );

        fake.reply(
            &list,
            200,
            &[],
            format!(
                "[{}]",
                commit_json(
                    "aaa111",
                    "second@example.com",
                    Some("https://avatars.githubusercontent.com/u/9?v=4")
                )
            )
            .as_bytes(),
        );
        let answer = ask(&mut resolver, "second@example.com", Some("aaa111"), NOW);
        assert!(!answer.provisional);
        assert_eq!(
            answer.urls[0],
            "https://avatars.githubusercontent.com/u/9?v=4&s=96"
        );
        assert_eq!(fake.urls(), [list.clone(), list]);
    }

    /// Each lookup waits its turn, so an API that cannot be reached is asked
    /// once, not once per person. It is not a rate limit: the settings page
    /// would call `paused_until` one.
    #[test]
    fn an_api_out_of_reach_is_left_alone_for_a_while() {
        for error in [HttpError::TimedOut, HttpError::Connect] {
            let (fake, mut resolver) = resolver();
            fake.fail(&list_url(100, Some("aaa111")), error.clone());
            let back = NOW + UNREACHABLE_SECS;
            // (person, when, requests sent by then)
            for case @ (email, now, sent) in [
                ("ada@example.com", NOW, 1),
                ("west@example.com", NOW, 1),
                ("west@example.com", back - 1, 1),
                ("west@example.com", back, 2),
            ] {
                let answer = ask(&mut resolver, email, None, now);
                assert!(answer.provisional, "{error:?} {case:?}");
                assert_eq!(resolver.status().paused_until, None, "{error:?} {case:?}");
                assert_eq!(fake.urls().len(), sent, "{error:?} {case:?}");
            }
            // A token the user just saved is tried at once.
            resolver.set_token(Some(token()));
            ask(&mut resolver, "ada@example.com", None, back);
            assert_eq!(fake.urls().len(), 3, "{error:?}: after a new token");
        }
    }

    /// A listing that never works stops being tried, and the commit each
    /// person wrote is asked about instead.
    #[test]
    fn a_listing_that_keeps_failing_gives_way_to_the_commit() {
        let (fake, mut resolver) = resolver();
        fake.reply(&list_url(100, Some("aaa111")), 500, &[], b"{}");
        let avatar = "https://avatars.githubusercontent.com/u/7?v=4";
        let commit = commit_json("ccc333", "someone@example.com", Some(avatar));
        fake.reply(
            &list_url(1, Some("ccc333")),
            200,
            &[],
            format!("[{commit}]").as_bytes(),
        );
        for attempt in 1..=WARM_ATTEMPTS {
            let answer = ask(&mut resolver, "someone@example.com", Some("ccc333"), NOW);
            let last = attempt == WARM_ATTEMPTS;
            assert_eq!(answer.provisional, !last, "attempt {attempt}");
            assert_eq!(answer.urls[0] == sized(avatar), last, "attempt {attempt}");
        }
        assert_eq!(fake.urls().len(), usize::from(WARM_ATTEMPTS) + 1);
    }

    #[test]
    fn a_paused_api_is_provisional_and_says_when_to_retry() {
        type Headers = &'static [(&'static str, &'static str)];
        // (case, the listing's status, headers and body, when to retry). A
        // listing that answers but spends the last request pauses too, before
        // the person's own commit is asked about.
        const CASES: &[(&str, u16, Headers, &str, u64)] = &[
            (
                "retry-after",
                429,
                &[("retry-after", "120")],
                "{}",
                NOW + 120,
            ),
            (
                "no time given",
                403,
                &[("x-ratelimit-remaining", "0")],
                "{}",
                NOW + DEFAULT_PAUSE_SECS,
            ),
            (
                "a reset years away",
                403,
                &[
                    ("x-ratelimit-remaining", "0"),
                    ("x-ratelimit-reset", "4000000000"),
                ],
                "{}",
                NOW + MAX_PAUSE_SECS,
            ),
            (
                "a listing that spent the last request",
                200,
                &[
                    ("x-ratelimit-remaining", "0"),
                    ("x-ratelimit-reset", "1800000060"),
                ],
                "[]",
                NOW + 60,
            ),
        ];
        for case @ &(_, status, headers, body, retry_at) in CASES {
            let (fake, mut resolver) = resolver();
            fake.reply(
                &list_url(100, Some("aaa111")),
                status,
                headers,
                body.as_bytes(),
            );
            let answer = ask(&mut resolver, "someone@example.com", Some("ddd444"), NOW);
            assert!(answer.provisional, "{case:?}");
            assert_eq!(answer.retry_at, Some(retry_at), "{case:?}");
            assert_eq!(
                fake.urls().len(),
                1,
                "{case:?}: nothing more is asked while paused"
            );
            let settled = resolver.resolve(
                &AvatarQuery {
                    emails: &emails(&["someone@example.com"]),
                    repo: None,
                    authored: None,
                },
                NOW,
                &|| true,
            );
            assert!(
                !settled.provisional,
                "{case:?}: without a repository there is nothing to wait for"
            );
        }
    }

    #[test]
    fn an_empty_commit_id_is_never_looked_up() {
        let (fake, mut resolver) = resolver();
        fake.reply(&list_url(100, Some("aaa111")), 200, &[], b"[]");
        let answer = ask(&mut resolver, "someone@example.com", Some(""), NOW);
        assert!(!answer.provisional);
        assert_eq!(fake.urls().len(), 1);
    }

    #[test]
    fn a_private_repository_without_a_token_is_not_asked_again() {
        let (fake, mut resolver) = resolver();
        // A 404 that names the head is also what an unpublished commit looks
        // like, so the default branch is asked once. That 404 is the repository.
        fake.reply(&list_url(100, Some("aaa111")), 404, &[], b"{}");
        fake.reply(&list_url(100, None), 404, &[], b"{}");
        for email in ["a@example.com", "b@example.com"] {
            ask(&mut resolver, email, Some("eee555"), NOW);
        }
        assert_eq!(fake.urls().len(), 2);
    }

    #[test]
    fn people_without_a_commit_share_one_listing() {
        let (fake, mut resolver) = resolver();
        let warm = list_url(100, Some("aaa111"));
        fake.reply(
            &warm,
            200,
            &[("x-ratelimit-remaining", "40")],
            format!("[{}]", commit_json("aaa111", "author@example.com", None)).as_bytes(),
        );
        for email in ["co1@example.com", "co2@example.com", "co3@example.com"] {
            let urls = ask(&mut resolver, email, None, NOW).urls;
            assert!(
                urls.iter().all(|url| url.contains("gravatar.com")),
                "{urls:?}"
            );
        }
        assert_eq!(fake.urls(), vec![warm.clone()]);
        assert!(fake.urls().iter().all(|url| {
            !url.split('&')
                .any(|part| part == "per_page=1" || part.ends_with("?per_page=1"))
        }));

        let one = list_url(1, Some("ccc333"));
        fake.reply(
            &one,
            200,
            &[],
            format!(
                "[{}]",
                commit_json(
                    "ccc333",
                    "raw@example.com",
                    Some("https://avatars.githubusercontent.com/u/7?v=4")
                )
            )
            .as_bytes(),
        );
        let urls = ask(&mut resolver, "co1@example.com", Some("ccc333"), NOW).urls;
        assert_eq!(
            urls[0],
            "https://avatars.githubusercontent.com/u/7?v=4&s=96"
        );
        assert_eq!(fake.urls(), vec![warm, one]);
    }

    #[test]
    fn a_rate_limit_pause_ends_at_the_reset() {
        let (fake, mut resolver) = resolver();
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
            format!(
                "[{}]",
                commit_json(
                    "bbb222",
                    "person@example.com",
                    Some("https://avatars.githubusercontent.com/u/8?v=4")
                )
            )
            .as_bytes(),
        );
        let urls = ask(&mut resolver, "person@example.com", Some("bbb222"), NOW).urls;
        assert_eq!(urls.len(), 1, "{urls:?}");
        assert!(urls[0].contains("gravatar.com"));
        assert_eq!(resolver.status().paused_until, Some(reset));
        ask(
            &mut resolver,
            "person@example.com",
            Some("bbb222"),
            reset - 1,
        );
        assert_eq!(fake.urls(), vec![warm.clone()]);
        // After the reset the listing is tried again first, then the one commit.
        fake.reply(&warm, 200, &[("x-ratelimit-remaining", "21")], b"[]");
        let urls = ask(&mut resolver, "person@example.com", Some("bbb222"), reset).urls;
        assert_eq!(
            urls[0],
            "https://avatars.githubusercontent.com/u/8?v=4&s=96"
        );
        assert_eq!(fake.urls(), vec![warm.clone(), warm, one]);
    }

    #[test]
    fn a_new_token_forgets_what_the_api_said() {
        let (fake, mut resolver) = resolver();
        let warm = list_url(100, Some("aaa111"));
        // GitHub now links the address to avatar `id`, and a lookup finds it.
        let finds = |resolver: &mut AvatarResolver, headers: &[(&str, &str)], id: u32| {
            let avatar = format!("https://avatars.githubusercontent.com/u/{id}?v=4");
            let listing = format!(
                "[{}]",
                commit_json("aaa111", "person@example.com", Some(&avatar))
            );
            fake.reply(&warm, 200, headers, listing.as_bytes());
            let urls = ask(resolver, "person@example.com", Some("aaa111"), NOW).urls;
            assert_eq!(urls[0], format!("{avatar}&s=96"));
        };
        finds(
            &mut resolver,
            &[("x-ratelimit-remaining", "40"), ("x-ratelimit-limit", "60")],
            1,
        );
        assert_eq!(
            resolver.status().rate.and_then(|rate| rate.remaining),
            Some(40)
        );

        let fresh = Token::parse("ghp_brand_new_token_value_012345").expect("a valid test token");
        resolver.set_token(Some(fresh.clone()));
        assert_eq!(resolver.status(), &ApiStatus::default());

        finds(&mut resolver, &[("x-ratelimit-remaining", "7")], 2);
        assert_eq!(fake.urls().len(), 2);
        let requests = fake.requests.lock().expect("requests");
        let expected = format!("Bearer {}", fresh.expose());
        assert!(auth_value(&requests[0].1).is_none());
        assert_eq!(auth_value(&requests[1].1), Some(expected.as_str()));
    }

    #[test]
    fn a_new_token_lifts_a_rate_limit_pause() {
        let (fake, mut resolver) = resolver();
        fake.reply(
            &list_url(100, Some("aaa111")),
            403,
            &[
                ("x-ratelimit-remaining", "0"),
                ("x-ratelimit-reset", "1800003600"),
            ],
            b"{}",
        );
        resolver.set_token(Some(token()));
        ask(&mut resolver, "person@example.com", None, NOW);
        assert_eq!(resolver.status().paused_until, Some(1_800_003_600));
        assert_eq!(fake.urls().len(), 1);
        resolver.set_token(None);
        assert_eq!(resolver.status(), &ApiStatus::default());
        ask(&mut resolver, "person@example.com", None, NOW);
        assert_eq!(fake.urls().len(), 2, "pause must not survive set_token");
    }
}
