//! User settings, stored as one JSON file in the per-user config folder of
//! each OS. The map for changing this module is `docs/SETTINGS.md`.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize};

pub const FILE_NAME: &str = "settings.json";
pub const MAX_RECENT_REPOSITORIES: usize = 10;
/// Saved font ids are cut here, on a char boundary. A longer name is not stored raw.
const MAX_FONT_NAME_BYTES: usize = 128;

/// Every field has a default, so files written by older or newer versions
/// still load: missing fields take the default and unknown ones are ignored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Id of the active theme. `None` or an unknown id means the default theme.
    pub theme: Option<String>,
    /// Root of the repository reopened on launch.
    pub last_repository: Option<PathBuf>,
    /// Repository roots, newest first, without duplicates.
    /// JSON `null` is the empty list, so one null field does not reject the file.
    #[serde(deserialize_with = "null_as_default")]
    pub recent_repositories: Vec<PathBuf>,
    /// Whether the branches sidebar of the repository view is hidden.
    /// The JSON name is historical: this flag used to hide the commit list,
    /// which is now the center of the window. Stored negated so the sidebar
    /// shows when the field is missing.
    pub history_sidebar_hidden: bool,
    /// Whether the latest-commit sidebar on the right is hidden.
    /// Stored negated so the sidebar shows when the field is missing.
    pub detail_sidebar_hidden: bool,
    /// Whether the terminal strip in the right sidebar is hidden.
    /// A missing field keeps it hidden, unlike the sidebars.
    pub terminal_hidden: bool,
    /// Interface typeface. `None`, blank, or an unknown id keeps
    /// `ubuntu-sans`. An id from the bundled catalog, not a file path or a
    /// system family.
    /// A value that is not a string is ignored, so the rest of the file loads.
    #[serde(deserialize_with = "lenient_font")]
    pub ui_font: Option<String>,
    /// Font drawn in the terminal. `None`, blank, or an unknown id keeps
    /// `openmono-nerd`. `builtin` keeps the monospace shipped with the app.
    /// Any other value is an id from the bundled catalog, not a file path.
    /// A value that is not a string is ignored, so the rest of the file loads.
    #[serde(deserialize_with = "lenient_font")]
    pub terminal_font: Option<String>,
    /// Width of each commit history column. A value that is not an object
    /// keeps every default; a bad field keeps only its own default.
    #[serde(deserialize_with = "lenient_columns")]
    pub history_columns: HistoryColumns,
    /// The keyboard shortcuts the user changed: the keys as text, such as
    /// `Ctrl+Shift+E`, by the id of what they do. One that is missing, or whose
    /// keys mean nothing to the window, keeps its default. A value that is not
    /// an object keeps every default; keys that are not text are dropped.
    #[serde(deserialize_with = "lenient_shortcuts")]
    pub shortcuts: BTreeMap<String, String>,
    /// Author avatars are downloaded from GitHub and Gravatar. Off draws
    /// initials only and sends nothing.
    pub author_avatars: bool,
    /// The logo draws itself when the app opens. Off goes straight to the
    /// first screen.
    pub startup_animation: bool,
    /// A GitHub token was saved in the system keychain. The token itself is
    /// never written here; this flag only says whether to look for it, so a
    /// user without a token never triggers a keychain prompt.
    pub github_token_in_keyring: bool,
}

/// Width of each commit history column, in thousandths of the history panel.
///
/// The columns are independent: no width is derived from another, and the
/// sum does not have to be 1000. The defaults add up to 1000, so they fill
/// the panel exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryColumns {
    #[serde(deserialize_with = "lenient_per_mille")]
    pub branch: u16,
    #[serde(deserialize_with = "lenient_per_mille")]
    pub graph: u16,
    #[serde(deserialize_with = "lenient_per_mille")]
    pub hash: u16,
    #[serde(deserialize_with = "lenient_per_mille")]
    pub message: u16,
    #[serde(deserialize_with = "lenient_per_mille")]
    pub author: u16,
}

impl HistoryColumns {
    /// Smallest and largest stored width. A full panel is 1000.
    pub const RANGE: std::ops::RangeInclusive<u16> = 20..=1000;

    /// Puts each field outside [`Self::RANGE`] back to its own default.
    #[must_use]
    pub fn normalized(self) -> Self {
        let defaults = Self::default();
        let keep = |value: u16, default: u16| {
            if Self::RANGE.contains(&value) {
                value
            } else {
                default
            }
        };
        Self {
            branch: keep(self.branch, defaults.branch),
            graph: keep(self.graph, defaults.graph),
            hash: keep(self.hash, defaults.hash),
            message: keep(self.message, defaults.message),
            author: keep(self.author, defaults.author),
        }
    }
}

impl Default for HistoryColumns {
    fn default() -> Self {
        Self {
            branch: 180,
            graph: 140,
            hash: 110,
            message: 370,
            author: 200,
        }
    }
}

/// Anything that is not a whole number in `u16` becomes 0, which
/// [`HistoryColumns::normalized`] replaces with that field's default.
fn lenient_per_mille<'de, D>(deserializer: D) -> Result<u16, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    // A hand-edited `180.0` is still 180.
    let number = value.as_u64().or_else(|| {
        let float = value.as_f64()?;
        (float.is_finite() && float >= 0.0 && float.fract() == 0.0).then_some(float as u64)
    });
    Ok(number
        .and_then(|number| u16::try_from(number).ok())
        .unwrap_or(0))
}

/// A non-string is not a font id. `null` and any other JSON type become
/// `None`, which is the same as a missing field.
fn lenient_font<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::String(text) => Some(text),
        _ => None,
    })
}

fn lenient_columns<'de, D>(deserializer: D) -> Result<HistoryColumns, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    // serde would also read an array, field by field in order, so
    // `[300, 300]` became branch 300 and graph 300. The field doc says a
    // value that is not an object keeps every default.
    let columns = if value.is_object() {
        serde_json::from_value(value).unwrap_or_default()
    } else {
        HistoryColumns::default()
    };
    Ok(columns.normalized())
}

fn lenient_shortcuts<'de, D>(deserializer: D) -> Result<BTreeMap<String, String>, D::Error>
where
    D: Deserializer<'de>,
{
    let serde_json::Value::Object(saved) = serde_json::Value::deserialize(deserializer)? else {
        return Ok(BTreeMap::new());
    };
    let text = |(id, keys)| match keys {
        serde_json::Value::String(keys) => Some((id, keys)),
        _ => None,
    };
    Ok(saved.into_iter().filter_map(text).collect())
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: None,
            last_repository: None,
            recent_repositories: Vec::new(),
            history_sidebar_hidden: false,
            detail_sidebar_hidden: false,
            terminal_hidden: true,
            ui_font: None,
            terminal_font: None,
            history_columns: HistoryColumns::default(),
            shortcuts: BTreeMap::new(),
            author_avatars: true,
            startup_animation: true,
            github_token_in_keyring: false,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("Could not read settings from {}: {}. Changes are not saved.", .0.display(), .1)]
    Read(PathBuf, #[source] io::Error),
    #[error(
        "Settings file {} is invalid ({}). It is left as it is, and changes are not saved.",
        .0.display(),
        .1
    )]
    Parse(PathBuf, #[source] serde_json::Error),
    #[error("Could not save settings to {}: {}", .0.display(), .1)]
    Write(PathBuf, #[source] io::Error),
}

impl Settings {
    /// `settings.json` in the config folder the OS assigns to the app:
    /// - Linux: `$XDG_CONFIG_HOME/cthulhu-git/` (default `~/.config/cthulhu-git/`)
    /// - macOS: `~/Library/Application Support/io.github.don-linux.cthulhu-git/`
    /// - Windows: `%APPDATA%\don-linux\cthulhu-git\config\`
    ///
    /// `None` when the OS reports no home folder.
    pub fn default_path() -> Option<PathBuf> {
        directories::ProjectDirs::from("io.github", "don-linux", "cthulhu-git")
            .map(|dirs| dirs.config_dir().join(FILE_NAME))
    }

    /// A missing file gives the defaults; an unreadable or invalid one is an error.
    pub fn load_from(path: &Path) -> Result<Self, SettingsError> {
        Self::load_with(path, cfg!(windows), || fs::read(path), thread::sleep)
    }

    fn load_with(
        path: &Path,
        windows: bool,
        mut read: impl FnMut() -> io::Result<Vec<u8>>,
        mut pause: impl FnMut(Duration),
    ) -> Result<Self, SettingsError> {
        let mut loaded = read();
        for wait in BUSY_PAUSES {
            match &loaded {
                Err(error) if is_busy(error, windows) => {
                    pause(wait);
                    loaded = read();
                }
                _ => break,
            }
        }
        let bytes = match loaded {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(SettingsError::Read(path.to_path_buf(), error)),
        };
        // Notepad on Windows writes a UTF-8 BOM in front of otherwise valid JSON.
        let json = bytes.trim_prefix(b"\xEF\xBB\xBF");
        let mut settings: Self = serde_json::from_slice(json)
            .map_err(|error| SettingsError::Parse(path.to_path_buf(), error))?;
        settings.normalize_recent();
        settings.normalize_fonts();
        Ok(settings)
    }

    /// Writes a temporary file next to `path` and renames it over `path`, so
    /// a crash never leaves a half-written file.
    pub fn save_to(&self, path: &Path) -> Result<(), SettingsError> {
        // One temp name per process. Serializing saves keeps two threads from
        // truncating that same file and publishing a mix of both documents.
        static SAVES: Mutex<()> = Mutex::new(());
        let _guard = SAVES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let fail = |error: io::Error| SettingsError::Write(path.to_path_buf(), error);

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(fail)?;
        }
        // A blank id is not a font. Writing the normalized copy keeps a
        // direct field assignment consistent with `load_from`.
        let mut stored = self.clone();
        stored.normalize_fonts();
        stored.history_columns = stored.history_columns.normalized();
        let mut json = serde_json::to_vec_pretty(&stored).map_err(|error| fail(error.into()))?;
        json.push(b'\n');
        write_atomically(path, &json).map_err(fail)
    }

    /// Makes `root` the repository reopened on launch and the first recent one.
    ///
    /// JSON strings must be UTF-8, so a root that is not valid Unicode is not
    /// remembered.
    pub fn remember_repository(&mut self, root: &Path) {
        if root.to_str().is_none() {
            return;
        }
        self.last_repository = Some(root.to_path_buf());
        self.recent_repositories.retain(|recent| recent != root);
        self.recent_repositories.insert(0, root.to_path_buf());
        self.recent_repositories.truncate(MAX_RECENT_REPOSITORIES);
    }

    /// Stops reopening the last repository on launch; it stays in the recents.
    pub fn forget_last_repository(&mut self) {
        self.last_repository = None;
    }

    /// Takes `root` off the recents, and stops reopening it on launch, which
    /// would put it back.
    pub fn forget_recent(&mut self, root: &Path) {
        self.recent_repositories.retain(|recent| recent != root);
        if self.last_repository.as_deref() == Some(root) {
            self.last_repository = None;
        }
    }

    /// Stores the interface typeface. Blank names, interior newlines, and a
    /// name that is empty after sanitizing clear it.
    pub fn set_ui_font(&mut self, name: Option<String>) {
        self.ui_font = name;
        normalize_font_name(&mut self.ui_font);
    }

    /// Stores the terminal typeface. Blank names, interior newlines, and a
    /// name that is empty after sanitizing clear it.
    pub fn set_terminal_font(&mut self, name: Option<String>) {
        self.terminal_font = name;
        normalize_font_name(&mut self.terminal_font);
    }

    /// A hand-edited file may repeat or pile up entries.
    fn normalize_recent(&mut self) {
        let mut seen = HashSet::new();
        self.recent_repositories
            .retain(|path| seen.insert(path.clone()));
        self.recent_repositories.truncate(MAX_RECENT_REPOSITORIES);
    }

    fn normalize_fonts(&mut self) {
        normalize_font_name(&mut self.ui_font);
        normalize_font_name(&mut self.terminal_font);
    }
}

/// The waits before reading again a file that another program holds for a
/// moment, such as a virus scanner or a sync client. Short: a failed load
/// lasts the whole session, but the window waits for this.
const BUSY_PAUSES: [Duration; 4] = [
    Duration::from_millis(20),
    Duration::from_millis(40),
    Duration::from_millis(80),
    Duration::from_millis(160),
];

/// `ERROR_SHARING_VIOLATION` and `ERROR_LOCK_VIOLATION`, which std gives no
/// kind of their own. Elsewhere the same numbers mean something else.
const WINDOWS_BUSY: [i32; 2] = [32, 33];

/// Whether `error` may be gone in a moment. `windows` says whose error
/// numbers it carries.
fn is_busy(error: &io::Error, windows: bool) -> bool {
    use io::ErrorKind::{ExecutableFileBusy, Interrupted, ResourceBusy, WouldBlock};
    matches!(
        error.kind(),
        Interrupted | WouldBlock | ResourceBusy | ExecutableFileBusy
    ) || windows
        && error
            .raw_os_error()
            .is_some_and(|code| WINDOWS_BUSY.contains(&code))
}

/// Drops a blank id and stores [`sanitize_font_name`] for the rest.
fn normalize_font_name(slot: &mut Option<String>) {
    let Some(name) = slot.as_deref() else {
        return;
    };
    match sanitize_font_name(name) {
        Some(clean) if clean == name => {}
        other => *slot = other,
    }
}

/// Font id safe to store and to show in a warning.
///
/// Trims, strips control characters, bidi marks and line separators, and keeps
/// at most 128 bytes. An interior newline is rejected, and so is a name that
/// is empty afterwards. The stored value is this sanitized token, or `None`.
pub fn sanitize_font_name(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || has_interior_newline(trimmed) {
        return None;
    }
    let stripped: String = trimmed.chars().filter(|ch| !is_hidden(*ch)).collect();
    let stripped = stripped.trim();
    let kept = &stripped[..stripped.floor_char_boundary(MAX_FONT_NAME_BYTES)];
    (!kept.is_empty()).then(|| kept.to_owned())
}

fn has_interior_newline(name: &str) -> bool {
    name.contains(['\n', '\r'])
}

fn is_hidden(ch: char) -> bool {
    ch.is_control()
        || matches!(
            ch,
            '\u{061C}'
                | '\u{200E}'
                | '\u{200F}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
        )
}

/// Writes `bytes` to `{path}.{pid}.tmp`, then renames it over `path`, so a
/// crash never leaves a half-written file. The process id keeps two running
/// instances from sharing a temp file. `std::fs::rename` replaces the
/// destination on Linux, macOS and Windows alike.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = &path.with_added_extension(format!("{}.tmp", std::process::id()));
    // `create_new` fails on a symlink instead of following it. Unlink first
    // so a planted temp symlink cannot truncate a file outside this directory.
    if fs::symlink_metadata(tmp).is_ok() {
        fs::remove_file(tmp)?;
    }
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(tmp)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        });
    if let Err(error) = written.and_then(|()| fs::rename(tmp, path)) {
        let _ = fs::remove_file(tmp);
        return Err(error);
    }
    Ok(())
}

fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn settings_path(dir: &TempDir) -> PathBuf {
        dir.path().join("nested").join(FILE_NAME)
    }

    /// A settings file holding `json`, in a folder that lives as long as the
    /// returned `TempDir`.
    fn settings_file(json: &str) -> (TempDir, PathBuf) {
        let dir = TempDir::new().expect("temp dir");
        let path = settings_path(&dir);
        fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        fs::write(&path, json).expect("write");
        (dir, path)
    }

    fn reload(settings: &Settings, path: &Path) -> Settings {
        settings.save_to(path).expect("save");
        Settings::load_from(path).expect("load")
    }

    /// The JSON that saving `settings` writes.
    fn saved_json(settings: &Settings, path: &Path) -> serde_json::Value {
        settings.save_to(path).expect("save");
        serde_json::from_slice(&fs::read(path).expect("read")).expect("json")
    }

    #[test]
    fn missing_and_unknown_fields_are_tolerated() {
        let dir = TempDir::new().expect("temp dir");
        let path = settings_path(&dir);
        // A first launch has neither the file nor its folder.
        assert_eq!(
            Settings::load_from(&path).expect("missing file"),
            Settings::default()
        );
        fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        fs::write(&path, r#"{ "theme": "abyss", "from_the_future": 1 }"#).expect("write");
        assert_eq!(
            Settings::load_from(&path).expect("load"),
            Settings {
                theme: Some("abyss".to_owned()),
                ..Settings::default()
            }
        );
    }

    /// A file that another program holds for a moment is read again; any
    /// other failure is final at once.
    #[test]
    fn a_busy_settings_file_is_read_again() {
        use io::ErrorKind;
        // (case, Windows numbers, error, failures before it reads, tries made)
        type Case<'a> = (&'a str, bool, &'a dyn Fn() -> io::Error, usize, usize);
        let tries = BUSY_PAUSES.len() + 1;
        let kind = |kind: ErrorKind| move || io::Error::from(kind);
        let cases: [Case<'_>; 11] = [
            ("free", true, &kind(ErrorKind::Other), 0, 1),
            (
                "shared on Windows",
                true,
                &|| io::Error::from_raw_os_error(32),
                1,
                2,
            ),
            (
                "locked on Windows",
                true,
                &|| io::Error::from_raw_os_error(33),
                3,
                4,
            ),
            (
                "shared for good",
                true,
                &|| io::Error::from_raw_os_error(32),
                usize::MAX,
                tries,
            ),
            (
                "32 elsewhere",
                false,
                &|| io::Error::from_raw_os_error(32),
                1,
                1,
            ),
            (
                "33 elsewhere",
                false,
                &|| io::Error::from_raw_os_error(33),
                1,
                1,
            ),
            ("interrupted", false, &kind(ErrorKind::Interrupted), 1, 2),
            ("would block", false, &kind(ErrorKind::WouldBlock), 1, 2),
            ("busy", false, &kind(ErrorKind::ResourceBusy), 2, 3),
            (
                "busy text",
                false,
                &kind(ErrorKind::ExecutableFileBusy),
                1,
                2,
            ),
            ("denied", true, &kind(ErrorKind::PermissionDenied), 1, 1),
        ];
        for (case, windows, error, failures, made) in cases {
            let (mut tried, mut paused) = (0, 0);
            let loaded = Settings::load_with(
                Path::new(FILE_NAME),
                windows,
                || {
                    tried += 1;
                    if tried > failures {
                        Ok(br#"{ "author_avatars": false }"#.to_vec())
                    } else {
                        Err(error())
                    }
                },
                |_| paused += 1,
            );
            assert_eq!((tried, paused), (made, made - 1), "{case:?}");
            match loaded {
                Ok(settings) => {
                    assert!(failures < made, "{case:?}: loaded");
                    assert!(!settings.author_avatars, "{case:?}");
                }
                Err(error) => {
                    assert!(failures >= made, "{case:?}: {error}");
                    assert!(matches!(error, SettingsError::Read(..)), "{case:?}");
                }
            }
        }
    }

    /// A file older than these flags shows both sidebars, hides the terminal,
    /// draws avatars and the startup animation, and does not look for a token.
    /// A saved value loads back.
    #[test]
    fn missing_flags_take_their_defaults_and_saved_ones_load_back() {
        /// The field a row reads and writes.
        type Flag = fn(&mut Settings) -> &mut bool;
        let flags: [(&str, bool, Flag); 6] = [
            ("history sidebar hidden", false, |settings| {
                &mut settings.history_sidebar_hidden
            }),
            ("detail sidebar hidden", false, |settings| {
                &mut settings.detail_sidebar_hidden
            }),
            ("terminal hidden", true, |settings| {
                &mut settings.terminal_hidden
            }),
            ("author avatars", true, |settings| {
                &mut settings.author_avatars
            }),
            ("startup animation", true, |settings| {
                &mut settings.startup_animation
            }),
            ("token in the keyring", false, |settings| {
                &mut settings.github_token_in_keyring
            }),
        ];
        let (_dir, path) = settings_file(r#"{ "recent_repositories": [] }"#);
        let mut older = Settings::load_from(&path).expect("load");
        assert_eq!(older.history_columns, HistoryColumns::default());
        for (case, default, flag) in flags {
            assert_eq!(*flag(&mut older), default, "{case:?} in an older file");
            for saved in [false, true, false] {
                let mut settings = Settings::default();
                *flag(&mut settings) = saved;
                assert_eq!(*flag(&mut reload(&settings, &path)), saved, "{case:?}");
            }
        }
    }

    #[test]
    fn terminal_font_trims_and_old_files_keep_the_default() {
        let (_dir, path) = settings_file(r#"{ "theme": "abyss" }"#);
        assert_eq!(
            Settings::load_from(&path).expect("old file").terminal_font,
            None
        );

        let settings = Settings {
            terminal_font: Some("JetBrains Mono".to_owned()),
            ..Settings::default()
        };
        assert_eq!(reload(&settings, &path), settings);

        for (json, expected) in [
            (r#"{ "terminal_font": "  Fira Code  " }"#, Some("Fira Code")),
            // The newline ends the name, so it does not reject it.
            (
                r#"{ "terminal_font": "  Fira Code \n" }"#,
                Some("Fira Code"),
            ),
            (r#"{ "terminal_font": "   " }"#, None),
            (r#"{ "terminal_font": "" }"#, None),
            (r#"{ "terminal_font": null }"#, None),
        ] {
            fs::write(&path, json).expect("write");
            assert_eq!(
                Settings::load_from(&path)
                    .expect("load")
                    .terminal_font
                    .as_deref(),
                expected,
                "{json}"
            );
        }

        let padded = Settings {
            terminal_font: Some("  Fira Code  ".to_owned()),
            ..Settings::default()
        };
        assert_eq!(saved_json(&padded, &path)["terminal_font"], "Fira Code");

        let blank = Settings {
            terminal_font: Some("   ".to_owned()),
            ..Settings::default()
        };
        assert!(saved_json(&blank, &path)["terminal_font"].is_null());
        assert_eq!(
            Settings::load_from(&path).expect("load").terminal_font,
            None
        );

        let mut settings = Settings::default();
        settings.set_terminal_font(Some("  ".to_owned()));
        assert_eq!(settings.terminal_font, None);
        settings.set_terminal_font(Some("  IBM Plex Mono  ".to_owned()));
        assert_eq!(settings.terminal_font.as_deref(), Some("IBM Plex Mono"));
    }

    /// A font field of the wrong type or with a hostile name costs only itself.
    #[test]
    fn bad_font_field_keeps_the_theme() {
        /// A file, then its fonts and recent repositories once loaded.
        type Row<'a> = (&'a str, Option<&'a str>, Option<&'a str>, &'a [&'a str]);
        let rows: [Row<'_>; 4] = [
            (r#"{"ui_font": 1, "theme": "abyss"}"#, None, None, &[]),
            (
                r#"{"terminal_font": [], "theme": "abyss", "recent_repositories": ["/src/rlyeh"]}"#,
                None,
                None,
                &["/src/rlyeh"],
            ),
            (
                r#"{"ui_font": "Comic Sans", "theme": "abyss"}"#,
                Some("Comic Sans"),
                None,
                &[],
            ),
            (
                "{\"ui_font\":\"obel\\nmono\",\"terminal_font\":\"\\u202EFira\",\"theme\":\"abyss\"}\n",
                None,
                Some("Fira"),
                &[],
            ),
        ];
        for (json, ui_font, terminal_font, recent) in rows {
            let (_dir, path) = settings_file(json);
            let loaded = Settings::load_from(&path).expect(json);
            assert_eq!(loaded.theme.as_deref(), Some("abyss"), "{json}");
            assert_eq!(loaded.ui_font.as_deref(), ui_font, "{json}");
            assert_eq!(loaded.terminal_font.as_deref(), terminal_font, "{json}");
            let recent: Vec<PathBuf> = recent.iter().map(PathBuf::from).collect();
            assert_eq!(loaded.recent_repositories, recent, "{json}");
        }
    }

    #[test]
    fn hostile_font_names_are_stored_sanitized() {
        let dir = TempDir::new().expect("temp dir");
        let path = settings_path(&dir);
        let huge = "a".repeat(100_000);
        let mut settings = Settings::default();
        settings.set_ui_font(Some(huge.clone()));
        assert_eq!(settings.ui_font.as_deref(), Some("a".repeat(128).as_str()));
        assert_ne!(settings.ui_font.as_deref(), Some(huge.as_str()));

        settings.set_terminal_font(Some("\u{202E}obel-mono".to_owned()));
        let stored = settings.terminal_font.clone().expect("sanitized");
        assert_eq!(stored, "obel-mono");
        settings.set_ui_font(Some("ob\0el\u{1b}-\u{200F}mo\u{85}no".to_owned()));
        assert_eq!(settings.ui_font.as_deref(), Some("obel-mono"));
        assert!(!stored.contains('\u{202E}'));

        settings.set_ui_font(Some("obel\nmono".to_owned()));
        assert_eq!(settings.ui_font, None);
        settings.set_terminal_font(Some("fira\rmono".to_owned()));
        assert_eq!(settings.terminal_font, None);
        settings.set_terminal_font(Some("\u{202E}".to_owned()));
        assert_eq!(settings.terminal_font, None);

        // (case, typed, kept): a cut inside a character leaves the character out.
        let cuts = [
            ("on a character boundary", "é".repeat(100), "é".repeat(64)),
            (
                "inside a character",
                format!("a{}", "é".repeat(100)),
                format!("a{}", "é".repeat(63)),
            ),
        ];
        for case @ (_, typed, kept) in &cuts {
            settings.set_ui_font(Some(typed.clone()));
            assert_eq!(settings.ui_font.as_ref(), Some(kept), "{case:?}");
        }

        // Assigned without the setter, so only `save_to` can cut it.
        settings.ui_font = Some(huge);
        settings.set_terminal_font(Some("meslo\u{202E}".to_owned()));
        let loaded = reload(&settings, &path);
        let text = fs::read_to_string(&path).expect("read");
        assert!(!text.contains(&"a".repeat(200)));
        assert!(!text.contains('\u{202E}'));
        assert_eq!(loaded.ui_font.as_deref(), Some("a".repeat(128).as_str()));
        assert_eq!(loaded.terminal_font.as_deref(), Some("meslo"));
    }

    #[test]
    fn history_columns_round_trip_and_stay_independent() {
        let dir = TempDir::new().expect("temp dir");
        let path = settings_path(&dir);
        let settings = Settings {
            history_columns: HistoryColumns {
                branch: 300,
                graph: 20,
                hash: 1000,
                message: 999,
                author: 21,
            },
            author_avatars: false,
            github_token_in_keyring: true,
            ..Settings::default()
        };
        assert_eq!(reload(&settings, &path), settings);
        let text = fs::read_to_string(&path).expect("read");
        assert!(
            !text.contains("token\":"),
            "no field named for a token: {text}"
        );
    }

    #[test]
    fn a_bad_column_keeps_only_its_own_default() {
        let defaults = HistoryColumns::default();
        let (_dir, path) = settings_file(
            r#"{ "theme": "abyss", "author_avatars": false, "github_token_in_keyring": true,
                 "history_columns": { "branch": 0, "graph": 5000, "hash": "wide",
                 "message": -3, "author": 250, "future_column": 7 } }"#,
        );
        let loaded = Settings::load_from(&path).expect("load");
        assert_eq!(
            loaded.history_columns,
            HistoryColumns {
                author: 250,
                ..defaults
            }
        );
        // Bad columns cost only themselves: the rest of the file still loads.
        assert_eq!(
            (
                loaded.theme.as_deref(),
                loaded.author_avatars,
                loaded.github_token_in_keyring
            ),
            (Some("abyss"), false, true)
        );

        // A hand-edited whole number keeps its width, written either way.
        for json in [
            r#"{ "history_columns": { "graph": 333 } }"#,
            r#"{ "history_columns": { "graph": 333.0 } }"#,
        ] {
            fs::write(&path, json).expect("write");
            assert_eq!(
                Settings::load_from(&path).expect(json).history_columns,
                HistoryColumns {
                    graph: 333,
                    ..defaults
                },
                "{json}"
            );
        }

        for json in [
            r#"{ "history_columns": null }"#,
            r#"{ "history_columns": 12 }"#,
            // Widths in range, but not under their names. serde would read them in order.
            r#"{ "history_columns": [300, 300, 300] }"#,
            // Truncated, 300.5 would fall in range.
            r#"{ "history_columns": { "hash": 300.5 } }"#,
        ] {
            fs::write(&path, json).expect("write");
            assert_eq!(
                Settings::load_from(&path).expect(json).history_columns,
                defaults,
                "{json}"
            );
        }

        let out_of_range = Settings {
            history_columns: HistoryColumns {
                message: 0,
                ..defaults
            },
            ..Settings::default()
        };
        assert_eq!(
            saved_json(&out_of_range, &path)["history_columns"]["message"],
            defaults.message
        );
    }

    /// A shortcut this version does not know is kept: a newer one wrote it.
    #[test]
    fn bad_shortcuts_cost_only_themselves() {
        // (the field in the file, what is left of it)
        let cases: [(&str, &[(&str, &str)]); 4] = [
            (
                r#"{ "open_settings": "Ctrl+E", "go_home": 7, "of_the_future": "Ctrl+9" }"#,
                &[("of_the_future", "Ctrl+9"), ("open_settings", "Ctrl+E")],
            ),
            ("null", &[]),
            ("12", &[]),
            (r#"["Ctrl+E"]"#, &[]),
        ];
        for case @ (field, left) in cases {
            let (_dir, path) =
                settings_file(&format!(r#"{{ "theme": "abyss", "shortcuts": {field} }}"#));
            let loaded = Settings::load_from(&path).expect(field);
            assert_eq!(loaded.theme.as_deref(), Some("abyss"), "{case:?}");
            let left = left.iter().map(|(id, keys)| ((*id).into(), (*keys).into()));
            assert_eq!(loaded.shortcuts, left.collect(), "{case:?}");
            assert_eq!(reload(&loaded, &path), loaded, "{case:?}: saved again");
        }
    }

    #[test]
    fn remember_moves_to_front_without_duplicates() {
        let mut settings = Settings::default();
        settings.remember_repository(Path::new("/a"));
        settings.remember_repository(Path::new("/b"));
        settings.remember_repository(Path::new("/a"));
        assert_eq!(settings.last_repository.as_deref(), Some(Path::new("/a")));
        assert_eq!(
            settings.recent_repositories,
            [PathBuf::from("/a"), PathBuf::from("/b")]
        );
    }

    #[test]
    fn recents_are_capped() {
        let mut settings = Settings::default();
        for index in 0..MAX_RECENT_REPOSITORIES + 5 {
            settings.remember_repository(&PathBuf::from(format!("/repo-{index}")));
        }
        assert_eq!(settings.recent_repositories.len(), MAX_RECENT_REPOSITORIES);
        assert_eq!(
            settings.recent_repositories[0],
            PathBuf::from(format!("/repo-{}", MAX_RECENT_REPOSITORIES + 4))
        );
    }

    #[test]
    fn loading_dedupes_and_caps_hand_edited_recents() {
        let mut recents: Vec<String> = (0..20).map(|index| format!("/repo-{index}")).collect();
        recents.insert(1, "/repo-0".to_owned());
        // A trailing slash names the same folder.
        recents.insert(3, "/repo-1/".to_owned());
        let (_dir, path) =
            settings_file(&serde_json::json!({ "recent_repositories": recents }).to_string());

        let loaded = Settings::load_from(&path).expect("load");
        assert_eq!(loaded.recent_repositories.len(), MAX_RECENT_REPOSITORIES);
        assert_eq!(loaded.recent_repositories[1], PathBuf::from("/repo-1"));
        assert_eq!(loaded.recent_repositories[2], PathBuf::from("/repo-2"));
    }

    /// Forgetting the last repository keeps it in the recents. Taking a
    /// recent off also stops reopening it, which would put it back.
    #[test]
    fn forgetting_the_last_repository_or_a_recent() {
        let mut settings = Settings::default();
        // Each step remembers a root, then forgets the last repository (`None`)
        // or a recent one. Then: the root reopened on launch, and the recents.
        for (remember, forget, last, recent) in [
            ("/a", None, None, "/a"),
            ("/b", Some("/b"), None, "/a"),
            ("/b", Some("/a"), Some("/b"), "/b"),
        ] {
            settings.remember_repository(Path::new(remember));
            match forget {
                Some(root) => settings.forget_recent(Path::new(root)),
                None => settings.forget_last_repository(),
            }
            let step = (remember, forget);
            assert_eq!(
                settings.last_repository.as_deref(),
                last.map(Path::new),
                "{step:?}"
            );
            assert_eq!(
                settings.recent_repositories,
                [PathBuf::from(recent)],
                "{step:?}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn non_unicode_roots_are_not_remembered() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let mut settings = Settings::default();
        settings.remember_repository(Path::new(OsStr::from_bytes(b"/caf\xe9")));
        assert_eq!(settings, Settings::default());
    }

    /// Only the path is built, never read: moving it would lose everyone's settings.
    #[test]
    fn default_path_is_the_settings_file_the_docs_name() {
        let path = Settings::default_path().expect("a home folder");
        let tail: &[&str] = if cfg!(target_os = "macos") {
            &[
                "Library",
                "Application Support",
                "io.github.don-linux.cthulhu-git",
            ]
        } else if cfg!(windows) {
            &["don-linux", "cthulhu-git", "config"]
        } else {
            &["cthulhu-git"]
        };
        let tail: PathBuf = tail.iter().chain([&FILE_NAME]).collect();
        assert!(
            path.is_absolute() && path.ends_with(&tail),
            "{}",
            path.display()
        );
    }
}
