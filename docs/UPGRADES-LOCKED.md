# Locked upgrades

What this app cannot raise, delete or fix by itself, because it waits for a
release of something it depends on. Add an entry when a change leaves one
behind, and delete it in the commit that unlocks it. What the app leaves out
by its own choice is in [`LIMITS.md`](LIMITS.md).

Last checked against each project: 2026-12-27.

| Locked today | Waits for | Then |
| --- | --- | --- |
| [A plain `cargo update`](#two-versions-taken-before-their-week) | 2027-01-04 | Nothing to look out for |
| [egui 0.37](#egui-stays-at-037) | A `rustext-egui` that takes a newer egui | Three fixes in egui 0.38 |
| [Right-to-left text](#right-to-left-text) | An egui that lays out bidirectional text | Arabic and Hebrew read in order |
| [`vendor/syntect`](#vendorsyntect) | A `syntect` that uses a newer `fancy-regex` | Delete the copy |
| [`vendor/alacritty_terminal`](#vendoralacritty_terminal) | An `alacritty_terminal` after 0.26.0 that has the three fixes of the copy | Delete the copy |
| [Terminal on Windows: inherited `GIT_*`](#the-terminal-on-windows-inherits-git_) | An `alacritty_terminal` that can remove a variable | The shell gets the same environment as on Linux and macOS |
| [Cmd+Q on macOS](#cmdq-on-macos) | A `winit` that lets the app hold back Quit | Cmd+Q asks before it stops a program |
| [GIF avatars](#gif-avatars) | An `image` that applies its limits while it reads a GIF | They can be shown |
| [Long paths on Windows](#long-paths-on-windows) | A resource compiler that takes the manifest | Folders past 260 characters open |

To look for news:

```bash
cargo info syntect           # the latest version published
cargo tree --locked -i egui  # which crates here use it, and so hold it
```

## Two versions taken before their week

Cargo skips a version published less than a week ago (`.cargo/config.toml`),
and cannot make an exception for one crate. Builds keep what `Cargo.lock`
holds, so the exceptions are there:

| Crate | Published | Why it did not wait | A week old on |
| --- | --- | --- | --- |
| `mimalloc` 3.7.3 | 2026-12-23 | The version before it is 0.1.52 | 2026-12-30 |
| `zbus` and `zbus_macros` 5.19.1 | 2026-12-28 | It closes RUSTSEC-2026-0724 | 2027-01-04 |

Until then, do not run `cargo update` without `-p`. Before the first date it
fails on `mimalloc`; between the two it takes `zbus` back to 5.19.0, the
version with the flaw, and only a line of its output says so.

**Unlocks on** 2027-01-04. Delete this section and its row.

## egui stays at 0.37

The diff viewer is [`rustext-egui`](https://crates.io/crates/rustext-egui), and
its `DiffEditor` takes egui 0.37. egui's types of two minor versions do not
mix, so the whole window stays on the one the viewer uses. Its author closed
the change to 0.38 without merging it (December 2026) and follows a fork of
egui rather than crates.io, so do not expect the next version by a date.
0.4.5, the latest, still asks for 0.37.

**Unlocks when** a published `rustext-egui` asks for a newer egui. Its page on
crates.io names the egui it depends on.

**How.** Raise `eframe`, `egui_kittest` and the four `rustext-*` crates in the
same commit, take the first two out of `ignore` in `.github/dependabot.yml`,
then bring back what 0.38 needs. Commit `53e2dac` made that change once:

| File | For egui 0.38 |
| --- | --- |
| `src/ui/theme/mod.rs` | `code_bg_color` becomes `code.bg_color`, with a stroke and a radius of its own. Tables are striped by default: set `grid` and `table` from the palette, unstriped, and assert it in `apply_sets_visuals_and_current` |
| `src/ui/repo_view.rs` | The terminal's splitter takes its line from `Ui::resize_line_stroke`, called every frame, so its highlight fades |
| `src/ui/network_tests.rs` | `ColorImage` hides its fields: `resolution()`, `width()`, `height()` and `image[(x, y)]` |
| `docs/THEMES.md` | Grids and tables are part of what `visuals` maps |
| `Cargo.toml` | `vello_cpu` goes to the version `epaint` asks for, 0.4 with egui 0.38. It stays in `ignore`: it follows egui |

Then run the checks in `AGENTS.md` and look at both diff modes in the window.

**What waits meanwhile.** Fixes in egui 0.38 that this app would notice: on
Wayland the window repaints without pause while a text field has the keyboard
(the commit message is one), flicking a touchpad stutters on Windows, and the
window repaints while it is moved.

**If the crate is abandoned.** Copy it into `vendor/` and patch it for the new
egui, as the two crates below are. `src/ui/diff_view.rs` is the only file that
uses it.

## Right-to-left text

egui has no bidirectional layout (the Unicode bidi algorithm). `epaint` splits
a line where the face changes, shapes each piece in the direction of its first
letter and puts the pieces from left to right, so Arabic and Hebrew come out
in the wrong order ([how](FONTS.md#right-to-left-text)). egui 0.38.1 and its
development branch, checked on 2027-01-02, do the same. Several changes that
add it are proposed, and none is merged
([issue 1016](https://github.com/emilk/egui/issues/1016)).

The app does not reorder the words before it hands them to egui:

- What egui does depends on the face. Cascadia Code NF already reverses a
  whole line, so reordering its words would put them wrong again.
- Commit messages mix scripts, numbers and punctuation, and only the whole
  algorithm places those. A guess that looks right and is wrong misleads more
  than an order that is plainly off.
- egui would cut the start of a reordered line, break it into rows in the
  wrong order, and give the reordered text to a copy and to a screen reader.
  The commit message field and the diff viewer could not be fixed that way.

**Unlocks when** an egui that this app can use
([above](#egui-stays-at-037)) has it: `segment_into_runs` in
`src/text/text_layout.rs` of `epaint` no longer waits for "RTL/bidi support".

**How.** Such an egui is likely to obey the invisible marks that force a
direction (U+202A to U+202E, U+2066 to U+2069), which `src/text/unicode.rs`
ignores today. A repository could then show a file name, a branch or a line of
code in another order than the one it has (Trojan Source). Before raising
egui, decide where those marks are dropped or shown, at least in paths, branch
names and diffs, and add a test for it. Check that the diff viewer still puts
its cursor and selection on the right letters of such a line, and correct
`LIMITS.md` and `FONTS.md`.

## `vendor/syntect`

[`syntect`](https://crates.io/crates/syntect) colors the diffs, through
`rustext-syntax`. Its latest release, 5.3.0, asks for `fancy-regex` 0.16. With
0.21 the same lines get the same colors in a third of the time, so the end of
a large file waits less for its own.

The copy changes three lines: the version in `Cargo.toml`, a type the new
version made generic (`src/parsing/regex.rs`), and a lifetime the compiler asks
to be written (`src/parsing/yaml_load.rs`). It leaves out the examples, tests
and benches. `RegexBuilder::seek`, which the development branch of `syntect`
turns on, stays off: `fancy-regex` calls it experimental and says it may skip
matches, and a diff gains less than a tenth with it.

**Unlocks when** a release of `syntect` asks for `fancy-regex` 0.20 or later,
and `rustext-syntax` and `two-face`, which also use it, accept that release.
Its development branch already does, but it also changes its API, and
`rustext-syntax` 0.4 does not compile with it. A 5.x release would need nothing
else; its maintainer is open to one
([issue 737](https://github.com/trishume/syntect/issues/737)).

**How.** Delete `vendor/syntect` and its line under `[patch.crates-io]`, then
`cargo update -p syntect`. `cargo tree --locked -i fancy-regex` must name a
single version, 0.20 or later.

## `vendor/alacritty_terminal`

[`alacritty_terminal`](https://crates.io/crates/alacritty_terminal) runs the
terminal's shell and keeps its screen. The latest release, 0.26.0, has three
bugs that this app would show, so it waits for a new one. The copy is 0.26.0
with a fix for each:

| Bug in 0.26.0 | Fix in the copy | In `alacritty` |
| --- | --- | --- |
| On closing, it waits for the shell before it closes the PTY master. On macOS that can hang when the shell is still writing and the reader has already stopped | `src/tty/unix.rs`, `impl Drop for Pty`: closes the master first | Not fixed yet |
| With the view scrolled up, a program that scrolls a region below the first line moves the view past the end of the history. Drawing it panics and the window closes | `src/grid/mod.rs`, `scroll_up`: only lines that go to the history move the view, never past its end | Fixed by `32edde84f`, not released |
| Marks that combine with a character pile up in its cell, so a program that never stops writing them takes all the memory | `src/term/cell.rs`, `push_zerowidth`: a cell keeps nine | Fixed by `ede2ac144`, not released |

**Unlocks when** a release has the three. The next one brings the last two; if
it still waits for the shell first, copy it into `vendor/` with only that fix.

**How.** Delete `vendor/alacritty_terminal` and its line under
`[patch.crates-io]`, then `cargo update -p alacritty_terminal`. Two tests in
`src/ui/terminal_tests.rs` fail if a release lacks one of the last two fixes:
`output_does_not_move_a_view_that_is_scrolled_up` and
`a_cell_keeps_the_marks_of_its_character_up_to_a_limit`. The first bug may hang
the shutdown tests on macOS, but not every time, so read `impl Drop for Pty`
too, and look at the two guards below.

| What the crate does | What this app does about it | On a release that changes it |
| --- | --- | --- |
| On Windows it pastes the program into the command line without quotes | `conpty_program` in `src/ui/terminal.rs` quotes it | Remove the function: the path would be quoted twice |
| It ends the whole process when the PTY refuses a size | `clamp_cell_px`, in the same file, keeps the size within what the call takes | It can stay |

## The terminal on Windows inherits `GIT_*`

On Linux and macOS the shell does not see the `GIT_*` variables the app was
started with. On Windows `alacritty_terminal` adds every inherited variable
back to the ones it is given, so a name can be changed but not removed. The two
GitHub token names are given empty; an empty `GIT_DIR` is not an unset one, so
the `GIT_*` ones stay. The app's own git commands do not go through it and are
clean on every system.

**Unlocks when** a release can leave an inherited variable out. Then
`shell_env_from` in `src/ui/terminal.rs` stops giving empty names, and the
paragraph about the shell in [`UI.md`](UI.md) loses its exception.

## Cmd+Q on macOS

The close button of the window sends a request that the app can cancel to ask
first (`src/ui/leave.rs`). Cmd+Q and the Quit item of the menu that `winit`
0.30 creates call `terminate:`, which ends the app at once: only `on_exit`
runs. Changing that item takes `unsafe` calls to AppKit.

**Unlocks when** `winit` reports Quit as a close request, and `eframe` uses
that `winit`. Then correct `LIMITS.md`.

## GIF avatars

`image` 0.25.10 takes a limit for the memory of an image, but its GIF decoder
does not pass it to the crate that reads the file, which has one of its own of
50 MB. An avatar comes from the network, so only PNG and JPEG are compiled in,
and a GIF shows initials.

**Unlocks when** the decoder in `src/codecs/gif.rs` of `image` passes its limit
to `gif::DecodeOptions::set_memory_limit`. The development branch does not yet.

**How.** Add `gif` to the features of `image` in `Cargo.toml`, accept the format
in `src/ui/avatars.rs`, and correct `LIMITS.md` and `SETTINGS.md`.

## Long paths on Windows

A path past 260 characters needs a `longPathAware` manifest in the executable.
It goes in the same resource script as the icon and the version, and when the
resource compiler rejects the manifest all three are lost, so `build.rs` leaves
it out.

**Unlocks when** `embed-resource` and the compiler it runs take the manifest in
the Windows release job. Then add it to `resource_script` in `build.rs` and
correct `LIMITS.md`.
