//! Windows fake git: a native executable, because `cmd.exe` can miss the
//! client's 1s `--version` probe when the suite is loaded.

#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use super::write_executable;

/// Copies the launcher to `dir/file_name` and records the version it answers.
pub fn plant_version(dir: &Path, file_name: &str, version: &str) -> PathBuf {
    fs::create_dir_all(dir).expect("fake git dir");
    let exe = dir.join(file_name);
    install_launcher(&exe);
    fs::write(sidecar(&exe, ".version"), version).expect("version file");
    exe
}

/// Copies the launcher and plants `script_file` for every call but `--version`.
pub fn plant_script(dir: &Path, file_name: &str, script_file: &str, body: &str) -> PathBuf {
    fs::create_dir_all(dir).expect("fake git dir");
    let exe = dir.join(file_name);
    install_launcher(&exe);
    write_executable(&dir.join(script_file), body);
    fs::write(sidecar(&exe, ".script"), script_file).expect("script sidecar");
    fs::write(sidecar(&exe, ".sh"), windows_sh()).expect("sh sidecar");
    exe
}

fn install_launcher(exe: &Path) {
    let _ = fs::remove_file(exe);
    fs::copy(compiled_launcher(), exe).unwrap_or_else(|error| {
        panic!("copy fake git to {}: {error}", exe.display());
    });
}

fn sidecar(exe: &Path, suffix: &str) -> PathBuf {
    let mut name = exe.file_name().expect("fake git name").to_os_string();
    name.push(suffix);
    exe.with_file_name(name)
}

fn compiled_launcher() -> &'static Path {
    static LAUNCHER: OnceLock<PathBuf> = OnceLock::new();
    LAUNCHER.get_or_init(|| {
        let dir = tempfile::Builder::new()
            .prefix("cthulhu-fake-git-")
            .tempdir()
            .expect("fake git build dir");
        let source = dir.path().join("fake_git_launcher.rs");
        let exe = dir.path().join("git.exe");
        fs::write(&source, include_str!("fake_git_launcher.rs")).expect("launcher source");
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        #[expect(
            clippy::disallowed_methods,
            reason = "this program is not git; it builds the test launcher"
        )]
        let output = Command::new(rustc)
            .args(["--edition", "2024", "-C", "opt-level=1"])
            .arg(&source)
            .arg("-o")
            .arg(&exe)
            .output()
            .expect("start rustc for the fake git");
        assert!(
            output.status.success(),
            "rustc fake git: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        // The directory has to outlive every test that copies the executable.
        std::mem::forget(dir);
        exe
    })
}

fn windows_sh() -> &'static str {
    static SH: OnceLock<String> = OnceLock::new();
    SH.get_or_init(|| {
        #[expect(
            clippy::disallowed_methods,
            reason = "this program is not git; repository commands are built in git::exec"
        )]
        let output = Command::new("git")
            .arg("--exec-path")
            .output()
            .expect("git --exec-path");
        assert!(output.status.success(), "git --exec-path failed");
        let exec = String::from_utf8_lossy(&output.stdout);
        let mut root = PathBuf::from(exec.trim());
        for _ in 0..3 {
            root = root
                .parent()
                .unwrap_or_else(|| panic!("git --exec-path has no Git root: {exec}"))
                .to_path_buf();
        }
        root.join("bin")
            .join("sh.exe")
            .to_string_lossy()
            .into_owned()
    })
}
