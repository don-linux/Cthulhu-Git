# Cthulhu Git

A small desktop Git client written in Rust with [egui/eframe](https://github.com/emilk/egui) 0.37.
It uses the Git installed on the machine. Open a repository with the system
folder dialog or from the recent list to see its current branch, latest
commit and commit history.

Fetch, fast-forward pull and switching the local branch are available, and
a commit's changes open as a diff. There is no commit, push or stage yet.

## Requirements

- [rustup](https://rustup.rs). The toolchain is pinned to Rust **1.100.0** in
  `rust-toolchain.toml`, so the first `cargo` command installs it automatically.
  `rust-version` in `Cargo.toml` is 1.100 too.
- Git **2.15 or newer** on the machine (the app never bundles Git).
- Linux only: the usual libraries for an OpenGL window on X11 or Wayland.
  On Debian/Ubuntu:

  ```bash
  sudo apt install libxkbcommon-x11-0 libgl1 libegl1 libxcursor1 libxrandr2 libxi6 libx11-xcb1 libgl1-mesa-dri
  ```

- Linux only, for the folder dialog: an XDG Desktop Portal backend
  (`xdg-desktop-portal-gtk`, `-gnome` or `-kde`, installed by every mainstream
  desktop) or, as a fallback, `zenity`.

## Build and run

```bash
cargo run                            # last repository, or the home screen
cargo run -- /path/to/a/repository   # open this folder instead
cargo build --release                # binary in target/release/cthulhu-git
```

To use a specific Git executable instead of searching for one:

```bash
CTHULHU_GIT=/opt/git/bin/git cargo run -- ~/src/project
```

## What the window shows

**Home screen.** The logo, the version and **Settings** sit with **Open
repository…**, which opens the system folder dialog (File Explorer on
Windows, Finder on macOS, the desktop's own dialog through the XDG Desktop
Portal on Linux). The ten most recent repositories sit in a grid of
fixed-size cards, newest first. A card shows the folder name, the path, the
current branch, whether that branch is ahead of or behind its upstream, and
the subject and time of the latest commit. Any folder inside a repository
works; its root is what gets remembered.

**Repository view.**

| Where | What | Example |
| ----- | ---- | ------- |
| Top bar, left | Panel button that hides or shows the branches sidebar; the choice is remembered | |
| Top bar, centered | Repository name (name of the root folder; hover for the full path) | `cthulhu-demo` |
| Top bar, right | Panel button that hides or shows the commit sidebar; the choice is remembered | |
| Left sidebar | Local branches with a checkbox each; checked branches are drawn in the graph | `main · 12 commits · origin/main · in sync` |
| Middle | Commit history as a table: **Branch**, **Graph**, **Commit Hash**, **Commit Message**, **Author** | `main │ ● │ 21de8d4a3b7c │ Rise from the sea │ (AV) Ada Voss` |
| Right sidebar | The commit chosen in the history, else the latest one: hash, author and co-authors with their avatars, date, message, branches, tags and file stats. **View changes** lists its files and shows each one's diff. The terminal sits beneath it | |
| Bottom bar, left | House, folder (the system folder dialog) and Settings buttons | |
| Bottom bar | Current branch, next to a branch icon, with Fetch and Pull | `main`, `main (no commits yet)` or `Detached HEAD at 21de8d4a3b7c` |
| Bottom bar, right | Terminal button. Showing the terminal also opens the right sidebar | |

**The terminal.** Clicking it gives it the keyboard. Tab, the arrows and
Escape then go to the shell, so completion, history and vim work; Ctrl+Tab
and Ctrl+Shift+Tab move focus back to the rest of the window. The shell gets
`TERM=xterm-256color` and `COLORTERM=truecolor`. Closing the repository or
the app stops the shell and the jobs it started, also those run with `nohup`
or `setsid`; the app waits up to two seconds for that before it exits. Jobs
that outlive an `exit` in the shell keep running, as in any other terminal.

**The history table.** Every column title starts exactly where that column's
content starts. Each column has its own width, saved as a share of the
history panel, and its own minimum; drag the divider at a column's right edge
to resize only that column, and double-click it to restore that column. When
the columns are wider than the panel, the table scrolls sideways. The Author
column shows the author's avatar, then up to two co-authors from
`Co-authored-by:` trailers stacked beside it (`+N` for more), then the names.
Resting the pointer on a commit's Author cell opens a card like VS Code's
Source Control Graph hover (it stays open while the pointer moves into the
card): avatar, author with a mail link when the address is a plain
`local@domain`, relative and exact date, co-authors, the message up to
16 KiB (`#123`, `GH-123` and `owner/repo#123` linked when the repository is on
GitHub), the branches and tags on that commit, the files changed with
insertions and deletions, the full hash (a click copies it), and Open on
GitHub when a GitHub remote was found. Clicking a commit's hash or message
shows that commit in the right sidebar; double-clicking the hash copies it.

Hashes show 12 hex digits, the Linux kernel convention: short, yet unique
in practice even in very large histories. The history lists the latest 1000
commits and says so when there are more.

**Which screen opens on launch:**

1. A folder passed on the command line (the Linux desktop entry passes one
   with `%f`). An argument that starts with `-`, such as Finder's `-psn_…`,
   is ignored.
2. Otherwise, the last repository opened. Going Home does not forget it.
3. Otherwise (first launch, or the last repository was moved or deleted),
   the home screen. A failed reopen is shown as an error and forgotten.

Errors (Git not found or too slow to answer, too old, not a folder, not a
repository, repository owned by another user, unreadable settings) appear in a
red panel.

## Settings

Stored as JSON in the per-user config folder of each OS, resolved with the
[`directories`](https://crates.io/crates/directories) crate:

| OS | File |
| -- | ---- |
| Linux | `$XDG_CONFIG_HOME/cthulhu-git/settings.json` (default `~/.config/cthulhu-git/settings.json`) |
| macOS | `~/Library/Application Support/io.github.don-linux.cthulhu-git/settings.json` |
| Windows | `%APPDATA%\don-linux\cthulhu-git\config\settings.json` |

It holds the theme, the last repository, the recent repositories, which
sidebars are hidden, the interface font, the terminal font, the history
column widths, whether
author avatars are downloaded, and whether a GitHub token sits in the system
keychain (never the token itself). It is rewritten atomically on every change,
readable only by you on Linux and macOS. A file that could not be read at
startup is left as it is for the rest of the session.
How to add a setting: [docs/SETTINGS.md](docs/SETTINGS.md).

## Network and privacy

Git commands are the only thing that reaches your remotes. Besides them, the
app makes HTTPS requests for author avatars, and only while Settings → History
→ *Show author avatars* is on (the default):

| Request | Sent to | Carries |
| ------- | ------- | ------- |
| Avatar of `id+login@users.noreply.github.com`, or of `cursoragent@cursor.com` | `avatars.githubusercontent.com` | The id in the address, or Cursor Agent's known id |
| Avatar of an older `login@users.noreply.github.com` | `github.com` (`/{login}.png`), then its redirect | The login |
| Commit authors, for a repository on GitHub (`upstream`, then `origin`, then the first GitHub remote) | `api.github.com` | Owner, repository and a commit hash; the token, if one is set |
| Avatar of every address, after the above | `gravatar.com` | The SHA-256 of the trimmed, lowercased address, never the address |

Redirects stay on `api.github.com`, `avatars.githubusercontent.com`,
`github.com`, `gravatar.com`, `www.gravatar.com` and `secure.gravatar.com`,
and the token is sent only to `api.github.com`. Without a token, the GitHub
API allows 60 requests an hour; one listing answers up to 100 commits, and
pictures are cached for a week, so the limit is rarely reached. At the limit
the app waits until `x-ratelimit-reset` (a minute for a secondary limit
without `retry-after`, ten minutes when no time is given) and draws initials;
that wait is not remembered as "no avatar".

**GitHub Auth (optional).** Settings → GitHub Auth takes a read-only token for
private repositories and a limit of 5,000 requests an hour. The page links to
GitHub's fine-grained token form with `contents=read`, which GitHub fills in
as *Contents: read-only* plus *Metadata: read-only*. The token is stored in
Keychain (macOS), Credential Manager (Windows) or the Secret Service (Linux),
never in `settings.json`; when no keychain answers, or the settings file
could not be read at startup, it is used for that session only. It can be imported from GitHub CLI (`gh auth token`) or from
`GH_TOKEN` or `GITHUB_TOKEN`. The page also lists read-only features the same
token could enable later.

## Themes

Colors come from a theme: a palette of named roles (`text`, `text_muted`,
`accent`, `hash`…) that is turned into egui's visuals in one place. Views
never use literal colors. One dark theme ships; there is no theme picker yet.
How to add a theme: [docs/THEMES.md](docs/THEMES.md).

## Fonts

The interface and terminal faces are compiled into the app and chosen in
Settings → Appearance and Settings → Terminal. Noto Color Emoji is bundled
too, so every emoji, every gitmoji among them, is drawn in color and looks
the same on every system. A character no bundled face has, such as Chinese,
Japanese or Korean text, is drawn with the system's fonts. The catalog and
the licenses are in [docs/FONTS.md](docs/FONTS.md).

## How the Git layer works

The code lives in `src/git/` and has no GUI dependency, so it is tested
headless.

**Finding Git** (`discover.rs`). The first candidate that exists, is
executable and answers `git --version` with 2.15+ wins. A candidate that fails
does not stop the search.

1. `CTHULHU_GIT`, if set. If it does not point to an executable file, that is
   reported as an error instead of silently falling back. A relative path,
   even a bare name such as `git`, names the file in the folder the app was
   started from, never one on `PATH` or inside the opened repository.
   `--version` must answer within a quarter of a second or that candidate is
   skipped. A pre-release such as `2.15.0-rc0` does not meet the 2.15.0 floor;
   vendor suffixes (`.windows.1`, `.vfs`, Apple Git) do.
2. Every absolute directory in `PATH`, looking for `git` (`git.exe` on
   Windows; `git.cmd`/`git.bat` are never used because they need a shell).
   Relative and empty `PATH` entries are skipped so a repository cannot plant
   its own `git.exe` in the current directory. On Windows the quotes around
   an entry are dropped first, so a quoted absolute directory is still
   searched. On macOS, `/usr/bin/git` on `PATH` is skipped here (see the next
   step).
3. Known install locations, for GUI apps that start with a minimal `PATH`:
   - Linux: `/usr/bin/git`, `/usr/local/bin/git`
   - macOS: `/opt/homebrew/bin/git`, `/usr/local/bin/git`,
     `/opt/local/bin/git` (MacPorts), then the Command Line Tools or Xcode
     `git` when that file exists. `/usr/bin/git` is the Xcode stub that opens
     the installer, so it is tried only after one of those developer copies
     is present, or when the folder `xcode-select -s` chose has a `git`, such
     as an Xcode under another name.
   - Windows: `%ProgramFiles%\Git\cmd\git.exe`, `%ProgramFiles%\Git\bin\git.exe`,
     `%ProgramFiles(x86)%\Git\cmd\git.exe`,
     `%LOCALAPPDATA%\Programs\Git\cmd\git.exe`, `%USERPROFILE%\scoop\shims\git.exe`,
     `%ProgramW6432%\Git\cmd\git.exe`, `%ProgramData%\chocolatey\bin\git.exe`

The window keeps the Git it found for every later open, the recent cards and
About. It searches again only when that Git can no longer start, for example
after it was moved or uninstalled.

**Running Git** (`exec.rs`). Every invocation goes through one helper:

- arguments are passed as argv, never through a shell;
- `--no-optional-locks`, `--no-pager`, `--no-replace-objects`,
  `core.fsmonitor=` (empty, off), and `GIT_TERMINAL_PROMPT=0` so Git does not wait
  for input or follow replace refs. Optional locks are skipped; a fast-forward
  pull still updates the index and working tree;
- `LC_ALL=C` so the messages the app matches on stay in English, and
  `GIT_NO_LAZY_FETCH=1`, unless you set it, so a read does not download a
  missing object of a partial clone;
- every inherited `GIT_*` variable is removed, except `GIT_SSH`,
  `GIT_SSH_COMMAND`, `GIT_SSH_VARIANT`, and `GIT_ASKPASS`. A fixed list cannot
  cover `GIT_EXEC_PATH` or `GIT_CONFIG_KEY_<n>`. On Windows the names match
  whatever their case, as Git for Windows reads them. `SSH_AUTH_SOCK` and
  `HOME` stay. Launching the app from a hook cannot redirect it to another
  repository, choose `core.sshCommand`, or run a planted `git-remote-*`;
- `PATH` stays without its empty and relative entries, so `ssh`, a credential
  helper or `gpg` is never looked up in the repository. On macOS, Homebrew's
  `/opt/homebrew/bin` and `/usr/local/bin` are appended when they exist;
- stdout and stderr are capped at 8 MiB. `git --version` is killed after
  250 ms, reads after 60 s, and fetch, pull or a switch after 3 minutes. On
  Linux and macOS the limit signals the whole process group, so a helper git
  spawned does not keep the pipe open;
- on Windows the process is created with `CREATE_NO_WINDOW` so no console
  flashes.

Git's `safe.directory` protection is respected: a repository owned by another
user produces an error that includes the
`git config --global --add safe.directory <root>` command to trust it. The
path is quoted only when Git would quote it, so a plain `C:/x/repo` stays
bare for `cmd.exe`, which keeps single quotes as part of the path.
"not a git repository" is matched only when it is the primary fatal, so a
path that merely contains those words is not mistyped. Git 2.15's capital
"Not a git repository" counts too.

**Reading the repository** (`repo.rs`). `git rev-parse --show-toplevel` gives
the root (normalized with `dunce`, which also removes Windows `\\?\` prefixes
and converts `C:/...` paths). Only the newline Git itself added is stripped,
so a directory whose name ends in CR or LF keeps that byte. A bare repository
uses `--absolute-git-dir` instead. The branch, detached HEAD or unborn branch
comes from `git symbolic-ref` and `git rev-parse`, not from `git status`:
status refreshes the index and would run clean and process filters planted in
the repository.

**Reading the history** (`graph.rs`, `log.rs`). One
`git log --date-order -z --encoding=UTF-8 --format=%H%x1f%P%x1f%aN<%aE>%an<%ae>%x1f%s%x1e%(trailers:only,unfold) --no-color --max-count=1001 <tips> --`
call gives the hash, parents, author after `.mailmap` (`%aN`, `%aE`) and as
recorded (`%an`, `%ae`), summary and trailer block of the latest commits of
the checked branches. git ends a name at `<` and an address at `>`, so those
bytes delimit the author even when a name holds the unit separator; asking for one more than the limit tells whether there
are more. Co-authors are the `Co-authored-by:` lines of the trailer block,
matched like VS Code does; one that names the author again (under either
identity) only adds an address to the author. The hover card and the right
sidebar ask
`git show --no-color --no-textconv --no-ext-diff -m --first-parent -M --numstat -z --date=format-local:%Y-%m-%d %H:%M --encoding=UTF-8 --format=%H%x1f%aN<%aE>%an<%ae>%x1f%at%x1f%ad%x1f%(trailers:only,unfold)%x1e%B%x1d <oid> --`
the first time they show a commit, plus one `git for-each-ref --points-at`
for its tags. `-M` pairs renames whatever `diff.renames` says, so a copy is a
new file. **View changes** runs `git show -p` for the one file chosen (both
paths of a rename, and never a folder that replaced it), also with
`--no-textconv` and `--no-ext-diff`, so a repository's diff drivers never run. The window keeps at most 256 commits and 256 diffs it
read, and drops the one asked for longest ago. An unborn branch skips the
calls.

**GitHub and avatars** (`src/github/`). No GUI code: every request goes through
a `Transport`. Tests pass a fake one, and the window under test is handed
`AvatarService::disabled()` through `Startup`, so tests do not touch the network. The
ignored `live_github` test does, and only with `CTHULHU_LIVE_GITHUB=1`. `remote.rs` picks the GitHub remote, `avatar_url.rs` derives URLs
that need no API call, `client.rs` reads the REST API, `resolver.rs` decides
which URLs to try for a person, and `token.rs` keeps the optional token.

In the UI, opening a repository and the folder dialog both run on worker
threads and report back over a channel, so the window never freezes. The
repository opened at launch is the exception: it is read before the window
first appears, so the first frame already shows it.

## Platform support

Linux, macOS and Windows are supported by design: the platform-specific code
(fallback paths, execute-bit check, `CREATE_NO_WINDOW`, path normalization)
is behind `cfg` and compiles for all three targets.

| Platform | Status |
| -------- | ------ |
| Linux x86_64 | Built, tested and run; packaged by CI on Ubuntu 24.04 as AppImage, `.deb`, `.rpm` and `.tar.gz` (glibc 2.39+: Ubuntu 24.04, Debian 13, Fedora 40 or later) |
| Windows x86_64 | Tests run in CI; packaged by CI (`x86_64-pc-windows-msvc`). The window has not been run on a real machine yet |
| macOS Apple Silicon and Intel | Tests run in CI. Packaged as one universal app (`aarch64` + `x86_64`, macOS 11+). The window has not been run on a real machine yet |

The Windows search logic (`git.exe` plus Git for Windows fallbacks) is also
covered by a simulated test that runs on Linux.

## Development

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo nextest run                     # every test in its own process
cargo test --locked                   # the same suite, plus doctests
cargo deny check licenses bans sources
cargo shear                           # unused dependencies
cargo llvm-cov --html                 # coverage report
rustup target add x86_64-pc-windows-gnu x86_64-apple-darwin
cargo check --target x86_64-pc-windows-gnu --all-targets
cargo check --target x86_64-apple-darwin --all-targets
```

`cargo-nextest`, `cargo-deny`, `cargo-shear` and `cargo-llvm-cov` are
separate installs. CI runs fmt, deny, shear, clippy and nextest (with
`cargo test --doc`) on Linux, and clippy and `cargo test` on Windows and
macOS; a weekly workflow checks RustSec advisories. How the tests are laid
out is in [docs/TESTING.md](docs/TESTING.md).

The two cross checks need a C compiler for the target: `ring` (TLS for the
avatar requests, through `ureq` and `rustls`) builds C code in its build
script. For Windows, put `x86_64-w64-mingw32-gcc` on `PATH` (MinGW-w64); for
macOS, Apple clang with an SDK (osxcross). The host's gcc cannot stand in.
Without them, the Windows and macOS CI jobs, which build natively, are the
check for those targets.

The crate forbids `unsafe` code. Tests never modify the process environment
(discovery takes its inputs as a `DiscoverInputs` value, git commands an
injected environment), so they run in parallel without locks. The test that
proves an inherited `GIT_DIR` and its kin are ignored re-runs the test binary
as a child process with those variables set.

Before a release that moves the Git layer, settings, startup or CI, run an
adversarial pass. The checklist and the file each pass owns are in
[docs/TESTING.md](docs/TESTING.md). The passes are written up in
[docs/adversarial-reports/](docs/adversarial-reports/).

## Icon

Every icon comes from one file, [`assets/icon.svg`](assets/icon.svg), rendered
with [resvg](https://github.com/linebender/resvg) at each size a platform
asks for, so nothing is scaled from a bitmap:

- **Window icon** (title bar and taskbar on Linux and Windows): `build.rs`
  renders a 256 px PNG that is embedded in the binary.
- **Inside the window** (home screen, About): the binary embeds the SVG and
  draws it with [`egui_extras`](https://crates.io/crates/egui_extras), at
  the size and display scale it is shown at.
- **Windows `.exe`** (Explorer, Start menu, taskbar): `build.rs` builds an
  `.ico` with 16, 20, 24, 32, 40, 48, 64 and 256 px images and embeds it,
  together with the version information shown in the file's properties, with
  [`embed-resource`](https://crates.io/crates/embed-resource).
- **macOS** (Dock, Finder): CI renders
  [`assets/icon-macos.svg`](assets/icon-macos.svg), which places the same
  drawing on Apple's icon grid, into `AppIcon.icns` inside the app bundle.
- **Linux** (application menus): CI renders PNGs from 16 to 512 px into the
  `hicolor` theme, used by the `.deb`, `.rpm`, AppImage and archive together
  with [`packaging/linux/cthulhu-git.desktop`](packaging/linux/cthulhu-git.desktop).
  PNGs are used instead of the SVG because some desktops draw SVG icons
  without the filters the drawing relies on.

To change the icon, edit `assets/icon.svg` and rebuild.

Besides those two icons, `build.rs` only records the commit and its date for
Settings → About, with one `git log`. Outside a Git checkout both read
`unknown`.

The interface icons (`panel-left`, `house`, `folder`, `git-branch`, `github`, `info`, `key-round`, …) are
[Lucide](https://lucide.dev) SVGs in [`assets/icons/`](assets/icons), under
the license in [`assets/icons/LICENSE`](assets/icons/LICENSE), with
`currentColor` replaced by white. The app draws them the same way as the logo
and tints them with the theme's colors. To add one, put the SVG there with
every `currentColor` set to `#ffffff` (a test fails on any that is left),
then add it to `Icon` in `src/ui/icons.rs`.

## Releases

Downloads for macOS (universal), Windows x86-64 and Linux x86-64 (AppImage,
`.deb`, `.rpm` and `.tar.gz`) are on the
[releases page](https://github.com/don-linux/Cthulhu-Git/releases).

Only a `v*` tag publishes a release: every pull request to `main` is checked
and built for the three platforms by `.github/workflows/ci.yml`, and pushing a
tag such as `v0.0.1` runs `.github/workflows/release.yml`, which builds the
same packages and publishes them with the notes in `docs/release-notes/`. How
to write those notes and cut a release is in
[docs/HOW-TO-CHANGELOG.md](docs/HOW-TO-CHANGELOG.md).

## Limits of this version

- No commit, push or stage. Fetch, fast-forward pull, and switching the current local branch are the writes. Switching uses `git switch --no-guess` on Git 2.23 and newer, so HEAD stays attached to that branch and a remote of the same name is not turned into a new local branch. Git 2.15 through 2.22 use `git checkout` after the local ref is confirmed, and a branch name that starts with `-` is refused. There is no `--force`: a dirty file that would be overwritten, or a branch checked out in another worktree, leaves the repository unchanged. The switch updates the work tree, so smudge filters and the `post-checkout` hook run. Fetch and pull, like the switch, run what the repository's config names (its ssh command, credential helper, hooks, filters and `gpg.program`), as they do in a terminal: open a folder you did not create only if you would run `git` in it. Fetch and pull refuse a bare repository that Git finds on its own (`safe.bareRepository=explicit`, Git 2.38 and newer), because a clone can carry one with its own hooks.
- The history stops at the latest 1000 commits. Dates and file stats are in
  the hover card and the right sidebar, not in a column.
- A commit message or subject is cut at 16 KiB and ends in `…`. **View
  changes** shows the first 50,000 lines of a file's diff and says so.
- The history follows at most 300 checked branches: the principal and the
  current branch, then the others in sidebar order. A line above the history
  says how many were left out.
- A co-author is not looked up on the GitHub API by a commit of their own
  (the API names commit authors only). They still get a picture from a
  no-reply address, the Cursor Agent account, Gravatar, or an address the
  100-commit listing already mapped (authors and committers).
- GIF avatars are not decoded (only PNG and JPEG). They show initials, and
  that is remembered for a day.
- A merge commit's files, stats and diffs are its changes against its first
  parent, not a combined diff.
- Partial clones are not fully covered. With Git 2.45 or newer, the hover
  card and **View changes** of a blobless clone fail with "could not fetch
  … from promisor remote" for a file that was never downloaded. Older Git
  ignores `GIT_NO_LAZY_FETCH`, so opening a partial clone can download
  objects and run the repository's `core.sshCommand` during a read. Ubuntu
  22.04 and 24.04 and Debian 12 ship an older Git.
- One theme and no theme picker yet.
- A Git read that does not exit is killed after 60 seconds (`git --version`
  after 250 ms, which a first launch under a virus scan can miss: the error
  then says Git did not answer, and opening again searches again). Fetch, pull and a switch are killed after 3 minutes, which
  can leave an `index.lock` for git to report next time. The window stays
  responsive, but that command still fails.
- A deleted repository stays in the recent list. Its card says "Can't read
  this repository", and opening it fails without removing the entry.
- Shortening a string at 12 bytes keeps the whole string when that cut would
  split a character. Git object ids are ASCII hex, so real commits are not
  affected.
- A repository whose path is not valid Unicode opens, but is not remembered
  (JSON strings must be UTF-8).
- No Windows installer: a portable zip. The Mac app is not signed or
  notarized by Apple.
- Linux packages are x86-64 only and need glibc 2.39 or newer. No Flatpak
  yet.

## License

[MIT](LICENSE) © 2026 Fernando Diaz / don-linux
