//! Native stand-in for git. `--version` is answered here so the client's 1s
//! probe does not wait on `cmd.exe` or `sh.exe`. Every other call runs the
//! shell script named next to this executable.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, exit};

fn main() {
    let exe = env::current_exe().unwrap_or_else(|_| exit(1));
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--version" {
        answer_version(&exe);
    }
    let dir = exe.parent().unwrap_or_else(|| exit(1));
    let script_name = read_sidecar(&exe, ".script").unwrap_or_else(|| "fake-git.sh".to_owned());
    let script = dir.join(script_name);
    let sh = read_sidecar(&exe, ".sh").unwrap_or_else(|| exit(1));
    let status = Command::new(sh)
        .arg(&script)
        .args(&args)
        .env("CTHULHU_FAKE_SELF", &exe)
        .env("MSYS_NO_PATHCONV", "1")
        .env("MSYS2_ARG_CONV_EXCL", "*")
        .status();
    match status {
        Ok(status) => exit(status.code().unwrap_or(1)),
        Err(_) => exit(1),
    }
}

fn answer_version(exe: &Path) -> ! {
    match read_sidecar(exe, ".version") {
        Some(version) if version.eq_ignore_ascii_case("broken") => exit(1),
        Some(version) if version.eq_ignore_ascii_case("garbage") => {
            println!("this is not git version output");
            exit(0);
        }
        Some(version) => {
            println!("git version {version}");
            exit(0);
        }
        None => {
            println!("git version 2.43.0");
            exit(0);
        }
    }
}

fn read_sidecar(exe: &Path, suffix: &str) -> Option<String> {
    let text = fs::read_to_string(sidecar(exe, suffix)).ok()?;
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_owned())
    }
}

fn sidecar(exe: &Path, suffix: &str) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_else(|| exit(1)).to_os_string();
    name.push(suffix);
    exe.with_file_name(name)
}
