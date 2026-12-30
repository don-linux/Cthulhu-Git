//! Renders the SVGs under `assets/`.
//!
//! - Every target: `OUT_DIR/icon-256.png` from `assets/icon.svg`, the single
//!   source of the application icon, embedded by `main.rs` as the window icon.
//! - Every target: `OUT_DIR/icon-512.png` and `OUT_DIR/logo_shapes.rs`, the same
//!   drawing larger and the shapes it is made of, for the startup animation
//!   (`src/ui/intro.rs`).
//! - Every target: `OUT_DIR/icons/<name>.alpha` for each interface icon in
//!   `assets/icons/`, embedded by `src/ui/icons.rs`.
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

use resvg::tiny_skia::PathSegment;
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
const UI_ICONS: [&str; 21] = [
    "panel-left",
    "panel-right",
    "house",
    "git-branch",
    "git-commit-horizontal",
    "terminal",
    "sliders-horizontal",
    "settings",
    "arrow-left",
    "cloud-download",
    "arrow-down-to-line",
    "calendar",
    "circle-user",
    "file-text",
    "folder",
    "git",
    "github",
    "info",
    "tag",
    "x",
    "zap",
];

/// Side of the interface icons' masks. The app shrinks each one to the pixels it
/// is drawn on, about 18 points, so this is enough up to a scale of 7.
const UI_ICON_SIZE: u32 = 128;

/// Sides in pixels, on a screen at 100 %, of an icon and of the one in a
/// branch's tag. Each icon is also written at these, fitted to the pixels.
const FIT_SIZES: [u32; 2] = [18, 16];
/// Side of the grid Rune Icons draws on.
const RUNE_GRID: f32 = 24.0;
/// How many times larger a fitted icon is drawn before it is averaged down.
const FIT_SAMPLES: u32 = 8;

/// Straight segments for each curve of the icon's outlines. The curves are
/// short, so a few are enough.
const CURVE_STEPS: u8 = 4;

fn main() {
    println!("cargo::rerun-if-changed={ICON_SVG}");
    println!("cargo::rerun-if-changed={UI_ICONS_DIR}");
    println!("cargo::rerun-if-changed=build.rs");

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let icon = fs::read(ICON_SVG).expect("read assets/icon.svg");
    let tree = load_svg(ICON_SVG, &icon);

    for size in [256, 512] {
        let png = render(&tree, size)
            .encode_png()
            .expect("encode the icon as PNG");
        fs::write(out_dir.join(format!("icon-{size}.png")), png).expect("write the icon");
    }
    fs::write(out_dir.join("logo_shapes.rs"), logo_shapes(&tree)).expect("write logo_shapes.rs");

    render_ui_icons(&out_dir);
    embed_source_revision();

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_resources(&tree, &out_dir);
    }
}

fn load_svg(path: &str, data: &[u8]) -> usvg::Tree {
    usvg::Tree::from_data(data, &usvg::Options::default(), &usvg::Resolvers::default())
        .unwrap_or_else(|error| panic!("parse {path}: {error}"))
}

/// What the startup animation draws, as the Rust constants `src/ui/intro/creature.rs`
/// declares the types of, in the units of the icon's `viewBox`. The parts are
/// found by the ids and paints of the drawing, so an edit that drops one fails
/// the build instead of leaving a hole.
fn logo_shapes(tree: &usvg::Tree) -> String {
    let Some(usvg::Node::Group(mark)) = tree.node_by_id("cthulhu-git-mark") else {
        panic!("{ICON_SVG} has no group #cthulhu-git-mark");
    };
    // What is under the beard: the head, and the dark between the tentacles.
    let mut face = Vec::new();
    for node in mark.children() {
        match node {
            usvg::Node::Group(group) if group.id() == "beard" => break,
            usvg::Node::Group(group) => walk(group, &mut face),
            usvg::Node::Path(path) => face.push(path),
            _ => {}
        }
    }
    let head = outlines(
        face.first()
            .expect("the mark starts with the head's outline"),
    );

    let mut tentacles = Vec::new();
    let mut knot = 0;
    for path in paths(tree, "beard") {
        let gradient = path.fill().is_some_and(|fill| {
            matches!(fill.paint(), usvg::Paint::LinearGradient(paint) if paint.id() == "limb")
        });
        if gradient {
            tentacles.push((knot, sides(path), vec![layer(path)]));
        } else if path.stroke().is_none()
            && matches!(path.fill(), Some(fill) if matches!(fill.paint(), usvg::Paint::Color(_)))
        {
            // The ink around the tentacles that follow, which the animation
            // draws around as much of each one as has grown.
            knot += 1;
        } else {
            let (_, _, layers) = tentacles.last_mut().expect("a #limb path comes first");
            layers.push(layer(path));
        }
    }
    assert!(
        !tentacles.is_empty(),
        "#beard has no path painted with #limb"
    );
    let tentacles: Vec<String> = tentacles
        .iter()
        .map(|(knot, sides, layers)| {
            format!(
                "Tentacle {{ knot: {knot}, sides: &{sides:.1?}, layers: &[{}] }}",
                layers.join(", ")
            )
        })
        .collect();

    let eyes = paths(tree, "eyes");
    let eye_lines = eyes
        .iter()
        .find(|path| path.stroke().is_some())
        .map(|path| outlines(path))
        .expect("#eyes has an outlined path");

    // The rings first, then the highlight of each one in the same order.
    let (rings, shines): (Vec<_>, Vec<_>) = paths(tree, "commits")
        .into_iter()
        .partition(|path| path.stroke().is_some());
    assert!(!rings.is_empty(), "#commits has no ring");
    assert_eq!(rings.len(), shines.len(), "a commit without its highlight");
    let commits: Vec<String> = rings
        .iter()
        .zip(&shines)
        .map(|(ring, shine)| {
            let bounds = ring.data().bounds();
            format!(
                "Commit {{ center: [{:.1}, {:.1}], radius: {:.1}, layers: &[{}, {}] }}",
                f32::midpoint(bounds.left(), bounds.right()),
                f32::midpoint(bounds.top(), bounds.bottom()),
                bounds.width() / 2.0,
                layer(ring),
                layer(shine)
            )
        })
        .collect();

    let layers = |paths: &[&usvg::Path]| {
        let layers: Vec<String> = paths.iter().map(|path| layer(path)).collect();
        layers.join(", ")
    };
    format!(
        "pub(super) const HEAD_LINE: &[[f32; 2]] = &{:.1?};\n\
         pub(super) const EYE_LINES: &[&[[f32; 2]]] = &[{}];\n\
         pub(super) const TENTACLES: &[Tentacle] = &[{}];\n\
         pub(super) const COMMITS: &[Commit] = &[{}];\n\
         const FACE: &[Layer] = &[{}];\n\
         const EYES: &[Layer] = &[{}];\n\
         const BROWS: &[Layer] = &[{}];\n",
        head[0],
        eye_lines
            .iter()
            .map(|line| format!("&{line:.1?}"))
            .collect::<Vec<_>>()
            .join(", "),
        tentacles.join(", "),
        commits.join(", "),
        layers(&face),
        layers(&eyes),
        layers(&paths(tree, "brows")),
    )
}

/// One path with its paints, as a `Layer`.
fn layer(path: &usvg::Path) -> String {
    let point = |point: tiny_skia::Point| format!("Point::new({:.1}, {:.1})", point.x, point.y);
    let shape: Vec<String> = path
        .data()
        .segments()
        .map(|segment| match segment {
            PathSegment::MoveTo(end) => format!("PathEl::MoveTo({})", point(end)),
            PathSegment::LineTo(end) => format!("PathEl::LineTo({})", point(end)),
            PathSegment::QuadTo(control, end) => {
                format!("PathEl::QuadTo({}, {})", point(control), point(end))
            }
            PathSegment::CubicTo(first, second, end) => format!(
                "PathEl::CurveTo({}, {}, {})",
                point(first),
                point(second),
                point(end)
            ),
            PathSegment::Close => "PathEl::ClosePath".to_owned(),
        })
        .collect();
    let fill = path.fill().map_or_else(
        || "None".to_owned(),
        |fill| format!("Some({})", ink(fill.paint(), fill.opacity().get())),
    );
    let stroke = path.stroke().map_or_else(
        || "None".to_owned(),
        |stroke| {
            format!(
                "Some(({}, {:.1}))",
                ink(stroke.paint(), stroke.opacity().get()),
                stroke.width().get()
            )
        },
    );
    format!(
        "Layer {{ shape: &[{}], fill: {fill}, stroke: {stroke} }}",
        shape.join(", ")
    )
}

fn ink(paint: &usvg::Paint, opacity: f32) -> String {
    let color = |color: usvg::Color, opacity: f32| {
        let alpha = (opacity * 255.0).round() as u8;
        format!("[{}, {}, {}, {alpha}]", color.red, color.green, color.blue)
    };
    match paint {
        usvg::Paint::Color(flat) => format!("Ink::Flat({})", color(*flat, opacity)),
        usvg::Paint::LinearGradient(gradient) => {
            let stops: Vec<String> = gradient
                .stops()
                .iter()
                .map(|stop| {
                    let alpha = stop.opacity().get() * opacity;
                    format!(
                        "({:.3}, {})",
                        stop.offset().get(),
                        color(stop.color(), alpha)
                    )
                })
                .collect();
            format!(
                "Ink::Fade {{ from: ({:.1}, {:.1}), to: ({:.1}, {:.1}), stops: &[{}] }}",
                gradient.x1(),
                gradient.y1(),
                gradient.x2(),
                gradient.y2(),
                stops.join(", ")
            )
        }
        _ => panic!("the mark is painted with colors and linear gradients only"),
    }
}

/// The two sides of a tentacle, as `[left x, left y, right x, right y]` from
/// its root to its tip. Its outline goes down one side, comes back up the
/// other with as many curves, and closes with one across the root.
fn sides(path: &usvg::Path) -> Vec<[f32; 4]> {
    let outline = outlines(path).swap_remove(0);
    // Without the curve across the root, and the point that closes the path.
    let there_and_back = &outline[..outline.len() - 1 - usize::from(CURVE_STEPS)];
    let tip = there_and_back.len() / 2;
    assert_eq!(
        there_and_back.len() % (2 * usize::from(CURVE_STEPS)),
        1,
        "a tentacle of {ICON_SVG} has more curves on one side than on the other"
    );
    (0..=tip)
        .map(|step| {
            let (left, right) = (
                there_and_back[step],
                there_and_back[there_and_back.len() - 1 - step],
            );
            [left[0], left[1], right[0], right[1]]
        })
        .collect()
}

/// Every path under the group `id`, in the order it is drawn.
fn paths<'a>(tree: &'a usvg::Tree, id: &str) -> Vec<&'a usvg::Path> {
    let Some(usvg::Node::Group(group)) = tree.node_by_id(id) else {
        panic!("{ICON_SVG} has no group #{id}");
    };
    let mut found = Vec::new();
    walk(group, &mut found);
    found
}

/// Leaves out what a filter draws, such as the glow of the eyes: only the
/// finished bitmap has it.
fn walk<'a>(group: &'a usvg::Group, found: &mut Vec<&'a usvg::Path>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(group) if group.filters().is_empty() => walk(group, found),
            usvg::Node::Path(path) => found.push(path),
            _ => {}
        }
    }
}

/// Each contour of `path` as straight segments.
fn outlines(path: &usvg::Path) -> Vec<Vec<[f32; 2]>> {
    let mut lines: Vec<Vec<[f32; 2]>> = Vec::new();
    for segment in path.data().segments() {
        if let PathSegment::MoveTo(start) = segment {
            lines.push(vec![[start.x, start.y]]);
            continue;
        }
        let line = lines.last_mut().expect("a path starts with a move");
        let from = *line.last().expect("a line starts with a point");
        // A line and a quadratic curve are cubic ones too.
        let [first, second, end] = match segment {
            PathSegment::CubicTo(first, second, end) => {
                [[first.x, first.y], [second.x, second.y], [end.x, end.y]]
            }
            PathSegment::QuadTo(control, end) => {
                let toward = |point: [f32; 2]| {
                    [0, 1].map(|axis| {
                        point[axis] + ([control.x, control.y][axis] - point[axis]) * 2.0 / 3.0
                    })
                };
                let end = [end.x, end.y];
                [toward(from), toward(end), end]
            }
            PathSegment::LineTo(end) => {
                line.push([end.x, end.y]);
                continue;
            }
            PathSegment::Close => {
                let start = line[0];
                line.push(start);
                continue;
            }
            PathSegment::MoveTo(_) => continue,
        };
        line.extend((1..=CURVE_STEPS).map(|step| {
            let t = f32::from(step) / f32::from(CURVE_STEPS);
            let u = 1.0 - t;
            [0, 1].map(|axis| {
                u * u * u * from[axis]
                    + 3.0 * u * u * t * first[axis]
                    + 3.0 * u * t * t * second[axis]
                    + t * t * t * end[axis]
            })
        }));
    }
    lines
}

/// Rune Icons draws in black, and each brand mark in its own color. Only the
/// shape is kept, one byte of alpha for each pixel, so the app can tint it.
fn render_ui_icons(out_dir: &Path) {
    let icons_dir = out_dir.join("icons");
    fs::create_dir_all(&icons_dir).expect("create OUT_DIR/icons");
    for name in UI_ICONS {
        let path = format!("{UI_ICONS_DIR}/{name}.svg");
        let svg = fs::read(&path).unwrap_or_else(|error| panic!("read {path}: {error}"));
        let tree = load_svg(&path, &svg);
        let mut alpha: Vec<u8> = render(&tree, UI_ICON_SIZE)
            .pixels()
            .iter()
            .map(|pixel| pixel.alpha())
            .collect();
        let mut paths = Vec::new();
        walk(tree.root(), &mut paths);
        // The brand marks are only filled shapes: they have no line to fit.
        let lines = paths.iter().any(|path| path.stroke().is_some());
        for size in FIT_SIZES {
            let large = if lines {
                fitted(&paths, size)
            } else {
                render(&tree, size * FIT_SAMPLES)
            };
            alpha.extend(averaged(&large));
        }
        fs::write(icons_dir.join(format!("{name}.alpha")), alpha)
            .unwrap_or_else(|error| panic!("write the {name} icon: {error}"));
    }
}

/// An icon for a screen at 100 %, [`FIT_SAMPLES`] times larger than its `size`.
/// Its lines keep their width, about a pixel and a half, but what runs straight
/// is centered on the edge between two pixels and covers both alike. Only shrunk,
/// a line covers one pixel and leaves a soft one beside it.
fn fitted(paths: &[&usvg::Path], size: u32) -> tiny_skia::Pixmap {
    let scale = size as f32 / RUNE_GRID;
    let [columns, rows] = straight(paths);
    let place = |point: tiny_skia::Point| {
        tiny_skia::Point::from_xy(fit(&columns, point.x, scale), fit(&rows, point.y, scale))
    };
    let side = size * FIT_SAMPLES;
    let mut large = tiny_skia::Pixmap::new(side, side).expect("non-zero icon size");
    let enlarge = scale * FIT_SAMPLES as f32;
    let transform = tiny_skia::Transform::from_scale(enlarge, enlarge);
    for path in paths {
        let mut moved = tiny_skia::PathBuilder::new();
        for segment in path.data().segments() {
            match segment {
                PathSegment::MoveTo(end) => {
                    let end = place(end);
                    moved.move_to(end.x, end.y);
                }
                PathSegment::LineTo(end) => {
                    let end = place(end);
                    moved.line_to(end.x, end.y);
                }
                PathSegment::QuadTo(control, end) => {
                    let (control, end) = (place(control), place(end));
                    moved.quad_to(control.x, control.y, end.x, end.y);
                }
                PathSegment::CubicTo(first, second, end) => {
                    let (first, second, end) = (place(first), place(second), place(end));
                    moved.cubic_to(first.x, first.y, second.x, second.y, end.x, end.y);
                }
                PathSegment::Close => moved.close(),
            }
        }
        let moved = moved.finish().expect("the path had points before");
        let paint = tiny_skia::Paint::default();
        // A dot among the lines is a filled shape, such as the hole of `tag`.
        if let Some(fill) = path.fill() {
            let rule = match fill.rule() {
                usvg::FillRule::NonZero => tiny_skia::FillRule::Winding,
                usvg::FillRule::EvenOdd => tiny_skia::FillRule::EvenOdd,
            };
            large.fill_path(&moved, &paint, rule, transform, None);
        }
        if let Some(stroke) = path.stroke() {
            large.stroke_path(&moved, &paint, &stroke.to_tiny_skia(), transform, None);
        }
    }
    large
}

/// The alpha of `large`, one byte for each square of [`FIT_SAMPLES`] pixels.
fn averaged(large: &tiny_skia::Pixmap) -> Vec<u8> {
    let side = large.width() / FIT_SAMPLES;
    (0..side * side)
        .map(|at| {
            let (left, top) = (at % side * FIT_SAMPLES, at / side * FIT_SAMPLES);
            let sum: u32 = (top..top + FIT_SAMPLES)
                .flat_map(|y| (left..left + FIT_SAMPLES).filter_map(move |x| large.pixel(x, y)))
                .map(|pixel| u32::from(pixel.alpha()))
                .sum();
            (sum / (FIT_SAMPLES * FIT_SAMPLES)) as u8
        })
        .collect()
}

/// Where the lines of an icon run straight up and straight across, in order.
/// The sides of a curve count too: a circle is sharp when its four sides are.
fn straight(paths: &[&usvg::Path]) -> [Vec<f32>; 2] {
    let mut found = [Vec::new(), Vec::new()];
    let mut line = |from: tiny_skia::Point, to: tiny_skia::Point| {
        let (across, down) = ((from.x - to.x).abs(), (from.y - to.y).abs());
        if across < 0.02 && down > 0.02 {
            found[0].push(from.x);
        } else if down < 0.02 && across > 0.02 {
            found[1].push(from.y);
        }
    };
    for path in paths {
        let (mut start, mut last) = (tiny_skia::Point::zero(), tiny_skia::Point::zero());
        for segment in path.data().segments() {
            match segment {
                PathSegment::MoveTo(end) => (start, last) = (end, end),
                PathSegment::LineTo(end) => {
                    line(last, end);
                    last = end;
                }
                PathSegment::QuadTo(control, end) => {
                    line(last, control);
                    line(end, control);
                    last = end;
                }
                PathSegment::CubicTo(first, second, end) => {
                    line(last, first);
                    line(end, second);
                    last = end;
                }
                PathSegment::Close => {
                    line(last, start);
                    last = start;
                }
            }
        }
    }
    for places in &mut found {
        places.sort_by(f32::total_cmp);
        places.dedup_by(|next, kept| (*next - *kept).abs() < 0.1);
    }
    found
}

/// Moves `at` so that each of the `straight` places falls on the edge of a pixel,
/// and what is between two of them keeps its share of the way. `scale` is the
/// pixels in a unit. Counted from the middle, so both halves move alike.
fn fit(straight: &[f32], at: f32, scale: f32) -> f32 {
    let middle = RUNE_GRID / 2.0;
    let whole = |place: f32| middle + ((place - middle) * scale).round() / scale;
    let next = straight.partition_point(|place| *place <= at);
    match (&straight[..next], &straight[next..]) {
        ([.., before], [after, ..]) => {
            let share = (at - before) / (after - before);
            whole(*before) + share * (whole(*after) - whole(*before))
        }
        ([.., only], []) | ([], [only, ..]) => at + whole(*only) - only,
        ([], []) => at,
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
      VALUE "LegalCopyright", "Copyright (C) 2026 Fernando Diaz / don-linux. GPL-3.0-or-later."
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
        println!("cargo::rerun-if-changed=.git/HEAD");
        if let Ok(contents) = fs::read_to_string(head)
            && let Some(reference) = contents.trim().strip_prefix("ref: ")
        {
            let ref_path = Path::new(".git").join(reference.trim());
            if ref_path.is_file() {
                println!("cargo::rerun-if-changed={}", ref_path.display());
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
        "cargo::rustc-env=CTHULHU_GIT_COMMIT={}",
        commit.map_or_else(|| "unknown".to_owned(), |value| sanitize_commit(&value))
    );
    println!(
        "cargo::rustc-env=CTHULHU_GIT_COMMIT_DATE={}",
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
    #[expect(
        clippy::disallowed_methods,
        reason = "reads the source revision for the About page; `git::exec` belongs to the crate being built"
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
