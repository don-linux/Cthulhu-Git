use std::collections::HashSet;
use std::path::Path;

use super::diff::{FileView, read_view};
use super::exec::{Git, GitError};
use super::repo::Head;

/// Hash prefix length shown everywhere in the UI. Twelve hex digits is the
/// Linux kernel convention: unique in practice even in very large histories.
pub const SHORT_OID_LEN: usize = 12;

/// Separates fields inside one `git log -z` record. Shared by the graph,
/// detail, and hover parsers. Each parser still cuts the trailer byte its
/// own way: the graph subject is before the trailers, the message is after.
pub(crate) const FIELD_SEPARATOR: u8 = 0x1f;

/// The first `count` fields of `record`, split on [`FIELD_SEPARATOR`].
/// The last field keeps any further separators, which is where a subject or
/// a message is allowed to contain `0x1f`.
pub(crate) fn split_fields(record: &[u8], count: usize) -> Option<Vec<&[u8]>> {
    let mut parts = record.splitn(count, |byte| *byte == FIELD_SEPARATOR);
    let mut fields = Vec::with_capacity(count);
    for _ in 0..count {
        fields.push(parts.next()?);
    }
    Some(fields)
}

/// `stdout` without the newline git ends a record with, and the CR before
/// that newline. A CR or LF anywhere else stays in the record.
pub(crate) fn trim_record_end(stdout: &[u8]) -> &[u8] {
    match stdout.strip_suffix(b"\n") {
        Some(record) => record.trim_suffix(b"\r"),
        None => stdout,
    }
}

/// The one value a plumbing command prints, without a trailing LF and then
/// without a trailing CR. `None` when the value is not UTF-8.
pub(crate) fn single_value(stdout: &[u8]) -> Option<&str> {
    std::str::from_utf8(stdout.trim_suffix(b"\n").trim_suffix(b"\r")).ok()
}

/// Digits only. `str::parse` accepts `+5`, which is not a count git prints.
pub(crate) fn count(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Hex digits only, so git cannot read it as an option or another revision.
pub(crate) fn is_oid(text: impl AsRef<[u8]>) -> bool {
    let text = text.as_ref();
    !text.is_empty() && text.iter().all(u8::is_ascii_hexdigit)
}

/// Unix seconds, or `None` inside for a date git cannot read, which it prints
/// empty, and for one past `i64`: git prints a committer date before 1970 as
/// a huge unsigned number. A commit with such a date is still shown. Anything
/// that is not an integer rejects the whole record.
#[expect(
    clippy::option_option,
    reason = "no usable time, a time, and a record that must be rejected are three answers"
)]
pub(crate) fn unix_time(bytes: &[u8]) -> Option<Option<i64>> {
    let digits = bytes.trim_prefix(b"-");
    if !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(std::str::from_utf8(bytes).ok()?.parse().ok())
}

/// The author after and before `.mailmap`, written `%aN<%aE>%an<%ae>` and
/// followed by a [`FIELD_SEPARATOR`], then the bytes after that separator.
/// git ends a name at its first `<` and an address at its first `>`, so
/// neither can hold the byte that ends it, while either may hold `0x1f`.
pub(crate) fn split_idents(record: &[u8]) -> Option<([&[u8]; 4], &[u8])> {
    let mut rest = record;
    let mut idents = [&rest[..0]; 4];
    for (ident, end) in idents.iter_mut().zip(*b"<><>") {
        let (before, after) = rest.split_once(|byte| *byte == end)?;
        *ident = before;
        rest = after;
    }
    Some((idents, rest.strip_prefix(&[FIELD_SEPARATOR])?))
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

    /// `email` first, then the aliases. `fold_with_recorded` adds an alias
    /// only when its key is new, so no key repeats.
    pub fn emails(&self) -> Vec<String> {
        std::iter::once(&self.email)
            .chain(&self.aliases)
            .map(|email| email_key(email))
            .filter(|key| !key.is_empty())
            .collect()
    }
}

/// The form two addresses are compared in: trimmed and lowercased.
pub fn email_key(email: &str) -> String {
    email.trim().to_lowercase()
}

/// `Co-authored-by: Name <email>` lines, in order, one per address.
///
/// Matches what VS Code's Git extension accepts: the key is case-insensitive,
/// the line may sit anywhere in `text`, and a line without a name or an
/// address is skipped.
pub fn parse_co_authors(text: &str) -> Vec<Person> {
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
/// `.mailmap` may have rewritten the author: `recorded` is the identity
/// written in the commit (`%an <%ae>`). Its address becomes an alias, and a
/// trailer naming it is the author too.
pub(crate) fn fold_with_recorded(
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

/// Ends `%(trailers:only,unfold)`, which comes before the free-form message.
const TRAILERS_END: u8 = 0x1e;

/// `trailers <0x1e> rest`, split at the first record separator.
fn split_trailers(bytes: &[u8], printed: Printed) -> Option<(String, &[u8])> {
    let (trailers, rest) = bytes.split_once(|byte| *byte == TRAILERS_END)?;
    Some((printed.trailers(trailers), rest))
}

/// The newest commit, with the fields the detail sidebar shows.
///
/// `message` is the raw commit message (`%B`): subject, a blank line, and the
/// body. Git's trailing record newline is not part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitDetail {
    pub oid: String,
    /// `%aN <%aE>`, so `.mailmap` applies.
    pub author: Person,
    /// From the `Co-authored-by` trailers, without the author: the same
    /// block the history reads, so both list the same people.
    pub co_authors: Vec<Person>,
    /// Author time in the local zone, `YYYY-MM-DD HH:MM`. Empty when git
    /// cannot read the date in the commit.
    pub authored_at: String,
    pub message: String,
}

const DETAIL_FORMAT: &str =
    "--format=%H%x1f%aN<%aE>%an<%ae>%x1f%ad%x1f%(trailers:only,unfold)%x1e%B";

/// [`DETAIL_FORMAT`] for a commit too long to print whole (see
/// [`read_within_cap`]).
const SMALLER_DETAIL_FORMATS: [(&str, Printed); 2] = [
    (
        "--format=%H%x1f%aN<%aE>%an<%ae>%x1f%ad%x1f%<(16384,trunc)%(trailers:only,unfold)%x1e%<(16384,trunc)%B",
        Printed::Cut(MAX_COLUMNS),
    ),
    ("--format=%H%x1f<><>%x1f%ad%x1f%x1e", Printed::Nothing),
];

/// Git's `i18n.logOutputEncoding` would otherwise recode names and messages.
pub(crate) const UTF8_OUTPUT: &str = "--encoding=UTF-8";

/// Reads `HEAD`'s newest commit. An unborn branch has none, so git is not asked.
///
/// The record is not NUL-terminated. A NUL inside the message stays in
/// `message` instead of cutting the record short. A commit too long for git
/// to print whole comes with the start of its message.
pub fn latest_commit(
    git: &Git,
    root: &Path,
    head: &Head,
) -> Result<Option<CommitDetail>, GitError> {
    head_commit(
        git,
        root,
        head,
        DETAIL_FORMAT,
        &SMALLER_DETAIL_FORMATS,
        parse_detail,
    )
}

/// `HEAD`'s newest commit printed with `format`, or one of `smaller` (see
/// [`read_within_cap`]), the dates as local `YYYY-MM-DD HH:MM`, and read by
/// `parse`. `None` on an unborn branch, which has no commit to ask git for.
///
/// No patch is printed, so git runs no diff driver here. `--no-textconv` and
/// `--no-ext-diff` keep a repository's driver from running if a patch is
/// ever added: displaying a commit never runs repository code.
pub(crate) fn head_commit<T>(
    git: &Git,
    root: &Path,
    head: &Head,
    format: &'static str,
    smaller: &[(&'static str, Printed)],
    parse: fn(&[u8], Printed) -> Option<T>,
) -> Result<Option<T>, GitError> {
    if matches!(head, Head::Unborn(_)) {
        return Ok(None);
    }

    let mut args = [
        "log",
        "-1",
        UTF8_OUTPUT,
        "--date=format-local:%Y-%m-%d %H:%M",
        format,
        "--no-textconv",
        "--no-ext-diff",
        "HEAD",
        "--",
    ];
    let (stdout, printed) = read_within_cap(git, root, &mut args, smaller)?;
    parse(&stdout, printed)
        .ok_or_else(|| {
            super::exec::rejected(
                &format!("git {}", args.join(" ")),
                "unrecognized log output",
            )
        })
        .map(Some)
}

/// Parses one [`DETAIL_FORMAT`] record: the oid, the author block
/// ([`split_idents`]) and the date, then the trailer block up to the first
/// record separator, then the message, so separators inside the message are
/// kept.
fn parse_detail(stdout: &[u8], printed: Printed) -> Option<CommitDetail> {
    let parts = split_fields(trim_record_end(stdout), 2)?;
    let oid = parts[0];
    let (identity, rest) = split_idents(parts[1])?;
    let parts = split_fields(rest, 2)?;
    let authored_at = parts[0];
    let (trailers, message) = split_trailers(parts[1], printed)?;
    if !is_oid(oid) {
        return None;
    }
    let message = printed.message(message);
    let (author, co_authors) = author_and_co_authors(identity, &trailers);
    Some(CommitDetail {
        oid: String::from_utf8_lossy(oid).into_owned(),
        author,
        co_authors,
        authored_at: String::from_utf8_lossy(authored_at).into_owned(),
        message,
    })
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
    pub path: String,
    pub previous: Option<String>,
    pub insertions: Option<u64>,
    pub deletions: Option<u64>,
}

impl CommitFile {
    pub fn is_binary(&self) -> bool {
        self.insertions.is_none() || self.deletions.is_none()
    }

    /// Path passed to `git show -- <path>`. For a deletion this is the path
    /// that was removed; for a rename it is the post-image path.
    pub fn diff_path(&self) -> &str {
        &self.path
    }
}

/// Everything the history hover shows that the graph log does not carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitHover {
    pub oid: String,
    pub author: Person,
    pub co_authors: Vec<Person>,
    /// Author time, Unix seconds. Zero when git cannot read it.
    pub authored_unix: i64,
    /// Author time in the local zone, as in [`CommitDetail`].
    pub authored_at: String,
    /// Full message, without git's trailing newline.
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

/// Ends the message; the short stat follows it.
const RECORD_END: u8 = 0x1d;

const HOVER_FORMAT: &str =
    "--format=%H%x1f%aN<%aE>%an<%ae>%x1f%at%x1f%ad%x1f%(trailers:only,unfold)%x1e%B%x1d";

/// [`HOVER_FORMAT`] for a commit too long to print whole (see
/// [`read_within_cap`]).
const SMALLER_HOVER_FORMATS: [(&str, Printed); 2] = [
    (
        "--format=%H%x1f%aN<%aE>%an<%ae>%x1f%at%x1f%ad%x1f%<(16384,trunc)%(trailers:only,unfold)%x1e%<(16384,trunc)%B%x1d",
        Printed::Cut(MAX_COLUMNS),
    ),
    (
        "--format=%H%x1f<><>%x1f%at%x1f%ad%x1f%x1e%x1d",
        Printed::Nothing,
    ),
];

/// Reads one commit for the hover: author, dates, full message, the files it
/// changes and the tags that point at it. Asked only when the hover opens,
/// because `--numstat` over the whole history would be slow.
///
/// `-m --first-parent` makes a merge list what landed on the first parent, as
/// a normal diff. A commit with one parent is unchanged. Tag lookup is a
/// second local command; if it fails the commit is still returned.
///
/// `--numstat` counts the stored contents and runs no diff driver.
/// `--no-textconv` and `--no-ext-diff` keep a repo-local `diff.<driver>` from
/// running if a patch is ever requested here. `-M` detects renames only: with
/// `diff.renames=copies` a copy would be listed as a rename of its source,
/// and its patch would show the source's changes. `--root` lists a root
/// commit's files even when the user set `log.showRoot=false`, and
/// `--ignore-submodules=none` a submodule that `.gitmodules` asks to ignore.
pub fn commit_hover(git: &Git, root: &Path, oid: &str) -> Result<CommitHover, GitError> {
    if !is_oid(oid) {
        return Err(super::exec::rejected(
            "git show",
            format!("{oid} is not a commit hash"),
        ));
    }
    let mut args = [
        "show",
        UTF8_OUTPUT,
        "--no-color",
        "--no-textconv",
        "--no-ext-diff",
        "--ignore-submodules=none",
        "-M",
        "-m",
        "--first-parent",
        "--root",
        "--numstat",
        "-z",
        "--date=format-local:%Y-%m-%d %H:%M",
        HOVER_FORMAT,
        oid,
        "--",
    ];
    let (stdout, printed) = read_within_cap(git, root, &mut args, &SMALLER_HOVER_FORMATS)?;
    let mut hover = parse_hover(&stdout, printed).ok_or_else(|| {
        super::exec::rejected(
            &format!("git {}", args.join(" ")),
            "unrecognized show output",
        )
    })?;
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

/// One tag name per line. A NUL is also a separator, so `%00` in the format
/// is accepted. A comma inside a name stays.
pub(crate) fn parse_tag_names(stdout: &[u8]) -> Vec<String> {
    stdout
        .split(|byte| matches!(byte, 0 | b'\n'))
        .map(|name| {
            String::from_utf8_lossy(name.trim_suffix(b"\r"))
                .trim()
                .to_owned()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

/// Parses one [`HOVER_FORMAT`] record: the oid, the author block
/// ([`split_idents`]) and the two dates, then the trailer block up to the
/// first record separator, the message up to the first group separator that
/// a NUL follows, and the numstat after it.
///
/// `-z` puts a NUL right after the format's group separator. A message
/// cannot hold a NUL, so the first `0x1d 0x00` ends the record even when a
/// numstat path holds `0x1d`.
fn parse_hover(stdout: &[u8], printed: Printed) -> Option<CommitHover> {
    let end = stdout.windows(2).position(|pair| pair == [RECORD_END, 0])?;
    let (record, stat) = (&stdout[..end], &stdout[end + 1..]);
    let parts = split_fields(record, 2)?;
    let oid = parts[0];
    let (identity, rest) = split_idents(parts[1])?;
    let parts = split_fields(rest, 3)?;
    let unix = parts[0];
    let authored_at = parts[1];
    let (trailers, message) = split_trailers(parts[2], printed)?;
    if !is_oid(oid) {
        return None;
    }
    let authored_unix = unix_time(unix)?.unwrap_or(0);
    let message = printed.message_without_end(message);
    let (author, co_authors) = author_and_co_authors(identity, &trailers);
    let files = parse_numstat(stat)?;
    let stats = stats_from_files(&files);
    Some(CommitHover {
        oid: String::from_utf8_lossy(oid).into_owned(),
        author,
        co_authors,
        authored_unix,
        authored_at: String::from_utf8_lossy(authored_at).into_owned(),
        message,
        files,
        stats,
        tags: Vec::new(),
    })
}

/// `added \t deleted \t path \0`, or for a rename `added \t deleted \t \0 old \0 new \0`.
///
/// `git show -z` puts a NUL, then a newline, between the format and this
/// list. Both are skipped. `-` is a binary file. An empty slice is an empty list.
pub(crate) fn parse_numstat(mut bytes: &[u8]) -> Option<Vec<CommitFile>> {
    while bytes
        .first()
        .is_some_and(|byte| matches!(byte, b'\n' | b'\r' | 0))
    {
        bytes = &bytes[1..];
    }
    let mut files = Vec::new();
    while !bytes.is_empty() {
        let (insertions, rest) = take_count(bytes)?;
        let rest = rest.strip_prefix(b"\t")?;
        let (deletions, rest) = take_count(rest)?;
        let rest = rest.strip_prefix(b"\t")?;
        let (path, rest) = split_nul(rest)?;
        let (path, previous, rest) = if path.is_empty() {
            let (old, rest) = split_nul(rest)?;
            let (new, rest) = split_nul(rest)?;
            if old.is_empty() || new.is_empty() {
                return None;
            }
            (new, Some(old), rest)
        } else {
            (path, None, rest)
        };
        files.push(CommitFile {
            path: String::from_utf8_lossy(path).into_owned(),
            previous: previous.map(|old| String::from_utf8_lossy(old).into_owned()),
            insertions,
            deletions,
        });
        bytes = rest;
    }
    Some(files)
}

/// A run of digits, or a single `-` for a binary file.
fn take_count(bytes: &[u8]) -> Option<(Option<u64>, &[u8])> {
    if bytes.first() == Some(&b'-') {
        return Some((None, &bytes[1..]));
    }
    let end = bytes.iter().position(|byte| !byte.is_ascii_digit())?;
    if end == 0 {
        return None;
    }
    let number = std::str::from_utf8(&bytes[..end]).ok()?.parse().ok()?;
    Some((Some(number), &bytes[end..]))
}

fn split_nul(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    bytes.split_once(|byte| *byte == 0)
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

/// The longest message, subject or diff line kept. A commit can carry
/// megabytes, and the window lays out a message or a line whole.
pub(crate) const MAX_MESSAGE_BYTES: usize = 16 * 1024;

/// `message` cut at [`MAX_MESSAGE_BYTES`] on a character boundary, with `…`
/// when something was dropped.
pub(crate) fn cut_message(message: String) -> String {
    cut_at(message, MAX_MESSAGE_BYTES)
}

fn cut_at(mut message: String, most: usize) -> String {
    if message.len() > most {
        message.truncate(message.floor_char_boundary(most));
        message.push('…');
    }
    message
}

/// The most columns `%<(N,trunc)` takes: newer git ignores a wider one.
pub(crate) const MAX_COLUMNS: usize = 16 * 1024;

/// How much of a commit's free text git was asked to print.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Printed {
    Whole,
    /// Each field after `%<(N,trunc)`, with this N: padded with spaces up to
    /// N columns, or cut there with `..`.
    Cut(usize),
    /// No free text at all.
    Nothing,
}

impl Printed {
    /// The message or subject in `field`, cut with `…` when it is too long.
    pub(crate) fn message(self, field: &[u8]) -> String {
        let (text, most) = self.text(field);
        cut_at(text, most)
    }

    /// [`Self::message`] without the line breaks that end it.
    fn message_without_end(self, field: &[u8]) -> String {
        let (mut text, most) = self.text(field);
        text.truncate(text.trim_end_matches(['\n', '\r']).len());
        cut_at(text, most)
    }

    /// The text in `field` and how many bytes of it to keep.
    fn text(self, field: &[u8]) -> (String, usize) {
        match self {
            Self::Whole => (
                String::from_utf8_lossy(field).into_owned(),
                MAX_MESSAGE_BYTES,
            ),
            Self::Cut(columns) => (unpadded(field), kept_of(columns)),
            Self::Nothing => ("…".to_owned(), MAX_MESSAGE_BYTES),
        }
    }

    /// The trailer lines in `field`. A line that git may have cut is left
    /// out: half an address would name someone else.
    pub(crate) fn trailers(self, field: &[u8]) -> String {
        let Self::Cut(columns) = self else {
            return String::from_utf8_lossy(field).into_owned();
        };
        let mut trailers = unpadded(field);
        let kept = kept_of(columns);
        if trailers.len() > kept {
            let whole = trailers.as_bytes()[..kept]
                .iter()
                .rposition(|byte| *byte == b'\n');
            trailers.truncate(whole.map_or(0, |end| end + 1));
        }
        trailers
    }
}

/// How many bytes of a field printed in `columns` are sure to be its own.
/// Git puts its `..` after `columns - 2` columns, and a column takes a byte
/// or more. What follows the `..` differs between versions of git.
const fn kept_of(columns: usize) -> usize {
    columns.saturating_sub(2)
}

/// `field` without the spaces git padded it with.
fn unpadded(field: &[u8]) -> String {
    let end = field
        .iter()
        .rposition(|byte| *byte != b' ')
        .map_or(0, |last| last + 1);
    String::from_utf8_lossy(&field[..end]).into_owned()
}

/// Runs `git args`. For as long as git prints more than the output cap, the
/// `--format=` in `args` gives way to the next of `smaller`. Returns what git
/// printed and how.
///
/// Anyone who can push can write a commit message past that cap. Git has no
/// sure way to print only its start: `%<(N,trunc)` leaves whole a text that
/// is not UTF-8, and keeps every character without a width. So the last
/// format asks for no free text.
pub(crate) fn read_within_cap(
    git: &Git,
    root: &Path,
    args: &mut [&str],
    smaller: &[(&'static str, Printed)],
) -> Result<(Vec<u8>, Printed), GitError> {
    let mut printed = Printed::Whole;
    let mut output = git.require_ok(root, args);
    for &(format, how) in smaller {
        if !matches!(output, Err(GitError::OutputLimit { .. })) {
            break;
        }
        let Some(at) = args.iter_mut().find(|arg| arg.starts_with("--format=")) else {
            break;
        };
        *at = format;
        printed = how;
        output = git.require_ok(root, args);
    }
    Ok((output?.stdout, printed))
}

/// The change of one path in a commit. `path` is the post-image path, or the
/// removed path for a deletion.
///
/// `--no-textconv` and `--no-ext-diff` are required here: `git show -p`
/// otherwise runs the repository's textconv and external diff commands.
/// `-M`, as in [`commit_hover`], pairs a rename the list shows into one
/// patch whatever `diff.renames` says. `--root` keeps a root commit's patch
/// under `log.showRoot=false`. `--submodule=short` prints the mode line that
/// names a submodule whatever `diff.submodule` says.
pub fn file_diff(
    git: &Git,
    root: &Path,
    oid: &str,
    path: &str,
    previous: Option<&str>,
) -> Result<FileView, GitError> {
    if !is_oid(oid) {
        return Err(super::exec::rejected(
            "git show",
            format!("{oid} is not a commit hash"),
        ));
    }
    if path.is_empty() || path.as_bytes().contains(&0) {
        return Err(super::exec::rejected("git show", "the path is empty"));
    }
    if previous.is_some_and(|old| old.is_empty() || old.as_bytes().contains(&0)) {
        return Err(super::exec::rejected(
            "git show",
            "the previous path is empty",
        ));
    }
    let sides: Vec<&str> = std::iter::once(path).chain(previous).collect();
    read_view(&sides, |context, specs| {
        let mut args = vec![
            "show",
            UTF8_OUTPUT,
            "--no-color",
            "--no-textconv",
            "--no-ext-diff",
            "--ignore-submodules=none",
            "--submodule=short",
            "--format=",
            "-M",
            "-m",
            "--first-parent",
            "--root",
            "-p",
            context,
            oid,
            "--",
        ];
        args.extend(specs.iter().map(String::as_str));
        git.require_ok(root, &args).map(|output| output.stdout)
    })
}

/// The first [`SHORT_OID_LEN`] characters of a hash, as the window shows it.
/// A shorter input comes back whole.
pub fn short_oid(oid: &str) -> &str {
    &oid[..oid.floor_char_boundary(SHORT_OID_LEN)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const OID_A: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

    fn parse_commit_detail(stdout: &[u8]) -> Option<CommitDetail> {
        parse_detail(stdout, Printed::Whole)
    }

    fn parse_commit_hover(stdout: &[u8]) -> Option<CommitHover> {
        parse_hover(stdout, Printed::Whole)
    }

    #[test]
    fn a_long_message_is_cut_on_a_character() {
        let kept = "b".repeat(MAX_MESSAGE_BYTES - 1);
        let full = "b".repeat(MAX_MESSAGE_BYTES);
        let cuts = [
            (
                "the two bytes of «á» straddle the limit, so the cut falls before it",
                format!("{kept}ábbb"),
                format!("{kept}…"),
            ),
            ("exactly at the limit", full.clone(), full),
            ("short", "short".to_owned(), "short".to_owned()),
        ];
        for (case, message, shown) in cuts {
            assert_eq!(cut_message(message), shown, "{case:?}");
        }
    }

    #[test]
    fn text_git_padded_or_cut_loses_the_padding_and_the_mark() {
        // (case, what `%<(10,trunc)` printed, the message shown)
        const CASES: [(&str, &str, &str); 8] = [
            ("padded", "short     ", "short"),
            ("padded after a line break", "short\n    ", "short\n"),
            ("empty", "          ", ""),
            ("as long as is kept", "12345678  ", "12345678"),
            ("cut", "12345678..", "12345678…"),
            (
                "cut, line breaks after the mark",
                "12\n345678..\n\n",
                "12\n34567…",
            ),
            ("cut by an older git", "12\n345678..z\n", "12\n34567…"),
            ("cut inside a character", "1234567日本..", "1234567…"),
        ];
        for case @ (_, field, shown) in CASES {
            assert_eq!(
                Printed::Cut(10).message(field.as_bytes()),
                shown,
                "{case:?}"
            );
        }
        assert_eq!(
            Printed::Cut(10).message_without_end(b"short\n    "),
            "short",
            "the hover's message"
        );
        assert_eq!(Printed::Nothing.message(b""), "…", "no text");
    }

    #[test]
    fn trailers_git_cut_keep_only_whole_lines() {
        // (case, what `%<(10,trunc)` printed, the lines kept)
        const CASES: [(&str, &str, &str); 4] = [
            ("none", "          ", ""),
            ("padded", "a: b\n     ", "a: b\n"),
            ("cut in the second", "a: b\nc: d..\n\n", "a: b\n"),
            ("cut in the first", "a: bcdef..\n", ""),
        ];
        for case @ (_, field, kept) in CASES {
            assert_eq!(
                Printed::Cut(10).trailers(field.as_bytes()),
                kept,
                "{case:?}"
            );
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

    fn detail_record(oid: &str, name: &str, email: &str, date: &str, message: &[u8]) -> Vec<u8> {
        let mut out = format!("{oid}\x1f{name}<{email}>{name}<{email}>\x1f{date}\x1f").into_bytes();
        out.extend_from_slice(&trailer_lines(message));
        out.push(TRAILERS_END);
        out.extend_from_slice(message);
        out.push(b'\n');
        out
    }

    #[test]
    fn a_unit_separator_inside_the_author_name_stays_in_the_name() {
        let name = "Ada\u{1f}Voss";
        let detail = parse_commit_detail(&detail_record(
            OID_A,
            name,
            "ada@miskatonic.test",
            "2026-10-21 11:10",
            b"kept\n",
        ))
        .expect("a 0x1f in the name must not split the record");
        assert_eq!(detail.author.name, name);
        assert_eq!(detail.message, "kept\n");
    }

    #[test]
    fn parses_commit_detail_and_keeps_a_separator_in_the_message() {
        let stdout = detail_record(
            OID_A,
            "cthulhu",
            "cthulhu@example.invalid",
            "2026-10-07 18:43",
            b"Second\n\nThe body\x1f stays.",
        );
        assert_eq!(
            parse_commit_detail(&stdout),
            Some(CommitDetail {
                oid: OID_A.to_owned(),
                author: Person::new("cthulhu", "cthulhu@example.invalid"),
                co_authors: Vec::new(),
                authored_at: "2026-10-07 18:43".to_owned(),
                message: "Second\n\nThe body\u{1f} stays.".to_owned(),
            })
        );
    }

    #[test]
    fn commit_detail_lists_co_authors_without_the_author() {
        let stdout = detail_record(
            OID_A,
            "Fernando Diaz",
            "fernando@example.invalid",
            "2026-10-07 18:43",
            b"Subject\n\nBody\n\nCo-authored-by: Cursor Agent <cursoragent@cursor.com>\n\
              Co-authored-by: Fernando Diaz <don-linux@users.noreply.github.com>\n\
              co-authored-by: Fernando Diaz <FERNANDO@example.invalid>",
        );
        let detail = parse_commit_detail(&stdout).expect("parsable");
        assert_eq!(
            detail.co_authors,
            [Person::new("Cursor Agent", "cursoragent@cursor.com")]
        );
        assert_eq!(
            detail.author.aliases,
            ["don-linux@users.noreply.github.com"]
        );
        assert_eq!(
            detail.author.emails(),
            [
                "fernando@example.invalid",
                "don-linux@users.noreply.github.com"
            ]
        );
    }

    #[test]
    fn commit_detail_keeps_a_nul_inside_the_message() {
        let stdout = detail_record(
            OID_A,
            "cthulhu",
            "cthulhu@example.invalid",
            "2026-10-07 18:43",
            b"subject with NUL\x00 and more",
        );
        let detail = parse_commit_detail(&stdout).expect("parsable");
        assert!(detail.message.contains('\u{0}'));
        assert!(detail.message.contains("and more"));
    }

    #[test]
    fn malformed_commit_detail_is_rejected() {
        assert_eq!(parse_commit_detail(b""), None);
        assert_eq!(parse_commit_detail(b"no separators\n"), None);
        assert_eq!(
            parse_commit_detail(&detail_record(
                "not-hex",
                "cthulhu",
                "cthulhu@example.invalid",
                "2026-10-07 18:43",
                b"msg"
            )),
            None
        );
    }

    #[test]
    fn folding_a_million_author_aliases_keeps_every_email() {
        // A fold that compared each alias with every earlier one would not
        // finish inside the CI job; this one is a single pass.
        const N: usize = 1_000_000;
        let mut author = Person::new("A", "a@x.test");
        let recorded = author.clone();
        let co_authors: Vec<_> = (0..N)
            .map(|n| Person::new("A", format!("a{n}@x.test")))
            .collect();
        let kept = fold_with_recorded(&mut author, &recorded, co_authors);
        assert_eq!(kept.len(), 0);
        assert_eq!(author.aliases.len(), N);
        assert_eq!(author.emails().len(), N + 1);
    }

    fn hover_record(message: &[u8], numstat: &[u8]) -> Vec<u8> {
        let mut out = format!(
            "{OID_A}\x1fAda Voss<ada@miskatonic.test>Ada Voss<ada@miskatonic.test>\x1f1792598400\x1f2026-10-21 11:10\x1f"
        )
        .into_bytes();
        out.extend_from_slice(&trailer_lines(message));
        out.push(TRAILERS_END);
        out.extend_from_slice(message);
        out.extend_from_slice(&[RECORD_END, 0]);
        out.extend_from_slice(numstat);
        out
    }

    #[test]
    fn parses_the_hover_record_and_its_numstat() {
        let stdout = hover_record(
            b"Seal the vault\n\nBody with \x1f, \x1e and \x1d inside.\n\nCo-authored-by: Cursor Agent <cursoragent@cursor.com>\n",
            b"\x00\n10\t2\ta.rs\x0032\t5\tb.rs\x000\t0\tc.rs\x00",
        );
        let hover = parse_commit_hover(&stdout).expect("parsable");
        assert_eq!(hover.oid, OID_A);
        assert_eq!(hover.author, Person::new("Ada Voss", "ada@miskatonic.test"));
        assert_eq!(
            hover.co_authors,
            [Person::new("Cursor Agent", "cursoragent@cursor.com")]
        );
        assert_eq!(hover.authored_unix, 1_792_598_400);
        assert_eq!(hover.authored_at, "2026-10-21 11:10");
        assert!(
            hover
                .message
                .starts_with("Seal the vault\n\nBody with \u{1f}")
        );
        assert!(hover.message.ends_with("<cursoragent@cursor.com>"));
        assert_eq!(
            hover.files,
            [
                CommitFile {
                    path: "a.rs".to_owned(),
                    previous: None,
                    insertions: Some(10),
                    deletions: Some(2),
                },
                CommitFile {
                    path: "b.rs".to_owned(),
                    previous: None,
                    insertions: Some(32),
                    deletions: Some(5),
                },
                CommitFile {
                    path: "c.rs".to_owned(),
                    previous: None,
                    insertions: Some(0),
                    deletions: Some(0),
                },
            ]
        );
        assert_eq!(
            hover.stats,
            Some(CommitStats {
                files: 3,
                insertions: 42,
                deletions: 7,
            })
        );
        assert_eq!(hover.tags, Vec::<String>::new());
    }

    #[test]
    fn numstat_keeps_a_rename_a_binary_and_a_newline_in_the_path() {
        let files =
            parse_numstat(b"\n1\t0\t\x00old name\x00new name\x00-\t-\tbin.dat\x001\t0\ta\nb\x00")
                .expect("parsable");
        assert_eq!(
            files,
            [
                CommitFile {
                    path: "new name".to_owned(),
                    previous: Some("old name".to_owned()),
                    insertions: Some(1),
                    deletions: Some(0),
                },
                CommitFile {
                    path: "bin.dat".to_owned(),
                    previous: None,
                    insertions: None,
                    deletions: None,
                },
                CommitFile {
                    path: "a\nb".to_owned(),
                    previous: None,
                    insertions: Some(1),
                    deletions: Some(0),
                },
            ]
        );
        assert!(files[1].is_binary());
        assert_eq!(files[0].diff_path(), "new name");
    }

    #[test]
    fn malformed_numstat_is_rejected() {
        let lists: [(&str, &[u8]); 4] = [
            ("no tabs", b"\nno tabs"),
            ("a rename without its new path", b"\n1\t0\t\0only-old\0"),
            ("a rename to an empty path", b"\n1\t0\t\0old\0\0"),
            ("a rename from an empty path", b"\n1\t0\t\0\0new\0"),
        ];
        for case @ (_, list) in lists {
            assert_eq!(parse_numstat(list), None, "{case:?}");
        }
        assert_eq!(
            parse_commit_hover(&hover_record(b"m", b"\nnot-numstat")),
            None
        );
    }

    #[test]
    fn tag_names_keep_a_comma_and_skip_empty_records() {
        assert_eq!(
            parse_tag_names(b"v1,0\nv0.0.1\n"),
            ["v1,0".to_owned(), "v0.0.1".to_owned()]
        );
        assert_eq!(
            parse_tag_names(b"v1,0\0\nv0.0.1\r\n"),
            ["v1,0".to_owned(), "v0.0.1".to_owned()]
        );
        assert_eq!(parse_tag_names(b""), Vec::<String>::new());
        assert_eq!(parse_tag_names(b"\n"), Vec::<String>::new());
    }

    #[test]
    fn malformed_hover_records_are_rejected() {
        let good = String::from_utf8(hover_record(b"m", b"")).expect("utf-8");
        let records = [
            ("empty", String::new()),
            ("no record end", "no record end".to_owned()),
            (
                "a letter in the time",
                good.replacen("1792598400", "x792598400", 1),
            ),
            ("an oid that is not hex", good.replacen(OID_A, "not-hex", 1)),
            ("no oid", good.replacen(OID_A, "", 1)),
        ];
        for (case, record) in records {
            assert_eq!(parse_commit_hover(record.as_bytes()), None, "{case:?}");
        }
    }

    #[test]
    fn short_oid_is_twelve_characters() {
        // A cut inside a character keeps the characters before it.
        for (text, short) in [
            (OID_A, "4b825dc642cb"),
            ("abc", "abc"),
            ("aaaaaaaaaaaé", "aaaaaaaaaaa"),
        ] {
            assert_eq!(short_oid(text), short, "{text:?}");
        }
    }
}
