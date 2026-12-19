//! Renders the SVGs under `assets/`.
//!
//! - Every target: `OUT_DIR/icon-256.png` from `assets/icon.svg`, the single
//!   source of the application icon, embedded by `main.rs` as the window icon.
//! - Every target: `OUT_DIR/icons/<name>.rgba` for each Lucide interface icon
//!   in `assets/icons/`, embedded by `src/ui/icons.rs`.
//! - Windows targets: a multi-size `.ico` plus `VERSIONINFO`, compiled into the
//!   executable so Explorer, the taskbar and Task Manager show the icon and name.

#![expect(
    clippy::expect_used,
    reason = "a missing tool or asset fails the build; there is no caller to return the error to"
)]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use resvg::{tiny_skia, usvg};

const ICON_SVG: &str = "assets/icon.svg";

/// Host program name. The build script runs on the host, even when the
/// target is Windows, so this is not `CARGO_CFG_TARGET_OS`.
#[cfg(windows)]
const GIT_PROGRAM: &str = "git.exe";
#[cfg(not(windows))]
const GIT_PROGRAM: &str = "git";

/// The sizes Windows asks for across Explorer views, the taskbar and
/// high-DPI scaling.
const WINDOWS_ICON_SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

const UI_ICONS_DIR: &str = "assets/icons";

/// Interface icons, by file name without `.svg`. Must match `src/ui/icons.rs`.
const UI_ICONS: [&str; 16] = [
    "panel-left",
    "panel-right",
    "house",
    "git-branch",
    "terminal",
    "type",
    "settings",
    "arrow-left",
    "cloud-download",
    "arrow-down-to-line",
    "circle-user-round",
    "key-round",
    "folder",
    "github",
    "info",
    "x",
];

/// Side of the rendered interface icons. Drawn at about 18 points, this stays
/// sharp up to 3x display scaling.
const UI_ICON_SIZE: u32 = 64;

fn main() {
    println!("cargo::rerun-if-changed={ICON_SVG}");
    println!("cargo::rerun-if-changed={UI_ICONS_DIR}");
    println!("cargo::rerun-if-changed=build.rs");

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let icon = fs::read(ICON_SVG).expect("read assets/icon.svg");
    let tree = load_svg(ICON_SVG, &icon);

    let png = render(&tree, 256)
        .encode_png()
        .expect("encode the window icon as PNG");
    fs::write(out_dir.join("icon-256.png"), png).expect("write icon-256.png");

    render_ui_icons(&out_dir);
    embed_source_revision();

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_resources(&tree, &out_dir);
    }
}

fn load_svg(path: &str, data: &[u8]) -> usvg::Tree {
    usvg::Tree::from_data(data, &usvg::Options::default())
        .unwrap_or_else(|error| panic!("parse {path}: {error}"))
}

/// Lucide strokes with `currentColor`, which resvg draws black. Rendered
/// white instead, the app tints each icon with a palette color.
fn render_ui_icons(out_dir: &Path) {
    let icons_dir = out_dir.join("icons");
    fs::create_dir_all(&icons_dir).expect("create OUT_DIR/icons");
    for name in UI_ICONS {
        let path = format!("{UI_ICONS_DIR}/{name}.svg");
        let svg = fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path}: {error}"));
        let svg = svg.replace("currentColor", "#ffffff");
        let tree = load_svg(&path, svg.as_bytes());
        let rgba = straight_rgba(&render(&tree, UI_ICON_SIZE));
        fs::write(icons_dir.join(format!("{name}.rgba")), rgba)
            .unwrap_or_else(|error| panic!("write the {name} icon: {error}"));
    }
}

/// tiny-skia keeps premultiplied alpha; ICO files and egui textures want
/// straight RGBA.
fn straight_rgba(pixmap: &tiny_skia::Pixmap) -> Vec<u8> {
    pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect()
}

fn render(tree: &usvg::Tree, size: u32) -> tiny_skia::Pixmap {
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("non-zero icon size");
    let scale = size as f32 / tree.size().width();
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap
}

fn embed_windows_resources(tree: &usvg::Tree, out_dir: &Path) {
    let mut icon_dir = ico::IconDir::new(ico::ResourceType::Icon);
    for size in WINDOWS_ICON_SIZES {
        let rgba = straight_rgba(&render(tree, size));
        let image = ico::IconImage::from_rgba_data(size, size, rgba);
        // 32-bit BMP for the small sizes (read by every Windows component),
        // PNG for 256 px as Microsoft recommends.
        let entry = if size >= 256 {
            ico::IconDirEntry::encode_as_png(&image)
        } else {
            ico::IconDirEntry::encode_as_bmp(&image)
        }
        .expect("encode icon image");
        icon_dir.add_entry(entry);
    }
    let ico_path = out_dir.join("cthulhu-git.ico");
    let file = fs::File::create(&ico_path).expect("create cthulhu-git.ico");
    icon_dir.write(file).expect("write cthulhu-git.ico");

    // The script is the icon and VERSIONINFO only. A longPathAware manifest
    // in the same windres invocation is not optional in practice: if the
    // resource compiler rejects the manifest, the icon and version info are
    // dropped with it. The Windows release job requires both, so the manifest
    // stays out.
    let rc_path = out_dir.join("cthulhu-git.rc");
    fs::write(&rc_path, resource_script(&ico_path)).expect("write cthulhu-git.rc");
    // A missing resource compiler only warns, so `cargo check --target
    // x86_64-pc-windows-gnu` keeps working on Linux without MinGW; the Windows
    // CI job verifies the icon is really in the release executable.
    match embed_resource::compile(&rc_path, embed_resource::NONE) {
        embed_resource::CompilationResult::NotAttempted(why) => {
            println!("cargo::warning=Windows icon and version info not embedded: {why}");
        }
        result => result
            .manifest_optional()
            .expect("compile Windows resources"),
    }
}

fn resource_script(ico_path: &Path) -> String {
    let version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let numeric = ["MAJOR", "MINOR", "PATCH"]
        .map(|part| env::var(format!("CARGO_PKG_VERSION_{part}")).expect("version part"))
        .join(",");
    let ico_path = windres_quoted(&ico_path.display().to_string());
    format!(
        r#"1 ICON "{ico_path}"

1 VERSIONINFO
FILEVERSION {numeric},0
PRODUCTVERSION {numeric},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "don-linux"
      VALUE "FileDescription", "Cthulhu Git"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "cthulhu-git"
      VALUE "LegalCopyright", "Copyright (C) 2026 Fernando Diaz / don-linux. MIT License."
      VALUE "OriginalFilename", "cthulhu-git.exe"
      VALUE "ProductName", "Cthulhu Git"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    )
}

/// Commit and commit date of the source tree, for the About page.
///
/// A build without a checkout (a packaged tarball) still compiles. Both values
/// are then `unknown`.
fn embed_source_revision() {
    let head = Path::new(".git/HEAD");
    let in_checkout = head.is_file();
    if in_checkout {
        println!("cargo:rerun-if-changed=.git/HEAD");
        if let Ok(contents) = fs::read_to_string(head)
            && let Some(reference) = contents.trim().strip_prefix("ref: ")
        {
            let ref_path = Path::new(".git").join(reference.trim());
            if ref_path.is_file() {
                println!("cargo:rerun-if-changed={}", ref_path.display());
            }
        }
    }
    let git = git_executable();
    let commit = git
        .as_deref()
        .and_then(|program| git_line(program, &["rev-parse", "HEAD"]));
    let date = git
        .as_deref()
        .and_then(|program| git_line(program, &["log", "-1", "--format=%cs"]));
    let found = commit.is_some() && date.is_some();
    println!(
        "cargo:rustc-env=CTHULHU_GIT_COMMIT={}",
        commit.map_or_else(|| "unknown".to_owned(), |value| sanitize_commit(&value))
    );
    println!(
        "cargo:rustc-env=CTHULHU_GIT_COMMIT_DATE={}",
        date.map_or_else(|| "unknown".to_owned(), |value| sanitize_date(&value))
    );
    // A release would otherwise say "unknown" in About with no signal during the build.
    if in_checkout && !found {
        println!("cargo::warning=git log failed in this checkout; About shows an unknown commit");
    }
}

/// windres strings are double-quoted. A quote or backslash in `OUT_DIR`
/// would end the string early or escape the closing quote.
fn windres_quoted(path: &str) -> String {
    let mut escaped = String::with_capacity(path.len());
    for character in path.chars() {
        if character == '\\' || character == '"' {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

/// Absolute `git` only. The build script's working directory is the crate
/// root, so `Command::new("git")` would run a `git` planted next to
/// `Cargo.toml`. Relative `PATH` entries are skipped for the same reason.
/// No match still compiles: the embedded revision stays `unknown`.
fn git_executable() -> Option<PathBuf> {
    if let Some(path_var) = env::var_os("PATH") {
        for entry in env::split_paths(&path_var) {
            if !entry.is_absolute() {
                continue;
            }
            let candidate = entry.join(GIT_PROGRAM);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    for fallback in [
        "/usr/bin/git",
        "/usr/local/bin/git",
        "/opt/homebrew/bin/git",
    ] {
        let path = PathBuf::from(fallback);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

fn git_line(program: &Path, args: &[&str]) -> Option<String> {
    // The host git reads one revision for the version resource. It is not a
    // repository command, so it does not go through `git::exec`.
    #[expect(
        clippy::disallowed_methods,
        reason = "reads the source revision for the version resource, not a repository git command"
    )]
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let line = text.trim();
    if line.is_empty() {
        None
    } else {
        Some(line.to_owned())
    }
}

fn sanitize_commit(raw: &str) -> String {
    if raw.len() >= 7 && raw.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        raw.to_owned()
    } else {
        "unknown".to_owned()
    }
}

/// `git log --format=%cs` prints `YYYY-MM-DD`.
fn sanitize_date(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let shaped = bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| matches!(index, 4 | 7) || byte.is_ascii_digit());
    if shaped {
        raw.to_owned()
    } else {
        "unknown".to_owned()
    }
}
