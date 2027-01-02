# Limits of this version

What the client does not do yet, and where it stops on purpose. Update this
file when a limit changes. What waits for a release of a dependency is in
[`UPGRADES-LOCKED.md`](UPGRADES-LOCKED.md).

- No push, no amend, and a file is staged whole, never some of its lines. A
  commit message is one line. Staging, committing, fetch, fast-forward pull,
  switching the current local branch and deleting another one are the writes.
  Switching uses `git switch --no-guess`
  on Git 2.23 and newer, so HEAD stays attached to that branch and a remote of
  the same name is not turned into a new local branch. Git 2.15 through 2.22
  use `git checkout` after the local ref is confirmed, and a branch name that
  starts with `-` is refused. A branch called just `-` is refused on every
  Git, which reads that as the previous branch. There is no `--force`: a dirty
  file that would be overwritten, or a branch checked out in another worktree,
  leaves the repository unchanged. The switch updates the work tree, so smudge
  filters and the `post-checkout` hook run.
- Only a local branch is deleted, never the one on the remote, and one at a
  time. The branch that is checked out, here or in another worktree, stays. No
  branch is created or renamed. The question before one is deleted counts as
  lost the commits on no other branch, remote-tracking branch or tag, as the
  last fetch left them; a stash does not count. There is no undo: the notice
  says which commit the branch was on, and `git branch <name> <commit>` in the
  terminal brings it back.
- Two branches whose names differ only in case, such as `Feature` and
  `feature`, can come from a repository made on Linux. On a disk that ignores
  case, as Windows and macOS usually do, git mixes them up. Neither is deleted
  here, and switching to one warns about it. Rename one in a terminal.
- Git checks no name. Hidden characters in the names of branches, tags, files
  and authors are written out, but a name can still imitate another: with
  letters of an alphabet other than Cyrillic or Greek, with a whole word in
  one of those two (only the question before a branch is deleted compares
  that), or by being the same. Commit messages and error messages show names
  as they are.
- Every write runs what the repository's config names (its ssh command,
  credential helper, hooks, filters and `gpg.program`), as it does in a
  terminal: open a folder you did not create only if you would run `git` in
  it. A repository without a `.git`, such as a bare one, refuses all of them,
  because a clone can carry one with its own hooks.
- Conflicts are resolved in a terminal. While a file has one, no box can be
  checked and nothing can be committed from the window.
- Only `.git` is watched. A commit, a switch, a fetch or staging done by
  another program shows by itself, once it stops writing or every second. An
  edited file does not: what changed in the files is read with the repository,
  which is when it opens, when `.git` changes, after each command, on leaving
  the terminal and when the app gets the focus back, and when the commit
  window opens.
- The system does not report every change to `.git`: not one made from another
  computer on a network disk, nor by a Windows program on a Windows disk seen
  from WSL 2, nor any once Linux runs out of inotify watches. A `refs` folder
  that is a symlink, or a `.git` replaced while it is open, is not watched
  either. The repository is then read at the other moments above, and nothing
  says so.
- Windows can refuse to rename or move the folder of a repository while it is
  open here, because its `.git` is being watched. Go Home first.
- What changed is read with the repository's `clean` and `process` filters
  off, so a file behind one, such as a Git LFS file, can show as modified when
  only its date is new, and its diff compares what the filter would have
  changed. Staging it runs the filter. When a filter cannot be turned off,
  because its name has a `=` or is not valid Unicode, the changes are not read
  and the Commit button says why.
- The commit window lists the first 5,000 files that changed; the box above
  the list takes all of them. A file whose name is not valid Unicode has no
  box of its own. On Windows neither has one whose name Git for Windows
  refuses, such as `aux.txt` or `CON`, and the box above the list leaves it
  out: once out of the index, git would not put it back.
- Leaving the commit window puts back what was staged before it opened. Closing
  the app does the same; if the app is killed, what was checked stays staged.
  If another program committed or moved `HEAD` meanwhile, the files that
  differ between the two commits keep the staging they have, and the red
  panel names them.
- Closing the window does not stop a git command that writes. The window waits
  up to 5 seconds for a commit or for the staged files. Past that, and for a
  fetch, a pull, a switch or a deletion, the app goes on without a window
  until the command ends or reaches its time limit, and then puts back what a
  refused commit had staged. Nobody sees why it was refused.
- The history stops at the latest 1000 commits. Dates and file stats are in
  the hover card, not in a column. The graph follows at most 300 branch
  tips (checked branches on one commit count once) and says so, and a commit
  message is cut at 16 KiB.
- Git does not record the branch a commit was made on. The graph takes the name
  of a branch that is not checked from the subject of its merge, so it has none
  after a merge with a subject of its own, such as the title of the pull
  request. A squash, a rebase or a fast-forward leaves no merge: those commits
  count as made on the branch that got them. Commits that two merged branches
  share go to the one merged first.
- The moving light of a branch needs a graphics card to be cheap. Each of its
  frames draws the whole window, about 60 times a second, because eframe cannot
  repaint a part of it. With a card that is 12 to 18 % of one processor core,
  measured on the integrated Radeon of a Ryzen 3 4300U at 1920×1080 and 60 Hz.
  Without one, as in many virtual machines, the processor draws every pixel:
  the same computer then takes about 175 % of a core and gets to 30 frames a
  second. That is expected, and the light is not slowed down for it. With no
  branch lit, or in the background, the window takes next to nothing.
- A file is compared whole up to 50,000 lines, 8 MiB of patch and 16 KiB in one
  line. Past that, the diff has three lines around each change and no line
  numbers, shows its first 50,000 lines, cuts each at 16 KiB, and shows an
  error when even that is over 8 MiB. The colors of a long file come after its
  text, from the first line down.
- Open on GitHub goes by the remote-tracking branches, as the last push or
  fetch left them, and asks GitHub nothing. A commit that is there but on none
  of them has no link, and the right sidebar says In local Git: one of a branch
  deleted on GitHub and pruned here, one pushed only with a tag, one of a pull
  request from a fork, and any in a `--bare` clone, which has no such branches.
- A co-author is not looked up on the GitHub API by a commit of their own
  (the API names commit authors only). They still get a picture from a
  no-reply address, the Cursor Agent account, Gravatar, or an address the
  100-commit listing already mapped (authors and committers).
- GIF avatars are not decoded (only PNG and JPEG). They show initials, and
  that is remembered for a day.
- A merge commit's hover and **View changes** show what landed against its
  first parent, not a combined diff.
- Partial clones are not fully covered. The hover card, **View changes** and the
  commit window of a blobless clone show Git's error for a file that was never
  downloaded. A
  read never connects to get it, because that would run the repository's
  `core.sshCommand`. Starting the app with `GIT_NO_LAZY_FETCH=0` allows those
  downloads.
- The terminal takes no text from an input method, such as Chinese or
  Japanese. Dead keys, such as `´` then `a`, are untested on macOS. The
  middle button pastes nothing on a Wayland desktop that keeps no primary
  selection, not even what was selected in the terminal.
- One theme and no theme picker yet.
- A Git read that does not exit is killed after 60 seconds (`git --version`
  after 1 second). Fetch, pull, a switch and staging are killed after 3
  minutes, and a commit after 10, because its hooks may build or test. The
  window stays responsive, but that command still fails.
- A deleted repository stays in the recent list until the × on its card takes
  it off: a disk that is not mounted is not a deleted repository. Opening it
  fails meanwhile.
- A repository whose path is not valid Unicode opens, but is not remembered
  (JSON strings must be UTF-8).
- On Windows, a path longer than 260 characters is refused with
  `Could not run git: The directory name is invalid` even when
  `LongPathsEnabled` is 1. The resource compiler rejects a long-path
  manifest, and without that compile the executable loses its icon and
  version.
- On Windows, the command offered to trust a repository of another user is
  left out when its path mixes characters that PowerShell, `cmd.exe` and Git
  Bash read differently, such as `$` with `'` or `&`, or has `%` or `!`. Add
  the folder as `safe.directory` to the global Git configuration by hand.
- On Windows, Fetch with a passphrase-protected SSH key and no `ssh-agent`
  waits until the 3-minute limit: this Windows build has no `ssh-askpass`,
  and `SSH_ASKPASS_REQUIRE=force` does not fail the prompt at once. Load
  the key into the agent, or use a key without a passphrase.
- On Windows, closing the terminal, going Home, opening another repository
  and `exit` all do the same: they close its console, as Windows Terminal
  does. The shell and the programs running inside that console end. A
  program started from it with a window or a console of its own, such as an
  editor or what `Start-Process` or `start` opened, keeps running.
- On some versions of Windows, Server 2022 among them, the system itself
  keeps one handle for each terminal that was closed.
- On macOS the terminal does not sweep the shell's session. A job that
  leaves the session can keep running after the terminal closes.
- The Mac app is signed ad hoc. Keychain can ask again when that signature
  changes. Avoiding the prompt needs a Developer ID.
- On Windows, `cthulhu-git --version` prints nothing in a console, because a
  windowed program has none of its own. `cthulhu-git --version | more` shows
  it in `cmd.exe` and in PowerShell, and so does redirecting it to a file.
  Attaching to the console would take `unsafe` code or another dependency.
- The Windows installer and the portable zip are not signed. The Mac app is
  not signed or notarized by Apple.
- Before it updates or uninstalls, the Windows installer closes the app that
  runs from its folder, as closing the window does. It asks first, unless it
  runs silently. It never kills the app: if the app is still running after
  15 seconds, for example while a Git command finishes without a window, the
  installer stops and changes nothing.
- Uninstalling on Windows removes the GitHub token from Credential Manager.
  Settings, the window layout and the avatar cache stay
  ([`SETTINGS.md`](SETTINGS.md#github-token)).
- Linux packages are x86-64 only and need glibc 2.39 or newer. No Flatpak
  yet. The Ubuntu 24.04.5 virtual machine that ran this tree used X11;
  Wayland was not tried. The `.rpm` was installed from a signed local DNF
  repository on a Fedora 41 container (`--version` printed `0.0.10`); a
  Fedora desktop session was not tried.
- On Linux the GitHub token is stored in the Secret Service. Saving needs a
  default collection (GNOME Keyring, KWallet). A session with no Secret
  Service daemon, or a daemon that has only a session collection, keeps the
  token until the window closes and does not save it.
- When a GitHub token is removed in one window, another window that is open
  drops it when the user comes back to it, when it saves a setting and before
  **Verify**. Until then it can still send it to look up avatars. A token
  saved or replaced in another window is picked up at the next launch.
- Settings → GitHub Auth → Verify asks GitHub who the token belongs to
  (`GET /user`). A GitHub App installation token (`ghs_`) is refused there,
  even though Import from GitHub CLI can fill the field with one.
