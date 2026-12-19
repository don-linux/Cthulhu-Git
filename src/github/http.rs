//! HTTPS GETs to the few hosts avatars come from.
//!
//! Redirects are followed here, not by ureq, so every hop is checked against
//! [`ALLOWED_HOSTS`]. The GitHub token is attached only on `api.github.com`.

use std::time::Duration;

use ureq::http::Uri;

use super::token::Token;

pub const USER_AGENT: &str = concat!("cthulhu-git/", env!("CARGO_PKG_VERSION"));
/// Avatars are a few kilobytes and a page of 100 commits well under a megabyte.
pub const MAX_BODY: u64 = 2 * 1024 * 1024;
pub const API_HOST: &str = "api.github.com";
const API_VERSION: &str = "2022-11-28";
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_REDIRECTS: usize = 3;
/// `github.com` only serves the `/{login}.png` redirect.
const ALLOWED_HOSTS: [&str; 6] = [
    API_HOST,
    "avatars.githubusercontent.com",
    "github.com",
    "gravatar.com",
    "www.gravatar.com",
    "secure.gravatar.com",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    /// Lowercase names.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// The first header called `name`, compared without regard to ASCII case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpError {
    /// Not HTTPS, a host outside `ALLOWED_HOSTS`, or a URL with credentials or a
    /// port. It does not carry the URL: the message reaches the UI, and a refused
    /// URL may hold credentials or a token in its query.
    NotAllowed,
    TooManyRedirects,
    TimedOut,
    Connect,
    Tls(String),
    /// A body over [`MAX_BODY`].
    TooLarge,
    /// Anything else the transport reported. The message is not matched on.
    Transport(String),
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAllowed => {
                f.write_str("refused to request a URL that is not plain HTTPS on a GitHub host")
            }
            Self::TooManyRedirects => f.write_str("too many redirects"),
            Self::TimedOut => f.write_str("the request timed out"),
            Self::Connect => f.write_str("could not connect"),
            Self::Tls(message) => write!(f, "the TLS handshake failed: {message}"),
            Self::TooLarge => f.write_str("the response is larger than the limit"),
            Self::Transport(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for HttpError {}

fn classify_ureq(error: &ureq::Error) -> HttpError {
    match error {
        ureq::Error::BodyExceedsLimit(_) => HttpError::TooLarge,
        ureq::Error::Timeout(_) => HttpError::TimedOut,
        ureq::Error::ConnectionFailed | ureq::Error::HostNotFound => HttpError::Connect,
        ureq::Error::Tls(message) => HttpError::Tls((*message).to_owned()),
        ureq::Error::TlsRequired => HttpError::Tls("TLS is required".to_owned()),
        ureq::Error::Io(error) => classify_io(error),
        other => HttpError::Transport(other.to_string()),
    }
}

fn classify_io(error: &std::io::Error) -> HttpError {
    // The body reader reports ureq's own errors wrapped in an io::Error.
    if let Some(inner) = error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<ureq::Error>())
    {
        return classify_ureq(inner);
    }
    match error.kind() {
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => HttpError::TimedOut,
        std::io::ErrorKind::ConnectionRefused
        | std::io::ErrorKind::ConnectionReset
        | std::io::ErrorKind::ConnectionAborted
        | std::io::ErrorKind::NotConnected
        | std::io::ErrorKind::NetworkUnreachable
        | std::io::ErrorKind::HostUnreachable
        | std::io::ErrorKind::AddrNotAvailable => HttpError::Connect,
        _ => HttpError::Transport(error.to_string()),
    }
}

/// One GET that does not follow redirects. [`UreqTransport`] is the real one.
pub trait Transport: Send + Sync {
    /// Sends one GET of `url` with exactly `headers`. A redirect comes back as
    /// the response: `http::get` decides whether to follow it, and which
    /// headers go with it.
    fn get_once(&self, url: &str, headers: &[(&str, String)]) -> Result<HttpResponse, HttpError>;
}

/// The real [`Transport`]: HTTPS only, no redirect followed, one timeout for
/// the whole request.
pub struct UreqTransport {
    agent: ureq::Agent,
}

impl Default for UreqTransport {
    fn default() -> Self {
        let config = ureq::Agent::config_builder()
            .https_only(true)
            .timeout_global(Some(TIMEOUT))
            .max_redirects(0)
            .http_status_as_error(false)
            .user_agent(USER_AGENT)
            .build();
        Self {
            agent: config.into(),
        }
    }
}

impl Transport for UreqTransport {
    fn get_once(&self, url: &str, headers: &[(&str, String)]) -> Result<HttpResponse, HttpError> {
        let mut request = self.agent.get(url);
        for (name, value) in headers {
            request = request.header(*name, value.as_str());
        }
        let mut response = request.call().map_err(|error| classify_ureq(&error))?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                value
                    .to_str()
                    .ok()
                    .map(|value| (name.as_str().to_ascii_lowercase(), value.to_owned()))
            })
            .collect();
        // ureq applies the limit to the decoded body (after gzip). read_capped
        // keeps the same cap for any reader handed to it.
        let mut reader = response.body_mut().with_config().limit(MAX_BODY).reader();
        let body = read_capped(&mut reader, MAX_BODY as usize)?;
        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
}

/// Reads at most `limit` bytes; a longer body is an error, not a truncation.
fn read_capped(reader: &mut impl std::io::Read, limit: usize) -> Result<Vec<u8>, HttpError> {
    let mut body = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) => return Ok(body),
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(classify_io(&error)),
        };
        if body.len() + read > limit {
            return Err(HttpError::TooLarge);
        }
        body.extend_from_slice(&buffer[..read]);
    }
}

/// GETs `url`, following up to three redirects inside [`ALLOWED_HOSTS`].
/// `token` is sent only to [`API_HOST`], and only until a redirect leaves it,
/// so a redirect can neither carry it away nor bring a request that did not
/// start at the API to it.
pub fn get(
    transport: &dyn Transport,
    url: &str,
    token: Option<&Token>,
) -> Result<HttpResponse, HttpError> {
    let mut current = url.to_owned();
    let mut token = token;
    for _ in 0..=MAX_REDIRECTS {
        let host = allowed_host(&current)?;
        let mut headers = Vec::new();
        if host != API_HOST {
            token = None;
        }
        if host == API_HOST {
            headers.push(("Accept", "application/vnd.github+json".to_owned()));
            headers.push(("X-GitHub-Api-Version", API_VERSION.to_owned()));
            if let Some(token) = token {
                headers.push(("Authorization", format!("Bearer {}", token.expose())));
            }
        }
        let response = transport.get_once(&current, &headers)?;
        if matches!(response.status, 301 | 302 | 303 | 307 | 308) {
            let location = response
                .header("location")
                .ok_or_else(|| HttpError::Transport("redirect without a location".to_owned()))?;
            current = resolve_location(&host, location)?;
            continue;
        }
        return Ok(response);
    }
    Err(HttpError::TooManyRedirects)
}

/// The lowercase host of an HTTPS URL on the default port, without
/// credentials, when it is one of [`ALLOWED_HOSTS`].
pub fn allowed_host(url: &str) -> Result<String, HttpError> {
    let uri: Uri = url.parse().map_err(|_| HttpError::NotAllowed)?;
    if uri.scheme_str() != Some("https") {
        return Err(HttpError::NotAllowed);
    }
    let authority = uri.authority().ok_or(HttpError::NotAllowed)?;
    if authority.as_str().contains('@') || authority.port().is_some() {
        return Err(HttpError::NotAllowed);
    }
    let host = authority.host().to_ascii_lowercase();
    if ALLOWED_HOSTS.contains(&host.as_str()) {
        Ok(host)
    } else {
        Err(HttpError::NotAllowed)
    }
}

fn resolve_location(host: &str, location: &str) -> Result<String, HttpError> {
    if location.starts_with("https://") {
        Ok(location.to_owned())
    } else if let Some(rest) = location.strip_prefix("//") {
        Ok(format!("https://{rest}"))
    } else if location.starts_with('/') {
        Ok(format!("https://{host}{location}"))
    } else {
        Err(HttpError::NotAllowed)
    }
}

#[cfg(test)]
pub(crate) mod fake {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;

    /// A URL and the headers sent with it.
    pub type Request = (String, Vec<(String, String)>);

    pub fn token() -> Token {
        Token::parse("ghp_test_token_value_0123456789").expect("a valid test token")
    }

    /// The `Authorization` header of a recorded request.
    pub fn auth_value(headers: &[(String, String)]) -> Option<&str> {
        headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("Authorization"))
            .map(|(_, value)| value.as_str())
    }

    /// Answers from a table and records every request, headers included.
    #[derive(Default)]
    pub struct FakeTransport {
        pub responses: Mutex<HashMap<String, HttpResponse>>,
        pub requests: Mutex<Vec<Request>>,
    }

    impl FakeTransport {
        pub fn reply(&self, url: &str, status: u16, headers: &[(&str, &str)], body: &[u8]) {
            self.responses.lock().unwrap().insert(
                url.to_owned(),
                HttpResponse {
                    status,
                    headers: headers
                        .iter()
                        .map(|(name, value)| (name.to_ascii_lowercase(), (*value).to_owned()))
                        .collect(),
                    body: body.to_vec(),
                },
            );
        }

        pub fn urls(&self) -> Vec<String> {
            self.requests
                .lock()
                .unwrap()
                .iter()
                .map(|(url, _)| url.clone())
                .collect()
        }
    }

    impl Transport for FakeTransport {
        fn get_once(
            &self,
            url: &str,
            headers: &[(&str, String)],
        ) -> Result<HttpResponse, HttpError> {
            self.requests.lock().unwrap().push((
                url.to_owned(),
                headers
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), value.clone()))
                    .collect(),
            ));
            self.responses
                .lock()
                .unwrap()
                .get(url)
                .cloned()
                .ok_or_else(|| HttpError::Transport(format!("no fake reply for {url}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{FakeTransport, auth_value, token};
    use super::*;

    /// ureq 3.5 returns an error from the call, or reports it through the
    /// body reader as an `io::Error` wrapping its own: the decoded-body limit,
    /// a timeout while the body arrives. Either way it keeps its class.
    #[test]
    fn a_ureq_error_keeps_its_class_when_the_body_reader_wraps_it() {
        type Make = fn() -> ureq::Error;
        let cases: [(&str, Make, HttpError); 7] = [
            (
                "the body limit",
                || ureq::Error::BodyExceedsLimit(MAX_BODY),
                HttpError::TooLarge,
            ),
            (
                "a timeout",
                || ureq::Error::Timeout(ureq::Timeout::Global),
                HttpError::TimedOut,
            ),
            (
                "a failed connection",
                || ureq::Error::ConnectionFailed,
                HttpError::Connect,
            ),
            (
                "a TLS failure",
                || ureq::Error::Tls("bad certificate"),
                HttpError::Tls("bad certificate".to_owned()),
            ),
            (
                "TLS required",
                || ureq::Error::TlsRequired,
                HttpError::Tls("TLS is required".to_owned()),
            ),
            (
                "a reset socket",
                || ureq::Error::Io(std::io::ErrorKind::ConnectionReset.into()),
                HttpError::Connect,
            ),
            (
                "anything else, with ureq's own words",
                || ureq::Error::RedirectFailed,
                HttpError::Transport(ureq::Error::RedirectFailed.to_string()),
            ),
        ];
        for (case, make, expected) in cases {
            assert_eq!(classify_ureq(&make()), expected, "{case:?}");
            assert_eq!(
                classify_io(&make().into_io()),
                expected,
                "{case:?}: wrapped by the body reader"
            );
        }
    }

    #[test]
    fn a_read_error_is_not_a_short_body() {
        use std::io::{ErrorKind, Read};

        /// Fails once with its kind, then reads as empty.
        struct FailOnce(Option<ErrorKind>);
        impl Read for FailOnce {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                self.0.take().map_or(Ok(0), |kind| Err(kind.into()))
            }
        }
        // (case, the error between two bytes, what the read gives). A signal
        // is retried; any other error ends the body with its own kind.
        let cases = [
            ("a signal", ErrorKind::Interrupted, Ok(b"xy".to_vec())),
            (
                "a reset",
                ErrorKind::ConnectionReset,
                Err(HttpError::Connect),
            ),
            (
                "a socket timeout",
                ErrorKind::TimedOut,
                Err(HttpError::TimedOut),
            ),
            (
                "a non-blocking timeout",
                ErrorKind::WouldBlock,
                Err(HttpError::TimedOut),
            ),
            (
                "a corrupt body",
                ErrorKind::InvalidData,
                Err(HttpError::Transport(
                    std::io::Error::from(ErrorKind::InvalidData).to_string(),
                )),
            ),
        ];
        for case @ (_, kind, read) in &cases {
            let mut reader = (&b"x"[..]).chain(FailOnce(Some(*kind))).chain(&b"y"[..]);
            assert_eq!(&read_capped(&mut reader, 64), read, "{case:?}");
        }
    }

    /// `read_capped` refuses a body one byte over its limit instead of cutting
    /// it. Only a real connection reaches `UreqTransport::get_once`, which
    /// applies it to the body after gzip, so that call has no test.
    #[test]
    fn a_body_over_the_cap_is_an_error_not_a_truncation() {
        let big = vec![0u8; 10_000];
        assert_eq!(
            read_capped(&mut big.as_slice(), 10_000).map(|body| body.len()),
            Ok(10_000)
        );
        assert!(matches!(
            read_capped(&mut big.as_slice(), 9_999),
            Err(HttpError::TooLarge)
        ));
    }

    #[test]
    fn redirects_stay_inside_the_allowed_hosts() {
        let fake = FakeTransport::default();
        fake.reply(
            "https://github.com/don-linux.png?size=96",
            302,
            &[(
                "Location",
                "https://avatars.githubusercontent.com/u/194445529?size=96&v=4",
            )],
            b"",
        );
        fake.reply(
            "https://avatars.githubusercontent.com/u/194445529?size=96&v=4",
            200,
            &[],
            b"png",
        );
        let response =
            get(&fake, "https://github.com/don-linux.png?size=96", None).expect("followed");
        assert_eq!(response.body, b"png");

        fake.reply(
            "https://github.com/leak.png",
            302,
            &[("Location", "https://evil.example/collect")],
            b"",
        );
        assert!(matches!(
            get(&fake, "https://github.com/leak.png", None),
            Err(HttpError::NotAllowed)
        ));
        assert!(!fake.urls().iter().any(|url| url.contains("evil")));

        fake.reply(
            "https://github.com/loop.png",
            302,
            &[("Location", "/loop.png")],
            b"",
        );
        assert_eq!(
            get(&fake, "https://github.com/loop.png", None),
            Err(HttpError::TooManyRedirects)
        );

        // A redirect that names no target is an error, not the answer.
        fake.reply("https://github.com/nowhere.png", 302, &[], b"");
        assert_eq!(
            get(&fake, "https://github.com/nowhere.png", None),
            Err(HttpError::Transport(
                "redirect without a location".to_owned()
            ))
        );
    }

    const ALLOWED: &[&str] = &[
        "api.github.com",
        "avatars.githubusercontent.com",
        "github.com",
        "gravatar.com",
        "www.gravatar.com",
        "secure.gravatar.com",
    ];

    /// The token goes with each request of one `get` to the API until one goes
    /// elsewhere, and with no other.
    fn assert_token_only_on_api(fake: &FakeTransport, token: &Token) {
        let requests = fake.requests.lock().expect("requests");
        let mut on_the_api = true;
        for (url, headers) in requests.iter() {
            let host = allowed_host(url).unwrap_or_else(|error| {
                panic!("requested a refused url {url}: {error}");
            });
            assert!(ALLOWED.contains(&host.as_str()), "{url} reached {host}");
            on_the_api &= host == "api.github.com";
            let expected = format!("Bearer {}", token.expose());
            match auth_value(headers) {
                Some(value) => {
                    assert!(on_the_api, "{url} got the token after the API was left");
                    assert_eq!(value, expected);
                }
                None => assert!(!on_the_api, "{url} dropped the token"),
            }
        }
    }

    /// URL, status, headers and body of one canned reply.
    type Reply<'a> = (&'a str, u16, &'a [(&'a str, &'a str)], &'a [u8]);

    fn script(replies: &[Reply<'_>]) -> FakeTransport {
        let fake = FakeTransport::default();
        for (url, status, headers, body) in replies {
            fake.reply(url, *status, headers, body);
        }
        fake
    }

    #[test]
    fn only_allowlisted_https_hosts_are_requested() {
        let cases = [
            ("https://github.com/x", Some("github.com")),
            ("https://GITHUB.COM/x", Some("github.com")),
            ("https://API.GITHUB.COM/repos/a/b", Some("api.github.com")),
            (
                "https://api.github.com#@evil.example",
                Some("api.github.com"),
            ),
            ("https://github.com/foo%2Fbar", Some("github.com")),
            ("https://github.com/\\@evil.example", Some("github.com")),
            (
                "https://Avatars.GitHubUserContent.com/u/1",
                Some("avatars.githubusercontent.com"),
            ),
            ("https://gravatar.com/avatar/abc", Some("gravatar.com")),
            (
                "https://www.gravatar.com/avatar/abc",
                Some("www.gravatar.com"),
            ),
            (
                "https://secure.gravatar.com/avatar/abc",
                Some("secure.gravatar.com"),
            ),
            ("https://github.com./x", None),
            ("https://api.github.com.", None),
            ("https://[::1]/", None),
            ("https://[::1]:443/", None),
            ("https://127.0.0.1/", None),
            ("https://2130706433/", None),
            ("https://api.github.com@evil.example/", None),
            ("https://api.github.com%2e%2e@evil.example/", None),
            ("https://user:pass@api.github.com/", None),
            ("https://evil.example#@api.github.com", None),
            ("https://evil.example?x=@api.github.com", None),
            ("https://xn--gthub-cza.com/x", None),
            ("https://xn--80ak6aa92e.com/", None),
            ("https://github%2ecom/", None),
            ("https://%67ithub.com/", None),
            ("https://api.github.com%00.evil.example/", None),
            ("https://api.github.com%2fevil.example/", None),
            ("https://github.com\\@evil.example/", None),
            ("https://evil.example\\@api.github.com/", None),
            ("https://github.com/x y", None),
            (" https://github.com/x", None),
            ("https:// github.com/x", None),
            ("https://api.github.com /x", None),
            ("https://api.github.com\n.evil.example/", None),
            ("https://api.github.com\t.evil.example/", None),
            ("https://api.github.com.evil.example/", None),
            ("https://www.github.com/", None),
            ("http://api.github.com/", None),
            ("http://github.com/x", None),
            ("https://api.github.com:443/x", None),
            ("https://api.github.com:8443/", None),
            ("https://evil.example/", None),
            ("https:///evil.example/", None),
            ("file:///etc/passwd", None),
            ("not a url", None),
            ("", None),
        ];

        let secret = token();
        for (url, expect) in cases {
            match allowed_host(url) {
                Ok(host) => {
                    assert!(ALLOWED.contains(&host.as_str()), "{url} reached {host}");
                    assert_eq!(Some(host.as_str()), expect, "{url}");
                }
                Err(HttpError::NotAllowed) => assert_eq!(expect, None, "{url} was refused"),
                Err(other) => panic!("{url} -> {other}"),
            }

            let fake = FakeTransport::default();
            let _ = get(&fake, url, Some(&secret));
            if expect.is_none() {
                assert!(
                    fake.urls().is_empty(),
                    "{url} was requested: {:?}",
                    fake.urls()
                );
            } else {
                assert_eq!(fake.urls(), vec![url.to_owned()]);
                assert_token_only_on_api(&fake, &secret);
            }
        }

        let huge = format!("https://evil.example/{}", "a".repeat(80_000));
        assert!(allowed_host(&huge).is_err());
        let fake = FakeTransport::default();
        assert!(get(&fake, &huge, Some(&secret)).is_err());
        assert_eq!(fake.urls(), Vec::<String>::new());

        let long_ok = format!("https://github.com/{}", "b".repeat(20_000));
        assert_eq!(allowed_host(&long_ok).as_deref(), Ok("github.com"));
        let fake = FakeTransport::default();
        let _ = get(&fake, &long_ok, Some(&secret));
        assert_eq!(fake.urls(), vec![long_ok]);
        assert_token_only_on_api(&fake, &secret);
    }

    /// A chain that starts at the API keeps the token only until it leaves; one
    /// that starts elsewhere never takes it there.
    #[test]
    fn a_redirect_chain_sends_the_token_only_to_the_api() {
        let secret = token();
        let back = script(&[
            (
                "https://api.github.com/a",
                302,
                &[("Location", "//api.github.com/b")],
                b"",
            ),
            (
                "https://api.github.com/b",
                302,
                &[("Location", "https://github.com/c")],
                b"",
            ),
            (
                "https://github.com/c",
                302,
                &[("Location", "https://api.github.com/d")],
                b"",
            ),
            ("https://api.github.com/d", 200, &[], b"{}"),
        ]);
        get(&back, "https://api.github.com/a", Some(&secret)).expect("followed");
        assert_eq!(back.urls().len(), 4);
        assert_token_only_on_api(&back, &secret);

        let fake = script(&[
            (
                "https://github.com/a",
                302,
                &[("Location", "//api.github.com/b")],
                b"",
            ),
            (
                "https://api.github.com/b",
                302,
                &[("Location", "//avatars.githubusercontent.com/u/9")],
                b"",
            ),
            (
                "https://avatars.githubusercontent.com/u/9",
                302,
                &[("Location", "https://github.com/x.png")],
                b"",
            ),
            ("https://github.com/x.png", 200, &[], b"png"),
        ]);
        let response = get(&fake, "https://github.com/a", Some(&secret)).expect("followed");
        assert_eq!(response.body, b"png");
        assert_eq!(
            fake.urls(),
            [
                "https://github.com/a",
                "https://api.github.com/b",
                "https://avatars.githubusercontent.com/u/9",
                "https://github.com/x.png",
            ]
        );
        assert_token_only_on_api(&fake, &secret);
    }

    #[test]
    fn relative_redirects_stay_on_the_same_host() {
        let secret = token();
        let api = script(&[
            (
                "https://api.github.com/old",
                302,
                &[("Location", "/new?x=1")],
                b"",
            ),
            ("https://api.github.com/new?x=1", 200, &[], b"{}"),
        ]);
        assert_eq!(
            get(&api, "https://api.github.com/old", Some(&secret))
                .expect("api")
                .body,
            b"{}"
        );
        assert_token_only_on_api(&api, &secret);

        let web = script(&[
            ("https://github.com/old", 302, &[("Location", "/new")], b""),
            ("https://github.com/new", 200, &[], b"ok"),
        ]);
        assert_eq!(
            get(&web, "https://github.com/old", Some(&secret))
                .expect("web")
                .body,
            b"ok"
        );
        assert_token_only_on_api(&web, &secret);

        let mixed = script(&[
            (
                "https://api.github.com/start",
                302,
                &[("Location", "//Avatars.GitHubUserContent.com/u/1")],
                b"",
            ),
            (
                "https://Avatars.GitHubUserContent.com/u/1",
                200,
                &[],
                b"png",
            ),
        ]);
        assert_eq!(
            get(&mixed, "https://api.github.com/start", Some(&secret))
                .expect("case")
                .body,
            b"png"
        );
        assert_token_only_on_api(&mixed, &secret);
    }

    #[test]
    fn redirects_to_http_or_foreign_hosts_are_refused() {
        let secret = token();
        let cases: &[(&str, &str)] = &[
            (
                "https://api.github.com/start",
                "http://api.github.com/start",
            ),
            (
                "https://api.github.com/start",
                "http://evil.example/collect",
            ),
            ("https://github.com/start", "http://github.com/start"),
            ("https://api.github.com/start", "//evil.example/steal"),
            ("https://api.github.com/start", "//user:pass@evil.example/x"),
            ("https://api.github.com/start", "///evil.example/x"),
            (
                "https://api.github.com/start",
                "https://api.github.com.evil.example/x",
            ),
            ("https://github.com/start", " https://evil.example/x"),
            (
                "https://api.github.com/start",
                "https://user:pass@evil example/?access_token=pass",
            ),
        ];
        for (start, location) in cases {
            let fake = script(&[(start, 302, &[("Location", location)], b"")]);
            let error = get(&fake, start, Some(&secret)).expect_err(location);
            let message = error.to_string();
            assert!(
                matches!(error, HttpError::NotAllowed)
                    && message
                        == "refused to request a URL that is not plain HTTPS on a GitHub host"
                    && !message.contains("pass")
                    && !message.contains(location),
                "{location} -> {message}"
            );
            assert_eq!(fake.urls(), vec![(*start).to_owned()], "{location}");
            assert_token_only_on_api(&fake, &secret);
        }

        let conflicting = script(&[(
            "https://api.github.com/start",
            302,
            &[
                ("Location", "https://evil.example/first"),
                ("Location", "https://github.com/second"),
            ],
            b"",
        )]);
        assert!(matches!(
            get(&conflicting, "https://api.github.com/start", Some(&secret)),
            Err(HttpError::NotAllowed)
        ));
        assert_eq!(
            conflicting.urls(),
            vec!["https://api.github.com/start".to_owned()]
        );
        assert_token_only_on_api(&conflicting, &secret);
    }
}
