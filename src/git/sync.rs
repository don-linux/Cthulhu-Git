//! Fetch the current branch's upstream, and fast-forward pull.
//!
//! Fetch names one remote-tracking ref. It does not pass `--all` or `--prune`.
//! Pull is `git pull --ff-only --no-rebase`. `--no-rebase` is required:
//! Git 2.15 through 2.33 rebase anyway when `pull.rebase` or
//! `branch.<name>.rebase` is set, and `--ff-only` alone does not stop them.
//! A non-fast-forward leaves the work tree untouched.

use std::path::Path;
use std::time::Duration;

use super::exec::{Git, GitError, classify_failure, rejected};

/// Fetch and pull talk to a network. A local read stays on the shorter limit.
const NETWORK_TIMEOUT: Duration = Duration::from_mins(3);

/// `git pull --ff-only --no-rebase`, with no remote and no branch: git uses
/// the upstream. `--no-rebase` skips `pull.rebase` and `branch.<name>.rebase`
/// on every Git this app accepts. An explicit `--ff-only` still wins on 2.34+,
/// so a divergence is an error and not a merge commit.
const PULL_FF_ONLY_ARGS: &[&str] = &["pull", "--ff-only", "--no-rebase"];

/// One `git fetch -- <remote> <refspec>` for the current branch's upstream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchRequest {
    remote: String,
    refspec: String,
}

impl FetchRequest {
    pub fn remote(&self) -> &str {
        &self.remote
    }

    pub fn refspec(&self) -> &str {
        &self.refspec
    }

    /// Argv after `git`. `--` keeps a strange remote from being read as an option.
    pub fn args(&self) -> [&str; 4] {
        ["fetch", "--", &self.remote, &self.refspec]
    }
}

/// Builds the fetch from the branch's upstream configuration: the remote
/// (`branch.<name>.remote`), the ref on that remote (`branch.<name>.merge`), and
/// the remote-tracking ref git maps it to (`%(upstream)`).
///
/// `%(upstream:short)` cannot be split into remote and branch: a remote may be
/// called `team/origin`. The refspec writes the remote ref into its tracking
/// ref with `+`, so a rewritten upstream still updates. A plain
/// `git fetch origin main` would only fill `FETCH_HEAD`.
///
/// `None` for a local upstream (`.`), a remote that starts like an option, a
/// merge ref outside `refs/`, a tracking ref outside `refs/remotes/`, or a
/// character that would change the refspec.
pub fn fetch_request(remote: &str, merge: &str, tracking: &str) -> Option<FetchRequest> {
    let plain = |text: &str| !text.is_empty() && !text.chars().any(refspec_forbidden);
    let usable = remote != "."
        && !remote.starts_with('-')
        && plain(remote)
        && merge.starts_with("refs/")
        && plain(merge)
        && tracking.starts_with("refs/remotes/")
        && plain(tracking);
    usable.then(|| FetchRequest {
        remote: remote.to_owned(),
        refspec: format!("+{merge}:{tracking}"),
    })
}

/// ASCII controls, ASCII whitespace, and the characters git treats specially
/// in a refspec. Git accepts U+00A0 and other Unicode spaces in a ref name;
/// `is_whitespace` rejects those.
fn refspec_forbidden(ch: char) -> bool {
    ch.is_ascii_control()
        || ch.is_ascii_whitespace()
        || matches!(ch, ':' | '?' | '*' | '[' | '\\' | '^' | '~')
}

/// `safe.bareRepository=explicit` refuses a bare repository git finds on its
/// own. A clone can track one, with its own hooks and `core.sshCommand`, and
/// a write would run them. Reads stay without it, so opening a bare
/// repository still works. Git older than 2.38 ignores the key.
const BARE_GUARD: &[&str] = &["-c", "safe.bareRepository=explicit"];

fn network_args<'a>(tail: &[&'a str]) -> Vec<&'a str> {
    let mut args = Vec::with_capacity(BARE_GUARD.len() + tail.len());
    args.extend_from_slice(BARE_GUARD);
    args.extend_from_slice(tail);
    args
}

/// Fetches the upstream of local `branch` into its remote-tracking ref.
pub fn fetch(git: &Git, root: &Path, branch: &str) -> Result<(), GitError> {
    // `%(upstream)` comes from the last `remote` and the first `merge`, the
    // pair git itself uses, so the refspec matches the tracking ref.
    let remote = config_values(git, root, &format!("branch.{branch}.remote"))?.pop();
    let merge = config_values(git, root, &format!("branch.{branch}.merge"))?
        .into_iter()
        .next();
    let tracking = git.require_ok(
        root,
        &[
            "for-each-ref",
            "--format=%(upstream)",
            &format!("refs/heads/{branch}"),
        ],
    )?;
    let tracking = String::from_utf8_lossy(&tracking.stdout);
    let request = remote
        .zip(merge)
        .and_then(|(remote, merge)| fetch_request(&remote, &merge, tracking.trim_end()))
        .ok_or_else(|| {
            rejected(
                "git fetch",
                "the branch has no upstream that can be fetched",
            )
        })?;
    let fetch_args = request.args();
    let args = network_args(&fetch_args);
    git.require_ok_for(root, &args, NETWORK_TIMEOUT)?;
    Ok(())
}

/// Every value of `key`, in the order git reads them. Empty when the key is
/// not set; any other failure, such as a broken config file, is an error.
fn config_values(git: &Git, root: &Path, key: &str) -> Result<Vec<String>, GitError> {
    let args = ["config", "--get-all", "-z", key];
    let output = git.run(root, &args)?;
    if output.status.code() == Some(1) {
        return Ok(Vec::new());
    }
    if !output.status.success() {
        return Err(classify_failure(root, &args, output.status, &output.stderr));
    }
    let mut values: Vec<String> = output
        .stdout
        .split(|byte| *byte == 0)
        .map(|value| String::from_utf8_lossy(value).into_owned())
        .collect();
    // `-z` ends every value with NUL, so the last piece is empty.
    values.pop();
    Ok(values)
}

/// Fast-forwards the current branch to its upstream. Anything else is an error
/// and git leaves the repository as it was.
pub fn pull_ff_only(git: &Git, root: &Path) -> Result<(), GitError> {
    let args = network_args(PULL_FF_ONLY_ARGS);
    git.require_ok_for(root, &args, NETWORK_TIMEOUT)?;
    Ok(())
}

/// `git switch` arrived in 2.23. Older Git uses `git checkout`.
const SWITCH_SINCE: (u32, u32, u32) = (2, 23, 0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SwitchKind {
    /// `git switch --no-guess -- <name>`.
    Switch,
    /// `git checkout <name> --`, only for Git 2.15 through 2.22.
    Checkout,
}

/// A local branch switch that leaves `HEAD` attached to that branch.
///
/// On Git 2.53, `git checkout refs/heads/<name> --` detaches and skips the
/// worktree lock. `git switch --no-guess -- <name>` stays attached, refuses a
/// branch checked out elsewhere, and does not create a branch from
/// `checkout.defaultRemote`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchRequest {
    name: String,
    kind: SwitchKind,
}

impl SwitchRequest {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Argv after `git`. The branch is one argument after `--` on Git 2.23+,
    /// so a name such as `-switch` is not an option.
    pub fn args(&self) -> Vec<&str> {
        match self.kind {
            SwitchKind::Switch => vec!["switch", "--no-guess", "--", self.name.as_str()],
            SwitchKind::Checkout => vec!["checkout", self.name.as_str(), "--"],
        }
    }
}

/// Builds the switch for a local branch name.
///
/// `None` when the name cannot be a ref under `refs/heads/`, and, on Git older
/// than 2.23, when the name starts with `-` (checkout would read it as an option).
pub fn switch_request(version: (u32, u32, u32), name: &str) -> Option<SwitchRequest> {
    if !branch_name_is_switchable(name) {
        return None;
    }
    let kind = if version >= SWITCH_SINCE {
        SwitchKind::Switch
    } else if name.starts_with('-') {
        return None;
    } else {
        SwitchKind::Checkout
    };
    Some(SwitchRequest {
        name: name.to_owned(),
        kind,
    })
}

/// Checks out a local branch and leaves `HEAD` attached to it. Returns git's
/// stderr: a switch away from a detached `HEAD` with commits of its own
/// succeeds and warns there that they are left behind.
///
/// No `--force`. A dirty file that would be overwritten, or a branch checked
/// out in another worktree, is an error and the repository stays as it was.
/// Checkout rewrites the work tree, so it gets the same three minutes as
/// fetch and pull. The 60s local limit kills a slow checkout halfway.
pub fn switch_branch(git: &Git, root: &Path, name: &str) -> Result<String, GitError> {
    let Some(request) = switch_request(git.version.numbers(), name) else {
        return Err(rejected(
            "git switch",
            "the branch name cannot be checked out",
        ));
    };
    // Git 2.15 has no `--no-guess`. Confirm the local ref first so checkout
    // cannot invent a branch from a remote.
    if request.kind == SwitchKind::Checkout {
        let spec = format!("refs/heads/{}", request.name);
        let verified = git.run(root, &["rev-parse", "--verify", "--quiet", spec.as_str()])?;
        if !verified.status.success() {
            return Err(rejected("git switch", "the branch does not exist"));
        }
    }
    let args = request.args();
    let output = git.require_ok_for(root, &args, NETWORK_TIMEOUT)?;
    Ok(output.stderr)
}

/// `git check-ref-format` rules for `refs/heads/<name>`, except a leading `-`.
///
/// `check-ref-format --branch` rejects that dash. A name such as `-switch` is
/// still a legal ref, and `git switch --` can take it.
fn branch_name_is_switchable(name: &str) -> bool {
    if name.is_empty() || name == "@" {
        return false;
    }
    if name.starts_with('/')
        || name.ends_with('/')
        || name.ends_with('.')
        || name.contains("//")
        || name.contains("..")
        || name.contains("@{")
    {
        return false;
    }
    if name.chars().any(ref_char_forbidden) {
        return false;
    }
    name.split('/').all(|component| {
        !component.is_empty()
            && !component.starts_with('.')
            && !component
                .get(component.len().saturating_sub(5)..)
                .is_some_and(|suffix| suffix.eq_ignore_ascii_case(".lock"))
    })
}

fn ref_char_forbidden(ch: char) -> bool {
    ch.is_ascii_control()
        || ch.is_ascii_whitespace()
        || matches!(ch, '~' | '^' | ':' | '?' | '*' | '[' | '\\')
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: &str = "refs/heads/main";
    const ORIGIN_MAIN: &str = "refs/remotes/origin/main";

    #[test]
    fn fetch_request_updates_the_remote_tracking_ref() {
        // A slash may be in the remote or in the branch, so neither is split off the other.
        for (remote, merge, tracking, refspec) in [
            (
                "origin",
                MAIN,
                ORIGIN_MAIN,
                "+refs/heads/main:refs/remotes/origin/main",
            ),
            (
                "origin",
                "refs/heads/feature/foo",
                "refs/remotes/origin/feature/foo",
                "+refs/heads/feature/foo:refs/remotes/origin/feature/foo",
            ),
            (
                "team/origin",
                MAIN,
                "refs/remotes/team/origin/main",
                "+refs/heads/main:refs/remotes/team/origin/main",
            ),
        ] {
            let request = fetch_request(remote, merge, tracking).expect(refspec);
            assert_eq!(request.remote(), remote, "{refspec:?}");
            assert_eq!(request.refspec(), refspec, "{refspec:?}");
            assert_eq!(
                request.args(),
                ["fetch", "--", remote, refspec],
                "{refspec:?}"
            );
            assert!(
                !request.args().iter().any(|arg| {
                    arg.contains("prune") || arg == &"--all" || arg.contains("--all")
                }),
                "{refspec:?}"
            );
        }
    }

    #[test]
    fn a_unicode_space_git_accepts_is_a_legal_branch_name() {
        let ideographic = "refs/heads/idea\u{3000}1";
        let request = fetch_request("origin", ideographic, "refs/remotes/origin/idea\u{3000}1")
            .expect("ideographic space");
        assert!(request.refspec().contains('\u{3000}'));
        for name in ["idea\u{00a0}1", "idea\u{2003}1", "idea\u{0085}1"] {
            assert!(
                switch_request((2, 43, 0), name).is_some(),
                "{name:?} is a branch git accepts"
            );
        }
        assert!(switch_request((2, 43, 0), "idea 1").is_none());
        assert!(switch_request((2, 43, 0), "idea\t1").is_none());
    }

    #[test]
    fn fetch_request_rejects_what_cannot_be_fetched_or_would_change_the_refspec() {
        for (remote, merge, tracking) in [
            (".", MAIN, ORIGIN_MAIN),
            ("-origin", MAIN, ORIGIN_MAIN),
            ("--upload-pack=evil", MAIN, ORIGIN_MAIN),
            ("", MAIN, ORIGIN_MAIN),
            ("ori gin", MAIN, ORIGIN_MAIN),
            ("origin", "", ORIGIN_MAIN),
            ("origin", "main", ORIGIN_MAIN),
            ("origin", "refs/heads/ma\nin", ORIGIN_MAIN),
            ("origin", "refs/heads/ma:in", ORIGIN_MAIN),
            ("origin", MAIN, ""),
            ("origin", MAIN, "refs/heads/main"),
            ("origin", MAIN, "refs/remotes/origin/m*"),
        ] {
            assert!(
                fetch_request(remote, merge, tracking).is_none(),
                "{remote:?} {merge:?} {tracking:?}"
            );
        }
    }

    // The only test that sees `--no-rebase` in CI: it changes git 2.15–2.33, and CI runs a newer git.
    #[test]
    fn pull_is_fast_forward_only() {
        assert_eq!(PULL_FF_ONLY_ARGS, ["pull", "--ff-only", "--no-rebase"]);
    }

    fn assert_switch_args(version: (u32, u32, u32), name: &str, expected: &[&str]) {
        let request = switch_request(version, name).unwrap_or_else(|| panic!("request for {name}"));
        let args = request.args();
        assert_eq!(args, expected, "{name}");
        let flags = &args[..args.len() - 1];
        for forbidden in [
            "-f", "--force", "--detach", "--orphan", "--guess", "--all", "--prune",
        ] {
            assert!(
                !flags.contains(&forbidden),
                "{name} flags include {forbidden}: {args:?}"
            );
        }
    }

    /// The branch follows `--`. Git 2.15 has no `switch` and its `checkout`
    /// would read a leading dash as an option, so there the name is refused.
    #[test]
    fn checkout_args_end_the_options_before_the_branch() {
        let (new, old) = ((2, 23, 0), (2, 15, 0));
        for name in [
            "main",
            "feature/necronomicon",
            "-switch",
            "--upload-pack=evil",
            "--force",
        ] {
            assert_switch_args(new, name, &["switch", "--no-guess", "--", name]);
            if name.starts_with('-') {
                assert!(switch_request(old, name).is_none(), "{name}");
            } else {
                assert_switch_args(old, name, &["checkout", name, "--"]);
            }
        }
    }

    #[test]
    fn checkout_args_reject_dotdot_newline_and_check_ref_format() {
        let versions = [(2, 15, 0), (2, 23, 0), (2, 53, 0)];
        let rejected = [
            "",
            " ",
            "ma\nin",
            "..",
            "../../.git",
            "foo/../../.git",
            "foo.lock",
            ".hidden",
            "a@{1}",
            "star*",
            "foo/",
            "@",
        ];
        for version in versions {
            for name in rejected {
                assert!(
                    switch_request(version, name).is_none(),
                    "{name:?} on {version:?}"
                );
            }
            assert!(switch_request(version, "HEAD").is_some());
        }
    }

    /// A checkout killed at 60s leaves the work tree half written. The switch
    /// must still be running after that minute; the test then stops it.
    #[cfg(unix)]
    #[test]
    fn switch_keeps_running_past_the_one_minute_limit() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::TempDir::new().expect("temp");
        let root = dir.path().join("repo");
        std::fs::create_dir(&root).expect("repo");
        let pidfile = dir.path().join("pid");
        let script = dir.path().join("git");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\necho $$ > '{}'\nexec sleep 180\n",
                pidfile.display()
            ),
        )
        .expect("script");
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("mode");
        let git = Git {
            path: script,
            version: super::super::exec::GitVersion {
                major: 2,
                minor: 43,
                patch: 0,
                raw: "2.43.0".to_owned(),
            },
        };
        let pidfile_watch = pidfile.clone();
        let watcher = std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let pid = loop {
                if let Ok(text) = std::fs::read_to_string(&pidfile_watch)
                    && let Ok(pid) = text.trim().parse::<i32>()
                    && pid > 0
                {
                    break pid;
                }
                assert!(
                    started.elapsed() <= std::time::Duration::from_secs(5),
                    "switch never started"
                );
                std::thread::sleep(std::time::Duration::from_millis(20));
            };
            std::thread::sleep(std::time::Duration::from_secs(70));
            #[expect(
                clippy::disallowed_methods,
                reason = "this program is not git; repository commands are built in git::exec"
            )]
            let alive = std::process::Command::new("kill")
                .args(["-0", &pid.to_string()])
                .status()
                .is_ok_and(|status| status.success());
            #[expect(
                clippy::disallowed_methods,
                reason = "this program is not git; repository commands are built in git::exec"
            )]
            let _ = std::process::Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status();
            alive
        });
        let _ = switch_branch(&git, &root, "main");
        assert!(
            watcher.join().expect("watcher"),
            "git switch was killed at the 60s limit and would leave the checkout half written"
        );
    }
}
