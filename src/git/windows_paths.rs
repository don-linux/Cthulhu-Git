//! Windows paths as people and git write them.

use std::io;
use std::path::{Path, PathBuf};

/// `dunce::canonicalize`, which also drops the `\\?\` of a network path.
pub(super) fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    let path = dunce::canonicalize(path)?;
    #[cfg(windows)]
    if let Some(plain) = path.to_str().and_then(plain_share) {
        return Ok(PathBuf::from(plain));
    }
    Ok(path)
}

/// `\\server\share\dir` for `\\?\UNC\server\share\dir`, when both name the
/// same folder. `dunce` decides that for the same folders on a drive: a path
/// too long, or with a name such as `aux`, keeps its prefix.
#[cfg(windows)]
fn plain_share(path: &str) -> Option<String> {
    let rest = path.strip_prefix(r"\\?\UNC\")?;
    let mut parts = rest.split('\\');
    let (server, share) = (parts.next()?, parts.next()?);
    if server.is_empty() || share.is_empty() {
        return None;
    }
    let on_a_drive = format!(r"\\?\C:\{rest}");
    let on_a_drive = Path::new(&on_a_drive);
    (dunce::simplified(on_a_drive) != on_a_drive).then(|| format!(r"\\{rest}"))
}

/// The folder that git's `safe.directory` hint names. Git for Windows writes
/// `%(prefix)/` before a network path.
pub(super) fn without_prefix_mark(hint: PathBuf) -> PathBuf {
    if cfg!(windows)
        && let Some(path) = hint.to_str().and_then(strip_prefix_mark)
    {
        return PathBuf::from(path);
    }
    hint
}

fn strip_prefix_mark(hint: &str) -> Option<&str> {
    hint.strip_prefix("%(prefix)/")
        .filter(|path| path.starts_with("//"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_network_path_loses_its_prefix_when_it_can() {
        let long = format!(r"\\?\UNC\server\share\{}", "n".repeat(260));
        let cases = [
            (
                r"\\?\UNC\server\share\my repo",
                Some(r"\\server\share\my repo"),
            ),
            (r"\\?\UNC\localhost\c$\repo", Some(r"\\localhost\c$\repo")),
            (r"\\?\UNC\server\share", Some(r"\\server\share")),
            (r"\\?\UNC\server\share\aux", None),
            (r"\\?\UNC\server\share\ends.", None),
            (r"\\?\UNC\server", None),
            (long.as_str(), None),
            (r"\\?\C:\repo", None),
            (r"C:\repo", None),
        ];
        for case @ (path, plain) in cases {
            assert_eq!(plain_share(path).as_deref(), plain, "{case:?}");
        }
    }

    #[test]
    fn only_a_network_path_comes_after_the_prefix_mark() {
        const CASES: [(&str, Option<&str>); 4] = [
            ("%(prefix)///server/share/repo", Some("//server/share/repo")),
            ("%(prefix)//etc", None),
            ("%(prefix)/*", None),
            ("//server/share/repo", None),
        ];
        for case @ (hint, path) in CASES {
            assert_eq!(strip_prefix_mark(hint), path, "{case:?}");
        }
    }
}
