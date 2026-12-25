//! One file's change: running git for it and reading the patch it prints.
//!
//! The viewer compares two whole texts, so git is asked for the patch with the
//! whole file around it, and both sides are put together from its lines. That
//! way git still settles line endings, filters, symbolic links, binary files
//! and submodules, and the client never opens a file of the repository. A file
//! too long for that comes as a patch with a few lines around each change.

use super::exec::GitError;
use super::log::{MAX_MESSAGE_BYTES, cut_message};

/// One line of a unified diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    Context,
    Added,
    Removed,
    /// A `@@` hunk header. `text` is the whole line.
    Hunk,
    /// `\ No newline at end of file`, without the marker prefix.
    Meta,
}

/// One line of a [`FileDiff`]. `old` and `new` are its line numbers on
/// each side, `None` on a side it is not on, a hunk header or a meta line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffKind,
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub text: String,
}

/// The unified diff of one file with a few lines around each change, or a
/// sentence when there are no lines to paint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    /// Why there are no lines to paint (binary, submodule, mode change, not
    /// UTF-8, no line changes), or that only the first 50,000 lines are
    /// kept.
    pub notice: Option<String>,
    pub lines: Vec<DiffLine>,
    /// Widest `text` in columns of the monospace face: a tab is four, and any
    /// character outside ASCII two, the most an ideograph takes. The gutter is
    /// extra.
    pub columns: usize,
}

/// What there is to show of one file's change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileView {
    /// Both sides, whole. A file that is on one side only has the other empty.
    Texts { old: String, new: String },
    /// A sentence, or the patch of a file too long to compare whole.
    Patch(FileDiff),
}

const NOTICE_BINARY: &str = "Binary file.";
const NOTICE_CUT: &str =
    "Showing the first 50,000 lines. Open the repository in a terminal to see the rest.";
/// The most lines a diff keeps, so a generated file does not hold hundreds of
/// MiB in the diff cache.
const MAX_DIFF_LINES: usize = 50_000;
const NOTICE_SUBMODULE: &str = "Submodule update.";
const NOTICE_MODE: &str = "File mode changed.";
pub(super) const NOTICE_EMPTY: &str = "No line changes.";
pub(super) const NOTICE_NOT_UTF8: &str =
    "File name is not valid UTF-8. Open the repository in a terminal to see its changes.";

/// More context than a file within [`MAX_DIFF_LINES`] has lines.
const WHOLE_FILE: &str = "--unified=1000000";
const FEW_LINES: &str = "--unified=3";

/// Reads one file's change. `run` runs git with a context option and the
/// pathspecs it is given, and returns what git printed. `sides` is the path
/// and, for a rename, the one the file had.
pub(super) fn read_view(
    sides: &[&str],
    run: impl Fn(&str, &[String]) -> Result<Vec<u8>, GitError>,
) -> Result<FileView, GitError> {
    let mut specs = pathspecs(sides);
    let mut whole = run(WHOLE_FILE, &specs);
    // Excluding what is under a submodule's path also hides the submodule.
    if whole.as_ref().is_ok_and(Vec::is_empty) {
        specs.retain(|spec| !spec.starts_with(EXCLUDE));
        whole = run(WHOLE_FILE, &specs);
    }
    match whole {
        // Git listed the name lossy. That name matches no file, so git prints
        // nothing and the view would say there are no line changes.
        Ok(stdout)
            if stdout.is_empty()
                && sides
                    .first()
                    .is_some_and(|path| path.contains(char::REPLACEMENT_CHARACTER)) =>
        {
            return Ok(FileView::Patch(noticed(NOTICE_NOT_UTF8)));
        }
        Ok(stdout) => {
            if let Some(view) = parse_whole_file(&String::from_utf8_lossy(&stdout)) {
                return Ok(view);
            }
        }
        // The file is too large; its patch may not be.
        Err(GitError::OutputLimit { .. }) => {}
        Err(error) => return Err(error),
    }
    let patch = run(FEW_LINES, &specs)?;
    Ok(FileView::Patch(parse_file_diff(&String::from_utf8_lossy(
        &patch,
    ))))
}

const EXCLUDE: &str = ":(exclude";

/// `:(literal)` keeps a path that starts with `:` from being read as pathspec
/// magic. A pathspec also matches the files under a folder of that name, which
/// a change that turns a file into a folder has; the `exclude` spec keeps them
/// out.
///
/// A rename across the boundary (`util` to `util/util`) keeps the folder
/// open: excluding it would drop the rename's other side. A file added in
/// that folder by the same commit then shows too.
fn pathspecs(sides: &[&str]) -> Vec<String> {
    sides
        .iter()
        .flat_map(|side| {
            let folder = format!("{side}/");
            let other_inside = sides.iter().any(|other| other.starts_with(&folder));
            std::iter::once(literal(side))
                .chain((!other_inside).then(|| format!("{EXCLUDE},literal){folder}")))
        })
        .collect()
}

/// The pathspec that names `path` and nothing that only looks like it. A
/// repository inside this one goes without its final `/`: with it, git 2.15
/// adds nothing and says nothing.
pub(super) fn literal(path: &str) -> String {
    format!(":(literal){}", path.trim_end_matches('/'))
}

/// Both sides of a patch printed with the whole file around each change.
/// `None` when it has more than [`MAX_DIFF_LINES`] lines, or one too long to lay
/// out whole, as a minified file has. A `\r` at the end of
/// a line stays: it may be all that changed.
pub(crate) fn parse_whole_file(text: &str) -> Option<FileView> {
    if let Some(notice) = header_notice(text) {
        return Some(FileView::Patch(noticed(notice)));
    }
    let (mut old, mut new) = (String::new(), String::new());
    let mut in_hunk = false;
    let mut changed = false;
    let mut count = 0usize;
    // The sides the last line went to, for the marker that follows it.
    let mut last = (false, false);
    for line in text.split_terminator('\n') {
        if line.starts_with("diff --git ") {
            in_hunk = false;
            continue;
        }
        if hunk_starts(line).is_some() {
            in_hunk = true;
            changed = true;
            continue;
        }
        if !in_hunk {
            continue;
        }
        let (body, sides) = match line.as_bytes().first() {
            Some(b'+') => (&line[1..], (false, true)),
            Some(b'-') => (&line[1..], (true, false)),
            Some(b' ') => (&line[1..], (true, true)),
            // `diff.suppressBlankEmpty` drops the space of a blank line.
            None => (line, (true, true)),
            Some(b'\\') => {
                if last.0 {
                    old.pop();
                }
                if last.1 {
                    new.pop();
                }
                last = (false, false);
                continue;
            }
            Some(_) => continue,
        };
        count += 1;
        if count > MAX_DIFF_LINES || body.len() > MAX_MESSAGE_BYTES {
            return None;
        }
        for (side, takes) in [(&mut old, sides.0), (&mut new, sides.1)] {
            if takes {
                side.push_str(body);
                side.push('\n');
            }
        }
        last = sides;
    }
    Some(if changed {
        FileView::Texts { old, new }
    } else {
        FileView::Patch(noticed(no_lines(text)))
    })
}

/// Why a patch with these headers has no lines a person can read.
fn header_notice(text: &str) -> Option<&'static str> {
    if header_lines(text)
        .any(|line| line.starts_with("Binary files ") || line.starts_with("GIT binary patch"))
    {
        return Some(NOTICE_BINARY);
    }
    header_lines(text)
        .any(is_gitlink_header)
        .then_some(NOTICE_SUBMODULE)
}

/// What a patch without a hunk says.
fn no_lines(text: &str) -> &'static str {
    if header_lines(text).any(|line| line.starts_with("old mode ") || line.starts_with("new mode "))
    {
        NOTICE_MODE
    } else {
        NOTICE_EMPTY
    }
}

/// Turns one patch into lines. The `diff --git` preamble is dropped.
/// A binary file, a submodule, or a mode-only change becomes `notice` and no lines.
pub(crate) fn parse_file_diff(text: &str) -> FileDiff {
    if let Some(notice) = header_notice(text) {
        return noticed(notice);
    }
    let mut lines = Vec::new();
    let mut old_no = 0u32;
    let mut new_no = 0u32;
    let mut in_hunk = false;
    let mut cut = false;
    let kept = |text: &str| cut_message(text.to_owned());
    for line in text.lines() {
        if lines.len() == MAX_DIFF_LINES {
            cut = true;
            break;
        }
        if line.starts_with("diff --git ") {
            in_hunk = false;
            continue;
        }
        if let Some((old, new)) = hunk_starts(line) {
            in_hunk = true;
            old_no = old;
            new_no = new;
            lines.push(DiffLine {
                kind: DiffKind::Hunk,
                old: None,
                new: None,
                text: line.to_owned(),
            });
            continue;
        }
        if !in_hunk {
            continue;
        }
        match line.chars().next() {
            Some('+') => {
                lines.push(DiffLine {
                    kind: DiffKind::Added,
                    old: None,
                    new: Some(new_no),
                    text: kept(&line[1..]),
                });
                new_no = new_no.saturating_add(1);
            }
            Some('-') => {
                lines.push(DiffLine {
                    kind: DiffKind::Removed,
                    old: Some(old_no),
                    new: None,
                    text: kept(&line[1..]),
                });
                old_no = old_no.saturating_add(1);
            }
            // `diff.suppressBlankEmpty` prints a blank context line with no
            // leading space. `git apply` reads that line as context.
            Some(' ') | None => {
                lines.push(DiffLine {
                    kind: DiffKind::Context,
                    old: Some(old_no),
                    new: Some(new_no),
                    text: kept(line.get(1..).unwrap_or_default()),
                });
                old_no = old_no.saturating_add(1);
                new_no = new_no.saturating_add(1);
            }
            Some('\\') => lines.push(DiffLine {
                kind: DiffKind::Meta,
                old: None,
                new: None,
                text: "No newline at end of file".to_owned(),
            }),
            _ => {}
        }
    }

    if lines.is_empty() {
        return noticed(no_lines(text));
    }
    let columns = lines
        .iter()
        .map(|line| {
            line.text
                .chars()
                .map(|ch| match ch {
                    '\t' => 4,
                    ch if ch.is_ascii() => 1,
                    _ => 2,
                })
                .sum()
        })
        .max()
        .unwrap_or(0);
    FileDiff {
        notice: cut.then(|| NOTICE_CUT.to_owned()),
        lines,
        columns,
    }
}

/// The header of every `diff --git` section: its lines before the first hunk.
/// `git show` prints a type change as two sections. Hunk lines are file
/// content and can contain anything, so they are left out.
fn header_lines(text: &str) -> impl Iterator<Item = &str> {
    let mut in_hunk = false;
    text.lines().filter(move |line| {
        if line.starts_with("diff --git ") {
            in_hunk = false;
        } else if hunk_starts(line).is_some() {
            in_hunk = true;
        }
        !in_hunk
    })
}

/// `index a..b 160000`, `new file mode 160000`, and the other mode lines of a
/// submodule (gitlink) entry.
fn is_gitlink_header(line: &str) -> bool {
    [
        "index ",
        "new file mode ",
        "deleted file mode ",
        "old mode ",
        "new mode ",
    ]
    .iter()
    .any(|prefix| line.starts_with(prefix))
        && line.ends_with(" 160000")
}

pub(super) fn noticed(notice: &str) -> FileDiff {
    FileDiff {
        notice: Some(notice.to_owned()),
        lines: Vec::new(),
        columns: 0,
    }
}

/// `@@ -old[,count] +new[,count] @@`, the first line number of each side.
fn hunk_starts(line: &str) -> Option<(u32, u32)> {
    let rest = line.strip_prefix("@@ -")?;
    let (old_spec, rest) = rest.split_once(' ')?;
    let rest = rest.strip_prefix('+')?;
    let new_spec = rest.split(" @@").next()?;
    Some((spec_start(old_spec)?, spec_start(new_spec)?))
}

fn spec_start(spec: &str) -> Option<u32> {
    spec.split_once(',')
        .map_or(spec, |(start, _)| start)
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_diff_says_so() {
        let mut text = String::from("diff --git a/f b/f\n@@ -1,1 +1,1 @@\n");
        for _ in 0..MAX_DIFF_LINES {
            text.push_str("+line\n");
        }
        assert!(
            matches!(parse_whole_file(&text), Some(FileView::Texts { .. })),
            "exactly at the limit"
        );
        text.push_str("+past the cap\n");
        assert_eq!(parse_whole_file(&text), None);
        let diff = parse_file_diff(&text);
        assert_eq!(diff.lines.len(), MAX_DIFF_LINES);
        assert_eq!(diff.notice.as_deref(), Some(NOTICE_CUT));
    }

    #[test]
    fn a_patch_with_the_whole_file_gives_both_sides() {
        // (case, the lines of its hunk, old, new)
        for (case, hunk, old, new) in [
            (
                "one line changed",
                " a\n-b\n+c\n d\n",
                "a\nb\nd\n",
                "a\nc\nd\n",
            ),
            (
                "the last line lost its newline",
                " a\n-b\n+b\n\\ No newline at end of file\n",
                "a\nb\n",
                "a\nb",
            ),
            (
                "neither side ends in a newline",
                "-a\n+b\n c\n\\ No newline at end of file\n",
                "a\nc",
                "b\nc",
            ),
            (
                "only the line ending changed",
                "-a\r\n+a\n b\r\n",
                "a\r\nb\r\n",
                "a\nb\r\n",
            ),
            (
                "a blank line without its space",
                " a\n\n+b\n",
                "a\n\n",
                "a\n\nb\n",
            ),
            (
                "lines that look like headers",
                "--- a\n+++ b\n+diff --git a/x b/x\n",
                "-- a\n",
                "++ b\ndiff --git a/x b/x\n",
            ),
        ] {
            let text = format!("diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,9 +1,9 @@\n{hunk}");
            let texts = FileView::Texts {
                old: old.to_owned(),
                new: new.to_owned(),
            };
            assert_eq!(parse_whole_file(&text), Some(texts), "{case:?}");
        }
    }

    #[test]
    fn unified_diff_numbers_lines_and_keeps_the_no_newline_marker() {
        // `~stray` has no prefix a patch line has: it is no line of the file,
        // so it is dropped and the numbers after it do not move.
        let diff = parse_file_diff(
            "diff --git a/noeol.txt b/noeol.txt\n--- a/noeol.txt\n+++ b/noeol.txt\n@@ -7,3 +9,3 @@\n kept\n~stray\n\n-old line\n+new line\n\\ No newline at end of file\n",
        );
        assert_eq!(diff.notice, None);
        assert_eq!(
            diff.lines,
            [
                DiffLine {
                    kind: DiffKind::Hunk,
                    old: None,
                    new: None,
                    text: "@@ -7,3 +9,3 @@".to_owned(),
                },
                DiffLine {
                    kind: DiffKind::Context,
                    old: Some(7),
                    new: Some(9),
                    text: "kept".to_owned(),
                },
                DiffLine {
                    kind: DiffKind::Context,
                    old: Some(8),
                    new: Some(10),
                    text: String::new(),
                },
                DiffLine {
                    kind: DiffKind::Removed,
                    old: Some(9),
                    new: None,
                    text: "old line".to_owned(),
                },
                DiffLine {
                    kind: DiffKind::Added,
                    old: None,
                    new: Some(11),
                    text: "new line".to_owned(),
                },
                DiffLine {
                    kind: DiffKind::Meta,
                    old: None,
                    new: None,
                    text: "No newline at end of file".to_owned(),
                },
            ]
        );

        // The view scrolls this far. egui draws a tab four spaces wide, and an
        // ideograph is wider than a letter.
        for (added, columns) in [("\t\t\t\tx", 17), ("海の底から来たものたち", 22)] {
            let diff = parse_file_diff(&format!(
                "diff --git a/t b/t\n--- a/t\n+++ b/t\n@@ -0,0 +1 @@\n+{added}\n"
            ));
            assert_eq!(diff.columns, columns, "{added:?}");
        }
    }

    /// A minified file is one line of megabytes, and the view lays out a whole
    /// line to show any of it.
    #[test]
    fn a_long_diff_line_is_cut() {
        let long = "x".repeat(MAX_MESSAGE_BYTES + 1);
        for sign in ['+', '-', ' '] {
            let diff = parse_file_diff(&format!("diff --git a/f b/f\n@@ -1 +1 @@\n{sign}{long}\n"));
            let shown = format!("{}…", &long[1..]);
            assert_eq!(diff.lines[1].text, shown, "{sign:?}");
        }
    }

    #[test]
    fn unified_diff_notices_replace_lines_that_are_not_a_text_hunk() {
        for (diff, notice) in [
            (
                "Binary files a/bin.dat and b/bin.dat differ\n",
                "Binary file.",
            ),
            ("GIT binary patch\ndelta 1\n", "Binary file."),
            (
                "index abc..def 160000\n@@ -1 +1 @@\n-Subproject commit abc\n+Subproject commit def\n",
                "Submodule update.",
            ),
            ("old mode 100644\nnew mode 100755\n", "File mode changed."),
            ("diff --git a/x b/x\n", "No line changes."),
            (
                "new file mode 160000\nindex 0000000..abc\n@@ -0,0 +1 @@\n+Subproject commit abc\n",
                "Submodule update.",
            ),
            // A type change is two sections, and the second header counts too.
            (
                concat!(
                    "diff --git a/x b/x\ndeleted file mode 120000\nindex 1de5659..0000000\n",
                    "--- a/x\n+++ /dev/null\n@@ -1 +0,0 @@\n-target\n\\ No newline at end of file\n",
                    "diff --git a/x b/x\nnew file mode 100644\nindex 0000000..8352675\n",
                    "Binary files /dev/null and b/x differ\n",
                ),
                "Binary file.",
            ),
            (
                concat!(
                    "diff --git a/x b/x\ndeleted file mode 100644\nindex 1de5659..0000000\n",
                    "--- a/x\n+++ /dev/null\n@@ -1 +0,0 @@\n-text\n",
                    "diff --git a/x b/x\nnew file mode 160000\nindex 0000000..abc\n",
                    "--- /dev/null\n+++ b/x\n@@ -0,0 +1 @@\n+Subproject commit abc\n",
                ),
                "Submodule update.",
            ),
        ] {
            assert_eq!(
                parse_file_diff(diff).notice.as_deref(),
                Some(notice),
                "{diff:?}"
            );
            assert_eq!(
                parse_whole_file(diff),
                Some(FileView::Patch(noticed(notice))),
                "{diff:?}"
            );
        }
        // The markers inside a text file's hunks are content, not a header.
        let text = parse_file_diff(
            "diff --git a/price.txt b/price.txt\nindex abc..def 100644\n@@ -1,2 +1,2 @@\n-price 150000\n+price 160000\n Subproject commit is just text here\n",
        );
        assert_eq!(text.notice, None);
        assert_eq!(text.lines.len(), 4, "hunk header and three lines: {text:?}");
        // The second section's `---`/`+++` header is not a hunk line.
        let type_change = parse_file_diff(concat!(
            "diff --git a/x b/x\ndeleted file mode 120000\n--- a/x\n+++ /dev/null\n",
            "@@ -1 +0,0 @@\n-target\n",
            "diff --git a/x b/x\nnew file mode 100644\n--- /dev/null\n+++ b/x\n",
            "@@ -0,0 +1 @@\n+hello\n",
        ));
        let texts: Vec<&str> = type_change
            .lines
            .iter()
            .map(|line| line.text.as_str())
            .collect();
        assert_eq!(
            texts,
            ["@@ -1 +0,0 @@", "target", "@@ -0,0 +1 @@", "hello"],
            "{type_change:?}"
        );
    }
}
