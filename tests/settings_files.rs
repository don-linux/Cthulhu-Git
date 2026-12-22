//! Loading and saving the settings file: hostile contents, symlinks,
//! read-only folders and concurrent saves.
//!
//! Every path is under a `tempfile` directory. These tests never call
//! `Settings::default_path()` and never touch the real config folder.

#[path = "common/mod.rs"]
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Barrier, Mutex};
use std::thread;

use cthulhu_git::settings::{FILE_NAME, MAX_RECENT_REPOSITORIES, Settings, SettingsError};
use tempfile::TempDir;

#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};

fn temp_dir() -> TempDir {
    TempDir::with_prefix("cthulhu-settings-").expect("temp dir")
}

fn settings_path(dir: &TempDir) -> PathBuf {
    dir.path().join("nested").join(FILE_NAME)
}

fn write_bytes(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent");
    }
    fs::write(path, bytes).expect("write");
}

fn entry_names(dir: &Path) -> Vec<String> {
    let mut names = fs::read_dir(dir)
        .expect("read dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect::<Vec<_>>();
    names.sort();
    names
}

fn pid_temp_path(path: &Path) -> PathBuf {
    path.with_extension(format!("json.{}.tmp", std::process::id()))
}

#[cfg(unix)]
fn plant_symlink(target: &Path, link: &Path) {
    fs::create_dir_all(link.parent().expect("parent")).expect("parent");
    symlink(target, link).expect("symlink");
    assert_eq!(fs::read_link(link).expect("readlink"), target);
}

#[track_caller]
fn assert_parse(error: &SettingsError) {
    assert!(matches!(error, SettingsError::Parse(..)), "{error:?}");
    let message = error.to_string();
    assert!(
        message.ends_with("It is left as it is, and changes are not saved."),
        "{message}"
    );
}

#[track_caller]
fn assert_read_or_write(error: &SettingsError) {
    assert!(
        matches!(error, SettingsError::Read(..) | SettingsError::Write(..)),
        "{error:?}"
    );
}

fn flag_torn(torn: &Mutex<Option<String>>, detail: &str) {
    let mut slot = torn.lock().expect("torn lock");
    if slot.is_none() {
        let clipped: String = detail.chars().take(240).collect();
        *slot = Some(clipped);
    }
}

struct Finish<'a>(&'a AtomicUsize);

impl Drop for Finish<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Release);
    }
}

/// Every save in the race remembers a repository, and a missing file loads
/// as the defaults, so an empty list means the reader found no file.
fn note_if_torn(path: &Path, torn: &Mutex<Option<String>>) {
    match Settings::load_from(path) {
        Ok(settings) => {
            let recent = settings.recent_repositories.len();
            if recent > MAX_RECENT_REPOSITORIES {
                flag_torn(
                    torn,
                    &format!("recent list longer than {MAX_RECENT_REPOSITORIES}: {recent}"),
                );
            }
            // rename(2) replaces the file in one step, so a Unix reader
            // never finds it missing.
            if recent == 0 && cfg!(unix) {
                flag_torn(torn, "the settings file was missing during a save");
            }
        }
        Err(error @ SettingsError::Parse(_, _)) => {
            let bytes = fs::read(path).unwrap_or_default();
            let sample: String = String::from_utf8_lossy(&bytes).chars().take(120).collect();
            flag_torn(
                torn,
                &format!("{error}; len {} sample {sample:?}", bytes.len()),
            );
        }
        Err(error) => flag_torn(torn, &error.to_string()),
    }
}

#[cfg(unix)]
struct RestoreMode<'a> {
    path: &'a Path,
    mode: u32,
}

#[cfg(unix)]
impl Drop for RestoreMode<'_> {
    fn drop(&mut self) {
        let _ = fs::set_permissions(self.path, fs::Permissions::from_mode(self.mode));
    }
}

#[test]
fn a_utf8_bom_before_the_json_still_loads() {
    let dir = temp_dir();
    let path = settings_path(&dir);
    let mut bytes = b"\xEF\xBB\xBF".to_vec();
    bytes.extend_from_slice(
        br#"{
  "theme": "abyss",
  "last_repository": "/src/rlyeh",
  "recent_repositories": ["/src/rlyeh", "/src/innsmouth"],
  "history_sidebar_hidden": true
}"#,
    );
    write_bytes(&path, &bytes);

    // A failed parse must still leave the user-edited file alone.
    let loaded = Settings::load_from(&path);
    assert_eq!(fs::read(&path).expect("read back"), bytes);
    let loaded = loaded.expect("a UTF-8 BOM before a valid settings object must load");
    assert_eq!(loaded.theme.as_deref(), Some("abyss"));
    assert_eq!(
        loaded.last_repository.as_deref(),
        Some(Path::new("/src/rlyeh"))
    );
    assert_eq!(
        loaded.recent_repositories,
        [PathBuf::from("/src/rlyeh"), PathBuf::from("/src/innsmouth")]
    );
    assert!(loaded.history_sidebar_hidden);
}

#[test]
fn a_null_recent_list_loads_empty() {
    let dir = temp_dir();
    let path = settings_path(&dir);
    // `null` on an option is "no value". `null` on the recent list is the same
    // idea as omitting it: an empty list, not a corrupt file.
    let original = br#"{
  "theme": null,
  "last_repository": null,
  "recent_repositories": null
}"#;
    write_bytes(&path, original);

    let loaded = Settings::load_from(&path);
    assert_eq!(fs::read(&path).expect("read back"), original);
    let loaded = loaded.expect("null fields should load as defaults");
    assert_eq!(loaded, Settings::default());
    assert!(!loaded.history_sidebar_hidden);
}

#[test]
fn a_corrupt_or_mistyped_file_is_a_parse_error_left_as_is() {
    let samples: [&[u8]; 4] = [
        b"{ not json",
        br#"{ "theme": 1 }"#,
        br#"{ "recent_repositories": "/tmp/not-a-list" }"#,
        br#"{ "theme": 7, "recent_repositories": "nope" }"#,
    ];
    for original in samples {
        let dir = temp_dir();
        let path = settings_path(&dir);
        write_bytes(&path, original);

        let error = Settings::load_from(&path).expect_err("wrong types");
        assert_parse(&error);
        assert_eq!(fs::read(&path).expect("read back"), original);
        assert_eq!(
            entry_names(path.parent().expect("parent")),
            vec![FILE_NAME.to_owned()]
        );
    }
}

/// Whatever a save finds at the settings path or at its
/// `settings.json.<pid>.tmp`, it creates the folders, replaces that entry and
/// leaves only `settings.json`, which loads what was saved. A symlink is
/// replaced, never written through (rename does not follow links), so a
/// target outside the config directory keeps its bytes.
#[test]
fn a_save_replaces_what_it_finds_without_writing_through_it() {
    /// Plants something before the save, given the settings path and the target.
    type Plant = fn(&Path, &Path);
    let outside = temp_dir();
    let target = outside.path().join("precious.txt");
    let original = b"precious-outside-target\n";
    assert!(target.is_absolute());
    fs::write(&target, original).expect("target");
    assert_eq!(
        pid_temp_path(Path::new(FILE_NAME)),
        Path::new(&format!("settings.json.{}.tmp", std::process::id()))
    );
    let rows: &[(&str, Plant)] = &[
        ("nothing, not even the folder", |_, _| {}),
        ("an older settings file", |path, _| write_bytes(path, b"{}")),
        ("a stale temp file", |path, _| {
            write_bytes(&pid_temp_path(path), b"STALE-TEMP-NOT-JSON");
        }),
        #[cfg(unix)]
        ("a symlink at the settings path", |path, target| {
            plant_symlink(target, path);
        }),
        #[cfg(unix)]
        ("a symlink at the temp path", |path, target| {
            plant_symlink(target, &pid_temp_path(path));
        }),
    ];
    for (case, plant) in rows {
        let config = temp_dir();
        let path = settings_path(&config);
        assert!(!target.starts_with(config.path()));
        plant(&path, &target);
        let mut settings = Settings {
            theme: Some("abyss".to_owned()),
            ..Settings::default()
        };
        settings.remember_repository(Path::new("/src/rlyeh"));

        let result = settings.save_to(&path);
        assert_eq!(
            fs::read(&target).expect("target after save"),
            original,
            "{case:?}: save_to modified a symlink target outside the config directory"
        );
        result.unwrap_or_else(|error| panic!("{case:?}: {error}"));
        assert!(
            !pid_temp_path(&path).exists(),
            "{case:?}: temp path must not remain"
        );
        assert_eq!(
            entry_names(path.parent().expect("parent")),
            vec![FILE_NAME.to_owned()],
            "{case:?}"
        );
        assert_eq!(
            Settings::load_from(&path).expect("load"),
            settings,
            "{case:?}"
        );
    }
}

#[test]
fn a_directory_at_the_settings_path_is_an_error() {
    let dir = temp_dir();
    let path = settings_path(&dir);
    fs::create_dir_all(&path).expect("settings path is a directory");
    assert!(path.is_dir());

    let load_error = Settings::load_from(&path).expect_err("load directory");
    assert_read_or_write(&load_error);
    assert!(
        path.is_dir(),
        "failed load must leave the directory in place"
    );

    let save_error = Settings::default()
        .save_to(&path)
        .expect_err("save directory");
    assert_read_or_write(&save_error);
    assert!(
        path.is_dir(),
        "failed save must leave the directory in place"
    );
}

#[cfg(unix)]
#[test]
fn a_read_only_folder_is_a_write_error() {
    let dir = temp_dir();
    let parent = dir.path().join("locked");
    fs::create_dir(&parent).expect("parent");
    let path = parent.join(FILE_NAME);
    let mode = fs::metadata(&parent).expect("meta").permissions().mode();
    // Restored on drop, including assertion failures, so TempDir can remove it.
    let _restore = RestoreMode {
        path: &parent,
        mode,
    };
    common::strip_acls(&parent);
    fs::set_permissions(&parent, fs::Permissions::from_mode(0o555)).expect("chmod");
    assert_eq!(
        fs::metadata(&parent).expect("meta").permissions().mode() & 0o777,
        0o555
    );
    // Root, or an ACL the test cannot strip, gets in despite the mode. Nothing
    // can be checked then: the test passes without checking anything.
    let probe = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path);
    if probe.is_ok() {
        let _ = fs::remove_file(&path);
        return;
    }

    let error = Settings::default()
        .save_to(&path)
        .expect_err("save into a read-only parent");
    assert!(matches!(error, SettingsError::Write(..)), "{error:?}");
    // The window shows this message: it names the file. The reason after it
    // is the system's.
    let shown = error.to_string();
    assert!(
        shown.starts_with(&format!("Could not save settings to {}: ", path.display())),
        "{shown}"
    );
    assert!(!path.exists(), "failed save must not create settings.json");
    assert!(
        !pid_temp_path(&path).exists(),
        "failed save must not leave a temp file"
    );
}

#[test]
fn concurrent_saves_never_publish_torn_json() {
    const WRITERS: usize = 2;
    const SAVES: usize = 1000;
    let dir = temp_dir();
    let path = settings_path(&dir);
    let mut seed = Settings::default();
    seed.remember_repository(Path::new("/seed"));
    seed.save_to(&path).expect("seed");

    // Big documents and small ones in turn, one of each at a time, so a temp
    // file shared between the writers would publish a mix of both. A writer
    // of small ones only would end long before the other.
    let document = |turn: usize| {
        let mut settings = Settings::default();
        if turn.is_multiple_of(2) {
            for slot in 0..MAX_RECENT_REPOSITORIES {
                settings.remember_repository(&PathBuf::from(format!(
                    "/turn-{turn}/slot-{slot}-{}",
                    "n".repeat(256)
                )));
            }
        } else {
            settings.remember_repository(Path::new(&format!("/turn-{turn}")));
        }
        settings
    };
    let start = Barrier::new(WRITERS);
    let finished = AtomicUsize::new(0);
    let torn = Mutex::new(None);
    thread::scope(|scope| {
        scope.spawn(|| {
            while finished.load(Ordering::Acquire) < WRITERS {
                note_if_torn(&path, &torn);
            }
            note_if_torn(&path, &torn);
        });
        for writer in 0..WRITERS {
            let (path, document, start, finished, torn) =
                (&path, &document, &start, &finished, &torn);
            scope.spawn(move || {
                let _done = Finish(finished);
                start.wait();
                for save in 0..SAVES {
                    // Two saves on one temp file fail far more often than they
                    // tear. Windows can also refuse to replace a file the
                    // reader has open, so there an error says nothing.
                    if let Err(error) = document(writer + save).save_to(path)
                        && cfg!(unix)
                    {
                        flag_torn(torn, &error.to_string());
                    }
                }
            });
        }
    });

    let observed = torn.lock().expect("torn lock").clone();
    if let Some(detail) = observed {
        panic!("two saves met (lost updates are ok; torn JSON and errors are not): {detail}");
    }
    let loaded = Settings::load_from(&path).expect("final settings are valid json");
    assert!(loaded.recent_repositories.len() <= MAX_RECENT_REPOSITORIES);
}
