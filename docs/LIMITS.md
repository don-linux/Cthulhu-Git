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
  last fetch left them; a stash, a detached `HEAD` and any other ref, such as
  those of a bisect, do not count. There is no undo: the notice
  says which commit the branch was on, and `git branch <name> <commit>` in the
  terminal brings it back.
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
  box of its own.
- Leaving the commit window puts back what was staged before it opened. Closing
  the app does the same and waits up to 5 seconds for it; if the app is killed,
  what was checked stays staged.
- Only the files that the commit window staged or unstaged go back: what
  another program staged in other files meanwhile stays. A file goes back to
  how it was at the first click in the window. If another program changed that
  same file after the window did, or a new commit or a branch switch changed it
  and something of it is still staged, it stays as it is and the red panel
  names it. A file and a folder of the same name count as one. Git does not
  record who staged a file, so a change made elsewhere that leaves the file
  exactly as the window left it goes unnoticed. For the same reason, two commit
  windows that touch the same file can leave it staged or unstaged against
  what was there before both. When another git holds `.git/index.lock`, leaving
  tries again for about a second, then says that it could not put the files
  back. Closing the app shows none of these warnings. Past some tens of
  thousands of changed files (8 MiB of git's list) the whole index goes back,
  and nothing does if `HEAD` moved.
- The history stops at the latest 1000 commits. Dates and file stats are in
  the hover card, not in a column. The graph follows at most 300 branch
  tips (checked branches on one commit count once) and says so, and a commit
  message is cut at 16 KiB. Checked branches past those tips show no number
  of commits, unless it was counted before.
- When git would print more than 8 MiB of commit messages at once, they are
  asked for again already cut. The history then keeps every commit, with the
  first 1 KiB of each subject and of its trailers, where co-authors are named.
  One commit's message keeps nearly 16 KiB. Git cannot cut a text that is not
  UTF-8, or megabytes of characters without a width: such a commit, and the
  history that holds it, shows `…` for the message and no author. The hover
  card of each other commit still shows it whole.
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
- **View changes** and the commit window each keep the last 32 diffs read, up
  to about 64 MiB of memory: two colored files of 40,000 lines fill that.
  The one on screen stays whatever it takes; an older one that was dropped is
  read again.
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
- Text that reads from right to left, such as Arabic and Hebrew, is not laid
  out as it should be. Usually each word is right and the words run from left
  to right; with Cascadia Code NF a whole line can be backwards
  ([details](FONTS.md#right-to-left-text)). This waits for egui
  ([UPGRADES-LOCKED.md](UPGRADES-LOCKED.md#right-to-left-text)). The invisible
  marks that force a direction, such as U+202E, reorder nothing today.
- On Linux and Windows the terminal takes no text from an input method, such
  as Chinese or Japanese. On macOS it does, and dead keys work there. The
  middle button pastes nothing on a Wayland desktop that keeps no primary
  selection, not even what was selected in the terminal.
- A window narrower than 720 points shows one sidebar at a time beside the
  history. The default columns fit a history about 590 points wide with one
  lane in the graph, 14 more for each other lane; in a narrower one, or once
  a column was widened, the table scrolls sideways.
- One theme and no theme picker yet.
- A Git read that does not exit is killed after 60 seconds (`git --version`
  after 1 second). Fetch, pull, a switch and staging are killed after 3
  minutes, and a commit after 10, because its hooks may build or test. The
  window stays responsive, but that command still fails. On Linux and macOS
  git is asked to end and has a second to remove its locks. A write that does
  not end in that second, or one stopped on Windows, can leave
  `.git/index.lock` behind; delete that file once no git is running there.
- Fetch, pull and a commit can be cancelled; a branch switch and deleting a
  branch cannot, and a pull cancelled while it writes files can leave some of
  them updated. Closing the window during a command asks whether to wait or
  to stop it. When the app ends without that question, as with Cmd+Q on
  macOS, the command gets 5 seconds and is then stopped. If the app is
  killed, the command runs on with no time limit.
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
- On Windows, Fetch with a passphrase-protected SSH key and no `ssh-agent`
  waits until the 3-minute limit: this Windows build has no `ssh-askpass`,
  and `SSH_ASKPASS_REQUIRE=force` does not fail the prompt at once. Load
  the key into the agent, or use a key without a passphrase.
- Before the terminal closes, the window asks only about a program in its
  foreground, and only on Linux and macOS. A job in the background, or one
  started with `exec` in place of the shell, is stopped unasked. On macOS
  Cmd+Q and Quit in the menu or the Dock end the app without asking, because
  winit gives no way to hold them back; the window's close button asks.
- Closing the terminal on Linux or macOS sends SIGHUP, as any terminal does,
  so an editor can keep a recovery file and git can remove its lock, and
  kills what still runs half a second later. It stops what the shell started and
  what is left in its session, `nohup` jobs included. A job that left the
  session after its parent ended, as a daemon does, keeps running. After
  `exit` nothing is stopped: jobs live or die by the shell's rules.
- The Mac app is signed ad hoc. Keychain can ask again when that signature
  changes. Avoiding the prompt needs a Developer ID.
- The Windows installer and the portable zip are not signed. The Mac app is
  not signed or notarized by Apple.
- Linux packages are x86-64 only and need glibc 2.39 or newer. No Flatpak
  yet. The Ubuntu 24.04.5 virtual machine that ran this tree used X11;
  Wayland was not tried. The `.rpm` was installed from a signed local DNF
  repository on a Fedora 41 container (`--version` printed `0.0.10`); a
  Fedora desktop session was not tried.
- On Linux the GitHub token is stored in the Secret Service. Saving needs a
  default collection (GNOME Keyring, KWallet). A session with no Secret
  Service daemon, or a daemon that has only a session collection, keeps the
  token until the window closes and does not save it.
- Settings → GitHub Auth → Verify asks GitHub who the token belongs to
  (`GET /user`). A GitHub App installation token (`ghs_`) is refused there,
  even though Import from GitHub CLI can fill the field with one.
