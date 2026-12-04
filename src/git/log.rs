use std::collections::HashSet;
use std::path::Path;
use std::str::FromStr;

use super::exec::{Cr, Git, GitError, trim_eol};
use super::repo::Head;

/// Hash prefix length shown everywhere in the UI. Twelve hex digits is the
/// Linux kernel convention: unique in practice even in very large histories.
pub const SHORT_OID_LEN: usize = 12;

/// Separates the fields of one record: a commit of the graph, detail, hover
/// or home card, or a branch of the listing.
pub(crate) const FIELD_SEPARATOR: u8 = 0x1f;

/// Between free text and `%(trailers:only,unfold)`: the graph prints the
/// subject then the trailers, the detail and the hover the trailers then the
/// message. A different byte from [`FIELD_SEPARATOR`], so a unit separator in
/// either one stays put. A trailer that holds this byte itself, which only a
/// hand-made message does, is cut there: the graph then loses the co-authors
/// before it and the hover those after it.
pub(crate) const TRAILER_SEPARATOR: u8 = 0x1e;

/// The first `N` fields of `record`, split on [`FIELD_SEPARATOR`].
/// The last field keeps any further separators, which is where a subject or
/// a message is allowed to contain `0x1f`.
pub(crate) fn split_fields<const N: usize>(record: &[u8]) -> Option<[&[u8]; N]> {
    let fields: Vec<&[u8]> = record.splitn(N, |byte| *byte == FIELD_SEPARATOR).collect();
    fields.try_into().ok()
}

/// The author after and before `.mailmap`, written `%aN<%aE>%an<%ae>` and
/// followed by a [`FIELD_SEPARATOR`], then the bytes after that separator.
/// git ends a name at its first `<` and an address at its first `>`, so
/// neither can hold the byte that ends it, while either may hold `0x1f`.
pub(crate) fn split_idents(record: &[u8]) -> Option<([&[u8]; 4], &[u8])> {
    let mut rest = record;
    let mut idents = [&rest[..0]; 4];
    for (ident, end) in idents.iter_mut().zip(*b"<><>") {
        let at = rest.iter().position(|byte| *byte == end)?;
        *ident = &rest[..at];
        rest = &rest[at + 1..];
    }
    Some((idents, rest.strip_prefix(&[FIELD_SEPARATOR])?))
}

/// A full or abbreviated object name: hex digits, at least one. A name that
/// passes cannot start with `-`, so git never reads it as an option.
pub(crate) fn is_oid(oid: impl AsRef<[u8]>) -> bool {
    let oid = oid.as_ref();
    !oid.is_empty() && oid.iter().all(u8::is_ascii_hexdigit)
}

/// A number written in ASCII digits only: `str::parse` alone takes `+5` too.
pub(crate) fn parse_digits<T: FromStr>(bytes: &[u8]) -> Option<T> {
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(bytes).ok()?.parse().ok()
}

/// Someone named on a commit: its author, or a `Co-authored-by` trailer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub email: String,
    /// Other addresses of the same person, from a co-author trailer that
    /// names the author again. Avatars try them after `email`.
    pub aliases: Vec<String>,
}

impl Person {
    pub fn new(name: impl Into<String>, email: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            email: email.into(),
            aliases: Vec::new(),
        }
    }

    /// Trimmed and lowercased, the form duplicates and avatars are matched on.
    pub fn email_key(&self) -> String {
        email_key(&self.email)
    }

    /// `email` first, then the aliases, without duplicates.
    pub fn emails(&self) -> Vec<String> {
        // A commit's trailers can give the author hundreds of thousands of
        // aliases, so duplicates are found by hash, not by search.
        let mut seen = HashSet::new();
        std::iter::once(&self.email)
            .chain(&self.aliases)
            .map(|email| email_key(email))
            .filter(|key| !key.is_empty() && seen.insert(key.clone()))
            .collect()
    }
}

pub fn email_key(email: &str) -> String {
    email.trim().to_lowercase()
}

/// `Co-authored-by: Name <email>` lines, in order, one per address.
///
/// Matches what VS Code's Git extension accepts: the key is case-insensitive,
/// the line may sit anywhere in `text`, and a line without a name or an
/// address is skipped.
fn parse_co_authors(text: &str) -> Vec<Person> {
    const KEY: &str = "co-authored-by:";
    let mut found: Vec<Person> = Vec::new();
    let mut seen = HashSet::new();
    // A bare CR and the Unicode separators end a line too, as they do for
    // the `m` flag of VS Code's regular expression.
    for line in text.split(['\n', '\r', '\u{2028}', '\u{2029}']) {
        let Some(head) = line.get(..KEY.len()) else {
            continue;
        };
        if !head.eq_ignore_ascii_case(KEY) {
            continue;
        }
        let Some(person) = parse_name_and_email(&line[KEY.len()..]) else {
            continue;
        };
        if seen.insert(person.email_key()) {
            found.push(person);
        }
    }
    found
}

/// `Name <email>`, where the address is the last `<…>` and holds no `>`.
fn parse_name_and_email(value: &str) -> Option<Person> {
    let value = value.trim();
    let inner = value.strip_suffix('>')?;
    // The first `<` after the last `>`. One pass each way: the trailer comes
    // from the repository, so it can be megabytes of brackets.
    let from = inner.rfind('>').map_or(0, |index| index + 1);
    let open = from + inner[from..].find('<')?;
    let name = inner[..open].trim();
    let email = inner[open + 1..].trim();
    if name.is_empty() || email.is_empty() {
        return None;
    }
    Some(Person::new(name, email))
}

/// Co-authors that are not the author. A trailer with one of the author's
/// addresses is dropped; one with the author's name but another address adds
/// that address to `author.aliases`.
///
/// `.mailmap` may have rewritten the author: `recorded` is the identity written
/// in the commit (`%an <%ae>`). Its address becomes an alias, and a trailer
/// naming it is the author too.
fn fold_with_recorded(
    author: &mut Person,
    recorded: &Person,
    co_authors: Vec<Person>,
) -> Vec<Person> {
    let mut author_keys: HashSet<String> = author.emails().into_iter().collect();
    let recorded_key = recorded.email_key();
    if !recorded_key.is_empty() && author_keys.insert(recorded_key) {
        author.aliases.push(recorded.email.clone());
    }
    let names: Vec<String> = [&author.name, &recorded.name]
        .iter()
        .map(|name| name.trim().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    let mut kept = Vec::new();
    let author_key = author.email_key();
    for person in co_authors {
        let key = person.email_key();
        if key == author_key || author_keys.contains(&key) {
            continue;
        }
        if names.contains(&person.name.trim().to_lowercase()) {
            author_keys.insert(key);
            author.aliases.push(person.email);
            continue;
        }
        kept.push(person);
    }
    kept
}

/// The mapped author (`%aN <%aE>`) and the recorded one (`%an <%ae>`), with
/// the co-authors from `trailers` folded into them.
pub(crate) fn author_and_co_authors(fields: [&[u8]; 4], trailers: &str) -> (Person, Vec<Person>) {
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let mut author = Person::new(text(fields[0]), text(fields[1]));
    let recorded = Person::new(text(fields[2]), text(fields[3]));
    let co_authors = fold_with_recorded(&mut author, &recorded, parse_co_authors(trailers));
    (author, co_authors)
}

/// `trailers <0x1e> rest`, split at the first [`TRAILER_SEPARATOR`].
fn split_trailers(bytes: &[u8]) -> Option<(String, &[u8])> {
    let end = bytes.iter().position(|byte| *byte == TRAILER_SEPARATOR)?;
    Some((
        String::from_utf8_lossy(&bytes[..end]).into_owned(),
        &bytes[end + 1..],
    ))
}

/// The newest commit, with the fields the detail sidebar shows.
///
/// `message` is the raw commit message (`%B`): subject, a blank line, and the
/// body, cut past 16 KiB with a closing `…`. Git's trailing record newline is
/// not part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitDetail {
    pub oid: String,
    /// `%aN <%aE>`, so `.mailmap` applies.
    pub author: Person,
    /// From the `Co-authored-by` trailers, without the author: the same
    /// block the history reads, so both list the same people.
    pub co_authors: Vec<Person>,
    pub authored_at: String,
    pub message: String,
}

/// Oid, author after and before `.mailmap` ([`split_idents`]), author time in
/// Unix seconds and in the local zone, the trailer block, then the message.
/// The detail and the hover both read it with [`parse_commit`].
const COMMIT_FORMAT: &str =
    "--format=%H%x1f%aN<%aE>%an<%ae>%x1f%at%x1f%ad%x1f%(trailers:only,unfold)%x1e%B";

/// One [`COMMIT_FORMAT`] record, before a view applies its own rules.
struct CommitRecord<'a> {
    oid: String,
    author: Person,
    co_authors: Vec<Person>,
    unix: &'a [u8],
    authored_at: &'a [u8],
    message: &'a [u8],
}

/// Unit separators split the fixed fields, the first record separator ends
/// the trailer block, and the rest is the message, so separators inside the
/// message are kept.
fn parse_commit(record: &[u8]) -> Option<CommitRecord<'_>> {
    let [oid, rest] = split_fields(record)?;
    let ([mapped_name, mapped_email, name, email], rest) = split_idents(rest)?;
    let [unix, authored_at, rest] = split_fields(rest)?;
    let (trailers, message) = split_trailers(rest)?;
    if !is_oid(oid) {
        return None;
    }
    let (author, co_authors) =
        author_and_co_authors([mapped_name, mapped_email, name, email], &trailers);
    Some(CommitRecord {
        oid: String::from_utf8_lossy(oid).into_owned(),
        author,
        co_authors,
        unix,
        authored_at,
        message,
    })
}

/// Author time in the local zone as `YYYY-MM-DD HH:MM`, the stamp every view shows.
pub(crate) const LOCAL_DATE: &str = "--date=format-local:%Y-%m-%d %H:%M";

/// Messages and names in UTF-8, whatever `i18n.logOutputEncoding` or
/// `i18n.commitEncoding` ask for: the parsers read UTF-8, and any other
/// encoding would come back as U+FFFD.
pub(crate) const UTF8_OUTPUT: &str = "--encoding=UTF-8";

/// Reads `HEAD`'s newest commit. An unborn branch has none, so git is not asked.
///
/// The record is not NUL-terminated. A NUL inside the message stays in
/// `message` instead of cutting the record short.
pub fn latest_commit(
    git: &Git,
    root: &Path,
    head: &Head,
) -> Result<Option<CommitDetail>, GitError> {
    head_commit(git, root, head, COMMIT_FORMAT, parse_commit_detail)
}

/// `git log -1` of `HEAD` in `format`, read by `parse`. An unborn branch has
/// no commit, so git is not asked. `--no-textconv` and `--no-ext-diff` keep
/// a repository diff driver from running while a commit is only displayed.
pub(crate) fn head_commit<T>(
    git: &Git,
    root: &Path,
    head: &Head,
    format: &str,
    parse: impl FnOnce(&[u8]) -> Option<T>,
) -> Result<Option<T>, GitError> {
    if matches!(head, Head::Unborn(_)) {
        return Ok(None);
    }
    let args = [
        "log",
        "-1",
        LOCAL_DATE,
        UTF8_OUTPUT,
        format,
        "--no-textconv",
        "--no-ext-diff",
        "HEAD",
        "--",
    ];
    git.read(root, &args, "log", parse).map(Some)
}

/// Parses `git log -1` with [`COMMIT_FORMAT`]. Only git's record newline
/// leaves the message, and the date must be there.
fn parse_commit_detail(stdout: &[u8]) -> Option<CommitDetail> {
    let commit = parse_commit(trim_eol(stdout, Cr::AfterLf))?;
    if commit.authored_at.is_empty() {
        return None;
    }
    Some(CommitDetail {
        oid: commit.oid,
        author: commit.author,
        co_authors: commit.co_authors,
        authored_at: String::from_utf8_lossy(commit.authored_at).into_owned(),
        message: cut_message(String::from_utf8_lossy(commit.message).into_owned()),
    })
}

/// The longest message or subject kept. A commit can carry megabytes, `%s`
/// joins its whole first paragraph, and the hover card and the sidebar lay out
/// every line of it on each frame.
pub(crate) const MAX_MESSAGE_BYTES: usize = 16 * 1024;

/// `message` cut at [`MAX_MESSAGE_BYTES`] on a character, with `…` to say so.
pub(crate) fn cut_message(mut message: String) -> String {
    if message.len() > MAX_MESSAGE_BYTES {
        message.truncate(message.floor_char_boundary(MAX_MESSAGE_BYTES));
        message.push('…');
    }
    message
}

/// `N files changed, N insertions(+), N deletions(-)`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CommitStats {
    pub files: u64,
    pub insertions: u64,
    pub deletions: u64,
}

/// One path from `git show --numstat -z`.
///
/// A rename or a copy stores the old path in `previous` and the new one in
/// `path`. A deletion has only `path`. `insertions` and `deletions` are
/// `None` for a binary file, where git prints `-`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFile {
    /// The path `git show -- <path>` takes: the removed path of a deletion,
    /// the post-image path of a rename.
    pub path: String,
    pub previous: Option<String>,
    pub insertions: Option<u64>,
    pub deletions: Option<u64>,
}

impl CommitFile {
    pub fn is_binary(&self) -> bool {
        self.insertions.is_none() || self.deletions.is_none()
    }
}

/// Everything the history hover shows that the graph log does not carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitHover {
    pub oid: String,
    pub author: Person,
    pub co_authors: Vec<Person>,
    /// Author time, Unix seconds.
    pub authored_unix: i64,
    /// Author time in the local zone, `YYYY-MM-DD HH:MM`.
    pub authored_at: String,
    /// The message without git's trailing newline, cut past 16 KiB with a
    /// closing `…`.
    pub message: String,
    /// Files the commit changes against its first parent. Empty when nothing
    /// changed. A merge lists what landed, not a combined diff.
    pub files: Vec<CommitFile>,
    /// Summed from `files`. `None` when that list is empty.
    pub stats: Option<CommitStats>,
    /// Tags that point at this commit, annotated or lightweight. Empty when
    /// the lookup fails, so the rest of the commit still shows.
    pub tags: Vec<String>,
}

/// Ends the hover's message; the numstat follows it.
const RECORD_END: u8 = 0x1d;

/// Reads one commit for the hover: author, dates, full message, the files it
/// changes and the tags that point at it. Asked only when the hover opens,
/// because `--numstat` over the whole history would be slow.
///
/// `-m --first-parent` makes a merge list what landed on the first parent, as
/// a normal diff. A commit with one parent is unchanged. Tag lookup is a
/// second local command; if it fails the commit is still returned.
///
/// `--no-textconv` and `--no-ext-diff` keep a repo-local `diff.<driver>`
/// from executing when the hover opens. `-M` pairs renames only, whatever
/// `diff.renames` says: a copy listed as `base -> clone` would hide that
/// `base` is still there.
pub fn commit_hover(git: &Git, root: &Path, oid: &str) -> Result<CommitHover, GitError> {
    if !is_oid(oid) {
        return Err(super::exec::rejected(
            "git show",
            format!("{oid} is not a commit hash"),
        ));
    }
    let format = format!("{COMMIT_FORMAT}%x1d");
    let args = [
        "show",
        "--no-color",
        "--no-textconv",
        "--no-ext-diff",
        "-m",
        "--first-parent",
        "-M",
        "--numstat",
        "-z",
        LOCAL_DATE,
        UTF8_OUTPUT,
        format.as_str(),
        oid,
        "--",
    ];
    let mut hover = git.read(root, &args, "show", parse_commit_hover)?;
    hover.tags = commit_tags(git, root, &hover.oid);
    Ok(hover)
}

/// Tags that point at `oid`. A failure becomes an empty list.
///
/// `for-each-ref` has no `-z` (not in Git 2.15, and not in 2.53 either).
/// A ref name cannot contain a newline, so one short name per line keeps a
/// comma inside the name.
fn commit_tags(git: &Git, root: &Path, oid: &str) -> Vec<String> {
    let points_at = format!("--points-at={oid}");
    let args = [
        "for-each-ref",
        points_at.as_str(),
        // Not `short`, which prints `tags/v1` when a branch is also named v1.
        "--format=%(refname:lstrip=2)",
        "refs/tags",
    ];
    match git.require_ok(root, &args) {
        Ok(output) => parse_tag_names(&output.stdout),
        Err(_) => Vec::new(),
    }
}

/// One tag name per line. A comma inside a name stays.
fn parse_tag_names(stdout: &[u8]) -> Vec<String> {
    stdout
        .split(|byte| *byte == b'\n')
        .map(|name| {
            let name = name.trim_suffix(b"\r");
            String::from_utf8_lossy(name).trim().to_owned()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

/// A [`COMMIT_FORMAT`] record up to its group separator, and the numstat
/// after it. The Unix time must parse, and the message loses every trailing
/// line ending.
///
/// `-z` puts a NUL right after the format's group separator, and a message
/// cannot hold a NUL, so the first `0x1d 0x00` ends the record even when the
/// message, or a numstat path, holds `0x1d`.
fn parse_commit_hover(stdout: &[u8]) -> Option<CommitHover> {
    let end = stdout.windows(2).position(|pair| pair == [RECORD_END, 0])?;
    let commit = parse_commit(&stdout[..end])?;
    let authored_unix = std::str::from_utf8(commit.unix).ok()?.trim().parse().ok()?;
    let files = parse_numstat(&stdout[end + 1..])?;
    Some(CommitHover {
        oid: commit.oid,
        author: commit.author,
        co_authors: commit.co_authors,
        authored_unix,
        authored_at: String::from_utf8_lossy(commit.authored_at).into_owned(),
        message: cut_message(
            String::from_utf8_lossy(commit.message)
                .trim_end_matches(['\n', '\r'])
                .to_owned(),
        ),
        stats: stats_from_files(&files),
        files,
        tags: Vec::new(),
    })
}

/// `added \t deleted \t path \0`, or for a rename `added \t deleted \t \0 old \0 new \0`.
///
/// `git show -z` puts a NUL, then a newline, between the format and this
/// list. Both are skipped. `-` is a binary file. An empty slice is an empty list.
fn parse_numstat(bytes: &[u8]) -> Option<Vec<CommitFile>> {
    let start = bytes
        .iter()
        .position(|byte| !matches!(byte, b'\n' | b'\r' | 0))
        .unwrap_or(bytes.len());
    // A rename's two paths are the next two pieces, so the split carries on
    // from inside an entry.
    let mut pieces = bytes[start..].split(|byte| *byte == 0);
    let mut files = Vec::new();
    while let Some(entry) = pieces.next() {
        if entry.is_empty() {
            // Every entry ends with NUL, so only the last piece is empty.
            return pieces.next().is_none().then_some(files);
        }
        let mut columns = entry.splitn(3, |byte| *byte == b'\t');
        let insertions = count(columns.next()?)?;
        let deletions = count(columns.next()?)?;
        let path = columns.next()?;
        let (path, previous) = if path.is_empty() {
            let (old, new) = (pieces.next()?, pieces.next()?);
            if old.is_empty() || new.is_empty() {
                return None;
            }
            (new, Some(old))
        } else {
            (path, None)
        };
        files.push(CommitFile {
            path: String::from_utf8_lossy(path).into_owned(),
            previous: previous.map(|old| String::from_utf8_lossy(old).into_owned()),
            insertions,
            deletions,
        });
    }
    None
}

/// [`parse_digits`], or `-` for a binary file.
#[expect(
    clippy::option_option,
    reason = "the outer `None` rejects the record, as in every parser here; the inner one is the field"
)]
fn count(field: &[u8]) -> Option<Option<u64>> {
    if field == b"-" {
        return Some(None);
    }
    parse_digits(field).map(Some)
}

fn stats_from_files(files: &[CommitFile]) -> Option<CommitStats> {
    if files.is_empty() {
        return None;
    }
    let mut insertions = 0u64;
    let mut deletions = 0u64;
    for file in files {
        insertions = insertions.saturating_add(file.insertions.unwrap_or(0));
        deletions = deletions.saturating_add(file.deletions.unwrap_or(0));
    }
    Some(CommitStats {
        files: u64::try_from(files.len()).unwrap_or(u64::MAX),
        insertions,
        deletions,
    })
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffKind,
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub text: String,
}

/// The unified diff of one file, and a sentence when there are no lines to
/// paint or not all of them are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    pub notice: Option<String>,
    pub lines: Vec<DiffLine>,
    /// Widest `text`, counting a tab as four columns. The gutter is extra.
    pub columns: usize,
}

const NOTICE_BINARY: &str = "Binary file.";
const NOTICE_SUBMODULE: &str = "Submodule update.";
const NOTICE_MODE: &str = "File mode changed.";
const NOTICE_EMPTY: &str = "No line changes.";
const NOTICE_CUT: &str =
    "Showing the first 50,000 lines. Open the repository in a terminal to see the rest.";
/// The most lines a diff keeps, so a generated file does not hold hundreds of
/// MiB in the diff cache.
const MAX_DIFF_LINES: usize = 50_000;
const NOTICE_NOT_UTF8: &str =
    "File name is not valid UTF-8. Open the repository in a terminal to see its changes.";

/// The patch of one file of [`commit_hover`]: its `path` and, for a rename,
/// its `previous` path, so git pairs the two instead of showing an added
/// file. `:(literal)` keeps a path that starts with `:` from being read as
/// pathspec magic, and the `exclude` of `<path>/` keeps out a directory that
/// replaced the file in the same commit, which `:(literal)fx` also matches.
///
/// `--no-textconv` and `--no-ext-diff` are required here: `git show -p`
/// otherwise runs the repository's textconv and external diff commands.
/// `-M` matches the numstat of [`commit_hover`].
pub fn file_diff(
    git: &Git,
    root: &Path,
    oid: &str,
    path: &str,
    previous: Option<&str>,
) -> Result<FileDiff, GitError> {
    if !is_oid(oid) {
        return Err(super::exec::rejected(
            "git show",
            format!("{oid} is not a commit hash"),
        ));
    }
    let paths: Vec<&str> = std::iter::once(path).chain(previous).collect();
    if paths
        .iter()
        .any(|path| path.is_empty() || path.as_bytes().contains(&0))
    {
        return Err(super::exec::rejected("git show", "the path is empty"));
    }
    let specs: Vec<String> = paths
        .iter()
        .flat_map(|path| {
            [
                format!(":(literal){path}"),
                format!(":(exclude,literal){path}/"),
            ]
        })
        .collect();
    let mut args = vec![
        "show",
        "--no-color",
        "--no-textconv",
        "--no-ext-diff",
        "--format=",
        "-m",
        "--first-parent",
        "-M",
        "-p",
        oid,
        "--",
    ];
    args.extend(specs.iter().map(String::as_str));
    let output = git.require_ok(root, &args)?;
    // Git printed a name that is not UTF-8 lossy, and that name matches no
    // file, so git prints nothing for it.
    if output.stdout.is_empty() && path.contains(char::REPLACEMENT_CHARACTER) {
        return Ok(FileDiff {
            notice: Some(NOTICE_NOT_UTF8.to_owned()),
            lines: Vec::new(),
            columns: 0,
        });
    }
    Ok(parse_file_diff(&String::from_utf8_lossy(&output.stdout)))
}

/// Turns one `git show -p` into lines. The `diff --git` preamble is dropped.
/// A binary file, a submodule, or a mode-only change becomes `notice` and no
/// lines, when no section of the diff has lines to show.
///
/// Only the header of each `diff --git` section, its lines before the first
/// hunk, can say so: hunk lines are file content and can contain anything.
/// `git show` prints a type change as two sections, so a file that became a
/// symlink or a submodule still shows its removed lines. A submodule's own
/// section is dropped: its hunk is a `Subproject commit` line.
fn parse_file_diff(text: &str) -> FileDiff {
    let mut lines = Vec::new();
    let mut old_no = 0u32;
    let mut new_no = 0u32;
    let mut in_hunk = false;
    let (mut binary, mut gitlink, mut saw_mode) = (false, false, false);
    let mut section_gitlink = false;
    let mut cut = false;
    for line in text.lines() {
        if line.starts_with("diff --git ") {
            in_hunk = false;
            section_gitlink = false;
            continue;
        }
        let (kind, text) = if let Some(starts) = hunk_starts(line) {
            in_hunk = true;
            (old_no, new_no) = starts;
            (DiffKind::Hunk, line)
        } else if !in_hunk {
            binary |= line.starts_with("Binary files ") || line.starts_with("GIT binary patch");
            section_gitlink |= is_gitlink_header(line);
            gitlink |= section_gitlink;
            saw_mode |= line.starts_with("old mode ") || line.starts_with("new mode ");
            continue;
        } else {
            match line.as_bytes().first() {
                Some(b'+') => (DiffKind::Added, &line[1..]),
                Some(b'-') => (DiffKind::Removed, &line[1..]),
                Some(b' ') => (DiffKind::Context, &line[1..]),
                // `diff.suppressBlankEmpty` prints a blank context line
                // without its space; `git apply` reads it as context too.
                None => (DiffKind::Context, ""),
                Some(b'\\') => (DiffKind::Meta, "No newline at end of file"),
                _ => continue,
            }
        };
        if section_gitlink {
            continue;
        }
        if lines.len() == MAX_DIFF_LINES {
            cut = true;
            break;
        }
        let on_old = matches!(kind, DiffKind::Removed | DiffKind::Context);
        let on_new = matches!(kind, DiffKind::Added | DiffKind::Context);
        lines.push(DiffLine {
            kind,
            old: (on_old && old_no > 0).then_some(old_no),
            new: (on_new && new_no > 0).then_some(new_no),
            text: text.to_owned(),
        });
        old_no = old_no.saturating_add(u32::from(on_old));
        new_no = new_no.saturating_add(u32::from(on_new));
    }

    if lines.is_empty() {
        return noticed(if binary {
            NOTICE_BINARY
        } else if gitlink {
            NOTICE_SUBMODULE
        } else if saw_mode {
            NOTICE_MODE
        } else {
            NOTICE_EMPTY
        });
    }
    let columns = lines
        .iter()
        .map(|line| {
            line.text
                .chars()
                .map(|ch| if ch == '\t' { 4 } else { 1 })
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

fn noticed(notice: &str) -> FileDiff {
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

pub fn short_oid(oid: &str) -> &str {
    oid.get(..SHORT_OID_LEN).unwrap_or(oid)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use proptest::prelude::*;

    use super::*;
    use crate::test_support::OID_A;

    /// The short name, also in the detached `HEAD` label.
    #[test]
    fn short_oid_is_twelve_characters() {
        for (oid, short) in [
            ("", ""),
            ("abc", "abc"),
            ("0123456789ab", "0123456789ab"),
            ("0123456789abc", "0123456789ab"),
            (OID_A, "4b825dc642cb"),
        ] {
            assert_eq!(short_oid(oid), short, "{oid:?}");
            let head = Head::Detached {
                oid: oid.to_owned(),
            };
            let label = format!("Detached HEAD at {short}");
            assert_eq!(head.to_string(), label, "{oid:?}");
        }
    }

    const ADA_AND_GRACE: &[(&str, &str)] =
        &[("Ada", "ada@example.com"), ("Grace", "grace@example.com")];

    /// Trailer text, and the `(name, email)` pairs read from it in order.
    const CO_AUTHORS: &[(&str, &[(&str, &str)])] = &[
        ("", &[]),
        ("Co-authored", &[]),
        // `concat!` keeps the leading spaces; a `\` line continuation would strip them.
        (
            concat!(
                "Co-authored-by: Ada Voss <ada@miskatonic.test>\r\n",
                "CO-AUTHORED-BY:\tHerb\tWest\t<west@arkham.test>\t\r\n",
                "Co-authored-by: Ada Voss <ADA@miskatonic.test>\n",
                "Co-authored-by: First <Dup@Example.com>\n",
                "co-authored-by: Second <dup@example.com>\n",
                "Co-authored-by: <nameless@arkham.test>\n",
                "Co-authored-by: <>\n",
                "Co-authored-by: Nobody <>\n",
                "Co-authored-by: Nobody < >\n",
                "Co-authored-by: No Address\n",
                "Reviewed-by: Someone <someone@arkham.test>\n",
                "Co-authored-by: Odd <Name> <odd@arkham.test>\n",
                "Co-authored-by: Tagged <user<host@example.com>\n",
                "  Co-authored-by: Indented <in@example.com>\n",
                "Co-authored-by: Ünïcödé Ñame <unicode@arkham.test>",
            ),
            &[
                ("Ada Voss", "ada@miskatonic.test"),
                ("Herb\tWest", "west@arkham.test"),
                ("First", "Dup@Example.com"),
                ("Odd <Name>", "odd@arkham.test"),
                ("Tagged", "user<host@example.com"),
                ("Ünïcödé Ñame", "unicode@arkham.test"),
            ],
        ),
        // The key starts the line, in any case. Whitespace may follow the
        // address; text may not.
        ("  Co-authored-by: A <a@b.co>", &[]),
        ("prefix Co-authored-by: Name <a@b.co>", &[]),
        ("Co-authored-by: Name <a@b.co> trailing", &[]),
        (
            "cO-AuThOrEd-By:Herbert West   <west@arkham.test> \t ",
            &[("Herbert West", "west@arkham.test")],
        ),
        // A bare CR and the Unicode separators end a line, as in VS Code.
        (
            "Co-authored-by: Ada <ada@example.com>\rCo-authored-by: Grace <grace@example.com>",
            ADA_AND_GRACE,
        ),
        (
            "Co-authored-by: Ada <ada@example.com>\n\rCo-authored-by: Grace <grace@example.com>",
            ADA_AND_GRACE,
        ),
        (
            "Co-authored-by: Ada <ada@example.com>\u{2028}Co-authored-by: Grace <grace@example.com>",
            ADA_AND_GRACE,
        ),
        (
            "Co-authored-by: Ada <ada@example.com>\u{2029}Co-authored-by: Grace <grace@example.com>",
            ADA_AND_GRACE,
        ),
    ];

    fn people(pairs: &[(&str, &str)]) -> Vec<Person> {
        pairs
            .iter()
            .map(|(name, email)| Person::new(*name, *email))
            .collect()
    }

    #[test]
    fn parse_co_authors_table() {
        for (text, expected) in CO_AUTHORS {
            assert_eq!(parse_co_authors(text), people(expected), "{text:?}");
        }
    }

    #[test]
    fn parse_co_authors_stays_linear_on_huge_trailers() {
        let name = "N".repeat(60_000);
        let email = format!("{}@x.test", "e".repeat(20_000));
        let line = format!("Co-authored-by: {name} <{email}>");
        assert_eq!(parse_co_authors(&line), [Person::new(name, email)]);
        assert_eq!(parse_co_authors(&"a".repeat(100_000)), []);

        // A megabyte of `<` before the closing `>`, and thousands of distinct
        // co-authors, come from a repository and must parse in linear time.
        let brackets = format!("Co-authored-by: a {}>b>", "<".repeat(1 << 20));
        assert_eq!(parse_co_authors(&brackets), []);
        let many = (0..20_000).fold(String::new(), |mut many, n| {
            let _ = writeln!(many, "Co-authored-by: N{n} <n{n}@x.test>");
            many
        });
        assert_eq!(parse_co_authors(&many).len(), 20_000);

        // Each trailer naming the author with another address adds an alias.
        let aliases = (0..20_000).fold(String::new(), |mut many, n| {
            let _ = writeln!(many, "Co-authored-by: A <a{n}@x.test>");
            many
        });
        let fields = [b"A".as_slice(), b"a@x.test", b"A", b"a@x.test"];
        let (author, co_authors) = author_and_co_authors(fields, &aliases);
        assert_eq!((author.emails().len(), co_authors), (20_001, Vec::new()));
    }

    proptest! {
        #![proptest_config(crate::test_support::proptest_config())]

        #[test]
        fn parse_co_authors_never_panics(text in "(?s).{0,200}") {
            let _ = parse_co_authors(&text);
        }
    }

    /// The author as recorded (no `.mailmap`), the co-author trailers, and
    /// after folding the author's aliases, its `emails()` in the order avatars
    /// try them, and the co-authors kept.
    type Fold = (
        (&'static str, &'static str),
        &'static [(&'static str, &'static str)],
        &'static [&'static str],
        &'static [&'static str],
        &'static [(&'static str, &'static str)],
    );

    const FOLDS: &[Fold] = &[
        // The author's address in any case or padding is the author. The
        // author's name with another address is an alias, once.
        (
            ("Ada Lovelace", "Ada@Example.com"),
            &[
                ("Someone", "ada@example.com"),
                ("Other Name", "  ADA@example.com  "),
                ("ada lovelace", "Alt@Example.com"),
                ("ADA LOVELACE", "alt@example.com"),
                ("Ada Lovelace", "second@example.com"),
                ("Grace Hopper", "grace@example.com"),
            ],
            &["Alt@Example.com", "second@example.com"],
            &["ada@example.com", "alt@example.com", "second@example.com"],
            &[("Grace Hopper", "grace@example.com")],
        ),
        // An empty or blank name is no alias key.
        (
            ("", "author@example.com"),
            &[
                ("", "other@example.com"),
                ("   ", "space@example.com"),
                ("Author", "author@example.com"),
            ],
            &[],
            &["author@example.com"],
            &[("", "other@example.com"), ("   ", "space@example.com")],
        ),
        (
            ("   ", "ada@example.com"),
            &[("Ada", "alt@example.com")],
            &[],
            &["ada@example.com"],
            &[("Ada", "alt@example.com")],
        ),
        // Names match trimmed, and the author keeps the name as written.
        (
            ("Ada ", "ada@example.com"),
            &[("ada", "alt@example.com")],
            &["alt@example.com"],
            &["ada@example.com", "alt@example.com"],
            &[],
        ),
        // Without an address, a blank trailer address is the author's, and
        // `emails()` has no blank key.
        (
            ("Ada", ""),
            &[
                ("Grace", "grace@example.com"),
                ("Blank", "  "),
                ("ada", "alt@example.com"),
            ],
            &["alt@example.com"],
            &["alt@example.com"],
            &[("Grace", "grace@example.com")],
        ),
    ];

    #[test]
    fn fold_with_recorded_table() {
        for &((name, email), co_authors, aliases, emails, kept) in FOLDS {
            let mut author = Person::new(name, email);
            let recorded = author.clone();
            let got = fold_with_recorded(&mut author, &recorded, people(co_authors));
            assert_eq!(author.emails(), emails, "{name:?}");
            let expected = Person {
                aliases: aliases.iter().map(|alias| (*alias).to_owned()).collect(),
                ..recorded
            };
            assert_eq!((author, got), (expected, people(kept)), "{name:?}");
        }
    }

    /// What `%(trailers:only)` prints for these test messages: their
    /// `Co-authored-by` lines.
    fn trailer_lines(message: &[u8]) -> Vec<u8> {
        String::from_utf8_lossy(message)
            .lines()
            .filter(|line| line.to_lowercase().starts_with("co-authored-by:"))
            .flat_map(|line| format!("{line}\n").into_bytes())
            .collect()
    }

    /// A [`COMMIT_FORMAT`] record by Ada Voss, with git's record newline.
    fn detail_record(oid: &str, date: &str, message: &[u8]) -> Vec<u8> {
        let (name, email) = ("Ada Voss", "ada@miskatonic.test");
        let mut out =
            format!("{oid}\x1f{name}<{email}>{name}<{email}>\x1f1792598400\x1f{date}\x1f")
                .into_bytes();
        out.extend_from_slice(&trailer_lines(message));
        out.push(TRAILER_SEPARATOR);
        out.extend_from_slice(message);
        out.push(b'\n');
        out
    }

    fn hover_record(message: &[u8], numstat: &[u8]) -> Vec<u8> {
        let mut out = detail_record(OID_A, "2026-10-21 11:10", message);
        out.pop();
        out.extend_from_slice(&[RECORD_END, 0]);
        out.extend_from_slice(numstat);
        out
    }

    /// A numstat entry. `lines` is `None` for a binary file.
    fn file(path: &str, previous: Option<&str>, lines: Option<(u64, u64)>) -> CommitFile {
        CommitFile {
            path: path.to_owned(),
            previous: previous.map(str::to_owned),
            insertions: lines.map(|(added, _)| added),
            deletions: lines.map(|(_, removed)| removed),
        }
    }

    #[test]
    fn parses_the_hover_record_and_its_numstat() {
        let message = "Seal the vault\n\nBody with \x1f, \x1e and \x1d inside.\n\n\
                       Co-authored-by: Cursor Agent <cursoragent@cursor.com>";
        let stdout = hover_record(
            format!("{message}\n").as_bytes(),
            b"\n10\t2\ta.rs\x0032\t5\tb.rs\x000\t0\tc\x1d1\t1\tz\x1d\x00",
        );
        let stats = CommitStats {
            files: 3,
            insertions: 42,
            deletions: 7,
        };
        assert_eq!(
            parse_commit_hover(&stdout),
            Some(CommitHover {
                oid: OID_A.to_owned(),
                author: Person::new("Ada Voss", "ada@miskatonic.test"),
                co_authors: vec![Person::new("Cursor Agent", "cursoragent@cursor.com")],
                authored_unix: 1_792_598_400,
                authored_at: "2026-10-21 11:10".to_owned(),
                message: message.to_owned(),
                files: vec![
                    file("a.rs", None, Some((10, 2))),
                    file("b.rs", None, Some((32, 5))),
                    // A path that holds the group separator, also at its
                    // end, stays one path.
                    file("c\u{1d}1\t1\tz\u{1d}", None, Some((0, 0))),
                ],
                stats: Some(stats),
                tags: Vec::new(),
            })
        );

        // A message past the limit is cut on a character, in the hover and
        // the detail alike; one at the limit stays whole.
        let whole = "a".repeat(MAX_MESSAGE_BYTES);
        let split = format!("{}é", &whole[1..]);
        for (message, shown) in [
            (whole.clone(), whole.clone()),
            (split, format!("{}…", &whole[1..])),
        ] {
            let hover = parse_commit_hover(&hover_record(message.as_bytes(), b"\n"));
            let record = detail_record(OID_A, "2026-10-21 11:10", message.as_bytes());
            let detail = parse_commit_detail(&record);
            let got = (
                hover.map(|hover| hover.message),
                detail.map(|detail| detail.message),
            );
            assert_eq!(got, (Some(shown.clone()), Some(shown)), "{}", message.len());
        }
    }

    #[test]
    fn numstat_keeps_a_rename_a_binary_and_a_newline_in_the_path() {
        let files =
            parse_numstat(b"\n1\t0\t\x00old name\x00new name\x00-\t-\tbin.dat\x001\t0\ta\nb\x00")
                .expect("parsable");
        let expected = [
            file("new name", Some("old name"), Some((1, 0))),
            file("bin.dat", None, None),
            file("a\nb", None, Some((1, 0))),
        ];
        assert_eq!(files, expected);
        assert!(files[1].is_binary());
    }

    #[test]
    fn tag_names_keep_a_comma_and_skip_empty_records() {
        assert_eq!(
            parse_tag_names(b"v1,0\nv0.0.1\r\n"),
            ["v1,0".to_owned(), "v0.0.1".to_owned()]
        );
        assert_eq!(parse_tag_names(b""), [] as [String; 0]);
        assert_eq!(parse_tag_names(b"\n"), [] as [String; 0]);
    }

    #[test]
    fn unified_diff_numbers_lines_and_keeps_the_no_newline_marker() {
        let diff = parse_file_diff(
            // The empty line is a blank context line under `diff.suppressBlankEmpty`.
            "diff --git a/noeol.txt b/noeol.txt\n--- a/noeol.txt\n+++ b/noeol.txt\n@@ -1,3 +1,3 @@\n kept\n\n-old line\n+new line\n\\ No newline at end of file\n",
        );
        assert_eq!(diff.notice, None);
        let lines: Vec<_> = diff
            .lines
            .iter()
            .map(|line| (line.kind, line.old, line.new, line.text.as_str()))
            .collect();
        assert_eq!(
            lines,
            [
                (DiffKind::Hunk, None, None, "@@ -1,3 +1,3 @@"),
                (DiffKind::Context, Some(1), Some(1), "kept"),
                (DiffKind::Context, Some(2), Some(2), ""),
                (DiffKind::Removed, Some(3), None, "old line"),
                (DiffKind::Added, None, Some(3), "new line"),
                (DiffKind::Meta, None, None, "No newline at end of file"),
            ]
        );
        // A side that starts at 0 is empty, so a stray line there has no number.
        let stray = parse_file_diff("@@ -0,0 +0,0 @@\n x\n");
        assert_eq!((stray.lines[1].old, stray.lines[1].new), (None, None));
        // Past the limit the lines stop, and the notice says so.
        for (added, notice) in [
            (MAX_DIFF_LINES - 1, None),
            (MAX_DIFF_LINES, Some(NOTICE_CUT)),
        ] {
            let long = parse_file_diff(&format!("@@ -0,0 +1 @@\n{}", "+x\n".repeat(added)));
            let got = (long.lines.len(), long.notice.as_deref());
            assert_eq!(got, (MAX_DIFF_LINES, notice), "{added} added lines");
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
                    "Binary files a/x and /dev/null differ\n",
                    "diff --git a/x b/x\nnew file mode 160000\nindex 0000000..abc\n",
                    "--- /dev/null\n+++ b/x\n@@ -0,0 +1 @@\n+Subproject commit abc\n",
                ),
                "Binary file.",
            ),
        ] {
            assert_eq!(
                parse_file_diff(diff).notice.as_deref(),
                Some(notice),
                "{diff:?}"
            );
        }
        // The markers inside a text file's hunks are content, not a header.
        let text = parse_file_diff(
            "diff --git a/price.txt b/price.txt\nindex abc..def 100644\n@@ -1,2 +1,2 @@\n-price 150000\n+price 160000\n Subproject commit is just text here\n",
        );
        assert_eq!(text.notice, None);
        assert_eq!(text.lines.len(), 4, "hunk header and three lines: {text:?}");
        // A notice stands only for a diff where no section has lines: the
        // removed lines of a file that became a binary or a submodule show,
        // and the second section's `---`/`+++` header is not a hunk line.
        for (diff, texts) in [
            (
                concat!(
                    "diff --git a/x b/x\ndeleted file mode 120000\n--- a/x\n+++ /dev/null\n",
                    "@@ -1 +0,0 @@\n-target\n",
                    "diff --git a/x b/x\nnew file mode 100644\n--- /dev/null\n+++ b/x\n",
                    "@@ -0,0 +1 @@\n+hello\n",
                ),
                &["@@ -1 +0,0 @@", "target", "@@ -0,0 +1 @@", "hello"][..],
            ),
            (
                concat!(
                    "diff --git a/x b/x\ndeleted file mode 120000\nindex 1de5659..0000000\n",
                    "--- a/x\n+++ /dev/null\n@@ -1 +0,0 @@\n-target\n\\ No newline at end of file\n",
                    "diff --git a/x b/x\nnew file mode 100644\nindex 0000000..8352675\n",
                    "Binary files /dev/null and b/x differ\n",
                ),
                &["@@ -1 +0,0 @@", "target", "No newline at end of file"],
            ),
            (
                concat!(
                    "diff --git a/x b/x\ndeleted file mode 100644\nindex 1de5659..0000000\n",
                    "--- a/x\n+++ /dev/null\n@@ -1 +0,0 @@\n-text\n",
                    "diff --git a/x b/x\nnew file mode 160000\nindex 0000000..abc\n",
                    "--- /dev/null\n+++ b/x\n@@ -0,0 +1 @@\n+Subproject commit abc\n",
                ),
                &["@@ -1 +0,0 @@", "text"],
            ),
            (
                concat!(
                    "diff --git a/x b/x\ndeleted file mode 160000\nindex abc..0000000\n",
                    "--- a/x\n+++ /dev/null\n@@ -1 +0,0 @@\n-Subproject commit abc\n",
                    "diff --git a/x b/x\nnew file mode 100644\n--- /dev/null\n+++ b/x\n",
                    "@@ -0,0 +1 @@\n+text\n",
                ),
                &["@@ -0,0 +1 @@", "text"],
            ),
        ] {
            let parsed = parse_file_diff(diff);
            let got: Vec<&str> = parsed.lines.iter().map(|line| line.text.as_str()).collect();
            assert_eq!(
                (parsed.notice.as_deref(), &got[..]),
                (None, texts),
                "{diff:?}"
            );
        }
    }

    #[test]
    fn empty_and_malformed_hover_records() {
        for (numstat, files) in [
            (&b""[..], Some(0)),
            (b"\n", Some(0)),
            (b"\nno tabs", None),
            (b"\n1\t0\t\0only-old\0", None),
            // Digits only: `u64::from_str` alone would take the sign.
            (b"\n+1\t0\ta\0", None),
        ] {
            let parsed = parse_numstat(numstat).map(|files| files.len());
            assert_eq!(parsed, files, "{numstat:?}");
        }
        let merge = parse_commit_hover(&hover_record(b"Merge branch 'topic'\n", b"\n"))
            .expect("a merge with no changes");
        assert_eq!(merge.files, []);
        assert_eq!(merge.stats, None);

        let bad_time = String::from_utf8(hover_record(b"m", b""))
            .expect("ASCII record")
            .replace("1792598400", "x792598400");
        for stdout in [
            &b""[..],
            b"no record end",
            &hover_record(b"m", b"\nnot-numstat"),
            bad_time.as_bytes(),
        ] {
            assert_eq!(parse_commit_hover(stdout), None, "{stdout:?}");
        }

        // The detail, which shares the record, also needs a hash and a date.
        for (oid, date) in [("not-hex", "2026-10-07 18:43"), (OID_A, "")] {
            let record = detail_record(oid, date, b"msg");
            assert_eq!(parse_commit_detail(&record), None, "{oid} {date:?}");
        }
    }
}
