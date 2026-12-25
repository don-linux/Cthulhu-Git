//! Avatars and read-only GitHub lookups over HTTPS.
//!
//! No GUI code: requests go through a [`Transport`], which tests replace with
//! a fake, so nothing here needs the network to be tested. Requests only go
//! to GitHub and Gravatar hosts, and the optional token only to
//! `api.github.com`. Every request and what it carries: `docs/NETWORK.md`.

mod avatar_url;
mod client;
mod http;
mod remote;
mod resolver;
mod token;

pub use avatar_url::sha256_hex;
pub use client::{ApiError, FetchError, GitHubUser, RateLimit, authenticated_user, fetch_image};
pub use http::{HttpError, HttpResponse, MAX_BODY, Transport, UreqTransport};
pub use remote::{GitHubRemote, GitHubRepo, github_remotes};
pub use resolver::{ApiStatus, AvatarQuery, AvatarResolver, RepoContext};
pub use token::{
    Keychain, SecretStore, SystemKeychain, TOKEN_TEMPLATE_URL, Token, TokenError, gh_cli_token,
    token_from_env,
};
