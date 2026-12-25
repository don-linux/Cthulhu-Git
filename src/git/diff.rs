//! One file's change: running git for it and reading the patch it prints.
//!
//! The viewer compares two whole texts, so git is asked for the patch with the
//! whole file around it, and both sides are put together from its lines. That
//! way git still settles line endings, filters, symbolic links, binary files
//! and submodules, and the client never opens a file of the repository. A file
//! too long for that comes as an excerpt: a few lines around each change.

use super::exec::GitError;
use super::log::{MAX_MESSAGE_BYTES, cut_message};

/// What there is to show of one file's change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileView {
    /// Both sides, whole. A file that is on one side only has the other empty.
    Texts { old: String, new: String },
    /// Both sides of a file too long to compare whole, with only a few lines
    /// around each change. The `@@` line over each stretch is on both sides
    /// and says where it is. `notice` says what is missing.
    Excerpt {
        old: String,
        new: String,
        notice: &'static str,
    },
    /// Why there are no lines to show: a binary file, a submodule, a mode
    /// change, a name that is not UTF-8.
    Notice(&'static str),
}

const NOTICE_BINARY: &str = "Binary file.";
const NOTICE_LONG: &str = "File too long to show whole. These are the lines around each change.";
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
            return Ok(FileView::Notice(NOTICE_NOT_UTF8));
        }
        Ok(stdout) => {
            if let Some(view) = parse_whole_file(&String::from_utf8_lossy(&stdout)) {
                return Ok(view);
            }
        }
        // The file is too large; an excerpt may not be.
        Err(GitError::OutputLimit { .. }) => {}
        Err(error) => return Err(error),
    }
    let patch = run(FEW_LINES, &specs)?;
    Ok(parse_excerpt(&String::from_utf8_lossy(&patch)))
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
fn parse_whole_file(text: &str) -> Option<FileView> {
    if let Some(notice) = no_lines(text) {
        return Some(FileView::Notice(notice));
    }
    let mut sides = Sides::default();
    for line in patch_lines(text) {
        match line {
            PatchLine::Hunk { .. } => {}
            PatchLine::Text { body, on } => {
                if sides.lines == MAX_DIFF_LINES || body.len() > MAX_MESSAGE_BYTES {
                    return None;
                }
                sides.push(body, on);
            }
            PatchLine::NoNewline => sides.drop_newline(),
        }
    }
    let Sides { old, new, .. } = sides;
    Some(FileView::Texts { old, new })
}

/// Both sides of a patch printed with a few lines around each change, up to
/// [`MAX_DIFF_LINES`] lines and with the long ones cut.
fn parse_excerpt(text: &str) -> FileView {
    if let Some(notice) = no_lines(text) {
        return FileView::Notice(notice);
    }
    let mut sides = Sides::default();
    let mut notice = NOTICE_LONG;
    for line in patch_lines(text) {
        let (body, on) = match line {
            // A side that starts at 0 has no lines: the other is all there
            // is, and a header on both would show a side that is not there.
            PatchLine::Hunk {
                starts: (0, _) | (_, 0),
                ..
            } => continue,
            PatchLine::Hunk { header, .. } => (header, (true, true)),
            PatchLine::Text { body, on } => (body, on),
            PatchLine::NoNewline => {
                sides.drop_newline();
                continue;
            }
        };
        if sides.lines == MAX_DIFF_LINES {
            notice = NOTICE_CUT;
            break;
        }
        sides.push(&cut_message(body.to_owned()), on);
    }
    let Sides { old, new, .. } = sides;
    FileView::Excerpt { old, new, notice }
}

/// A line of a patch from its first hunk on.
enum PatchLine<'a> {
    /// A whole `@@` line, and the first line number of each side.
    Hunk { header: &'a str, starts: (u32, u32) },
    /// A line of the file without its sign, and whether the old and the new
    /// side have it.
    Text { body: &'a str, on: (bool, bool) },
    /// `\ No newline at end of file`, about the line before it.
    NoNewline,
}

fn patch_lines(text: &str) -> impl Iterator<Item = PatchLine<'_>> {
    let mut in_hunk = false;
    text.split_terminator('\n').filter_map(move |line| {
        if line.starts_with("diff --git ") {
            in_hunk = false;
        } else if let Some(starts) = hunk_starts(line) {
            in_hunk = true;
            return Some(PatchLine::Hunk {
                header: line,
                starts,
            });
        }
        if !in_hunk {
            return None;
        }
        let (body, on) = match line.as_bytes().first() {
            Some(b'+') => (&line[1..], (false, true)),
            Some(b'-') => (&line[1..], (true, false)),
            Some(b' ') => (&line[1..], (true, true)),
            // `diff.suppressBlankEmpty` drops the space of a blank line.
            None => (line, (true, true)),
            Some(b'\\') => return Some(PatchLine::NoNewline),
            Some(_) => return None,
        };
        Some(PatchLine::Text { body, on })
    })
}

/// The two texts of a patch, as its lines are read.
#[derive(Default)]
struct Sides {
    old: String,
    new: String,
    lines: usize,
    /// The sides the last line went to, for the marker that follows it.
    last: (bool, bool),
}

impl Sides {
    fn push(&mut self, body: &str, on: (bool, bool)) {
        for (side, takes) in [(&mut self.old, on.0), (&mut self.new, on.1)] {
            if takes {
                side.push_str(body);
                side.push('\n');
            }
        }
        self.lines += 1;
        self.last = on;
    }

    fn drop_newline(&mut self) {
        let on = std::mem::take(&mut self.last);
        for (side, ends) in [(&mut self.old, on.0), (&mut self.new, on.1)] {
            if ends {
                side.pop();
            }
        }
    }
}

/// Why a patch has no lines a person can read.
fn no_lines(text: &str) -> Option<&'static str> {
    let header = |test: fn(&str) -> bool| header_lines(text).any(test);
    if header(|line| line.starts_with("Binary files ") || line.starts_with("GIT binary patch")) {
        Some(NOTICE_BINARY)
    } else if header(is_gitlink_header) {
        Some(NOTICE_SUBMODULE)
    } else if text.lines().any(|line| hunk_starts(line).is_some()) {
        None
    } else if header(|line| line.starts_with("old mode ") || line.starts_with("new mode ")) {
        Some(NOTICE_MODE)
    } else {
        Some(NOTICE_EMPTY)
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

    fn excerpt(old: &str, new: &str, notice: &'static str) -> FileView {
        FileView::Excerpt {
            old: old.to_owned(),
            new: new.to_owned(),
            notice,
        }
    }

    #[test]
    fn a_long_diff_says_so() {
        let mut text = String::from("diff --git a/f b/f\n@@ -0,0 +1,50000 @@\n");
        text.push_str(&"+line\n".repeat(MAX_DIFF_LINES));
        let kept = "line\n".repeat(MAX_DIFF_LINES);
        assert!(
            matches!(parse_whole_file(&text), Some(FileView::Texts { .. })),
            "exactly at the limit"
        );
        // (case, what follows the last line kept, new, notice)
        for (case, rest, new, notice) in [
            ("at the limit", "", kept.as_str(), NOTICE_LONG),
            (
                "at the limit, without its last newline",
                "\\ No newline at end of file\n",
                kept.trim_end(),
                NOTICE_LONG,
            ),
            ("past it", "+past the cap\n", &kept, NOTICE_CUT),
        ] {
            let view = parse_excerpt(&format!("{text}{rest}"));
            assert!(view == excerpt("", new, notice), "{case:?}");
        }
        text.push_str("+past the cap\n");
        assert_eq!(parse_whole_file(&text), None);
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

    /// Every stretch starts with its `@@` line on both sides: nothing else
    /// says where in the file it is.
    #[test]
    fn an_excerpt_says_where_each_stretch_is() {
        // (case, the hunks, old, new)
        for (case, hunks, old, new) in [
            (
                // `~stray` has no prefix a patch line has: it is no line of
                // the file.
                "two stretches",
                "@@ -7,3 +9,3 @@ fn gate()\n kept\n~stray\n\n-old\n+new\n@@ -90 +92 @@\n-b\n+c\n\\ No newline at end of file\n",
                "@@ -7,3 +9,3 @@ fn gate()\nkept\n\nold\n@@ -90 +92 @@\nb\n",
                "@@ -7,3 +9,3 @@ fn gate()\nkept\n\nnew\n@@ -90 +92 @@\nc",
            ),
            ("a new file", "@@ -0,0 +1,2 @@\n+a\n+b\n", "", "a\nb\n"),
            ("a deleted file", "@@ -1,2 +0,0 @@\n-a\n-b\n", "a\nb\n", ""),
        ] {
            let text = format!("diff --git a/f b/f\n--- a/f\n+++ b/f\n{hunks}");
            assert_eq!(
                parse_excerpt(&text),
                excerpt(old, new, NOTICE_LONG),
                "{case:?}"
            );
        }
    }

    /// A minified file is one line of megabytes, and the view lays out a whole
    /// line to show any of it.
    #[test]
    fn a_long_diff_line_is_cut() {
        let long = "x".repeat(MAX_MESSAGE_BYTES + 1);
        let shown = format!("{}…\n", &long[1..]);
        for (sign, old, new) in [
            ('+', "", shown.as_str()),
            ('-', &shown, ""),
            (' ', &shown, &shown),
        ] {
            let text = format!("diff --git a/f b/f\n@@ -0,0 +0,0 @@\n{sign}{long}\n");
            assert_eq!(parse_whole_file(&text), None, "{sign:?}");
            let view = parse_excerpt(&text);
            assert!(view == excerpt(old, new, NOTICE_LONG), "{sign:?}");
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
            assert_eq!(parse_excerpt(diff), FileView::Notice(notice), "{diff:?}");
            assert_eq!(
                parse_whole_file(diff),
                Some(FileView::Notice(notice)),
                "{diff:?}"
            );
        }
        // (case, patch, old, new)
        for (case, diff, old, new) in [
            (
                "the markers inside a text file's hunks are content, not a header",
                "diff --git a/price.txt b/price.txt\nindex abc..def 100644\n@@ -1,2 +1,2 @@\n-price 150000\n+price 160000\n Subproject commit is just text here\n",
                "price 150000\nSubproject commit is just text here\n",
                "price 160000\nSubproject commit is just text here\n",
            ),
            (
                "the second section's `---` and `+++` are not lines of a hunk",
                concat!(
                    "diff --git a/x b/x\ndeleted file mode 120000\n--- a/x\n+++ /dev/null\n",
                    "@@ -1 +0,0 @@\n-target\n",
                    "diff --git a/x b/x\nnew file mode 100644\n--- /dev/null\n+++ b/x\n",
                    "@@ -0,0 +1 @@\n+hello\n",
                ),
                "target\n",
                "hello\n",
            ),
        ] {
            let texts = FileView::Texts {
                old: old.to_owned(),
                new: new.to_owned(),
            };
            assert_eq!(parse_whole_file(diff), Some(texts), "{case:?}");
        }
    }
}
