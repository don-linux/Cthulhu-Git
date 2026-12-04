//! Which shell the terminal starts, and the environment and working folder
//! it starts in. Only an absolute shell runs, so a repository cannot plant
//! one. On Unix the names the git commands scrub are unset for the shell
//! too; on Windows the GitHub token names are blanked.

use std::collections::HashMap;
#[cfg(unix)]
use std::ffi::{OsStr, OsString};
use std::path::Path;

use super::TerminalError;

/// Program and arguments for the PTY child.
#[derive(Debug)]
pub(super) struct ShellArgv {
    pub(super) program: String,
    pub(super) args: Vec<String>,
}

/// The shell for the PTY, from this process's environment.
#[cfg(unix)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "one signature with the Windows `shell`, which fails with `TerminalError::NoPowerShell`"
)]
pub(super) fn shell() -> Result<ShellArgv, TerminalError> {
    let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    Ok(shell_argv(
        std::env::var_os("SHELL").as_deref(),
        passwd_shell(&passwd, rustix::process::getuid().as_raw()).as_deref(),
        &vars_to_unset(std::env::vars_os()),
    ))
}

/// PowerShell, quoted for ConPTY. ConPTY merges `Options.env` into the
/// parent environment, so no inherited name can be removed here:
/// [`shell_env`] blanks the token ones.
#[cfg(windows)]
pub(super) fn shell() -> Result<ShellArgv, TerminalError> {
    let argv = windows_shell_argv(
        std::env::var("ProgramFiles").ok().as_deref(),
        std::env::var("SystemRoot").ok().as_deref(),
        |path| Path::new(path).is_file(),
    )?;
    Ok(ShellArgv {
        program: conpty_program(&argv.program),
        args: argv.args,
    })
}

/// Argv for the embedded shell.
///
/// macOS is a login shell (`-l`) so `/etc/zprofile` and `~/.zprofile` run.
/// Linux stays non-login, so an interactive bash still reads `~/.bashrc`.
/// A relative, empty, non-Unicode, missing, or non-executable `SHELL` uses
/// an absolute executable `passwd_shell`. macOS then tries `/bin/zsh`.
/// `/bin/sh` is the last resort.
/// `unset` is applied with `/usr/bin/env -u`, which can remove names.
/// `Options.env` can only add them.
#[cfg(unix)]
fn shell_argv(
    shell: Option<&OsStr>,
    passwd_shell: Option<&str>,
    unset: &[impl AsRef<str>],
) -> ShellArgv {
    let program = [
        shell.and_then(OsStr::to_str),
        passwd_shell,
        cfg!(target_os = "macos").then_some("/bin/zsh"),
    ]
    .into_iter()
    .flatten()
    .find(|candidate| Path::new(candidate).is_absolute() && is_executable(candidate))
    .unwrap_or("/bin/sh")
    .to_owned();
    let login = cfg!(target_os = "macos").then(|| "-l".to_owned());
    let mut args: Vec<String> = unset
        .iter()
        .flat_map(|name| ["-u".to_owned(), name.as_ref().to_owned()])
        .collect();
    if args.is_empty() {
        return ShellArgv {
            program,
            args: login.into_iter().collect(),
        };
    }
    args.push("--".to_owned());
    args.push(program);
    args.extend(login);
    ShellArgv {
        program: "/usr/bin/env".to_owned(),
        args,
    }
}

/// A file with an execute bit. A missing path or a mode without one falls
/// through, so the PTY is not pointed at a file `execve` will reject.
#[cfg(unix)]
fn is_executable(path: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// PowerShell, as a pure function of the Windows environment.
///
/// `Command` searches the working directory before `PATH`, so a bare
/// `powershell.exe` would run a binary planted in the repository. Order is
/// `%ProgramFiles%\PowerShell\7\pwsh.exe`, then
/// `%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`.
/// Relative paths are skipped. `COMSPEC` is not a candidate: a relative
/// value would search the repository, and an absolute one is often `cmd.exe`.
#[cfg(any(windows, test))]
fn windows_shell_argv(
    program_files: Option<&str>,
    system_root: Option<&str>,
    exists: impl Fn(&str) -> bool,
) -> Result<ShellArgv, TerminalError> {
    windows_file(program_files, r"PowerShell\7\pwsh.exe", &exists)
        .or_else(|| {
            windows_file(
                system_root,
                r"System32\WindowsPowerShell\v1.0\powershell.exe",
                &exists,
            )
        })
        .map(|program| ShellArgv {
            program,
            args: vec!["-NoLogo".to_owned()],
        })
        .ok_or(TerminalError::NoPowerShell)
}

/// `child` under `root`, when that path is absolute and `exists`. A
/// relative path would be searched for in the working directory.
#[cfg(any(windows, test))]
pub(super) fn windows_file(
    root: Option<&str>,
    child: &str,
    exists: &impl Fn(&str) -> bool,
) -> Option<String> {
    let path = windows_join(root?, child);
    (windows_path_is_absolute(&path) && exists(&path)).then_some(path)
}

/// alacritty builds the ConPTY command line by pasting the program in
/// unquoted, and `CreateProcessW` then splits `C:\Program Files\...` at the
/// space and tries `C:\Program.exe` first. Windows paths cannot contain `"`.
#[cfg(any(windows, test))]
fn conpty_program(path: &str) -> String {
    format!("\"{path}\"")
}

#[cfg(any(windows, test))]
fn windows_join(base: &str, child: &str) -> String {
    let base = base.trim_end_matches(['\\', '/']);
    format!("{base}\\{child}")
}

/// Drive path (`C:\...`) or UNC (`\\server\share`). `Path::is_absolute` is
/// false for both when this code is tested on Unix.
#[cfg(any(windows, test))]
fn windows_path_is_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/')
    {
        return true;
    }
    bytes.len() >= 3 && bytes[0] == b'\\' && bytes[1] == b'\\'
}

/// What alacritty sets for the child from the window id `tty::new` is given.
/// The strip has no window of its own, so both would be `0`: a tool that
/// reads `WINDOWID` would act on no window, and one that reads the other
/// would take the shell for Alacritty's.
#[cfg(unix)]
const ALACRITTY_VARS: [&str; 2] = ["ALACRITTY_WINDOW_ID", "WINDOWID"];

/// Names the shell must not see: the inherited ones git commands scrub, plus
/// the GitHub token variables, and [`ALACRITTY_VARS`]. A name that is not
/// Unicode is skipped, as the git scrub does; a value that is not Unicode does
/// not matter.
#[cfg(unix)]
fn vars_to_unset(vars: impl IntoIterator<Item = (OsString, OsString)>) -> Vec<String> {
    let mut names: Vec<String> = vars
        .into_iter()
        .filter_map(|(name, _)| name.into_string().ok())
        .filter(|name| {
            cthulhu_git::git::inherited_git_var_is_cleared(name)
                || cthulhu_git::github::TOKEN_VARS
                    .iter()
                    .any(|token| cthulhu_git::git::env_names_match(token, name))
        })
        .chain(ALACRITTY_VARS.map(str::to_owned))
        .collect();
    names.sort();
    names
}

/// The shell on `uid`'s line of `/etc/passwd`. Every other line is skipped,
/// a comment or a blank line too.
#[cfg(unix)]
fn passwd_shell(text: &str, uid: u32) -> Option<String> {
    let uid = uid.to_string();
    text.lines().find_map(|line| {
        let mut fields = line.splitn(7, ':');
        let id = fields.nth(2)?;
        let shell = fields.nth(3)?;
        (id == uid && !shell.is_empty()).then(|| shell.to_owned())
    })
}

pub(super) fn ensure_cwd(path: &Path) -> Result<(), TerminalError> {
    #[cfg(unix)]
    {
        rustix::fs::access(path, rustix::fs::Access::EXEC_OK).map_err(|source| TerminalError::Cwd {
            path: path.to_path_buf(),
            source,
        })
    }
    #[cfg(not(unix))]
    {
        if path.is_dir() {
            Ok(())
        } else {
            Err(TerminalError::Cwd {
                path: path.to_path_buf(),
            })
        }
    }
}

/// Environment applied only to the PTY child.
///
/// `TERM` is `xterm-256color`, whose terminfo every system ships. `clear` and
/// the shell binding for Ctrl+L (`clear-screen`) write its `clear`
/// capability; a parent `TERM` of `dumb`, or an empty one, writes nothing.
/// Alacritty's `setup_env` also sets `TERM` and `COLORTERM`, but on the whole
/// process; `tty::Options.env` sets them for the child only.
///
/// A Dock launch leaves `LANG`, `LC_ALL`, and `LC_CTYPE` unset, and the shell
/// then treats the stream as ASCII: it gets [`FALLBACK_LOCALE`]. An existing
/// locale is left alone so the child inherits it.
///
/// ConPTY cannot remove an inherited name, but it writes these first and
/// skips the inherited ones of the same name. So on Windows the GitHub token
/// variables are given empty, which gh reads as no token. `GIT_*` names are
/// not: an empty `GIT_DIR` is not an unset one.
pub(super) fn shell_env(
    lang: Option<&str>,
    lc_all: Option<&str>,
    lc_ctype: Option<&str>,
) -> HashMap<String, String> {
    let mut env = HashMap::from([
        ("TERM".to_owned(), "xterm-256color".to_owned()),
        ("COLORTERM".to_owned(), "truecolor".to_owned()),
    ]);
    let blank = |value: Option<&str>| value.is_none_or(str::is_empty);
    if blank(lang) && blank(lc_all) && blank(lc_ctype) {
        env.insert("LANG".to_owned(), FALLBACK_LOCALE.to_owned());
    }
    if cfg!(windows) {
        for name in cthulhu_git::github::TOKEN_VARS {
            env.insert(name.to_owned(), String::new());
        }
    }
    env
}

/// The locale a shell started without one gets. Linux systems ship `C.UTF-8`
/// (Debian and Fedora long before glibc 2.35 added it, and musl needs no
/// locale files), but have `en_US.UTF-8` only where it was generated: bash
/// warns that it cannot set a locale that is missing. macOS ships
/// `en_US.UTF-8`.
const FALLBACK_LOCALE: &str = if cfg!(target_os = "linux") {
    "C.UTF-8"
} else {
    "en_US.UTF-8"
};

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::thread;
    #[cfg(unix)]
    use std::time::Duration;

    #[cfg(unix)]
    use eframe::egui;

    use super::*;
    #[cfg(unix)]
    use crate::ui::terminal::{ShellSession, tests::test_metrics};

    /// What runs when neither `SHELL` nor the passwd shell can.
    #[cfg(unix)]
    const FALLBACK: &str = if cfg!(target_os = "macos") {
        "/bin/zsh"
    } else {
        "/bin/sh"
    };

    /// Program, then arguments.
    #[cfg(unix)]
    fn argv(shell: Option<&OsStr>, passwd: Option<&str>, unset: &[&str]) -> Vec<String> {
        let argv = shell_argv(shell, passwd, unset);
        std::iter::once(argv.program).chain(argv.args).collect()
    }

    /// (case, `/etc/passwd`, shell of uid 1000). A line that is not a user's
    /// does not end the search.
    #[cfg(unix)]
    #[test]
    fn passwd_shell_reads_past_lines_that_are_not_users() {
        #[rustfmt::skip]
        const PASSWD: &[(&str, &str, Option<&str>)] = &[
            ("comment", "# users\nme:x:1000:1000::/home/me:/bin/zsh", Some("/bin/zsh")),
            ("other uid", "root:x:0:0::/root:/bin/sh\nme:x:1000:1000::/home/me:/bin/zsh", Some("/bin/zsh")),
            ("empty shell", "me:x:1000:1000::/home/me:", None),
        ];
        for &(case, text, shell) in PASSWD {
            assert_eq!(passwd_shell(text, 1000).as_deref(), shell, "{case}");
        }
    }

    /// Names are unset through `env -u`, each one argument that no shell
    /// parses. A relative `SHELL` is never run: an absolute passwd shell
    /// comes next, then the fallback. macOS logs in (`-l`), Linux does not.
    #[cfg(unix)]
    #[test]
    fn shell_argv_runs_an_absolute_shell_without_the_unset_names() {
        use std::os::unix::ffi::OsStrExt;

        // Case, `SHELL`, passwd shell, names to unset, program then arguments.
        type Row = (
            &'static str,
            Option<&'static str>,
            Option<&'static str>,
            &'static [&'static str],
            &'static [&'static str],
        );
        const ENV: &str = "/usr/bin/env";
        #[rustfmt::skip]
        const SHELLS: &[Row] = &[
            ("bash", Some("/bin/bash"), None, &[], &["/bin/bash"]),
            ("scrubbed", Some("/bin/bash"), None, &["GIT_DIR", "GH_TOKEN"],
                &[ENV, "-u", "GIT_DIR", "-u", "GH_TOKEN", "--", "/bin/bash"]),
            ("passwd shell", None, Some("/bin/bash"), &["GIT_EXEC_PATH"],
                &[ENV, "-u", "GIT_EXEC_PATH", "--", "/bin/bash"]),
            ("empty SHELL", Some(""), None, &[], &[FALLBACK]),
            ("odd name", Some("/bin/sh"), None, &["GIT_DIR;touch /tmp/x", "GH_TOKEN"],
                &[ENV, "-u", "GIT_DIR;touch /tmp/x", "-u", "GH_TOKEN", "--", "/bin/sh"]),
            ("relative SHELL", Some("./sh"), Some("/bin/bash"), &[], &["/bin/bash"]),
            ("relative passwd", Some("bash"), Some("bin/zsh"), &[], &[FALLBACK]),
            ("parent SHELL", Some("../sh"), None, &["GIT_DIR"], &[ENV, "-u", "GIT_DIR", "--", FALLBACK]),
        ];
        let login: &[&str] = if cfg!(target_os = "macos") {
            &["-l"]
        } else {
            &[]
        };
        for &(case, shell, passwd, unset, expected) in SHELLS {
            assert_eq!(
                argv(shell.map(OsStr::new), passwd, unset),
                [expected, login].concat(),
                "{case}"
            );
        }
        assert_eq!(
            argv(Some(OsStr::from_bytes(b"\xff")), None, &[]),
            [&[FALLBACK], login].concat(),
            "non-Unicode SHELL"
        );
    }

    #[cfg(unix)]
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "re-runs this test binary in another working directory"
    )]
    fn relative_shell_does_not_execute_a_planted_binary() {
        use std::os::unix::fs::PermissionsExt;

        let shell_before = std::env::var_os("SHELL");
        let dir = tempfile::TempDir::new().expect("temp dir");
        let marker = dir.path().join("marker");
        let planted = dir.path().join("sh");
        let script = format!("#!/bin/sh\ntouch '{}'\n", marker.display());
        std::fs::write(&planted, script).expect("write planted shell");
        std::fs::set_permissions(&planted, std::fs::Permissions::from_mode(0o755))
            .expect("chmod planted shell");

        let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
            .args([
                "--exact",
                "ui::terminal::launch::tests::child_relative_shell_does_not_execute_a_planted_binary",
                "--include-ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            // From the planted folder, `./sh` is the planted binary.
            .current_dir(dir.path())
            .env("SHELL", "./sh")
            .env("CTHULHU_TERMINAL_RELATIVE_SHELL_DIR", dir.path())
            .output()
            .expect("spawn child test");

        assert_eq!(std::env::var_os("SHELL"), shell_before);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "child failed:\n{stdout}\n{stderr}");
        assert!(
            stdout.contains("1 passed"),
            "child did not run:\n{stdout}\n{stderr}"
        );
    }

    /// Re-exec target for [`relative_shell_does_not_execute_a_planted_binary`].
    /// `SHELL=./sh` and the planted folder as working directory are set on
    /// this process only.
    #[cfg(unix)]
    #[test]
    #[ignore = "helper run by relative_shell_does_not_execute_a_planted_binary"]
    fn child_relative_shell_does_not_execute_a_planted_binary() {
        let Some(dir) = std::env::var_os("CTHULHU_TERMINAL_RELATIVE_SHELL_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let marker = dir.join("marker");
        let ctx = egui::Context::default();
        let metrics = test_metrics();
        let (session, closer) = match ShellSession::spawn(&dir, &ctx, &metrics) {
            Ok(started) => started,
            Err(error) => panic!("{error}"),
        };
        thread::sleep(Duration::from_millis(400));
        assert!(
            !marker.exists(),
            "relative SHELL executed the planted binary"
        );
        drop(session);
        closer.run();
    }

    /// A folder the shell cannot enter ends the terminal before a shell starts.
    #[test]
    fn missing_cwd_is_not_a_usable_shell_directory() {
        let missing = std::env::temp_dir().join("cthulhu-missing-cwd-does-not-exist");
        let metrics = crate::ui::terminal::tests::grid_metrics(80, 24, 8.0, 16.0);
        let ctx = eframe::egui::Context::default();
        let terminal = crate::ui::terminal::begin_shell(&ctx, &missing, &metrics);
        let crate::ui::terminal::Terminal::Exited(error) = terminal else {
            panic!("a shell was started in a missing folder");
        };
        #[cfg(unix)]
        let expected = format!(
            "Cannot enter {}: {}",
            missing.display(),
            rustix::io::Errno::NOENT
        );
        #[cfg(not(unix))]
        let expected = format!("Cannot enter {}.", missing.display());
        assert_eq!(error.to_string(), expected);
    }

    /// (`LANG`, `LC_ALL`, `LC_CTYPE`, `LANG` for the shell). A Dock launch has no
    /// locale, so the shell gets UTF-8, the one every Linux system ships there;
    /// a locale that is set is inherited. Windows, where ConPTY cannot remove a
    /// name, blanks the token ones.
    #[test]
    fn shell_env_names_the_terminal_and_fills_a_missing_locale() {
        let utf8 = Some(if cfg!(target_os = "linux") {
            "C.UTF-8"
        } else {
            "en_US.UTF-8"
        });
        #[rustfmt::skip]
        let cases = [
            (None, None, None, utf8),
            (Some(""), Some(""), Some(""), utf8),
            (Some("fr_FR.UTF-8"), None, None, None),
            (None, Some("C"), None, None),
            (None, None, Some("en_US.UTF-8"), None),
        ];
        let token = cfg!(windows).then_some("");
        for (lang, lc_all, lc_ctype, given) in cases {
            let env = shell_env(lang, lc_all, lc_ctype);
            let case = format!("{lang:?} {lc_all:?} {lc_ctype:?}");
            assert_eq!(env["TERM"], "xterm-256color", "{case}");
            assert_eq!(env["COLORTERM"], "truecolor", "{case}");
            assert_eq!(env.get("LANG").map(String::as_str), given, "{case}");
            for name in cthulhu_git::github::TOKEN_VARS {
                let value = env.get(name).map(String::as_str);
                assert_eq!(value, token, "{case} {name}");
            }
        }
    }

    #[test]
    fn windows_shell_prefers_pwsh_then_windows_powershell() {
        let pwsh = r"C:\Program Files\PowerShell\7\pwsh.exe";
        let powershell = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
        let both = windows_shell_argv(Some(r"C:\Program Files"), Some(r"C:\Windows"), |path| {
            path == pwsh || path == powershell
        })
        .expect("pwsh");
        assert_eq!(both.program, pwsh);
        assert_eq!(both.args, ["-NoLogo"]);
        assert_eq!(
            conpty_program(&both.program),
            r#""C:\Program Files\PowerShell\7\pwsh.exe""#
        );

        let second = windows_shell_argv(Some(r"C:\Program Files"), Some(r"C:\Windows"), |path| {
            path == powershell
        })
        .expect("powershell");
        assert_eq!(second.program, powershell);
        assert_eq!(second.args, ["-NoLogo"]);

        let relative = windows_shell_argv(Some(r"Program Files"), Some("Windows"), |_| true);
        assert!(relative.is_err(), "{relative:?}");

        let missing = windows_shell_argv(Some(r"C:\Program Files"), Some(r"C:\Windows"), |_| false);
        assert!(missing.is_err(), "{missing:?}");
    }

    #[cfg(unix)]
    #[test]
    fn non_executable_absolute_shell_falls_through() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::TempDir::new().expect("temp dir");
        let locked = dir.path().join("locked-shell");
        let next = dir.path().join("next-shell");
        std::fs::write(&locked, "#!/bin/sh\n").expect("write locked");
        std::fs::write(&next, "#!/bin/sh\n").expect("write next");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644))
            .expect("mode 0644");
        std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755)).expect("mode 0755");
        let locked = locked.to_str().expect("utf-8 locked path");
        let next = next.to_str().expect("utf-8 next path");
        for (passwd, program) in [(next, next), (locked, FALLBACK)] {
            let shell = argv(Some(OsStr::new(locked)), Some(passwd), &[]);
            assert_eq!(shell[0], program, "passwd shell {passwd}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn unset_names_ignore_values_and_names_that_are_not_unicode() {
        use std::os::unix::ffi::OsStringExt;

        let raw = |bytes: &[u8]| OsString::from_vec(bytes.to_vec());
        let vars = [
            (raw(b"GIT_DIR"), raw(b"\xff")),
            (raw(b"LANG"), raw(b"\xff")),
            (raw(b"GIT_\xff"), raw(b"x")),
            (raw(b"GITHUB_TOKEN"), raw(b"\xff")),
            (raw(b"GIT_SSH_COMMAND"), raw(b"ssh")),
            // Another variable on Unix, which git and gh never read.
            (raw(b"github_token"), raw(b"mine")),
            (raw(b"git_prompt_style"), raw(b"short")),
        ];
        // alacritty sets its window ids whatever this process inherited.
        assert_eq!(
            vars_to_unset(vars),
            ["ALACRITTY_WINDOW_ID", "GITHUB_TOKEN", "GIT_DIR", "WINDOWID"]
        );
    }
}
