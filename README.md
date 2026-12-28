<p align="center">
  <img src="assets/icon.svg" width="128" alt="Cthulhu Git logo">
</p>

# Cthulhu Git

A small desktop Git client written in Rust with [egui/eframe](https://github.com/emilk/egui).
It uses the Git installed on the machine. Open a repository with the system
folder dialog or from the recent list to see its current branch, latest
commit and commit history.

When something changed, **Commit** in the bottom bar shows each file and its
diff, stages the ones you check and commits them. Fetch, fast-forward pull and
switching to or deleting a local branch are there too. There is no push yet.

## Requirements

- [rustup](https://rustup.rs). The toolchain is pinned to Rust **1.101.0** in
  `rust-toolchain.toml`, so the first `cargo` command installs it automatically.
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

## Install

Linux x86_64 with glibc 2.39 or newer (Ubuntu 24.04, Debian 13, Fedora 40 or later):

```bash
curl -fsSL https://don-linux.github.io/cthulhu-git-packages/install.sh | sh
```

That script adds the signed APT repository on Debian and Ubuntu, or the signed RPM repository on Fedora. On another distribution, or without `sudo`:

```bash
curl -fsSL https://don-linux.github.io/cthulhu-git-packages/install.sh | sh -s -- --portable
```

`--portable` installs the `.tar.gz` under `~/.local`. Direct downloads of the AppImage, `.deb`, `.rpm` and `.tar.gz` stay on the [releases page](https://github.com/don-linux/Cthulhu-Git/releases).

Windows: download `cthulhu-git-windows-setup.exe` (per-user installer) or `cthulhu-git-windows-portable.zip` from the same page. Both are unsigned. On the Windows Server 2022 virtual machine the SmartScreen "Windows protected your PC" screen did not appear; opening the marked files showed the older "Open File - Security Warning" instead.

macOS: download `cthulhu-git-macos.dmg` and copy `Cthulhu Git.app` to Applications. The app is not signed by Apple. On the macOS 26.6.2 virtual machine Gatekeeper blocked the quarantined app; **Open Anyway** then asked for an administrator password, which that machine did not have. From a terminal, `xattr -dr com.apple.quarantine "/Applications/Cthulhu Git.app"` is the other way past quarantine.

## Screenshots

![Home: the ten most recent repositories, each with its branch and latest commit](docs/images/home.png)

![A repository: branches on the left, the history graph in the middle, the latest commit on the right](docs/images/repository.png)

## Platform support

Linux, macOS and Windows are supported by design: the platform-specific code
(fallback paths, execute-bit check, `CREATE_NO_WINDOW`, path normalization)
is behind `cfg` and compiles for all three targets.

| Platform | Status |
| -------- | ------ |
| Linux x86_64 | Built, tested and run in a virtual machine: Ubuntu 24.04.5 LTS, kernel 6.12.120, X11 with XFCE 4.18, Git 2.43.0. Packaged on that machine as AppImage, `.deb`, `.rpm` and `.tar.gz`; the `.deb` was installed, launched and removed, and the AppImage and `.tar.gz` binaries were launched. CI also builds those packages on Ubuntu 24.04 (glibc 2.39+: Ubuntu 24.04, Debian 13, Fedora 40 or later). `install.sh` installed the `.deb` from a signed local APT repository on a clean Ubuntu 24.04 container, the `.tar.gz` under `~/.local` with `--portable`, and the `.rpm` from a signed local DNF repository on Fedora 41; `cthulhu-git --version` printed `0.0.10` in each case. Wayland and a Fedora desktop session have not been tested |
| Windows x86_64 | Built, tested and run in a virtual machine: Windows Server 2022 Datacenter 21H2 (build 10.0.20348.6019), with Git 2.56.1.windows.1 and Windows PowerShell 5.1. Tests run in CI (`windows-2025`); packaged by CI as a per-user installer and a portable zip, not signed. Windows 10 and 11 desktop editions and Windows on ARM64 have not been tested |
| macOS Apple Silicon and Intel | Built, tested and run in a virtual machine: macOS 26.6.2 (build 25G83, Apple Silicon), with `/bin/zsh`, Homebrew Git 2.56.0 and Apple Git 2.54.0. Tests run in CI (`macos-26`), also with Apple Git. Packaged by CI as one universal app (`arm64` + `x86_64`), built for macOS 11+, ad-hoc signed and not notarized. The Intel build is only compiled, and macOS versions before 26.6.2 have not been tested |

Downloads for every platform are on the
[releases page](https://github.com/don-linux/Cthulhu-Git/releases).

## License

[GPL-3.0-or-later](LICENSE) © 2026 Fernando Diaz / don-linux. Releases up to
0.0.10 were published under the MIT license.
