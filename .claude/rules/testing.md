---
paths:
  - "tests/**"
  - "src/**/*_tests.rs"
---

# Test rules for this repo

## Keep the suite lean

- Before writing a test, search for one that already covers the behavior and add
  a row to its table (`const` array of cases, `{case:?}` in every assert message).
- A new test must reproduce a bug the current suite would miss. Otherwise it is
  not added.
- Do not test std, serde, git itself, a derived impl, or a constant against its
  own literal. Do not assert pixel positions or mesh vertices.
- "One assertion per test" from the rust-best-practices skill does not apply here:
  table-driven tests with many rows are the house style.
- A refactor must not grow net test lines.

## Never

- Weaken an assertion, or `#[ignore]` a failing test, to make it pass. A failing
  security test is a finding: fix the code.
- Delete a test that is the only guard of a security invariant (token reaches
  only `api.github.com`; token never in logs/errors/settings/accessibility tree;
  `GIT_*` scrubbing; repository config never runs on reads; argv hardening
  prefix; timeouts kill the process group; output and body size caps; settings
  never corrupted or written through a symlink). Merge it instead.
- Touch the real keychain, the network, `Settings::default_path()`, or the
  process environment / working directory. Inject them: settings path, transport,
  credential store, `DiscoverInputs`, git command environment.

## Mechanics

- `unsafe` is forbidden in tests too, so `env::set_var` is unavailable. When a
  case truly needs a hostile inherited environment, re-exec the test binary
  (`--exact` with the full module path).
- Integration fixtures live in `tests/common/mod.rs` and `tests/repo.rs`, UI
  fixtures shared by several screens in `src/ui/test_support.rs`. A suite is
  named for what it tests, never for the technique.
- Anything that can hang uses `recv_timeout` and a fake that sleeps briefly.
  Never assert on wall-clock speed.
- Proptest: `prop_assert!`, default 64 cases (`.cargo/config.toml`), override
  with `PROPTEST_CASES=N`.
- egui_kittest: prefer `query_all_by_role_and_label` and `click_accesskit`.
  `run()` stops after a few steps; use `step()` while a spinner is up.
