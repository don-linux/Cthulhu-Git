//! GitHub CLI as a source of the token (`gh auth token`).

use std::ffi::OsString;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use zeroize::Zeroizing;

use super::token::Token;

const GH_TIMEOUT: Duration = Duration::from_secs(5);

/// Why GitHub CLI gave no token. No variant holds what gh printed, so the
/// token never reaches a message.
#[derive(Debug, thiserror::Error)]
pub enum GhError {
    #[error("GitHub CLI (gh) was not found.")]
    NotFound,
    #[error("Could not start GitHub CLI: {0}")]
    Start(#[source] io::Error),
    #[error("GitHub CLI did not answer in time.")]
    TimedOut,
    #[error("GitHub CLI failed: {0}")]
    Wait(#[source] io::Error),
    #[error("GitHub CLI is not signed in to github.com (run `gh auth login`).")]
    SignedOut,
    #[error("GitHub CLI did not print a token.")]
    NoToken,
}

/// Asks GitHub CLI for its github.com token (`gh auth token`). Only absolute
/// `PATH` entries and the usual install folders are searched, in the
/// environment `var` reads.
#[expect(
    clippy::disallowed_methods,
    reason = "GitHub CLI, found by absolute path, not git"
)]
pub fn gh_cli_token(var: impl Fn(&str) -> Option<OsString>) -> Result<Token, GhError> {
    let home = var("HOME")
        .or_else(|| var("USERPROFILE"))
        .map(PathBuf::from);
    let fallbacks = gh_fallbacks(home.as_deref(), var("ProgramFiles"));
    let gh = find_gh(var("PATH").as_deref(), fallbacks).ok_or(GhError::NotFound)?;
    run_gh(
        Command::new(&gh)
            .args(["auth", "token", "--hostname", "github.com"])
            .env("GH_PROMPT_DISABLED", "1")
            .env("NO_COLOR", "1"),
        GH_TIMEOUT,
    )
}

fn gh_name() -> &'static str {
    if cfg!(windows) { "gh.exe" } else { "gh" }
}

fn gh_fallbacks(home: Option<&Path>, program_files: Option<OsString>) -> Vec<PathBuf> {
    let mut paths = if cfg!(windows) {
        program_files
            .map_or_default(|dir| vec![PathBuf::from(dir).join("GitHub CLI").join("gh.exe")])
    } else {
        ["/opt/homebrew/bin/gh", "/usr/local/bin/gh", "/usr/bin/gh"]
            .into_iter()
            .map(PathBuf::from)
            .collect()
    };
    if let Some(home) = home {
        paths.push(home.join(".local").join("bin").join(gh_name()));
    }
    paths
}

/// Relative `PATH` entries resolve against the current directory, so a
/// repository could plant its own `gh`; they are skipped. A file without the
/// execute bit is skipped too, so an earlier non-executable does not hide
/// `/usr/bin/gh`.
fn find_gh(path_var: Option<&std::ffi::OsStr>, fallbacks: Vec<PathBuf>) -> Option<PathBuf> {
    path_var
        .into_iter()
        .flat_map(std::env::split_paths)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(gh_name()))
        .chain(fallbacks)
        .find(|path| is_executable_file(path))
}

fn is_executable_file(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

/// Runs `gh auth token` and reads the token it prints. The child is killed
/// when it runs past `timeout`. Its output may hold a token, so it is wiped
/// wherever it is dropped.
fn run_gh(command: &mut Command, timeout: Duration) -> Result<Token, GhError> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(GhError::Start)?;
    #[expect(
        clippy::expect_used,
        reason = "stdout is piped above, so `take` cannot come back empty"
    )]
    let mut stdout = child.stdout.take().expect("gh stdout is piped");
    // A grandchild of gh may hold the pipe after gh exits, so the reader is
    // waited for only as long as the budget lasts, never joined. A buffer
    // sent after that is wiped with the channel.
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Zeroizing::new(Vec::new());
        let _ = (&mut stdout).take(64 * 1024).read_to_end(&mut bytes);
        let _ = sender.send(bytes);
    });
    let started = Instant::now();
    let success = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if started.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                drop(receiver);
                return Err(GhError::TimedOut);
            }
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(error) => return Err(GhError::Wait(error)),
        }
    };
    if !success {
        return Err(GhError::SignedOut);
    }
    let stdout = match receiver.recv_timeout(timeout.saturating_sub(started.elapsed())) {
        Ok(bytes) => bytes,
        Err(RecvTimeoutError::Timeout) => return Err(GhError::TimedOut),
        Err(RecvTimeoutError::Disconnected) => Zeroizing::default(),
    };
    // Parsed in place, without a copy: text that is not UTF-8 is no token.
    std::str::from_utf8(&stdout)
        .ok()
        .and_then(Token::parse)
        .ok_or(GhError::NoToken)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn gh_is_found_only_on_absolute_path_entries() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::TempDir::new().expect("temp dir");
        let gh = dir.path().join("gh");
        std::fs::write(&gh, "#!/bin/sh\n").expect("write");
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let path = std::env::join_paths([PathBuf::from("relative/bin"), dir.path().to_path_buf()])
            .expect("join");
        assert_eq!(find_gh(Some(&path), Vec::new()), Some(gh.clone()));

        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o644)).expect("chmod");
        let later = dir.path().join("later");
        std::fs::create_dir(&later).expect("dir");
        let next = later.join("gh");
        std::fs::write(&next, "#!/bin/sh\n").expect("write");
        std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let path = std::env::join_paths([
            PathBuf::from("relative/bin"),
            dir.path().to_path_buf(),
            later,
        ])
        .expect("join");
        assert_eq!(find_gh(Some(&path), Vec::new()), Some(next));

        let home = tempfile::TempDir::new().expect("home");
        let local = home.path().join(".local").join("bin").join("gh");
        std::fs::create_dir_all(local.parent().expect("parent")).expect("dir");
        std::fs::write(&local, "#!/bin/sh\n").expect("write");
        std::fs::set_permissions(&local, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        assert!(
            gh_fallbacks(Some(home.path()), None)
                .iter()
                .any(|path| path == &local),
            "the user-local gh install must be on the fallback list"
        );
    }

    #[test]
    #[expect(clippy::disallowed_methods, reason = "`/bin/sh` stands in for gh")]
    fn run_gh_kills_a_hung_child_and_reads_only_a_signed_in_token() {
        let started = Instant::now();
        let result = run_gh(
            Command::new("/bin/sh").args(["-c", "sleep 5"]),
            Duration::from_millis(100),
        );
        assert!(matches!(result, Err(GhError::TimedOut)), "{result:?}");
        assert!(started.elapsed() < Duration::from_secs(3));

        // Only a gh that exits signed in hands over the token it printed.
        let token = "ghp_abcdefghijklmnopqrstuvwxyz";
        for (exit, expected) in [(0, Some(token)), (1, None)] {
            let script = format!("printf {token}; exit {exit}");
            let got = run_gh(
                Command::new("/bin/sh").args(["-c", &script]),
                Duration::from_secs(5),
            );
            assert_eq!(got.as_ref().ok().map(Token::expose), expected, "{script}");
        }
    }
}
