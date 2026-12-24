# Limits of this version

What the client does not do yet, and where it stops on purpose. Update this
file when a limit changes.

- No commit, push or stage. Fetch, fast-forward pull, and switching the
  current local branch are the writes. Switching uses `git switch --no-guess`
  on Git 2.23 and newer, so HEAD stays attached to that branch and a remote of
  the same name is not turned into a new local branch. Git 2.15 through 2.22
  use `git checkout` after the local ref is confirmed, and a branch name that
  starts with `-` is refused. A branch called just `-` is refused on every
  Git, which reads that as the previous branch. There is no `--force`: a dirty
  file that would be overwritten, or a branch checked out in another worktree,
  leaves the repository unchanged. The switch updates the work tree, so smudge
  filters and the `post-checkout` hook run.
- Fetch and pull, like the switch, run what the repository's config names (its
  ssh command, credential helper, hooks, filters and `gpg.program`), as they
  do in a terminal: open a folder you did not create only if you would run
  `git` in it. Fetch, pull and the switch refuse a repository without a
  `.git`, such as a bare one, because a clone can carry one with its own
  hooks.
- The history stops at the latest 1000 commits. Dates and file stats are in
  the hover card, not in a column. The graph follows at most 300 branch
  tips (checked branches on one commit count once) and says so, and a commit
  message is cut at 16 KiB.
- A file is compared whole up to 50,000 lines, 8 MiB of patch and 16 KiB in one
  line. Past that, the diff has one column, no syntax colors and three lines
  around each change, shows its first 50,000 lines, cuts each at 16 KiB, and
  shows an error when even that is over 8 MiB. Coloring one side of a file
  stops after half a second, and the lines after that stay plain.
- A co-author is not looked up on the GitHub API by a commit of their own
  (the API names commit authors only). They still get a picture from a
  no-reply address, the Cursor Agent account, Gravatar, or an address the
  100-commit listing already mapped (authors and committers).
- GIF avatars are not decoded (only PNG and JPEG). They show initials, and
  that is remembered for a day.
- A merge commit's hover and **View changes** show what landed against its
  first parent, not a combined diff.
- Partial clones are not fully covered. The hover card and **View changes** of
  a blobless clone show Git's error for a file that was never downloaded. A
  read never connects to get it, because that would run the repository's
  `core.sshCommand`. Starting the app with `GIT_NO_LAZY_FETCH=0` allows those
  downloads.
- The terminal takes no text from an input method, such as Chinese or
  Japanese. Dead keys, such as `´` then `a`, are untested on macOS. The
  middle button pastes only what was selected in that terminal, not in another
  program: egui does not offer the system's primary selection.
- One theme and no theme picker yet.
- A Git read that does not exit is killed after 60 seconds (`git --version`
  after 1 second). Fetch, pull and a switch are killed after 3 minutes. The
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
- On Windows, Fetch with a passphrase-protected SSH key and no `ssh-agent`
  waits until the 3-minute limit: this Windows build has no `ssh-askpass`,
  and `SSH_ASKPASS_REQUIRE=force` does not fail the prompt at once. Load
  the key into the agent, or use a key without a passphrase.
- On macOS the terminal does not sweep the shell's session. A job that
  leaves the session can keep running after the terminal closes.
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
