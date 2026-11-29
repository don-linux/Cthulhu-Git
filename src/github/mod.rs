//! Avatars and read-only GitHub lookups over HTTPS.
//!
//! No GUI code: requests go through a [`Transport`], which tests replace with
//! a fake, so nothing here needs the network to be tested. Requests only go
//! to GitHub and Gravatar hosts, and the optional token only to
//! `api.github.com`.

#[cfg(test)]
mod adversarial_tests;
mod avatar_url;
mod client;
mod gh;
mod http;
mod remote;
mod resolver;
mod token;

pub use avatar_url::{direct_avatar_url, gravatar_url, sha256_hex};
pub use client::{ApiError, FetchError, GitHubUser, RateLimit, authenticated_user, fetch_image};
pub use gh::{GhError, gh_cli_token};
pub use http::{HttpError, HttpResponse, MAX_BODY, Transport, UreqTransport};
pub use remote::{GitHubRepo, github_repo};
pub use resolver::{ApiStatus, AvatarQuery, AvatarResolver, Candidates, RepoContext};
pub use token::{
    Keychain, TOKEN_TEMPLATE_URL, TOKEN_VARS, Token, TokenStoreError, system_keychain,
    token_from_env,
};
