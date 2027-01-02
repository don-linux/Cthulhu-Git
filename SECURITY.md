# Security policy

## Reporting a vulnerability

Please do not open a public issue. Report it privately, either way:

- GitHub: the **Security** tab of this repository → **Report a
  vulnerability**.
- Email: [donlinuxdev@gmail.com](mailto:donlinuxdev@gmail.com).

Say what an attacker controls (a repository you open, its config, a remote,
the network) and what the client then does. A repository or a script that
reproduces it helps most.

## Supported versions

The project is pre-1.0: fixes go into the next release only. Use the latest
one from the [releases page](https://github.com/don-linux/Cthulhu-Git/releases).

## What the client promises

- **A repository is untrusted.** Opening it and reading its history, a
  commit, a patch or its uncommitted changes runs none of its hooks, filters, textconv or diff
  drivers, fsmonitor or ssh command, and does not connect to download a
  missing object unless you start the app with `GIT_NO_LAZY_FETCH=0`.
  Staging, committing, fetch, pull, a branch switch and deleting a branch
  refuse a repository without a `.git`, such as a bare one a clone carries with
  hooks of its own.
- **On Windows, no library is loaded from the folder the app was started
  in.** Before the window opens, the app moves to the folder of its own
  executable. It looks for no `dxcompiler.dll` or `conpty.dll`, and uses
  Vulkan only when `vulkan-1.dll` is installed in `System32`.
- **The GitHub token goes only to `api.github.com`**, over HTTPS, on a
  request that started there and never left it. It is never written to a
  log, an error message or `settings.json`: it is kept in the system
  keychain, or for that session only when no keychain answers.
- **Every git child is contained**: inherited `GIT_*` variables are removed
  (except the SSH and askpass ones), its output is capped, and it is killed
  when its time runs out, also after the window was closed on a write.
- **The settings file** is never corrupted, never overwritten after a failed
  load, and never written through a symlink.

The full list, with the tests that hold each promise:
[`AGENTS.md` → Security invariants](AGENTS.md#security-invariants). What is
sent over the network, and to whom: [`docs/NETWORK.md`](docs/NETWORK.md).

## Out of scope

Staging, committing, fetch, pull, a branch switch and deleting a branch run what
the repository's config names (its ssh command, credential helper, hooks,
filters and `gpg.program`), as `git` does in a terminal: open a folder you did not create only if you would run
`git` in it. That and the other known limits are in
[`docs/LIMITS.md`](docs/LIMITS.md).
