//! Changing the settings file while another window may be changing it too.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use super::{Settings, SettingsError};

/// How long a change waits for another window's. A save takes milliseconds,
/// and the window stands still meanwhile.
const PATIENCE: Duration = Duration::from_secs(2);

impl Settings {
    /// Applies `change` to the settings in `path` as they are now, saves the
    /// result and returns it.
    ///
    /// From the read to the save no other `update_at` runs, in this process
    /// or another, so two changes made at once are both kept.
    pub fn update_at(path: &Path, change: impl FnOnce(&mut Self)) -> Result<Self, SettingsError> {
        update_within(path, PATIENCE, change)
    }
}

fn update_within(
    path: &Path,
    patience: Duration,
    change: impl FnOnce(&mut Settings),
) -> Result<Settings, SettingsError> {
    // Beside a file that cannot be read nothing is created, not even the lock.
    Settings::load_from(path)?;
    let _turn = take_turn(path, patience)
        .map_err(|error| SettingsError::Write(path.to_path_buf(), error))?;
    let mut settings = Settings::load_from(path)?;
    change(&mut settings);
    settings.save_to(path)?;
    Ok(settings)
}

/// Holds the lock on `{path}.lock` until the file is dropped or the process
/// ends. The settings file itself cannot hold it: each save replaces it.
///
/// `None` when there is no lock to take. A folder that cannot be written
/// then fails in the save, with its own message, and a disk without locks
/// still saves.
fn take_turn(path: &Path, patience: Duration) -> io::Result<Option<File>> {
    let Some(file) = open_lock(path) else {
        return Ok(None);
    };
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::Error(_)) => return Ok(None),
            Err(TryLockError::WouldBlock) if start.elapsed() >= patience => {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "another window is saving them",
                ));
            }
            Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(5)),
        }
    }
}

/// The empty file that carries the lock. Nothing is written to it, and
/// anything but a plain file in its place, such as a symlink, is left alone.
fn open_lock(path: &Path) -> Option<File> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).ok()?;
    }
    let lock = path.with_added_extension("lock");
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    // `create_new` does not follow a symlink.
    match options.clone().create_new(true).open(&lock) {
        Ok(file) => Some(file),
        Err(error)
            if error.kind() == io::ErrorKind::AlreadyExists
                && fs::symlink_metadata(&lock).is_ok_and(|found| found.is_file()) =>
        {
            options.open(&lock).ok()
        }
        Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::mpsc;

    use tempfile::TempDir;

    use super::*;

    fn settings_path(dir: &TempDir) -> PathBuf {
        dir.path().join("nested").join("settings.json")
    }

    /// The second change starts while the first is between its read and its
    /// save. Without the lock it would finish there and be overwritten.
    #[test]
    fn two_changes_at_once_are_both_kept() {
        for (case, seeded) in [("no file yet", false), ("a file", true)] {
            let dir = TempDir::new().expect("temp dir");
            let path = settings_path(&dir);
            if seeded {
                Settings::default().save_to(&path).expect("seed");
            }
            let (done, second_done) = mpsc::channel();
            let first = Settings::update_at(&path, |first| {
                let path = path.clone();
                thread::spawn(move || {
                    let saved = Settings::update_at(&path, |second| {
                        second.detail_sidebar_hidden = true;
                    });
                    let _ = done.send(saved.map(drop));
                });
                assert!(
                    second_done
                        .recv_timeout(Duration::from_millis(200))
                        .is_err(),
                    "{case:?}: the second change did not wait"
                );
                first.history_sidebar_hidden = true;
            });
            assert!(first.expect(case).history_sidebar_hidden, "{case:?}");
            second_done
                .recv_timeout(Duration::from_secs(20))
                .expect("the second change ends")
                .expect(case);
            let saved = Settings::load_from(&path).expect("reload");
            assert!(saved.history_sidebar_hidden, "{case:?}: the first is lost");
            assert!(saved.detail_sidebar_hidden, "{case:?}: the second is lost");
        }
    }

    #[test]
    fn a_change_that_cannot_be_saved_leaves_the_folder_alone() {
        let dir = TempDir::new().expect("temp dir");
        let path = settings_path(&dir);
        let folder = path.parent().expect("folder");
        fs::create_dir_all(folder).expect("folder");
        let hide = |settings: &mut Settings| settings.history_sidebar_hidden = true;

        fs::write(&path, "{").expect("corrupt");
        let error = Settings::update_at(&path, hide).expect_err("corrupt");
        assert!(matches!(error, SettingsError::Parse(..)), "{error:?}");
        assert_eq!(fs::read_dir(folder).expect("list").count(), 1);

        fs::write(&path, "{}").expect("valid");
        let held = take_turn(&path, Duration::ZERO).expect("turn");
        assert!(held.is_some());
        let error = update_within(&path, Duration::ZERO, hide).expect_err("held");
        assert!(matches!(error, SettingsError::Write(..)), "{error:?}");
        assert_eq!(fs::read(&path).expect("read"), b"{}");
        drop(held);

        // A folder in the lock's place does not keep the settings from saving.
        let lock = path.with_added_extension("lock");
        fs::remove_file(&lock).expect("remove the lock");
        fs::create_dir(&lock).expect("folder in its place");
        assert!(
            Settings::update_at(&path, hide)
                .expect("saved")
                .history_sidebar_hidden
        );
    }
}
