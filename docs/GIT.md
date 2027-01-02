# Git layer

How the client finds git, runs it and reads a repository. The code lives in
`src/git/` and has no GUI dependency, so it is tested headless. Update this
file when you change it. The guarantees behind it are the security
invariants in [`AGENTS.md`](../AGENTS.md#security-invariants).

## Finding Git (`discover.rs`)

The first candidate that exists, is executable and answers `git --version`
with 2.15+ wins. A candidate that fails does not stop the search. Each
`git --version` must answer within a second: a searched candidate that does
not is skipped, and when no candidate works the error says Git did not
answer in time, or names the Git that failed. A pre-release such as
`2.15.0-rc0` does not meet the 2.15.0 floor; vendor suffixes (`.windows.1`,
`.vfs`, Apple Git) do.

1. `CTHULHU_GIT`, if set, and then nothing else is searched. If it does not
   point to an executable file, or that git does not answer in time, that is
   reported as an error instead of silently falling back. A bare name such as
   `git` is run from the working directory (`./git`), not looked up on `PATH`.
2. Every absolute directory in `PATH`, looking for `git` (`git.exe` on
   Windows; `git.cmd`/`git.bat` are never used because they need a shell).
   Relative and empty `PATH` entries are skipped so a repository cannot plant
   its own `git.exe` in the current directory. On Windows, an entry in quotes
   is searched without them.
3. Known install locations, for GUI apps that start with a minimal `PATH`:
   - Linux: `/usr/bin/git`, `/usr/local/bin/git`
   - macOS: `/opt/homebrew/bin/git`, `/usr/local/bin/git`, `/opt/local/bin/git`
     (MacPorts), then the developer `git` that `/usr/bin/git` would run, in
     the same order: the one under `DEVELOPER_DIR`, the one in the folder
     `xcode-select -s` chose (`/var/db/xcode_select_link`), Xcode.app's and
     the Command Line Tools'. `/usr/bin/git` is the Xcode stub that opens the
     installer, so it is skipped on `PATH` and tried only after one of those
     developer copies is present.
   - Windows: `%ProgramFiles%\Git\cmd\git.exe`, `%ProgramFiles%\Git\bin\git.exe`,
     `%ProgramFiles(x86)%\Git\cmd\git.exe`,
     `%LOCALAPPDATA%\Programs\Git\cmd\git.exe`, `%USERPROFILE%\scoop\shims\git.exe`,
     `%ProgramW6432%\Git\cmd\git.exe`, `%ProgramData%\chocolatey\bin\git.exe`

The git found is kept while the date and the size of its file stay the same,
so an upgrade is noticed without a restart. A search that finds none is not
kept: the next action searches again. A git installed later in a folder that
comes first in `PATH` is used after a restart.

## Running Git (`exec.rs`)

Every invocation goes through one helper:

- arguments are passed as argv, never through a shell;
- `--no-optional-locks`, `--no-pager`, `--no-replace-objects`,
  `-c core.fsmonitor=` (empty, off), `-c log.showSignature=false` and
  `-c log.diffMerges=separate` (a merge shows what it brought) before every
  command except `git --version`, and `GIT_TERMINAL_PROMPT=0`,
  `GIT_OPTIONAL_LOCKS=0` and `GIT_PAGER=cat` in the environment, so Git does
  not wait for input or follow replace refs, and an empty `GIT_GRAFT_FILE`, so
  `.git/info/grafts` hides no history. Optional locks are skipped; a
  fast-forward pull still updates the index and working tree;
- `SSH_ASKPASS_REQUIRE=force`, unless you set it: ssh asks for a passphrase or
  about a new host through `SSH_ASKPASS`, or fails at once. On the terminal
  the app was started from, its question would stop it until the time limit;
- `LC_ALL=C` and `LANGUAGE=C` so the messages the app matches on stay in
  English. A read also gets `GIT_NO_LAZY_FETCH=1`, unless you set it, so it
  does not download a missing object of a partial clone, and an empty
  `GIT_ALLOW_PROTOCOL`, which leaves it no way to connect: Git before 2.45 does
  not know the first name;
- every inherited `GIT_*` variable is removed, except `GIT_SSH`,
  `GIT_SSH_COMMAND`, `GIT_SSH_VARIANT`, and `GIT_ASKPASS`. A fixed list cannot
  cover `GIT_EXEC_PATH` or `GIT_CONFIG_KEY_<n>`. `SSH_AUTH_SOCK` and `HOME`
  stay. `PATH` stays without its empty and relative entries, so a repository
  cannot plant `ssh` or a credential helper; on macOS `/opt/homebrew/bin` and
  `/usr/local/bin` are appended when they exist. Launching the app from a hook
  cannot redirect it to another repository, choose `core.sshCommand`, or run a
  planted `git-remote-*`;
- stdout or stderr over 8 MiB is an error for a read, never a cut answer. A
  write goes on, since a hook may print a whole test run, and only the last
  16 KiB of that stream are kept. `git --version`
  is killed after 1 s, reads after 60 s, staging, fetch, pull, a switch
  or deleting a branch after 3 minutes, and a commit after 10, because its hooks may build or test. On Linux and macOS the limit signals the whole process group, and
  on Windows a Job Object assigned at spawn ends git and every helper still
  in that job, including one whose parent already exited, so a helper git
  spawned does not keep the pipe open. `taskkill` is the fallback when the
  job cannot be created or assigned. On Linux and macOS a command in a
  repository first gets SIGTERM and up to a second to end, so git removes its
  locks; SIGKILL follows for what is left. When git ends by itself, what it leaves
  running with its output closed goes on, as in a terminal: a job that a hook
  put in the background, or the credential cache's daemon;
- a write run inside `Cancel::scope` is stopped the same way when another
  thread cancels it, and later writes in that scope do not start. Reads go
  on, so a commit cancelled after it was made still counts as made;
- on Windows the process is created with `CREATE_NO_WINDOW` so no console
  flashes.

Git's `safe.directory` protection is respected: a repository owned by another
user produces an error that includes a shell-quoted
`git config --global --add safe.directory <root>` command to trust it.
"not a git repository" is matched only when it is the primary fatal, so a
path that merely contains those words is not mistyped. Git 2.15's capital
"Not a git repository" counts too. On macOS, a folder whose access was refused
when the system asked, such as one in Desktop or Documents, fails with
"Operation not permitted" (EPERM): the error names the folder and says where
in System Settings to allow it.

## Reading the repository (`repo.rs`)

`git rev-parse --show-toplevel` gives the root (normalized with `dunce`,
which also removes Windows `\\?\` prefixes and converts `C:/...` paths). Only
the newline Git itself added is stripped, so a directory whose name ends in
CR or LF keeps that byte. A bare repository uses `--absolute-git-dir`
instead. The branch, detached HEAD or unborn branch comes from
`git symbolic-ref` and `git rev-parse`, not from `git status`, which compares
every file and takes the care described
[below](#what-is-not-committed-stagers).

One `git for-each-ref` lists the branches with their upstreams. How many
commits a branch has takes a walk of its whole history, so the window asks for
it after the repository opens (`counts.rs`), and only for the current branch
and the checked ones among the 300 tips the graph follows.

One tip alone takes a `git rev-list --count`. Several take one
`git rev-list --parents <tips> --`, and the commits each tip reaches are
counted from its output, whatever order it lists them in. When that output
passes 8 MiB, about 100,000 commits, or the walk fails, each tip takes a
`git rev-list --count` of its own, one after another.

## Deleting a branch (`branches.rs`)

`delete_branch` deletes only what the user agreed to: the branch, the commit it
is on, and how many commits are lost with it. The first call has no agreement,
so it deletes nothing and its error carries those three for the window to ask.
The second one brings them back. They are read again each time, and if they are
no longer the same it is a new question.

1. `git worktree list --porcelain`: a branch that is checked out, here or in
   another worktree, is refused before there is a question.
2. `git rev-list --count <tip> --not --exclude=refs/heads/<name> --glob=refs/heads/* --remotes --tags --`
   counts the commits that no other branch, remote-tracking branch or tag
   reaches. Any other ref, such as a stash or `refs/bisect/*`, and a detached
   `HEAD` do not count.
3. `git branch -D -- <name>`. `-d` would add nothing: it compares only with the
   upstream, or with `HEAD` when there is none, so it refuses a branch merged
   into another one or pushed without an upstream.

## Watching `.git` (`watch.rs`)

`Watch` calls back when something changes what the window shows, through
`notify`: inotify on Linux, FSEvents on macOS, `ReadDirectoryChangesW` on
Windows. `git rev-parse --absolute-git-dir --git-common-dir` finds the
folders, so a linked worktree, whose `.git` is a file, a submodule and a bare
repository work the same.

| Watched | Reports |
| --- | --- |
| The git folder of this work tree, without what is inside its folders | `Index` for `index`, `Refs` for `HEAD` |
| The common one, the same way | `Refs` for `packed-refs` and `config` |
| `refs` and `reftable`, whole | `Refs` for anything |

- Reads are not reported. By default `notify` also tells that a file was
  opened, and git opens `HEAD` and the refs to read them: each read would ask
  for the next one. The client's own reads write nothing in `.git`.
- A `*.lock` is left out: git writes it first and renames it over the file.
- Symlinks are not followed. A repository could hold one to `/`.
- The watch starts before the repository is read, so nothing falls in between.

## Reading the history (`graph.rs`, `log.rs`)

One
`git log --date-order -z --encoding=UTF-8 --format=%H%x1f%P%x1f%aN<%aE>%an<%ae>%x1f%s%x1e%(trailers:only,unfold) --no-color --max-count=1001 <tips> --`
call, with at most 300 tips, gives the hash, parents, author after `.mailmap`
(`%aN`, `%aE`) and as recorded (`%an`, `%ae`), summary and trailer block of
the latest commits of the checked branches; asking for one more than the
limit tells whether there are more. Co-authors are the `Co-authored-by:`
lines of the trailer block, matched like VS Code does; one that names the
author again (under either identity) only adds an address to the author.

Git does not record the branch a commit was made on, so the graph works it out
from that same output, with no other call. A checked branch names the commits
drawn in its color. Any other, deleted ones included, has the name that the
subject of the merge that brought it in gives: `Merge branch 'x'` and its
variants (git, GitLab), `Merge pull request #1 from owner/x` (GitHub), `Merge
pull request '…' (#1) from x into y` (Gitea, Forgejo) and `Merged in x (pull
request #1)` (Bitbucket).

The same walk numbers the line of each branch, named or not, and every stroke
of the graph carries the number of its branch. `branch_path` follows one from
the commit it left to the one that merged it. A deleted branch that was merged,
went on and was merged again is one line, because both merges name it.

The hover asks
`git show --encoding=UTF-8 --no-color --no-textconv --no-ext-diff --ignore-submodules=none -M -m --first-parent --root --numstat -z --date=format-local:%Y-%m-%d %H:%M --format=%H%x1f%aN<%aE>%an<%ae>%x1f%at%x1f%ad%x1f%(trailers:only,unfold)%x1e%B%x1d <oid> --`
and then one `git for-each-ref --points-at=<oid>` for the tags on that
commit, the first time a commit's card opens or the right sidebar shows it.
An unborn branch skips the calls.

When one of these reads, the `git log -1` of the latest commit or that of a
Home card prints more than 8 MiB, it runs again with `%<(N,trunc)` before the
message or subject and before the trailers. N is 16384 for one commit, the
most git takes, and 1026 for the history, because git pads every field to N.
The padding is dropped and the text is cut two bytes before N, ahead of the
`..` git writes and of what older versions leave after it. Of the trailers
only whole lines stay. `%<(N,trunc)` does not shorten a text that is not
UTF-8, nor characters without a width, so a third read asks for the hash, the
parents and the dates alone, and the message is `…`.

The link to GitHub is a read of its own, because `git show` fails in a partial
clone for a file that was never downloaded, and that commit is on GitHub. For
each GitHub remote, until one has the commit:
`git rev-list --max-count=1 <oid> --not --remotes=<remote> --` prints nothing
when a remote-tracking branch of that remote reaches it, and a hash when none
does. A push and a fetch move those branches, so nothing is asked of the
network.

## Reading one file's change (`diff.rs`)

The viewer compares two whole texts. Both come from one patch with the whole
file around it (`--unified=1000000`): the context and the removed lines are the
old text, the context and the added lines the new one. Git still settles line
endings, links, binary files and submodules, and the client opens no file of
the repository. A file past the limits (50,000 lines, 8 MiB of patch, 16 KiB in
one line) is asked for again with three lines of context. Both sides are then an
excerpt, put together the same way: the `@@` line over each stretch goes on both
and says where in the file it is.

## What is not committed (`stage.rs`)

`git status` and `git diff` compare the work tree with the index, and there git
runs the `clean` and `process` commands of the filters a repository names. A
read must not, so each of these reads first lists the `filter.*` keys and turns
every driver off with
`-c filter.<name>.clean= -c filter.<name>.process= -c filter.<name>.required=false`:
git runs nothing for an empty value. A driver that `-c` cannot name (git splits
it at the first `=`) refuses the read. `--ignore-submodules=dirty` keeps git
from running inside a submodule, with that one's config.

| What | Git |
| --- | --- |
| The changes | `status --porcelain -z --untracked-files=all --ignore-submodules=dirty`, with `status.renames` off: one row for each path |
| What a commit takes of a file | `diff --cached` |
| What it leaves out | `diff`, with `diff.autoRefreshIndex` off, which would write the index. `diff --ours` for a conflict, and `diff --no-index /dev/null ./<path>` for a file git does not track |
| Stage a file | `add -- <path>`, or `rm --cached -f -q -- <path>` when it is gone: `add` would also take a folder that has its name now |
| Stage every file | `add --all` |
| Unstage | `reset -q -- <path>`, or `-- .` for all. Never without a path: that would end a merge under way |
| Remember what is staged | `write-tree`, with the commit `HEAD` is on. `diff-index --cached --raw -z <tree>` before and after each step tells which paths it changed and what it left in them |
| Put it back | `reset -q <tree> -- <paths>`, only the paths the steps changed that are still as they left them, then `add -N` for the files that had it. When `HEAD` has moved, `diff-tree -r` names the paths it changed: those stay. A path left alone is named in a warning, unless `HEAD` changed it and nothing of it is staged. Many paths, or a name that is not Unicode, go as `.` with the others excluded. While `index.lock` is held it tries again for about a second, and reads everything again each time |
| Commit | `commit --cleanup=whitespace --message=<message>`, which keeps a line that starts with `#` |

Every path is a `:(literal)` pathspec. The commands that write run the
repository's filters and hooks, as in a terminal, and an error names only the
subcommand, never the message or the paths.
