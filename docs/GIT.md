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
     (MacPorts), then the Command Line Tools or Xcode `git` when that file
     exists. `/usr/bin/git` is the Xcode stub that opens the installer, so it
     is skipped on `PATH` and tried only after one of those developer copies is
     present, or when the folder `xcode-select -s` chose has a `git`
     (`/var/db/xcode_select_link`), such as an Xcode under another name.
   - Windows: `%ProgramFiles%\Git\cmd\git.exe`, `%ProgramFiles%\Git\bin\git.exe`,
     `%ProgramFiles(x86)%\Git\cmd\git.exe`,
     `%LOCALAPPDATA%\Programs\Git\cmd\git.exe`, `%USERPROFILE%\scoop\shims\git.exe`,
     `%ProgramW6432%\Git\cmd\git.exe`, `%ProgramData%\chocolatey\bin\git.exe`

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
- stdout or stderr over 8 MiB is an error, never a cut answer. `git --version`
  is killed after 1 s, reads after 60 s, and fetch, pull or a switch after
  3 minutes. On Linux and macOS the limit signals the whole process group, and
  on Windows a Job Object assigned at spawn ends git and every helper still
  in that job, including one whose parent already exited, so a helper git
  spawned does not keep the pipe open. `taskkill` is the fallback when the
  job cannot be created or assigned. When git ends by itself, what it leaves
  running with its output closed goes on, as in a terminal: a job that a hook
  put in the background, or the credential cache's daemon;
- on Windows the process is created with `CREATE_NO_WINDOW` so no console
  flashes.

Git's `safe.directory` protection is respected: a repository owned by another
user produces an error that includes a shell-quoted
`git config --global --add safe.directory <root>` command to trust it.
"not a git repository" is matched only when it is the primary fatal, so a
path that merely contains those words is not mistyped. Git 2.15's capital
"Not a git repository" counts too.

## Reading the repository (`repo.rs`)

`git rev-parse --show-toplevel` gives the root (normalized with `dunce`,
which also removes Windows `\\?\` prefixes and converts `C:/...` paths). Only
the newline Git itself added is stripped, so a directory whose name ends in
CR or LF keeps that byte. A bare repository uses `--absolute-git-dir`
instead. The branch, detached HEAD or unborn branch comes from
`git symbolic-ref` and `git rev-parse`, not from `git status`: status
refreshes the index and would run clean and process filters planted in the
repository.

One `git for-each-ref` lists the branches with their upstreams. How many
commits a branch has takes a `git rev-list --count` of its own, so the window
asks for it after the repository opens, and only for the current branch and the
checked ones.

## Reading the history (`graph.rs`, `log.rs`)

One
`git log --date-order -z --encoding=UTF-8 --format=%H%x1f%P%x1f%aN<%aE>%an<%ae>%x1f%s%x1e%(trailers:only,unfold) --no-color --max-count=1001 <tips> --`
call, with at most 300 tips, gives the hash, parents, author after `.mailmap`
(`%aN`, `%aE`) and as recorded (`%an`, `%ae`), summary and trailer block of
the latest commits of the checked branches; asking for one more than the
limit tells whether there are more. Co-authors are the `Co-authored-by:`
lines of the trailer block, matched like VS Code does; one that names the
author again (under either identity) only adds an address to the author.

The hover asks
`git show --encoding=UTF-8 --no-color --no-textconv --no-ext-diff --ignore-submodules=none -M -m --first-parent --root --numstat -z --date=format-local:%Y-%m-%d %H:%M --format=%H%x1f%aN<%aE>%an<%ae>%x1f%at%x1f%ad%x1f%(trailers:only,unfold)%x1e%B%x1d <oid> --`
and then one `git for-each-ref --points-at=<oid>` for the tags on that
commit, the first time a commit's card opens or the right sidebar shows it.
An unborn branch skips the calls.
