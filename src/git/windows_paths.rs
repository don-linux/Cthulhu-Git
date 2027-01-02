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
    hint.strip_prefix(PREFIX_MARK)
        .filter(|path| path.starts_with("//"))
}

const PREFIX_MARK: &str = "%(prefix)/";

/// How to trust the folder `path` from a shell on Windows, where the command
/// may be pasted into PowerShell, `cmd.exe` or Git Bash.
///
/// Each of them quotes in its own way, so the command is offered only in a
/// form that none of them reads as anything but that folder.
pub(super) fn trust_advice(path: &str) -> String {
    const COMMAND: &str = "git config --global --add safe.directory";
    let (mark, folder) = config_value(path);
    let value = format!("{mark}{folder}");
    let plain = !folder.is_empty() && folder.chars().all(is_plain);
    if plain && mark.is_empty() && folder.chars().all(is_bare) {
        format!("If you trust it, run: {COMMAND} {value}")
    } else if plain && !folder.contains(['$', '`', '%', '!']) {
        format!("If you trust it, run: {COMMAND} \"{value}\"")
    } else if plain && !folder.contains(breaks_single_quotes) {
        // Pasted into `cmd.exe` all the same, it only adds a wrong entry.
        format!("If you trust it, run in PowerShell or Git Bash: {COMMAND} '{value}'")
    } else {
        "If you trust it, add this folder as safe.directory to your global Git configuration."
            .to_owned()
    }
}

/// PowerShell also closes a single quote with the typographic ones. The rest
/// mean something to `cmd.exe`, which ignores single quotes.
fn breaks_single_quotes(ch: char) -> bool {
    matches!(ch, '\'' | '\u{2018}'..='\u{201B}' | '&' | '^' | '%' | '!')
}

/// `path` as Git for Windows writes it in its hint, after the mark a network
/// path takes there, which older versions of Git need.
fn config_value(path: &str) -> (&'static str, String) {
    let path = path.replace('\\', "/");
    let path = if let Some(share) = path.strip_prefix("//?/UNC/") {
        format!("//{share}")
    } else {
        path.trim_prefix("//?/").to_owned()
    };
    let mark = if path.starts_with("//") {
        PREFIX_MARK
    } else {
        ""
    };
    (mark, path)
}

/// `,` splits a word in PowerShell and `^` escapes in `cmd.exe`.
fn is_bare(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || "-._/:~".contains(ch)
}

/// A character that a Windows path can have and that shows as itself.
fn is_plain(ch: char) -> bool {
    if ch.is_ascii() {
        return ch == ' ' || (ch.is_ascii_graphic() && !"\"<>|?*\\".contains(ch));
    }
    !(ch.is_control()
        || ch.is_whitespace()
        || matches!(
            ch,
            // PowerShell closes a double quote with these.
            '\u{201C}'..='\u{201E}'
                | '\u{00AD}'
                | '\u{061C}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{FEFF}'
                | '\u{FFFD}'
        ))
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
    fn the_command_to_trust_a_folder_means_one_thing_in_every_shell() {
        const ANY: &str = "run: git config --global --add safe.directory ";
        const SOME: &str =
            "run in PowerShell or Git Bash: git config --global --add safe.directory ";
        // (the folder, how the advice starts and the word it ends with)
        const CASES: [(&str, Option<(&str, &str)>); 20] = [
            ("C:/src/repo", Some((ANY, "C:/src/repo"))),
            (r"C:\src\REPO~1", Some((ANY, "C:/src/REPO~1"))),
            (r"\\?\C:\src\repo", Some((ANY, "C:/src/repo"))),
            ("C:/my repo", Some((ANY, "\"C:/my repo\""))),
            ("C:/o'brien", Some((ANY, "\"C:/o'brien\""))),
            (
                "C:/x\u{2019};calc;\u{2019}y",
                Some((ANY, "\"C:/x\u{2019};calc;\u{2019}y\"")),
            ),
            ("C:/a&b", Some((ANY, "\"C:/a&b\""))),
            ("C:/a,b", Some((ANY, "\"C:/a,b\""))),
            ("C:/a^b", Some((ANY, "\"C:/a^b\""))),
            ("C:/café", Some((ANY, "\"C:/café\""))),
            (
                r"\\server\share\repo",
                Some((ANY, "\"%(prefix)///server/share/repo\"")),
            ),
            (
                r"\\?\UNC\server\c$\repo",
                Some((SOME, "'%(prefix)///server/c$/repo'")),
            ),
            ("C:/$(calc)", Some((SOME, "'C:/$(calc)'"))),
            ("C:/`calc`", Some((SOME, "'C:/`calc`'"))),
            ("C:/$(calc)';calc;'", None),
            ("C:/$x&calc", None),
            ("C:/%PATH%", None),
            ("C:/a\u{201D};calc", None),
            ("C:/a\nb", None),
            ("C:/a\u{202E}b", None),
        ];
        for case @ (folder, offered) in CASES {
            let advice = trust_advice(folder);
            match offered {
                Some((start, word)) => {
                    assert_eq!(
                        advice,
                        format!("If you trust it, {start}{word}"),
                        "{case:?}"
                    );
                }
                None => assert!(!advice.contains("git config"), "{case:?}: {advice}"),
            }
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
