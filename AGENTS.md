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
- Touching settings, fonts or themes: update `docs/SETTINGS.md`,
  `docs/FONTS.md` and `docs/THEMES.md`.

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
  patch pass `--no-textconv` and `--no-ext-diff`. Fetch, pull and a switch
  refuse a repository without a `.git`: a clone can carry one. A read is
  allowed no protocol (`GIT_ALLOW_PROTOCOL` empty), so a partial clone cannot
  make it run `core.sshCommand`; only a `GIT_NO_LAZY_FETCH` from the user
  that git reads as false, such as `0`, allows it. An empty one does not.
- A git that does not finish is killed when its timeout ends: on Linux and
  macOS with its process group and the descendants that left it; on Windows
  with its process tree, through `taskkill`. A process whose parent already
  exited is out of that tree, and Job Objects, which would hold it, need
  `unsafe`.
- Git output, HTTP bodies and images are capped in size.
- The settings file is never corrupted, never overwritten after a failed
  load, and never written through a symlink.

## Tests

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
  git command's environment.
  - `CthulhuApp::new` builds the system keychain. A test of the whole window
    never sets `github_token_in_keyring` and never presses Save with readable
    settings, or Remove. `GitHubAuth` tests pass `memory_keychain()`.
  - The `gh` import still tries the fixed install paths. A test puts its fake
    `gh` first in the `PATH` it injects, so the real `gh` never runs.
  - A test never types into the login shell of whoever runs the tests: its
    startup files can print anything, and zsh with none drops the first key
    typed. The terminal's own tests pass `plain_sh()` (`env -u ENV --
    /bin/sh`); a test of another screen starts `terminal::begin_test_shell`,
    a `/bin/sh` that prints a prompt and waits. Only two kinds of test start
    the user's shell, with an empty `HOME`, and type nothing into it: the
    window tests that show the real terminal (`app_tests/workers.rs`), and
    `relative_shell_does_not_execute_a_planted_binary`.
- `unsafe` is forbidden in tests too, so `env::set_var` is unavailable. The
  test binary re-executes itself (`--exact` with the full test path, the child
  `#[ignore]`d with the name of its parent) only to isolate an inherited
  environment or a working directory:
  - an inherited `GIT_DIR` or hostile `GIT_*` variables
    (`tests/repo.rs`, `tests/git_security.rs`);
  - a relative `CTHULHU_GIT` resolved against the start directory, and a fake
    git that starts its own session (`tests/discover.rs`);
  - a parent `GIT_NO_LAZY_FETCH` value (`tests/git_child.rs`);
  - a relative shell path resolved against the start directory
    (`src/ui/terminal.rs`);
  - the window with a git named by `CTHULHU_GIT` or `PATH` and a `HOME` of its
    own (`src/ui/app_tests/workers.rs`).
- A fixture that runs git does not read the `~/.gitconfig`, the hooks or the
  inherited `GIT_*` variables of whoever runs the tests. Integration fixtures
  go through `tests/common/mod.rs` (`isolate`, `hermetic_git`); a repository
  the window's own git opens sets its own `core.hooksPath` and
  `core.attributesFile`. What the client must withstand from the user's
  config is tested by putting it in the repository's config, which the
  client reads.
- Fixtures run on the declared minimum, git 2.15: `git init` plus
  `symbolic-ref HEAD`, never `init -b`, and `checkout`, never `switch`.
- A script a test runs (a fake git or `gh`, a hook, a shell) is planted with
  `write_executable` (`tests/common/executable.rs`). Written by the test
  process itself, it fails now and then with `ETXTBSY` under `cargo test`.
- Integration fixtures live in `tests/common/mod.rs` and `tests/repo.rs`, UI
  fixtures shared by several screens in `src/ui/test_support.rs`. A suite is
  named for what it tests, never for the technique.
- Anything that can hang waits for its condition with `recv_timeout` or a
  bounded poll, and a fake sleeps only briefly. Never assert on wall-clock
  speed. CI rejects an `assert…elapsed()` on one line and misses one that
  rustfmt wraps; a bounded poll may assert its own deadline.
- Proptest: `prop_assert!`, 64 cases by default (`.cargo/config.toml`),
  `PROPTEST_CASES=N` to change it. Failures are not saved to a file: add the
  case proptest prints as a named row.
- egui_kittest: find widgets with `query_all_by_role_and_label` and click with
  `click_accesskit`. `run()` stops after a few steps; use `step()` while a
  spinner is up. A history branch tag is a `Role::Button` with a `toggled`
  state, not a label.
- A new text with an uncommon glyph is checked by the two
  `every_interface_face_draws_*` tests, which draw it with every bundled face.

### What each suite covers

| Suite | Covers |
| --- | --- |
| `tests/git_security.rs` | Opening a repository and reading its history, a hover or a patch run no clean filter, hook, textconv or ssh command of the repository; a repository planted in a clone refuses every write; a switch runs no fsmonitor and never creates a branch; replace refs, grafts and an inherited shallow file hide no history; unbounded, ambiguous or unrecognized output is refused. The names of the inherited `GIT_*` variables that are dropped are checked in `src/git/exec.rs`. |
| `tests/repo.rs` | `inspect`, history, fetch, pull and switch against real temporary repositories. |
| `tests/repo_states.rs` | Unusual repository states: worktrees, submodules, bare, shallow, SHA-256, broken `HEAD` or gitfile, odd names and subjects; and switching: a dirty file, an edit carried over, a branch open in another worktree, a name that starts with a dash, git older than 2.23. |
| `tests/discover.rs`, `src/git/discover.rs` | Finding git: `CTHULHU_GIT`, `PATH`, the per-platform fallbacks, a git that is too old or does not answer; and a git whose stderr a process outside its group still holds: its output is used if it succeeded. |
| `tests/git_child.rs` | The argv and environment of a git child, the error when it cannot start, the kill when it does not end. |
| `tests/settings_files.rs`, `src/settings.rs` | Loading and saving settings: hostile contents, symlinks, read-only folders, concurrent saves. |
| `src/git/proptest_tests.rs`, `src/git/author_tests.rs` | Parsers that never panic: git versions, short OIDs, failure classification, the graph log and its co-author trailers. |
| `src/github/http.rs`, `src/github/token.rs` | The host allowlist and redirects, size caps, the keychain worker and `gh` import, and where the token may go. |
| `src/ui/network_tests.rs` | Avatar images, issue links and relative times, the Settings pages (GitHub Auth with `memory_keychain()`, the bundled faces, History, About) and the author card, with no network and no real keychain. The avatar JSON, headers and rate limits are tested in `src/github/client.rs` and `src/github/resolver.rs`. |
| `src/ui/app_tests.rs`, `src/ui/app_tests/workers.rs` | The window's state machine: opening, failing, Home, settings that cannot be read, the history worker. `app_tests.rs` runs on every OS, each case with a settings file of its own; `workers.rs` is Unix only, because its fake git is a shell script. |
| `src/ui/repo_view_tests.rs`, `src/ui/history_tests.rs` | The repository view and the history table: columns, long text, keyboard, scrolling. |
| `src/ui/terminal.rs` | The terminal: keys, mouse, colors, the shell's environment and its shutdown. Windows stops the shell's tree with `taskkill`; Linux also sweeps the shell's session, macOS does not. |

Some things only a person can check: the folder dialog on each OS, and how
the window looks.
