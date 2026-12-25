//! Which remotes are GitHub repositories, in the order VS Code's GitHub
//! extension prefers them: `upstream`, then `origin`, then the others.

use crate::git::Remote;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GitHubRepo {
    pub owner: String,
    pub name: String,
}

impl GitHubRepo {
    pub fn commit_url(&self, oid: &str) -> String {
        format!(
            "https://github.com/{}/{}/commit/{oid}",
            self.owner, self.name
        )
    }

    pub fn issue_url(&self, number: u64) -> String {
        format!(
            "https://github.com/{}/{}/issues/{number}",
            self.owner, self.name
        )
    }

    /// `GET /repos/{owner}/{repo}/commits`. Owner and name were validated, so
    /// they need no escaping.
    pub(crate) fn commits_api(&self) -> String {
        format!(
            "https://api.github.com/repos/{}/{}/commits",
            self.owner, self.name
        )
    }
}

/// A remote of the local repository that is on GitHub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubRemote {
    /// Its name in the config, which its remote-tracking branches start with.
    pub name: String,
    pub repo: GitHubRepo,
}

/// The remotes on GitHub: `upstream`, then `origin`, then the others in
/// config order.
pub fn github_remotes(remotes: &[Remote]) -> Vec<GitHubRemote> {
    let mut on_github: Vec<GitHubRemote> = remotes
        .iter()
        .filter_map(|remote| {
            Some(GitHubRemote {
                name: remote.name.clone(),
                repo: parse_github_url(&remote.url)?,
            })
        })
        .collect();
    on_github.sort_by_key(|remote| match remote.name.as_str() {
        "upstream" => 0,
        "origin" => 1,
        _ => 2,
    });
    on_github
}

/// `https://github.com/o/r(.git)`, `git@github.com:o/r(.git)` and
/// `ssh://git@github.com/o/r(.git)`. A user name, the default port, `www.`
/// and a trailing slash are accepted.
pub fn parse_github_url(url: &str) -> Option<GitHubRepo> {
    let url = url.trim();
    let path = if let Some(rest) = strip_prefix_ignore_case(url, "https://") {
        let (authority, path) = rest.split_once('/')?;
        github_authority(authority, ":443").then_some(path)?
    } else if let Some(rest) = strip_prefix_ignore_case(url, "ssh://") {
        let (authority, path) = rest.split_once('/')?;
        github_authority(authority, ":22").then_some(path)?
    } else {
        let (authority, path) = url.split_once(':')?;
        let host = authority.strip_prefix("git@")?;
        is_github_host(host).then_some(path)?
    };
    let path = path.trim_end_matches('/').trim_suffix(".git");
    let (owner, name) = path.split_once('/')?;
    (valid_owner(owner) && valid_name(name)).then(|| GitHubRepo {
        owner: owner.to_owned(),
        name: name.to_owned(),
    })
}

/// `[user@]host[:port]` naming GitHub. Characters a URL treats as the end of
/// the authority (`#`, `?`, `\`, spaces) refuse it, so
/// `https://evil.example#@github.com/o/r` is not taken for GitHub.
fn github_authority(authority: &str, default_port: &str) -> bool {
    if authority
        .chars()
        .any(|c| matches!(c, '#' | '?' | '\\') || c.is_whitespace() || c.is_control())
    {
        return false;
    }
    let host = authority.rsplit('@').next().unwrap_or(authority);
    is_github_host(host.trim_suffix(default_port))
}

fn is_github_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("github.com") || host.eq_ignore_ascii_case("www.github.com")
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}

/// GitHub logins: letters, digits and single hyphens, up to 39 characters.
/// A company's managed user adds `_` and the company's short code.
fn valid_owner(owner: &str) -> bool {
    (1..=39).contains(&owner.len())
        && owner
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn valid_name(name: &str) -> bool {
    (1..=100).contains(&name.len())
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(owner: &str, name: &str) -> GitHubRepo {
        GitHubRepo {
            owner: owner.to_owned(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn parses_the_github_url_forms() {
        for url in [
            "https://github.com/don-linux/Cthulhu-Git",
            "https://github.com/don-linux/Cthulhu-Git.git",
            "https://github.com/don-linux/Cthulhu-Git/",
            "HTTPS://GitHub.com/don-linux/Cthulhu-Git.git",
            "https://token@github.com/don-linux/Cthulhu-Git.git",
            "git@github.com:don-linux/Cthulhu-Git.git",
            "git@github.com:don-linux/Cthulhu-Git",
            "ssh://git@github.com/don-linux/Cthulhu-Git.git",
            "ssh://git@github.com:22/don-linux/Cthulhu-Git.git",
            "https://www.github.com/don-linux/Cthulhu-Git",
            "https://github.com:443/don-linux/Cthulhu-Git.git",
        ] {
            assert_eq!(
                parse_github_url(url),
                Some(repo("don-linux", "Cthulhu-Git")),
                "{url}"
            );
        }
        // The owner is a company's managed user.
        assert_eq!(
            parse_github_url("https://github.com/octo_acme/notes.git"),
            Some(repo("octo_acme", "notes"))
        );
    }

    #[test]
    fn rejects_other_hosts_and_unsafe_paths() {
        for url in [
            "https://gitlab.com/don-linux/Cthulhu-Git.git",
            "https://github.com.evil.example/a/b",
            "http://github.com/a/b",
            "git@gitlab.com:a/b.git",
            "https://github.com/a",
            "https://github.com/a/b/c",
            "https://github.com/a/..",
            "https://github.com/a%2f/b",
            "https://github.com/a/b?x=1",
            "https://evil.example#@github.com/o/r",
            "https://evil.example?@github.com/o/r",
            "https://evil.example\\@github.com/o/r",
            "https://evil.example @github.com/o/r",
            "https://a\u{7}@github.com/o/r",
            "https://github.com:8443/o/r",
            "/srv/git/repo.git",
            "",
        ] {
            assert_eq!(parse_github_url(url), None, "{url}");
        }
    }

    #[test]
    fn lists_upstream_then_origin_then_the_other_github_remotes() {
        /// The case, the config's remotes, and the name, owner and repository
        /// of each one listed.
        type Case<'a> = (&'a str, &'a [&'a Remote], &'a [(&'a str, &'a str, &'a str)]);
        let fork = Remote::new("fork", "https://github.com/me/fork.git");
        let mirror = Remote::new("mirror", "https://github.com/me/mirror.git");
        let origin = Remote::new("origin", "git@github.com:me/project.git");
        let upstream = Remote::new("upstream", "https://github.com/team/project.git");
        let elsewhere = Remote::new("upstream", "https://gitlab.com/team/project.git");
        let cases: [Case<'_>; 5] = [
            (
                "all of them, the preferred ones last in the config",
                &[&mirror, &fork, &origin, &upstream],
                &[
                    ("upstream", "team", "project"),
                    ("origin", "me", "project"),
                    ("mirror", "me", "mirror"),
                    ("fork", "me", "fork"),
                ],
            ),
            (
                "an upstream that is not on GitHub",
                &[&fork, &elsewhere, &origin],
                &[("origin", "me", "project"), ("fork", "me", "fork")],
            ),
            (
                "neither upstream nor origin on GitHub",
                &[&elsewhere, &fork],
                &[("fork", "me", "fork")],
            ),
            ("none on GitHub", &[&elsewhere], &[]),
            ("no remotes", &[], &[]),
        ];
        for (case, remotes, expected) in cases {
            let remotes: Vec<Remote> = remotes.iter().copied().cloned().collect();
            let listed: Vec<_> = github_remotes(&remotes)
                .into_iter()
                .map(|remote| (remote.name, remote.repo))
                .collect();
            let expected: Vec<_> = expected
                .iter()
                .map(|(remote, owner, name)| ((*remote).to_owned(), repo(owner, name)))
                .collect();
            assert_eq!(listed, expected, "{case:?}");
        }
    }

    #[test]
    fn builds_links() {
        let repo = repo("don-linux", "Cthulhu-Git");
        assert_eq!(
            repo.commit_url("f605456"),
            "https://github.com/don-linux/Cthulhu-Git/commit/f605456"
        );
        assert_eq!(
            repo.issue_url(12),
            "https://github.com/don-linux/Cthulhu-Git/issues/12"
        );
    }
}
