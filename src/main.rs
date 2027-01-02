// Release builds on Windows must not open a console window next to the GUI.
// `--version` then reaches only a pipe or a file (docs/LIMITS.md).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;
mod windows_start;

use std::env;
use std::path::PathBuf;
use std::sync::Arc;

use cthulhu_git::github::{Keychain, SystemKeychain, UreqTransport};
use cthulhu_git::settings::Settings;
use eframe::egui;

/// Drawing asks for memory thousands of times a frame: see Cargo.toml.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> eframe::Result {
    let first_argument = env::args_os().nth(1);
    // Finder passes `-psn_…`, and startup_folder treats every leading dash as
    // "not a folder". `--version` has to win over that and leave before
    // eframe, which would open a window.
    if version_flag(first_argument.as_deref()) {
        println!("{}", env!("CARGO_PKG_VERSION"));
        std::process::exit(0);
    }

    // A folder given on the command line (or by the Linux desktop entry's
    // `%f`) opens instead of the last repository. macOS Finder also passes
    // `-psn_…`, which is not a folder.
    let command_line = startup_folder(first_argument);

    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Cthulhu Git")
            .with_app_id("cthulhu-git")
            .with_icon(window_icon())
            .with_inner_size([860.0, 620.0])
            .with_min_inner_size([520.0, 400.0])
            .with_maximized(true),
        ..Default::default()
    };
    // After `startup_folder`, which reads the working directory.
    if cfg!(windows) {
        windows_start::harden(&mut options.wgpu_options);
    }

    let unfinished = ui::Unfinished::default();
    let left = unfinished.clone();
    let closed = eframe::run_native(
        "Cthulhu Git",
        options,
        Box::new(move |cc| {
            if let Some(state) = &cc.wgpu_render_state {
                ui::install_branch_glow(state);
            }
            let mut app = ui::CthulhuApp::new(
                &cc.egui_ctx,
                command_line,
                Settings::default_path(),
                ui::AvatarService::new(avatar_cache_dir()),
                ui::GitHubAuth::new(
                    Arc::new(UreqTransport::default()),
                    |name| env::var_os(name),
                    Keychain::new(SystemKeychain),
                ),
                Some(ui::Intro::new()),
            );
            app.leave_unfinished_in(left);
            Ok(Box::new(app))
        }),
    );
    unfinished.finish();
    closed
}

/// Downloaded avatars, in the per-user cache folder.
fn avatar_cache_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "don-linux", "cthulhu-git")
        .map(|dirs| dirs.cache_dir().join("avatars"))
}

fn version_flag(arg: Option<&std::ffi::OsStr>) -> bool {
    arg.is_some_and(|flag| flag == "--version" || flag == "-V")
}

fn startup_folder(arg: Option<std::ffi::OsString>) -> Option<PathBuf> {
    let arg = arg?;
    if arg.to_string_lossy().starts_with('-') {
        return None;
    }
    let path = PathBuf::from(arg);
    Some(std::path::absolute(&path).unwrap_or(path))
}

/// Without an explicit icon, eframe shows the egui logo in the title bar,
/// taskbar and Dock.
#[cfg(not(target_os = "macos"))]
fn window_icon() -> egui::IconData {
    match eframe::icon_data::from_png_bytes(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/icon-256.png"
    ))) {
        Ok(icon) => icon,
        Err(error) => panic!("icon-256.png rendered by build.rs: {error}"),
    }
}

/// On macOS an empty icon keeps eframe away from the Dock, so it shows
/// `AppIcon.icns` from the app bundle, drawn on Apple's icon grid.
#[cfg(target_os = "macos")]
fn window_icon() -> egui::IconData {
    egui::IconData::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_argument_becomes_absolute_and_a_flag_opens_nothing() {
        let here = env::current_dir().expect("the working directory");
        // (argument, folder it opens)
        let cases = [
            (None, None),
            (Some("repo"), Some(here.join("repo"))),
            // Finder's process serial number.
            (Some("-psn_0_12345"), None),
            (Some("--help"), None),
        ];
        for case @ (arg, folder) in &cases {
            assert_eq!(startup_folder(arg.map(Into::into)), *folder, "{case:?}");
        }
    }

    #[test]
    fn the_version_flag_is_exact() {
        use std::ffi::OsStr;

        assert!(version_flag(Some(OsStr::new("--version"))));
        assert!(version_flag(Some(OsStr::new("-V"))));
        assert!(!version_flag(Some(OsStr::new("--help"))));
        assert!(!version_flag(Some(OsStr::new("-v"))));
        assert!(!version_flag(Some(OsStr::new("-psn_0_12345"))));
        assert!(!version_flag(None));
    }
}
