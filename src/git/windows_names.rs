//! File names Git for Windows refuses to put in an index. Compiled on every
//! system, so the rules are tested everywhere.

/// Whether Git for Windows refuses `path`, written with `/`, while
/// `core.protectNTFS` is on, as it is by default. The rules are those of
/// `is_valid_win32_path` and `is_ntfs_dotgit` in git.
pub(super) fn refused(path: &str) -> bool {
    path.contains('\\') || path.split('/').any(refused_name)
}

fn refused_name(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    let illegal = |byte: u8| byte < 0x20 || b":<>\"|?*".contains(&byte);
    if name.bytes().any(illegal) || name.ends_with([' ', '.']) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    if lower == ".git" || lower == "git~1" {
        return true;
    }
    // A device keeps its meaning with an extension, or spaces before one.
    let stem = lower.split('.').next().unwrap_or_default();
    match stem.trim_end_matches(' ').as_bytes() {
        b"aux" | b"con" | b"conin$" | b"conout$" | b"nul" | b"prn" => true,
        [b'c', b'o', b'm', digit] => (b'1'..=b'9').contains(digit),
        [b'l', b'p', b't', digit] => digit.is_ascii_digit(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_git_for_windows_refuses_are_known() {
        const CASES: [(&str, bool); 30] = [
            ("aux.txt", true),
            ("CON", true),
            ("dir/Nul.tar.gz", true),
            ("aux/inside.txt", true),
            ("prn .txt", true),
            ("com1", true),
            ("COM9.log", true),
            ("lpt0", true),
            ("conin$", true),
            ("CONOUT$.x", true),
            ("ends.", true),
            ("ends ", true),
            ("dir./file", true),
            ("a:b", true),
            ("what?", true),
            ("a\tb", true),
            ("back\\slash", true),
            ("GIT~1/config", true),
            ("x/.GIT", true),
            ("auxiliary", false),
            ("x.aux", false),
            (".aux", false),
            ("aux x", false),
            ("com0", false),
            ("com10", false),
            ("lpt", false),
            ("git~2", false),
            (".gitignore", false),
            ("año [1].txt", false),
            ("inner/", false),
        ];
        for case @ (path, expected) in CASES {
            assert_eq!(refused(path), expected, "{case:?}");
        }
    }
}
