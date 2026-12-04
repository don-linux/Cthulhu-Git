//! GitHub CLI as a source of the token (`gh auth token`).

use std::ffi::{OsStr, OsString};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use zeroize::Zeroizing;

use super::token::Token;
use crate::git::{HOMEBREW_DIRS, is_executable, path_candidates};

const GH_NAME: &str = if cfg!(windows) { "gh.exe" } else { "gh" };
const GH_TIMEOUT: Duration = Duration::from_secs(5);
/// The most of `gh auth token`'s output that is read: a token is far shorter.
const GH_OUTPUT_CAP: usize = 64 * 1024;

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

fn gh_fallbacks(home: Option<&Path>, program_files: Option<OsString>) -> Vec<PathBuf> {
    let mut paths = if cfg!(windows) {
        program_files
            .map_or_default(|dir| vec![PathBuf::from(dir).join("GitHub CLI").join(GH_NAME)])
    } else {
        HOMEBREW_DIRS
            .iter()
            .chain(&["/usr/bin"])
            .map(|dir| Path::new(dir).join(GH_NAME))
            .collect()
    };
    if let Some(home) = home {
        paths.push(home.join(".local").join("bin").join(GH_NAME));
    }
    // A relative home or `ProgramFiles` would resolve against the current
    // directory, where a repository could plant its own gh.
    paths.retain(|path| path.is_absolute());
    paths
}

/// The first executable `gh` on `PATH`, then among `fallbacks`. A file
/// without the execute bit is skipped, so an earlier non-executable does not
/// hide `/usr/bin/gh`.
fn find_gh(path_var: Option<&OsStr>, fallbacks: Vec<PathBuf>) -> Option<PathBuf> {
    path_candidates(path_var, GH_NAME)
        .chain(fallbacks)
        .find(|path| is_executable(path))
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
        command.creation_flags(crate::git::CREATE_NO_WINDOW);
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
    let reader = thread::Builder::new()
        .name("gh output".to_owned())
        .spawn(move || {
            // Allocated once at the cap: growing would free copies of the
            // token without wiping them.
            let mut bytes = Zeroizing::new(Vec::with_capacity(GH_OUTPUT_CAP));
            let _ = (&mut stdout)
                .take(GH_OUTPUT_CAP as u64)
                .read_to_end(&mut bytes);
            let _ = sender.send(bytes);
        });
    if let Err(error) = reader {
        // Not waited on yet, so the pid is still gh's.
        let _ = child.kill();
        let _ = child.wait();
        return Err(GhError::Start(error));
    }
    let started = Instant::now();
    let success = loop {
        match crate::git::has_exited(&mut child) {
            // Returns at once: gh has exited.
            Ok(true) => break child.wait().map_err(GhError::Wait)?.success(),
            Ok(false) if started.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                drop(receiver);
                return Err(GhError::TimedOut);
            }
            Ok(false) => thread::sleep(Duration::from_millis(10)),
            // The pid may no longer be gh's: nothing is signaled.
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
        let plant = |folder: &Path, mode| {
            std::fs::create_dir_all(folder).expect("dir");
            let gh = folder.join("gh");
            std::fs::write(&gh, "#!/bin/sh\n").expect("write");
            std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(mode)).expect("chmod");
            gh
        };
        // A relative entry that reaches an executable gh from the current
        // directory, as a repository's own `bin` would: only the absolute
        // filter skips it.
        let planted = dir.path().join("planted");
        plant(&planted, 0o755);
        let cwd = std::env::current_dir().expect("current dir");
        let relative = cwd
            .components()
            .skip(1)
            .map(|_| std::path::Component::ParentDir)
            .collect::<PathBuf>()
            .join(planted.strip_prefix("/").expect("absolute temp dir"));
        assert!(is_executable(&relative.join("gh")), "{relative:?}");

        let gh = plant(dir.path(), 0o755);
        let path = std::env::join_paths([relative.as_path(), dir.path()]).expect("join");
        assert_eq!(find_gh(Some(&path), Vec::new()), Some(gh));

        plant(dir.path(), 0o644);
        let later = dir.path().join("later");
        let next = plant(&later, 0o755);
        let path =
            std::env::join_paths([relative.as_path(), dir.path(), later.as_path()]).expect("join");
        assert_eq!(find_gh(Some(&path), Vec::new()), Some(next));

        // The user-local install is listed under an absolute home only: a
        // relative one would resolve against the current directory.
        for (home, listed) in [("/home/ada", true), ("rel", false), ("", false)] {
            let fallbacks = gh_fallbacks(Some(Path::new(home)), None);
            let local = Path::new(home).join(".local").join("bin").join("gh");
            assert_eq!(fallbacks.contains(&local), listed, "{home:?}");
            assert!(
                fallbacks.iter().all(|path| path.is_absolute()),
                "{home:?}: {fallbacks:?}"
            );
        }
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

        // Only a gh that exits signed in hands over the token it printed,
        // read up to the 64 KiB cap: 60 KiB of blanks before it still fit.
        let token = "ghp_abcdefghijklmnopqrstuvwxyz";
        for (script, expected) in [
            (format!("printf {token}; exit 0"), Some(token)),
            (format!("printf {token}; exit 1"), None),
            (format!("printf '%61440s' ''; printf {token}"), Some(token)),
        ] {
            let got = run_gh(
                Command::new("/bin/sh").args(["-c", &script]),
                Duration::from_secs(5),
            );
            assert_eq!(got.as_ref().ok().map(Token::expose), expected, "{script}");
        }
    }
}
