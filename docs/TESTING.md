# Testing

Map of the test suites. Update it when what a suite covers changes. The
rules for tests are in [`AGENTS.md`](../AGENTS.md#tests); how to write one is
the `write-a-test` skill (`.agents/skills/write-a-test/SKILL.md`).

## What each suite covers

| Suite | Covers |
| --- | --- |
| `tests/git_security.rs` | Opening a repository and reading its history, a hover, a patch or what changed in the work tree run no filter, hook, textconv, diff driver or ssh command of the repository, nor a filter of a submodule, and do not write its index; a repository planted in a clone refuses every write; a switch runs no fsmonitor and never creates a branch; replace refs, grafts and an inherited shallow file hide no history; unbounded, ambiguous or unrecognized output is refused; the `safe.directory` command pastes as one word into the shells of each system. The names of the inherited `GIT_*` variables that are dropped are checked in `src/git/exec.rs`. |
| `tests/repo.rs` | `inspect`, history, whether a commit was pushed, fetch, pull and switch against real temporary repositories. |
| `tests/repo_states.rs` | Unusual repository states: worktrees, submodules, bare, shallow, SHA-256, broken `HEAD` or gitfile, odd names and subjects; and switching: a dirty file, an edit carried over, a branch open in another worktree, a name that starts with a dash, git older than 2.23; and deleting a branch: which commits are lost, only what was agreed to, one that is checked out, one with a twin in another case. |
| `tests/watch.rs` | Which changes to `.git` are reported, in a plain repository, a linked worktree, a submodule, a bare one and the reftable format; and which are not: what the client itself reads, a lock, the work tree, what is behind a symlink. |
| `tests/commit.rs` | What is not committed yet: listing it, the two halves of each change, staging one path or all, leaving without a commit, also after one made elsewhere, and the commit itself, with odd names and those Git for Windows refuses, a merge under way, a branch with no commits and a hook that refuses. |
| `tests/discover.rs`, `src/git/discover.rs` | Finding git: `CTHULHU_GIT`, `PATH`, the per-platform fallbacks, a git that is too old or does not answer, and when it is searched again; and a git whose stderr a process outside its group still holds: its output is used if it succeeded. The Windows search (`git.exe` and the Git for Windows fallbacks) is also simulated on Linux. On Windows the fake is a native `git.exe` that answers `--version`; the cases that leave a `setsid` grandchild stay on Unix. |
| `tests/git_child.rs` | The environment of a git child, the error when it cannot start, the kill when it does not end, and the background job that outlives it when it does. Its argv is checked in `tests/git_security.rs`. |
| `tests/settings_files.rs`, `src/settings.rs`, `src/settings/update.rs` | Loading and saving settings: hostile contents, symlinks, read-only folders, concurrent saves, two changes at once. |
| `src/git/proptest_tests.rs`, `src/git/author_tests.rs` | Parsers that never panic: git versions, failure classification, the graph log and its co-author trailers, and what `git status` prints. |
| `src/github/http.rs`, `src/github/token.rs` | The host allowlist and redirects, size caps, the keychain worker and `gh` import, and where the token may go. |
| `src/ui/network_tests.rs` | Avatar images, issue links and relative times, the Settings pages (GitHub Auth with `memory_keychain()`, the bundled faces, History, Shortcuts, About) and the author card, with no network and no real keychain. The avatar JSON, headers and rate limits are tested in `src/github/client.rs` and `src/github/resolver.rs`. |
| `src/ui/state_tests.rs`, `src/ui/task.rs`, `src/ui/watch.rs` | The window's state without its screens, with the workers' answers planted: what a launch asks the network and the keychain for, saves that fail or meet another window's, the banner, the result of a sync or a history load, the folder dialog, when Home reads its cards; a worker that panics or answers in parts; and when a burst of changes to `.git` is read. |
| `src/ui/app_tests.rs`, `src/ui/app_tests/commit.rs`, `src/ui/app_tests/shortcuts.rs`, `src/ui/app_tests/watch.rs`, `src/ui/app_tests/workers.rs` | The window's state machine: the startup animation and its switch, opening, failing, Home, settings that cannot be read, committing from the bar, a commit that outlasts the window and what a push made elsewhere changes, deleting a branch and the question before it, what another program does showing by itself, the shortcuts, the history worker. `app_tests.rs`, `commit.rs`, `shortcuts.rs` and `watch.rs` run on every OS, each case with a settings file of its own. `workers.rs` runs on every OS: on Windows the fake git is a native `git.exe` that starts the shell script, and `launch_shows_the_window_while_a_slow_open_runs` stays on Unix. |
| `src/ui/repo_view_tests.rs`, `src/ui/history_tests.rs` | The repository view and the history table: the menus of the branches, columns, long text, keyboard, scrolling, the branch a commit of the graph came from and the one that is lit, and which commits link to GitHub. |
| `src/ui/branch_glow.rs` | The shader of a lit branch compiles, and what it is given is as long as it expects. How it looks has no test: open the app. |
| `src/ui/home.rs`, `src/ui/settings.rs` | Home: its cards, its brand column and its banners. Settings: the folder button, the account and rate limit lines, a saved font that is not bundled, the shell preview. |
| `src/ui/shortcuts.rs` | The shortcuts: which saved keys are used, that the ones Settings accepts are read back, and what is taken out of the input. When each one waits is in `src/ui/state_tests.rs`; the dialog that changes them, the terminal and a modal, in `src/ui/app_tests/shortcuts.rs`. |
| `src/ui/shown_name.rs` | Which characters of a name are written out and which writing systems keep theirs, branches that look alike, and an author's name with another address in it. That the screens use it is in `src/ui/repo_view_tests.rs`. |
| `src/ui/widgets.rs` | What the screens share: Tab on every screen and the focus outline, the notices after a copy and after a deletion, the centered column. |
| `src/ui/icons.rs` | An interface icon is as many pixels as it is drawn on at every display scale, shrinking it skips none of its shape, and at 100 % its straight lines have no soft edge. |
| `src/ui/theme/mod.rs` | A theme's palette reaches egui whatever the system prefers, and each letter is drawn alike wherever it falls. |
| `src/ui/hover.rs`, `src/ui/changes.rs` | The commit card: relative times, issue and mail links, where a message and the name in a chip break into rows, and the cache of git reads. The changes window: its file list and the diff beside it. |
| `src/ui/commit.rs` | The commit window without git: what Commit waits for, what a box shows before git answers, what cannot be checked, how a commit ends, and that it all fits the smallest window. |
| `src/ui/diff_view.rs` | The diff viewer: both modes, the folded lines, the colors that come after the text and when they stop, its keys and Escape, links that do not open, and the excerpt of a long file. |
| `src/ui/github_auth.rs` | The GitHub token's states: typed, taken from the environment, saved, verified, removed (also in another window, in `src/ui/state_tests.rs`), and a keychain or a settings file that fails. |
| `src/windows_start.rs` | What wgpu may load on Windows: no `dxcompiler.dll`, and Vulkan only from `System32`. That a relative `CTHULHU_GIT` survives leaving the start directory is in `tests/discover.rs`. |
| `src/ui/folder_picker.rs` | The folder the dialog starts in is looked for off the UI thread, and not waited for long. |
| `src/ui/terminal_tests.rs` | The terminal: keys, mouse, colors, the view scrolled up, the shell's environment and its shutdown. Linux also sweeps the shell's session, macOS does not. |
| `src/ui/terminal_windows_tests.rs` | A real shell on Windows: a `conpty.dll` planted in the working directory and on `PATH` is not loaded, closed sessions leave no thread or handle, closing one ends what runs inside it and nothing else, and Windows PowerShell starts in a folder with brackets in its name. |

## What only a person can check

The folder dialog on each OS, and how the window looks.
