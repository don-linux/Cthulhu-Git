---
name: write-a-test
description: Use before writing, rewriting or moving a test in Cthulhu Git, and whenever a test needs a fake git or gh, a shell, the keychain, an inherited environment or working directory, egui_kittest or proptest. Says where the test goes and how to build it without touching the machine of whoever runs it.
---

# Write a test

The limits are in `AGENTS.md` → Tests. This is how to meet them.

## 1. Find where it goes

1. Read the suite map in `docs/TESTING.md` and open the suite that covers
   the behavior.
2. Look for a `const` table of cases there that already exercises it, and add
   a row. Every assertion message carries `{case:?}`.
3. Write a new test only when no table fits, and only if it reproduces a bug
   the current suite would miss.

## 2. Prove it tests what its name says

1. Run the test against the real code: it passes.
2. Sabotage what the name promises (drop the flag, skip the check, return
   early) and run it again: it fails, and the message names the case.
3. Undo the sabotage. Never weaken the assertion instead.

What the test plants sits where the product looks for it: a hook in the hooks
path the repository uses, a setting in the repository's config, a fake git
where discovery searches.

## 3. Fixtures

- Integration tests: `tests/common/mod.rs`. `TempRepo::in_scratch(…)
  .on_main(…)` builds a repository; `isolate` and `hermetic_git()` keep the
  runner's `~/.gitconfig`, hooks and inherited `GIT_*` out of the fixture's
  git. More repository setups live in `tests/repo.rs`.
- UI tests: `src/ui/test_support.rs`, shared by every screen.
- Git 2.15 is the floor: `git init` then `symbolic-ref HEAD refs/heads/main`,
  and `checkout`. CI rejects `init -b` and `switch` in fixtures.
- A repository the window's own git opens sets its own `core.hooksPath` and
  `core.attributesFile`.
- What the client must withstand from the user's config goes in the
  repository's config, which the client reads.
- A script the test runs (fake git or `gh`, hook, shell) is planted with
  `write_executable` (`tests/common/executable.rs`). `fs::write` plus `chmod`
  fails now and then with `ETXTBSY` under `cargo test`.

## 4. Keep off the runner's machine

- **Settings**: each case gets a settings file in a temporary folder of its
  own.
- **Network**: a fake `Transport`. `Offline` (`src/ui/test_support.rs`)
  refuses every request.
- **Keychain**: `memory_keychain()` or `keychain_that_answers()`
  (`src/ui/github_auth.rs`).
- **The whole window**: `CthulhuApp::new` takes both from its caller. Pass
  `AvatarService::disabled()` and `github_auth::tests::offline()`, as
  `AppSettings::harness` (`src/ui/app_tests.rs`) does.
- **`gh`**: the import still tries the fixed install paths. Put the fake `gh`
  first in the `PATH` the test injects, so the real one never runs.
- **Shell**: never type into the login shell of whoever runs the tests. Its
  startup files can print anything, and zsh with none drops the first key
  typed.
  - The terminal's own tests pass `plain_sh()` (`env -u ENV -- /bin/sh`).
  - A test of another screen starts `terminal::begin_test_shell`, a `/bin/sh`
    that prints a prompt and waits.
  - Only two kinds of test start the user's shell, with an empty `HOME`, and
    type nothing into it: the window tests that show the real terminal
    (`src/ui/app_tests/workers.rs`) and
    `relative_shell_does_not_execute_a_planted_binary`.

## 5. Isolate an inherited environment or working directory

`env::set_var` is `unsafe` in edition 2024, and `unsafe` is forbidden. When
the behavior depends on what the process itself inherited (a variable, the
start directory), the test re-executes its own binary:

1. The parent test builds a `Command` on `std::env::current_exe()` (with
   `#[expect(clippy::disallowed_methods, reason = "this program is not git;
   …")]`), passes `--exact <full test path> --include-ignored --nocapture
   --test-threads=1`, sets the environment or `current_dir` on the command,
   passes what it expects through a variable of its own, and checks the run
   with `assert_child_ok` (`tests/common/child.rs`).
2. The child is `#[test] #[ignore = "helper run by <parent test name>"]`. It
   reads the expectation and asserts.

The full test path is the function name in an integration test, and the
module path in the lib or the bin
(`ui::terminal::tests::child_relative_shell_does_not_execute_a_planted_binary`).
Copy the closest existing one:

| Isolates | Where |
| --- | --- |
| An inherited `GIT_DIR`, hostile `GIT_*` variables | `tests/repo.rs`, `tests/git_security.rs` |
| A relative `CTHULHU_GIT` resolved against the start directory; a fake git that starts its own session | `tests/discover.rs` |
| A parent `GIT_NO_LAZY_FETCH` or `SSH_ASKPASS_REQUIRE` value | `tests/git_child.rs` |
| A relative shell path resolved against the start directory | `src/ui/terminal_tests.rs` |
| The window with a git named by `CTHULHU_GIT` or `PATH` and a `HOME` of its own | `src/ui/app_tests/workers.rs` |

Use it for nothing else: everything else is injected (settings path,
transport, `SecretStore`, `DiscoverInputs`, the git command's environment).

## 6. Waiting

Anything that can hang waits for its condition with `recv_timeout` or a
bounded poll, and a fake sleeps only briefly. Never assert on wall-clock
speed: CI rejects an `assert…elapsed()` on one line and misses one that
rustfmt wraps. A bounded poll may assert its own deadline.

## 7. egui_kittest

- Find widgets with `query_all_by_role_and_label`; click with
  `click_accesskit`.
- `run()` stops after a few steps. A spinner repaints forever, so use
  `step()` while one is up (opening a repository shows one).
- A history branch tag is a `Role::Button` with a `toggled` state, not a
  label.
- Assert what the window names and does, never pixel positions or mesh
  vertices.

## 8. proptest

- `prop_assert!`, not `assert!`.
- 64 cases by default (`.cargo/config.toml`); `PROPTEST_CASES=N cargo test …`
  runs more.
- Failures are not saved to a file. Add the case proptest prints as a named
  row of the parser's table.

## 9. Text with an uncommon glyph

`every_interface_face_draws_every_settings_page` (`src/ui/network_tests.rs`)
and `every_interface_face_draws_the_repository` (`src/ui/history_tests.rs`)
draw every screen with every bundled face. New text on those screens is
checked by them; text elsewhere needs a screen they draw.

## 10. Before finishing

Run `cargo test --locked` and `cargo clippy --locked --all-targets -- -D
warnings`. If what a suite covers changed, update its row in
`docs/TESTING.md`.
