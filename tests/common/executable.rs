//! A script a test plants and then runs. The library, the window and the
//! integration tests all include this file.

use std::fs;
use std::path::Path;

/// Installs `body` at `path` as an executable, mode `0755`.
///
/// A child `sh` writes the bytes, so this process never opens the file.
/// `cargo test` runs a suite's tests as threads of one process, and a child
/// that another thread is starting holds every file this process has open
/// for writing until that child runs its own program. Running the script in
/// that window fails with `ETXTBSY`, renamed or not. The copy is staged in a
/// folder of its own and renamed into place, so a process already running
/// `path` keeps the file it started.
#[cfg(unix)]
pub fn write_executable(path: &Path, body: &str) {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let parent = path.parent().expect("script directory");
    fs::create_dir_all(parent).expect("script directory");
    let stage = tempfile::Builder::new()
        .prefix(".stage-")
        .tempdir_in(parent)
        .expect("stage folder");
    let staged = stage.path().join("script");
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; it writes the script so that no file of this process is open on it"
    )]
    let mut writer = Command::new("/bin/sh");
    let mut writer = writer
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(&staged)
        .env_clear()
        .env("PATH", "/bin:/usr/bin")
        .stdin(Stdio::piped())
        .spawn()
        .expect("start sh");
    writer
        .stdin
        .take()
        .expect("sh stdin")
        .write_all(body.as_bytes())
        .expect("write script");
    let status = writer.wait().expect("wait for sh");
    assert!(
        status.success(),
        "sh could not write {}: {status}",
        staged.display()
    );
    fs::rename(&staged, path).unwrap_or_else(|error| panic!("install {}: {error}", path.display()));
}

/// Windows has no mode bit to set and no `ETXTBSY`.
#[cfg(not(unix))]
pub fn write_executable(path: &Path, body: &str) {
    let parent = path.parent().expect("script directory");
    fs::create_dir_all(parent).expect("script directory");
    fs::write(path, body).unwrap_or_else(|error| panic!("write {}: {error}", path.display()));
}
