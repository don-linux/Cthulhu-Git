# Cthulhu Git

Desktop Git client in Rust (edition 2024) with egui/eframe. It runs the
system `git` as a child process (no libgit2). One package, two crates:

- **lib** (`src/lib.rs`): `git/` (process execution, parsing, graph layout),
  `github/` (HTTPS through ureq, token in the system keychain), `settings.rs`.
  Nothing in the lib depends on egui.
- **bin** (`src/main.rs`, `src/ui/`): the window, built on egui.

## Commands

```bash
cargo fmt --all
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo deny --locked check licenses bans sources
cargo shear --locked
```

CI runs them (`cargo fmt --check` instead of `--all`), and clippy and
`cargo test` on Linux, macOS and Windows.

## Code rules

- `unsafe` is forbidden (`[lints.rust]`). Edition 2024 makes `env::set_var`
  unsafe, so code takes its environment as an argument instead of changing
  the process's.
- No `unwrap`/`expect` outside tests unless the failure is impossible; then
  say why. Silence a lint with `#[expect(lint, reason = "…")]`, never a bare
  `allow`.
- Every git child is built in `git::exec`. `Command::new` is denied
  everywhere else (`clippy.toml`); another program needs
  `#[expect(clippy::disallowed_methods, reason = "…")]`.
- Errors: a typed enum, never `Result<_, String>`; a new one derives
  `thiserror`. Keep the messages stable: the window shows them.
- Do not add a dependency without asking. Prefer std and what `Cargo.lock`
  already holds. Cargo skips versions published less than a week ago;
  `.cargo/config.toml` says how to take an urgent fix.
- Inject a dependency (settings path, HTTP transport, secret store, git,
  shell, environment) instead of adding a test-only hook to production code.
- Prefer deleting or merging code over adding a layer.
- Comments explain *why*. They do not narrate history or past bugs. A
  comment that no longer matches the code is a bug: fix it in the change
  that makes it false.

## Docs

Read the doc of an area before changing it. A change that makes a doc false
updates it in the same commit.

| Doc | Covers |
| --- | --- |
| `docs/UI.md` | What the window shows; its screens, workers, and how a repository opens |
| `docs/GIT.md` | Finding and running git, reading a repository and its history |
| `docs/NETWORK.md` | Every HTTPS request, its host and what it carries; GitHub Auth; `src/github/` |
| `docs/SETTINGS.md` | The settings file and how to add a setting |
| `docs/THEMES.md`, `docs/FONTS.md`, `docs/ICONS.md` | Colors, bundled faces and their licenses, icons |
| `docs/LIMITS.md` | What the client does not do, and where it stops on purpose |
| `docs/UPGRADES-LOCKED.md` | What waits for a release of a dependency: held versions, the copies in `vendor/`, and how to unlock each |
| `docs/TESTING.md` | What each test suite covers |
| `docs/HOW-TO-CHANGELOG.md` | Release notes and cutting a release |
| `SECURITY.md` | How to report a vulnerability; the promises in short |

Recipes are skills in `.agents/skills/` (`.claude/skills` links there):
`write-a-test` and `check-other-targets`. `rust-best-practices`, `rust-review`
and `rust-port` are the ones of
[BeautifulRust](https://github.com/morganlinton/BeautifulRust) 1.6.0 (commit
`3557764`), copied without their evals. Do not edit them: an update copies
them again. Where they disagree with this file, this file wins.

## Security invariants

Each one has tests. Keep them; a change that breaks one is a bug in the
change, not in the test.

- The GitHub token is sent only to `api.github.com`, over HTTPS, on a request
  that started there: never to the avatar CDN, and never once a redirect has
  gone to another host, even if a later one comes back.
- The token never appears in a log, an error message, `settings.json` or the
  accessibility tree. The client wipes its own copies before it frees them:
  the typed token once saved or removed, `gh`'s output and the keychain's
  answer. egui keeps short-lived copies of what is typed or pasted (the key
  and paste events, the field's text each frame, its undo history, and the
  buffers the field's own text leaves behind as it grows), and frees them
  without wiping. The `Authorization` header built for each API request, and
  ureq's copies of it, are freed without wiping too. No logger is installed:
  ureq-proto logs what it sends, the token included, at TRACE. Whoever adds
  one keeps `ureq_proto` below that level.
- Inherited `GIT_*` variables are scrubbed from every git child, except the
  SSH and askpass ones.
- Repository config never runs code on a read. Every git child except
  `git --version` gets the hardened prefix (`--no-optional-locks`,
  `--no-pager`, `--no-replace-objects`, `core.fsmonitor` off,
  `log.showSignature` off, `log.diffMerges` separate), and reads that print a
  patch pass `--no-textconv` and `--no-ext-diff`. A read of the work tree
  turns off every `filter.*` the config names, is refused when one cannot be
  turned off, and stays out of submodules. Staging, a commit, fetch, pull, a
  switch and deleting a branch refuse a repository without a `.git`: a clone
  can carry one. A read is allowed no protocol (`GIT_ALLOW_PROTOCOL` empty),
  so a partial clone cannot make it run `core.sshCommand`; only a
  `GIT_NO_LAZY_FETCH` from the user that git reads as false, such as `0`,
  allows it. An empty one does not.
- A git that does not finish is killed when its timeout ends: on Linux and
  macOS with its process group and the descendants that left it; on Windows
  with a Job Object assigned at spawn, which still holds a process whose
  parent already exited. `taskkill` walks the tree only when that job cannot
  be created or assigned.
- Git output, HTTP bodies and images are capped in size.
- The settings file is never corrupted, never overwritten after a failed
  load, and never written through a symlink.

## Tests

How to write one, step by step: the `write-a-test` skill. Which suite covers
what: [`docs/TESTING.md`](docs/TESTING.md).

- Before writing a test, look for one that already covers the behavior and
  add a row to its table: a `const` array of cases, with `{case:?}` in every
  assertion message. Tables of cases are the house style.
- A new test must reproduce a bug the current suite would miss. A test fails
  when the client breaks, not when a dependency changes: do not test std,
  serde, git itself, a derived impl, or a constant against its own literal.
  Do not assert pixel positions or mesh vertices.
- A rewritten test must fail with a sabotage of what its name promises and
  pass with the real code. What a test plants must sit where the product
  looks for it.
- Never weaken an assertion, or `#[ignore]` a failing test, to make it pass.
  A failing security test is a finding: fix the code. Never delete the only
  test of a security invariant; merge it into another as a row.
- Never read or write the real settings file, the real keychain or the
  network, and never change the process environment or working directory.
  Inject them: settings path, transport, `SecretStore`, `DiscoverInputs`, the
  git command's environment. A test of the whole window never touches the
  system keychain, a fake `gh` goes first in the `PATH` the test injects, and
  no test types into the login shell of whoever runs the tests.
- `unsafe` is forbidden in tests too, so `env::set_var` is unavailable. A
  test re-executes its own binary only to isolate an inherited environment
  or a working directory.
- A fixture that runs git does not read the `~/.gitconfig`, the hooks or the
  inherited `GIT_*` variables of whoever runs the tests, and runs on the
  declared minimum, git 2.15: `git init` plus `symbolic-ref HEAD`, never
  `init -b`, and `checkout`, never `switch`.
- A script a test runs (a fake git or `gh`, a hook, a shell) is planted with
  `write_executable` (`tests/common/executable.rs`).
- Integration fixtures live in `tests/common/mod.rs` and `tests/repo.rs`, UI
  fixtures shared by several screens in `src/ui/test_support.rs`. A suite is
  named for what it tests, never for the technique.
- Anything that can hang waits for its condition with `recv_timeout` or a
  bounded poll. Never assert on wall-clock speed.
- Proptest failures are not saved to a file: add the case proptest prints as
  a named row.
