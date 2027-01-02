# Interface

What the window shows, and how `src/ui/` is built. Update this file when you
change a screen, a worker or the way a repository opens.

## What the window shows

### Home screen

The logo, the version and **Settings** sit with **Open repository…**, which
opens the system folder dialog (File Explorer on Windows, Finder on macOS, the
desktop's own dialog through the XDG Desktop Portal on Linux). The ten most
recent repositories sit in a grid of fixed-size cards, newest first. A card
shows the folder name, the path, the current branch, whether that branch is
ahead of or behind its upstream, and the subject and time of the latest
commit. The × in a card's corner takes it off the list. Any folder inside a
repository's work tree works (not one inside `.git`); its root is what gets
remembered.

### Repository view

| Where | What | Example |
| ----- | ---- | ------- |
| Top bar, left | Panel button that hides or shows the branches sidebar; the choice is remembered | |
| Top bar, centered | Repository name (name of the root folder; hover for the full path) | `cthulhu-demo` |
| Top bar, right | Panel button that hides or shows the latest-commit sidebar; the choice is remembered | |
| Left sidebar | Local branches with a checkbox each; checked branches are drawn in the graph. With more than one, the box above them checks every branch, or unchecks all but `main` (without one, `master`, then `trunk`, then the current branch). The current branch and the checked ones say how many commits they have; past 300 tips, only those the graph follows. A right click on one opens [its menu](#a-branchs-menu) | `main · 12 commits · origin/main · in sync` |
| Middle | Commit history as a table: **Branch**, **Graph**, **Commit Hash**, **Commit Message**, **Author** | `main │ ● │ 21de8d4a3b7c │ Rise from the sea │ (AV) Ada Voss` |
| Right sidebar | The latest commit, or the one whose hash, message or place in the graph was clicked: hash (click to copy), Open on GitHub once it was pushed there or In local Git until then, author and co-authors with their avatars, date beside a calendar, message, branches and tags with an icon each, and under **Changes** the files changed, insertions and deletions, one to a row, with **View changes** below them; the terminal beneath it | |
| Bottom bar, left | House, folder and Settings buttons | |
| Bottom bar | Current branch, as a menu that switches to another local branch, with Fetch (the current branch's upstream) and Pull (fast-forward only). **Commit** follows them while there is something to commit | `main`, `main (no commits yet)` or `Detached HEAD at 21de8d4a3b7c` |
| Bottom bar, right | Terminal button. Showing the terminal also opens the right sidebar | |

While a fetch or a pull runs, **Cancel** takes the place of its button and
stops it. The commit window has the same button while a commit runs. Closing the window meanwhile asks whether to
**Wait** or to **Stop and quit**.

The sidebars get narrower before they leave the history less than 280 points,
and have their width back in a wider window. Below 720 points only one of them
fits. With both open, the right one shows, and the button or shortcut of the
other shows that one in its place; the terminal button and choosing a commit
bring the right one back. Nothing of that is saved, hiding the one on screen
included: a wider window shows both again.

### A branch's menu

A right click anywhere on a branch of the left sidebar offers **Switch to this
branch**, **Copy name** and **Delete branch…**. The current branch can only be
copied, and while a command runs so can the others; the hover says why.

Deleting always asks first. The question says how many commits would be lost,
the ones on no other branch, remote or tag, or that none is; the button is then
**Delete anyway** or **Delete**. If the branch, or what would be lost with it,
changes meanwhile, it asks again. Once deleted, a notice says which commit the
branch was on. A branch open in another worktree is not asked about: the red
panel says where it is open.

### Commit

The bottom bar has a **Commit** button while a file is modified, new, deleted
or staged. It opens a window over the repository: the files on the left, the
change of the one selected on the right, and the message and the **Commit**
button at the top.

- A checked box is `git add` of that file, run at once, and the box above the
  list is `git add .`. A dash is a file staged and changed again since; its
  change has a **Staged** and a **Not staged** half.
- Commit needs a checked file and a message, and says which one is missing.
  Enter in the message commits too.
- Leaving without a commit (Escape, a click outside, or closing the app) puts
  back what was staged before, a file staged in part included. The message
  stays for the next time.
  Files staged elsewhere meanwhile stay staged. What cannot be put back, because
  another program changed the same file or git failed, is said in the red panel
  ([limits](LIMITS.md)).
- When git refuses the commit, a hook for example, the reason shows in the
  window, which stays open as it was.

### Diffs

**View changes** and the commit window show a file with the same viewer
(`diff_view.rs`): both versions side by side, or in one column with the
**Inline** button, a narrow window, or a file that is only on one side. The
words that changed are marked, unchanged stretches fold, and the code has the
colors of its language. In a long file the text comes first and the colors
follow, from its first line down. Ctrl+F searches the side that has the
keyboard; Escape closes that search first, and the window after it. Links do not
open: they come from the repository. The diffs read last are kept, within a
limit of number and memory ([limits](LIMITS.md)).

### Terminal

Clicking it gives it the keyboard. Tab, the arrows and Escape then go to the
shell, so completion, history and vim work; Ctrl+Tab and Ctrl+Shift+Tab move
focus back to the rest of the window. Two clicks select a word and three a
line. On macOS dead keys (`´` then `a`) and input methods work: what is being
composed shows at the cursor until it is chosen. On Linux the middle button pastes the text last selected, here or in
another program, and other programs paste what was selected here. The shell
does not see the app's `GH_TOKEN` or `GITHUB_TOKEN`, nor, on Linux and macOS,
the `GIT_*` variables the app inherited. Leaving the terminal, for another
control or another window, reads the repository again, and so does ending its
shell: a branch switch or a commit typed there shows up.

On Linux and macOS, going Home, opening another repository or closing the
window while a program runs in the foreground of the terminal asks first
(`leave.rs`). **Stay** keeps everything as it is.

It has two places, with the same shell in both: the strip under the commit
details and, with Ctrl+Shift+J, the whole window but the bars and the branches.
The full terminal covers the history and the commit details; the same keys
bring them back as they were. So do the terminal button, which hides the strip
too, and the button of the commit details, which shows them. It is not
remembered: a repository opens on its history.

### Shortcuts

These work anywhere in the window. Settings → **Shortcuts** lists them and
resets them all. On macOS Ctrl is Cmd, except to go Home, which is
Cmd+Shift+H there: Cmd+Space opens Spotlight and Ctrl+Space changes the input
source.

| Keys | What they do |
| ---- | ------------ |
| Ctrl+B | Shows or hides the branches |
| Ctrl+Shift+B | Shows or hides the commit details |
| Ctrl+J | Shows the terminal under the commit details and gives it the keyboard, or hides it. From the full terminal, goes back to that strip |
| Ctrl+Shift+J | Puts the terminal in place of the history and the commit details and gives it the keyboard, or brings them back |
| Ctrl+S | Opens Settings |
| Ctrl+Space | Goes to the home screen |
| Ctrl+O | Opens the folder dialog |

They come before the shell's own keys, so the terminal does not get them. Each
one does what its button does and waits where that one is disabled: nothing
leaves a repository while a command runs in it, and the first four need it on
screen. Only the full terminal has no button. Under a modal none works.

In Settings, a click on one opens a dialog that shows the keys pressed.
Pressing others replaces them, and they are used only once saved, with **Save**
or Enter; Escape or **Cancel** leaves the shortcut as it was. Backspace disables
it. New keys need Ctrl or Alt (Cmd, Ctrl or Option on macOS), or a function key.
The ones that copy, cut and paste, and the ones of another shortcut, cannot be
saved.

### Changes made elsewhere

What another program does to `.git` shows without coming back to the window.
Coming back reads the repository again too, for the files edited meanwhile,
which are not watched.

Switching to another branch, here or in another program, leaves only that one
checked, as when the repository opens. A rebase, which leaves the branch and
comes back to it, and a commit checked out by itself keep what was checked.

### History table

Every column title starts exactly where that column's content starts. Each
column has its own width, saved as a share of the history panel, and its own
minimum; drag the divider at a column's right edge to resize only that column,
and double-click it to restore that column; Settings → History → *Reset all
column widths* restores them all. A column dragged down to its minimum stays
at its minimum when the window grows. Columns at their default width give up
some of it to fit the panel together, and in a narrow panel the minimums are
lower. When the columns are wider than the
panel, the table scrolls sideways. The Author column shows the author's
avatar, then up to two co-authors from `Co-authored-by:` trailers stacked
beside it (`+N` for more), then the names. Pointing at a commit's Author cell
opens, at once, a card like VS Code's Source Control Graph hover (it stays
open while the pointer moves into the card, and closes when the table scrolls
its row away): avatar, author with a mail link when the address is a plain
`local@domain`, relative and exact date, co-authors, the full message (`#123`,
`GH-123` and `owner/repo#123` linked when the repository is on GitHub), the
branches and tags on that commit, files changed with insertions and deletions,
the full hash (click it to copy), and Open on GitHub once the commit was pushed
to a GitHub remote. The date, the branches and the tags have the same icons as
in the right sidebar.

Open on GitHub, here and in the right sidebar, opens the commit in the first
GitHub remote that has it: `upstream`, then `origin`, then the others. After a
push it shows up the next time the repository is read, like the branch's count
of commits ahead. Until then the right sidebar has the Git mark and In local Git
in its place, with nothing to open. A repository with no GitHub remote shows
neither, and neither shows while git has not answered.

Clicking a hash or a message makes that commit the one the right sidebar
shows; clicking an Author cell goes back to the latest. **View changes** opens
the commit's files with the diff of each.

Clicking a commit in the Graph column chooses it too, and lights its branch:
from the commit it left, through its own, to the one that merged it, or as far
as the history goes. Those two ends have a ring, its own commits a bright rim,
the other branches fade, and the light has the branch's color. It spreads from
the commit clicked, and then a pulse keeps climbing from where the branch left
to where it was merged. A branch that is not checked or was deleted has the
color of `main`, and only its own part shines. Another click on the same commit
puts it out. The branch's label in the Branch column lights and puts out the
same branch, and goes back to the latest commit. The light moves only while it
is in view and the window has the keyboard: each of its frames draws the whole
window ([what that costs](LIMITS.md)).

Pointing at a commit's Graph cell names the branch it was made on, even one
that is not checked, was deleted or was never here: `tide-tables`. On a merge
it says what came in and where: `Merged tide-tables into main`. Nothing shows
when the history does not tell ([limits](LIMITS.md)).

Hashes show 12 hex digits, the Linux kernel convention: short, yet unique
in practice even in very large histories. The history lists the latest 1000
commits and says so when there are more.

### Which screen opens on launch

Every launch starts with the logo drawing itself in the middle of the window,
lines first and the color behind them, while the repository opens. It takes a
second. Then the logo fades out over the repository, or flies to its place on
the home screen. A click or a key skips it, and Settings → Appearance turns it
off.

1. A folder passed on the command line (the Linux desktop entry passes one
   with `%f`). An argument that starts with `-`, such as Finder's `-psn_…`,
   is ignored, except `--version` and `-V`, which print the version and exit.
2. Otherwise, the last repository opened. Going Home does not forget it.
3. Otherwise (first launch, or the last repository was moved or deleted),
   the home screen. A failed reopen is shown as an error. The folder stops
   being reopened only when it is gone or no longer holds a repository, and it
   stays in the recent list either way.

### Errors

Errors (Git not found, too old, not a folder, not a repository, repository
owned by another user, unreadable settings) appear in a red panel. The one
about unreadable settings stays on every screen for the whole session; over a
repository it shares the panel with any other error.

## How it is built

`src/ui/` is the binary's half: everything egui. It reads repositories only
through the lib (`cthulhu_git::git`, `cthulhu_git::github`,
`cthulhu_git::settings`), which knows nothing of egui.

### One owner, screens that return actions

`main.rs` handles `--version`, picks the startup folder, builds what reaches
the network and the keychain (`AvatarService` and `GitHubAuth`) and starts
eframe. `CthulhuApp::new` (`src/ui/mod.rs`) loads the settings, applies the
theme and the fonts, and starts opening the startup repository. It turns
avatars on, and reads the keychain, only when the settings say so. Settings
that cannot be read leave both off.

`CthulhuApp` owns all state. `Screen` is `Home` or `Repo(OpenedRepo)`, and
Settings covers either one (`settings_open`) while the repository, terminal
included, stays open underneath. Each frame, `CthulhuApp::ui` first polls
every worker and takes the shortcuts out of the input, then draws one screen.
The shortcuts and the screen each give a list of `Action`s, which it then
applies: open, go Home, toggle a sidebar, fetch, save a setting. A screen never
changes the app or the settings by itself.

| Screen | Files |
| ------ | ----- |
| Home | `home.rs` |
| Repository | `repo_view.rs`; the table in `history.rs`, the author card and detail reads in `hover.rs`, **View changes** in `changes.rs`, the commit window in `commit.rs`, the diff both show in `diff_view.rs`, the shell in `terminal.rs` |
| Settings | `settings.rs`; the GitHub Auth page's state in `github_auth.rs` |
| Startup animation | `intro.rs`, over either screen; the figure in color in `intro/creature.rs`; `home.rs` says where the logo lands and brings its parts in |
| Shared | `shortcuts.rs`, `leave.rs`, `watch.rs`, `widgets.rs`, `icons.rs`, `fonts.rs`, `theme/`, `avatars.rs` |

### Workers

Nothing that runs git, touches the network or the keychain, or waits on a
dialog runs on the UI thread. Each job runs on a thread of its own, sends its
answer over a channel and asks for a repaint; the next frame's poll installs
it. Most jobs with a single answer are a `Task` (`task.rs`), which asks for
that repaint even when its worker panics.

| Job | Started by | Lands in |
| --- | ---------- | -------- |
| Open a repository: discover git, read root, head, branches, latest commit, remotes | `open` → `load` | `poll_opening` → `finish_open` |
| The history graph of the checked branches | `sync_graph` | `poll_graph` |
| The number of commits of the current branch and of the checked ones the graph follows, all that are missing in one worker | `sync_counts` | `sync_counts`, on the next frame, every count that came |
| Fetch, pull, a branch switch, deleting a branch, a commit, or a reload | `start_sync` | `poll_sync` |
| The watch of `.git`, for as long as the repository is on screen | `load` → `Watched::start` (`watch.rs`) | `poll_watch`, which starts a reload, or reads only what is not committed when just the index changed |
| What changed in the work tree; each box of the commit window, one at a time; and putting back what was staged | `WorkTree::poll` (`commit.rs`) | `WorkTree::poll`, on a later frame |
| Branch and latest commit of each Home card | `start_glance` → `scan_glances` | `poll_glances` |
| `git --version` for the About page | `ensure_git_version` | `poll_git_version` |
| The folder dialog | `FolderPicker::open` (`folder_picker.rs`) | `poll_picker` |
| A commit's details, and a file's change, compared | `Reads` (`hover.rs`), one for the cards, one for **View changes** and one for the commit window | that cache, on the next frame that asks |
| The colors of the change on screen, one worker for each side, in parts | `Coloring` (`diff_view.rs`), which the window that shows the change owns: closing it or choosing another file stops them | that change, on the next frame |
| Avatars: a few download threads and a disk cache | `AvatarService` (`avatars.rs`) | `AvatarService::poll` |
| Keychain, `gh auth token`, `GET /user` | `GitHubAuth` (`github_auth.rs`) | `poll_github` |
| The shell | `terminal.rs`, on a PTY from `alacritty_terminal` | `terminal::service` |

Two rules keep a late answer harmless. A job for the repository on screen
carries that view's id, and its result lands only on the repository that ran
it; opening another one or going Home drops the pending history. Dropping a
`Task` drops its result, so whoever owns the task decides where a late answer
may land.

### How a repository opens

1. A folder from the command line, the folder dialog or a Home card reaches
   `CthulhuApp::open`, which closes Settings and starts the open worker.
2. The worker (`load`) discovers git, starts the watch, finds the root
   (`git::inspect`, or `inspect_root` for a root saved earlier), then reads
   branches, the latest commit, the detached `HEAD` and the GitHub remote
   (`read_repo`).
3. At launch the startup animation (`Intro`, `intro.rs`) covers the window
   meanwhile. A repository that is open when the logo is finished shows as the
   logo fades out; otherwise the logo lands on Home, which says what is being
   opened or why it failed. The Home cards are not read while an open runs
   behind the animation. Without one, `CthulhuApp::new` waits up to a second
   for the answer while eframe keeps the window hidden.
4. `finish_open` installs `Screen::Repo` with only the current branch
   checked, and remembers the root in the settings. A failure stays on the
   screen it started from, and the last repository is forgotten only when the
   folder is gone or no longer holds a repository.
5. `sync_graph` starts the history worker for the checked branches. Until it
   answers, the table says the history is loading; its failure stays on the
   repository screen and does not undo the open. `sync_counts` counts the
   commits of those branches beside it, once per tip. Unchecking one that is
   still to be counted stops that worker after the count under way.

Changing which branches are checked asks for a new graph the same way.
Leaving the terminal or ending its shell reads the repository again
(`Action::Reload`), so what was typed there shows up. `poll_work` starts the
same read when the window gets the focus back after losing it with that
repository open, and `poll_watch` when `.git`
changed: 200 ms after the last write, or a second after the first one when
they do not stop, as in a rebase. Nothing is read while a command of the
window runs. It takes what is `Unread` before it reads the repository, so its
own writes do not have it read twice.

### Where to read next

Settings and how a change is saved: [`SETTINGS.md`](SETTINGS.md). Colors:
[`THEMES.md`](THEMES.md). Faces: [`FONTS.md`](FONTS.md). Icons:
[`ICONS.md`](ICONS.md). Which tests cover each screen:
[`TESTING.md`](TESTING.md). Why egui stays at 0.37:
[`UPGRADES-LOCKED.md`](UPGRADES-LOCKED.md).
