# Network and privacy

What the client sends over the network, to whom, and where that code lives.
Update this file when you change a request. Where the token may go is a
security invariant ([`AGENTS.md`](../AGENTS.md#security-invariants)).

## What is sent

Git commands are the only thing that reaches your remotes. Besides them, the
app makes HTTPS requests for author avatars, only while Settings → History →
*Show author avatars* is on (the default), and to check a GitHub token:

| Request | Sent to | Carries |
| ------- | ------- | ------- |
| Avatar of `id+login@users.noreply.github.com`, or of `cursoragent@cursor.com` | `avatars.githubusercontent.com` | The id in the address, or Cursor Agent's known id |
| Avatar of an older `login@users.noreply.github.com` | `github.com` (`/{login}.png`), then its redirect | The login |
| Commit authors, for a repository on GitHub (`upstream`, then `origin`, then the first GitHub remote) | `api.github.com` | Owner, repository and a commit hash; the token, if one is set |
| The picture the API names for a commit's author | `avatars.githubusercontent.com` | The account id in the URL the API gave |
| Avatar of every address, after the above | `gravatar.com` | The SHA-256 of the trimmed, lowercased address, never the address |
| Who a token belongs to, after a Save that stores it in the keychain, or Verify, on Settings → GitHub Auth (whatever the avatar switch says) | `api.github.com` (`/user`) | The token |

Redirects stay on `api.github.com`, `avatars.githubusercontent.com`,
`github.com`, `gravatar.com`, `www.gravatar.com` and `secure.gravatar.com`,
and the token is sent only to `api.github.com`, on a request that started
there and never left it.

When `settings.json` cannot be read or is invalid at launch, avatars start off
and none of their requests is sent: the file may have turned them off. The
switch in Settings → History turns them on for that session.

## Rate limits

Without a token, the GitHub API allows 60 requests an hour; one listing
answers up to 100 commits, and pictures are cached for a week, so the limit
is rarely reached. At the limit the app waits until `x-ratelimit-reset` (a
minute for a secondary limit without `retry-after`, ten minutes when no time
is given, never more than a day) and draws initials; that wait is not
remembered as "no avatar". Neither is the two-minute one after a request to
the API that timed out or could not connect.

## GitHub Auth (optional)

Settings → GitHub Auth takes a read-only token for private repositories and a
limit of 5,000 requests an hour. The page links to GitHub's fine-grained
token form with `contents=read`, which GitHub fills in as *Contents:
read-only* plus *Metadata: read-only*. The token is stored in Keychain
(macOS), Credential Manager (Windows) or the Secret Service (Linux), never in
`settings.json`; when no keychain answers it is used for that session only.
It can be imported from GitHub CLI (`gh auth token`) or from `GH_TOKEN` or
`GITHUB_TOKEN`. The page also lists read-only features the same token could
enable later.

## Where things are (`src/github/`)

No GUI code: every request goes through a `Transport`. `main.rs` hands the
window the real one and the system keychain. Tests pass fake ones, so
`cargo test` touches neither.

| File | What it does |
| ---- | ------------ |
| `remote.rs` | Lists the GitHub remotes, the preferred one first |
| `avatar_url.rs` | Derives the avatar URLs that need no API call |
| `http.rs` | Sends the requests and checks every redirect against the allowed hosts; the token goes only to `api.github.com`, and a body is capped at 2 MiB |
| `client.rs` | Reads the REST API |
| `resolver.rs` | Decides which URLs to try for a person |
| `token.rs` | Keeps the optional token |

The window's side (download threads, disk cache, textures) is
`src/ui/avatars.rs`; the token's page and keychain worker are
`src/ui/github_auth.rs`.
