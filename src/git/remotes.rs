//! The repository's remotes, so the history can tell which one is on GitHub.

use std::path::Path;

use super::exec::{Git, GitError, classify_failure, rejected};
use super::log::{is_oid, single_value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub name: String,
    pub url: String,
}

impl Remote {
    pub fn new(name: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            url: url.into(),
        }
    }
}

/// Every `remote.<name>.url` of this repository, in config order. Only the
/// repository's own config is read: a remote in the global file belongs to
/// no repository in particular. A repository without remotes gives an empty
/// list.
pub fn remotes(git: &Git, root: &Path) -> Result<Vec<Remote>, GitError> {
    let args = [
        "config",
        "--local",
        "-z",
        "--get-regexp",
        r"^remote\..*\.url$",
    ];
    Ok(parse_remote_config(&config_read(git, root, &args)?))
}

/// Whether a remote-tracking branch of `remote` reaches the commit `oid`: it
/// was there at the last push or fetch. This connects to nothing, so a commit
/// the remote has on no branch this repository tracks counts as missing.
pub fn is_on_remote(git: &Git, root: &Path, oid: &str, remote: &str) -> Result<bool, GitError> {
    if !is_oid(oid) {
        return Err(rejected(
            "git rev-list",
            format!("{oid} is not a commit hash"),
        ));
    }
    // One walk, however many branches the remote has: `for-each-ref
    // --contains` walks once for each.
    let tracking = format!("--remotes={remote}");
    let args = ["rev-list", "--max-count=1", oid, "--not", &tracking, "--"];
    let output = git.require_ok(root, &args)?;
    match single_value(&output.stdout) {
        Some("") => Ok(true),
        Some(missing) if is_oid(missing) => Ok(false),
        _ => Err(rejected(
            &format!("git {}", args.join(" ")),
            "unrecognized rev-list output",
        )),
    }
}

/// What a `git config` read printed. Git exits 1 when the key or pattern
/// matches nothing: that is no output, not a failure.
pub(super) fn config_read(git: &Git, root: &Path, args: &[&str]) -> Result<Vec<u8>, GitError> {
    let output = git.run(root, args)?;
    if output.status.code() == Some(1) {
        return Ok(Vec::new());
    }
    if !output.status.success() {
        return Err(classify_failure(root, args, output.status, &output.stderr));
    }
    Ok(output.stdout)
}

/// Parses `git config -z --get-regexp`: `key\nvalue\0` per entry. A remote
/// name may contain dots, so only the `remote.` prefix and `.url` suffix are
/// removed from the key.
pub(crate) fn parse_remote_config(stdout: &[u8]) -> Vec<Remote> {
    stdout
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
        .filter_map(|entry| {
            let entry = String::from_utf8_lossy(entry);
            let (key, value) = entry.split_once('\n')?;
            let name = key.strip_prefix("remote.")?.strip_suffix(".url")?;
            let url = value.trim();
            if name.is_empty() || url.is_empty() {
                return None;
            }
            Some(Remote::new(name, url))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_names_with_dots_and_keeps_config_order() {
        let stdout = b"remote.origin.url\ngit@github.com:don-linux/Cthulhu-Git.git\0\
                       remote.my.fork.url\nhttps://github.com/someone/fork\0\
                       remote.upstream.url\nhttps://example.invalid/a b.git\0\
                       remote.cr.url\nhttps://example.invalid/a\rb\r\0\
                       remote.crlf.url\ngit@github.com:org/repo.git\r\nmore\0\
                       remote.spaced.url\n  https://example.invalid/spaced  \0";
        assert_eq!(
            parse_remote_config(stdout),
            [
                Remote::new("origin", "git@github.com:don-linux/Cthulhu-Git.git"),
                Remote::new("my.fork", "https://github.com/someone/fork"),
                Remote::new("upstream", "https://example.invalid/a b.git"),
                Remote::new("cr", "https://example.invalid/a\rb"),
                Remote::new("crlf", "git@github.com:org/repo.git\r\nmore"),
                Remote::new("spaced", "https://example.invalid/spaced"),
            ]
        );
    }

    #[test]
    fn skips_malformed_entries() {
        assert_eq!(parse_remote_config(b""), []);
        assert_eq!(parse_remote_config(b"remote.origin.url\0"), []);
        assert_eq!(parse_remote_config(b"remote..url\nx\0"), []);
        assert_eq!(parse_remote_config(b"remote.origin.url\n\0"), []);
        assert_eq!(parse_remote_config(b"core.editor\nvim\0"), []);
    }
}
