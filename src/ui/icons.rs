//! Interface icons (`assets/icons/`): Rune Icons, and the marks of Git and
//! GitHub. `build.rs` keeps the shape of each SVG as a mask; drawing shrinks it
//! to the pixels it covers and tints it with a palette color, so the icons
//! follow the theme. The two marks stay white or black.
//!
//! [`app_logo`] is the application mark from the same build, in color. It is
//! not one of the tinted interface icons. Adding an icon: `docs/ICONS.md`.

use eframe::egui::epaint::{FontColorTransferFunction, RectShape};
use eframe::egui::{
    Button, Color32, ColorImage, Context, CursorIcon, Frame, Id, Image, Painter, Pos2, Rect,
    Response, RichText, TextStyle, TextureHandle, TextureOptions, Tooltip, Ui, Vec2,
};

use super::theme;

/// Side of the masks written by `build.rs` (`UI_ICON_SIZE`).
const MASK_SIDE: usize = 128;

/// Sides of the same icon fitted to the pixels of a screen at 100 %, which
/// follow its mask (`FIT_SIZES`).
const FIT_SIDES: [usize; 2] = [18, 16];
const ALPHA_BYTES: usize =
    MASK_SIDE * MASK_SIDE + FIT_SIDES[0] * FIT_SIDES[0] + FIT_SIDES[1] * FIT_SIDES[1];

/// Side an icon is drawn at, in points.
const ICON_SIZE: f32 = 18.0;

/// Space between an icon button and its hover label. egui's own tooltip sits
/// 4px away, close enough to read as part of the bar it came from.
const HOVER_TIP_GAP: f32 = 8.0;

/// What `build.rs` wrote for an icon.
macro_rules! built {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/icons/", $name, ".alpha"))
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    PanelLeft,
    PanelRight,
    House,
    GitBranch,
    GitCommit,
    Terminal,
    Sliders,
    Settings,
    ArrowLeft,
    CloudDownload,
    ArrowDownToLine,
    Calendar,
    CircleUser,
    FileText,
    Folder,
    Git,
    GitHub,
    Info,
    Tag,
    X,
    Zap,
}

impl Icon {
    /// The file name under `assets/icons/`, without `.svg`.
    fn name(self) -> &'static str {
        match self {
            Self::PanelLeft => "panel-left",
            Self::PanelRight => "panel-right",
            Self::House => "house",
            Self::GitBranch => "git-branch",
            Self::GitCommit => "git-commit-horizontal",
            Self::Terminal => "terminal",
            Self::Sliders => "sliders-horizontal",
            Self::Settings => "settings",
            Self::ArrowLeft => "arrow-left",
            Self::CloudDownload => "cloud-download",
            Self::ArrowDownToLine => "arrow-down-to-line",
            Self::Calendar => "calendar",
            Self::CircleUser => "circle-user",
            Self::FileText => "file-text",
            Self::Folder => "folder",
            Self::Git => "git",
            Self::GitHub => "github",
            Self::Info => "info",
            Self::Tag => "tag",
            Self::X => "x",
            Self::Zap => "zap",
        }
    }

    /// Its mask, then the icon at each of [`FIT_SIDES`].
    fn alpha(self) -> &'static [u8; ALPHA_BYTES] {
        match self {
            Self::PanelLeft => built!("panel-left"),
            Self::PanelRight => built!("panel-right"),
            Self::House => built!("house"),
            Self::GitBranch => built!("git-branch"),
            Self::GitCommit => built!("git-commit-horizontal"),
            Self::Terminal => built!("terminal"),
            Self::Sliders => built!("sliders-horizontal"),
            Self::Settings => built!("settings"),
            Self::ArrowLeft => built!("arrow-left"),
            Self::CloudDownload => built!("cloud-download"),
            Self::ArrowDownToLine => built!("arrow-down-to-line"),
            Self::Calendar => built!("calendar"),
            Self::CircleUser => built!("circle-user"),
            Self::FileText => built!("file-text"),
            Self::Folder => built!("folder"),
            Self::Git => built!("git"),
            Self::GitHub => built!("github"),
            Self::Info => built!("info"),
            Self::Tag => built!("tag"),
            Self::X => built!("x"),
            Self::Zap => built!("zap"),
        }
    }

    /// The icon in white, `side` pixels on a side. `edges` says how opaque a
    /// pixel is that a line covers in part.
    fn pixels(self, side: usize, edges: FontColorTransferFunction) -> ColorImage {
        let (mask, fitted) = self.alpha().split_at(MASK_SIDE * MASK_SIDE);
        let [icon, tag] = FIT_SIDES;
        let (large, small) = fitted.split_at(icon * icon);
        let fitted = if side == icon {
            large
        } else if side == tag {
            small
        } else {
            return shrink(mask, side, edges);
        };
        let pixels = fitted
            .iter()
            .map(|alpha| edges.color_from_coverage(f32::from(*alpha) / 255.0))
            .collect();
        ColorImage::new([side, side], pixels)
    }

    /// The icon with a texel for each pixel of `size` points. Each size is
    /// uploaded to the GPU on first use and kept for the life of the context,
    /// once for the dark themes and once for the light ones.
    fn texture(self, ctx: &Context, size: f32) -> TextureHandle {
        let side = ((size * ctx.pixels_per_point()).round() as usize).clamp(1, MASK_SIDE);
        let visuals = &ctx.global_style().visuals;
        let id = Id::unique(("cthulhu-git-icon", self.name(), side, visuals.dark_mode));
        if let Some(texture) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
            return texture;
        }
        // The correction of the text beside it: on a dark background the edges of
        // light lines look thinner and more jagged than they are.
        let edges = visuals.text_options.color_transfer_function;
        let texture = ctx.load_texture(
            format!("icon-{}-{side}", self.name()),
            self.pixels(side, edges),
            TextureOptions::LINEAR,
        );
        ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
        texture
    }

    /// GitHub allows its mark in white or black, never in a theme's accent,
    /// and Git publishes its own in those two. A mark takes the one that shows
    /// on the theme, whatever `tint` its place gives the other icons.
    fn color(self, ctx: &Context, tint: Color32) -> Color32 {
        match self {
            Self::Git | Self::GitHub if theme::current(ctx).dark => Color32::WHITE,
            Self::Git | Self::GitHub => Color32::BLACK,
            _ => tint,
        }
    }

    fn image(self, ctx: &Context, tint: Color32) -> Image<'static> {
        let size = whole_pixels(ctx, ICON_SIZE);
        Image::new(&self.texture(ctx, size))
            .fit_to_exact_size(Vec2::splat(size))
            .tint(self.color(ctx, tint))
    }
}

/// The size nearest to `size` points that covers whole pixels. An icon drawn at
/// 22.5 pixels would be stretched over 22 or 23, and blurred.
fn whole_pixels(ctx: &Context, size: f32) -> f32 {
    let scale = ctx.pixels_per_point();
    (size * scale).round() / scale
}

/// `mask` in white, `side` pixels on a side, each one the average of what it
/// covers. The GPU would read four texels for each pixel however many it
/// covers, since egui makes no mipmaps, and the lines would come out jagged.
fn shrink(mask: &[u8], side: usize, edges: FontColorTransferFunction) -> ColorImage {
    let step = MASK_SIDE as f32 / side as f32;
    // What each pixel of a row, or of a column, covers of the mask: the
    // positions, and the share of the pixel that each one fills.
    let covered: Vec<Vec<(usize, f32)>> = (0..side)
        .map(|pixel| {
            let (start, end) = (pixel as f32 * step, (pixel + 1) as f32 * step);
            (start as usize..(end.ceil() as usize).min(MASK_SIDE))
                .map(|at| {
                    let from = start.max(at as f32);
                    let to = end.min((at + 1) as f32);
                    (at, (to - from) / step)
                })
                .collect()
        })
        .collect();
    let average = |rows: &[(usize, f32)], columns: &[(usize, f32)]| {
        let mut coverage = 0.0;
        for &(y, height) in rows {
            for &(x, width) in columns {
                coverage += f32::from(mask[y * MASK_SIDE + x]) / 255.0 * width * height;
            }
        }
        edges.color_from_coverage(coverage)
    };
    let pixels = covered
        .iter()
        .flat_map(|rows| covered.iter().map(|columns| average(rows, columns)))
        .collect();
    ColorImage::new([side, side], pixels)
}

/// An icon that only shows a frame while hovered or pressed.
///
/// The rect is the hovered size from the first frame, so the bar around it
/// does not grow when the pointer arrives.
pub fn icon_button(ui: &mut Ui, icon: Icon, tint: Color32, hover_text: &str) -> Response {
    icon_button_blocked(ui, icon, tint, hover_text, None)
}

/// Same as [`icon_button`]. A `blocked` control keeps the icon, does not take
/// the click, and its hover says why. Its accessible name stays `name`.
pub fn icon_button_blocked(
    ui: &mut Ui,
    icon: Icon,
    tint: Color32,
    name: &str,
    blocked: Option<&str>,
) -> Response {
    let enabled = blocked.is_none();
    let mut response = ui.add_enabled(
        enabled,
        Button::image(icon.image(ui.ctx(), tint))
            .frame_when_inactive(false)
            .min_size(icon_button_min_size(ui)),
    );
    // Nothing visible names an icon-only button, so the hover text does.
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
    show_hover_tip(ui, &response, blocked.unwrap_or(name));
    if enabled {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    }
    response
}

/// The tinted icon image, for a button built outside this module.
pub fn tinted(ui: &Ui, icon: Icon, tint: Color32) -> Image<'static> {
    icon.image(ui.ctx(), tint)
}

pub fn icon(ui: &mut Ui, icon: Icon, tint: Color32) -> Response {
    ui.add(icon.image(ui.ctx(), tint))
}

/// Draws `icon` into `rect`, tinted. Used where the icon sits inside a painted
/// row rather than as its own widget.
pub fn paint_icon(painter: &Painter, ctx: &Context, rect: Rect, icon: Icon, tint: Color32) {
    let size = whole_pixels(ctx, rect.width());
    let place = Rect::from_center_size(rect.center(), Vec2::splat(size));
    let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    // Not `Painter::image`: egui moves a rectangle to whole pixels, and leaves
    // a mesh between two.
    painter.add(
        RectShape::filled(place, 0.0, icon.color(ctx, tint))
            .with_texture(icon.texture(ctx, size).id(), whole),
    );
}

/// Icon with a word beside it. The whole control is one click, and the frame
/// only shows while hovered or pressed. A disabled control keeps the word and
/// does not take the click.
pub fn icon_text_button(
    ui: &mut Ui,
    icon: Icon,
    text: &str,
    tint: Color32,
    hover_text: &str,
    enabled: bool,
) -> Response {
    let mut response = ui.add_enabled(
        enabled,
        Button::image_and_text(icon.image(ui.ctx(), tint), RichText::new(text).color(tint))
            .frame_when_inactive(false)
            .min_size(icon_text_min_size(ui, text)),
    );
    show_hover_tip(ui, &response, hover_text);
    if enabled {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    }
    response
}

/// Side [`icon_button`] occupies, so a neighbor can stop before it.
pub fn icon_button_width(ui: &Ui) -> f32 {
    icon_button_min_size(ui).x
}

/// Width [`icon_text_button`] occupies, so a neighbor can stop before it.
pub fn icon_text_button_width(ui: &Ui, text: &str) -> f32 {
    icon_text_min_size(ui, text).x
}

/// Hovered outer size of an icon button.
///
/// egui's full frame totals `button_padding` per side. With
/// `frame_when_inactive(false)` the inactive path drops the stroke after
/// `button_style` already subtracted it from `inner_margin`. A 1px inactive
/// stroke then makes the button, and the bar around it, grow on hover.
fn icon_button_min_size(ui: &Ui) -> Vec2 {
    Vec2::splat(whole_pixels(ui.ctx(), ICON_SIZE)) + ui.spacing().button_padding * 2.0
}

/// Same floor as [`icon_button_min_size`], plus the label.
///
/// The extra inactive stroke on the width is the amount hover would add back
/// if the measured label is a hair narrower than the button's atoms. Fetch
/// and Pull then stay put instead of pushing the branch name.
fn icon_text_min_size(ui: &Ui, text: &str) -> Vec2 {
    let font = TextStyle::Button.resolve(ui.style());
    let text_size = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER)
        .rect
        .size();
    let icon = whole_pixels(ui.ctx(), ICON_SIZE);
    let content = Vec2::new(
        icon + ui.spacing().icon_spacing + text_size.x,
        icon.max(text_size.y),
    );
    let padding = ui.spacing().button_padding;
    let stroke = ui.visuals().widgets.inactive.bg_stroke.width;
    Vec2::new(
        content.x + padding.x * 2.0 + stroke * 2.0,
        content.y + padding.y * 2.0,
    )
}

/// A disabled control shows its hover too: there it says why it cannot run.
fn show_hover_tip(ui: &Ui, response: &Response, text: &str) {
    let tip = if response.enabled() {
        Tooltip::for_enabled(response)
    } else {
        Tooltip::for_disabled(response)
    };
    let mut tip = tip.gap(HOVER_TIP_GAP);
    tip.popup = tip.popup.frame(hover_tip_frame(ui));
    tip.show(|ui| {
        ui.set_max_width(ui.spacing().tooltip_width);
        ui.label(text);
    });
}

fn hover_tip_frame(ui: &Ui) -> Frame {
    // `Frame::popup` fills with `window_fill`, and this theme sets that to the
    // same surface as the bars. The field background keeps the label separate.
    Frame::popup(ui.style()).fill(ui.visuals().extreme_bg_color)
}

/// The most pixels the 256 px icon is stretched to. egui makes no mipmaps, so
/// the 512 px one would look jagged at the sizes Home and About use.
const SMALL_LOGO_UP_TO: f32 = 300.0;

/// Draws the application icon at `size` points on a side, unchanged.
pub fn app_logo(ui: &mut Ui, size: f32) -> Response {
    let texture = logo_texture(ui.ctx(), size);
    ui.add(
        Image::new(&texture)
            .fit_to_exact_size(Vec2::splat(size))
            .alt_text("Cthulhu Git logo"),
    )
}

/// The application icon on `rect`, as opaque as `opacity`.
pub fn paint_logo(painter: &Painter, rect: Rect, opacity: f32) {
    let texture = logo_texture(painter.ctx(), rect.width());
    let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    painter.image(
        texture.id(),
        rect,
        whole,
        Color32::WHITE.gamma_multiply(opacity),
    );
}

/// The icon for `size` points on a side. Each of the two is uploaded once and
/// kept for the life of the context, same as the interface icons.
fn logo_texture(ctx: &Context, size: f32) -> TextureHandle {
    let (name, png): (_, &[u8]) = if size * ctx.pixels_per_point() <= SMALL_LOGO_UP_TO {
        (
            "icon-256.png",
            include_bytes!(concat!(env!("OUT_DIR"), "/icon-256.png")),
        )
    } else {
        (
            "icon-512.png",
            include_bytes!(concat!(env!("OUT_DIR"), "/icon-512.png")),
        )
    };
    let id = Id::unique(name);
    if let Some(texture) = ctx.data(|data| data.get_temp(id)) {
        return texture;
    }
    let rgba = match image::load_from_memory(png) {
        Ok(image) => image.into_rgba8(),
        Err(error) => panic!("{name} rendered by build.rs: {error}"),
    };
    let image = ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    );
    let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

#[cfg(test)]
mod tests {
    use eframe::egui::Shape;
    use egui_kittest::Harness;

    use super::*;

    /// A texture that is not the size it is drawn at goes through the GPU's
    /// filter, which skips texels and leaves the lines jagged.
    #[test]
    fn an_icon_has_one_texel_for_each_pixel_it_is_drawn_on() {
        // 100 % to 300 %, and the odd steps of Ctrl and + in between.
        for scale in [1.0, 1.1, 1.25, 1.5, 1.7, 2.0, 3.0] {
            let harness = Harness::builder()
                .with_pixels_per_point(scale)
                .build_ui(|ui| {
                    let tint = Color32::WHITE;
                    icon(ui, Icon::House, tint);
                    icon_button(ui, Icon::Settings, tint, "Settings");
                    icon_text_button(ui, Icon::CloudDownload, "Fetch", tint, "Fetch", true);
                    // The size of the icon in a branch chip.
                    let rect = ui.allocate_space(Vec2::splat(16.0)).1;
                    paint_icon(ui.painter(), ui.ctx(), rect, Icon::GitBranch, tint);
                });
            let textures = harness.ctx.tex_manager();
            let drawn: Vec<([f32; 2], [usize; 2])> = harness
                .output()
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    Shape::Rect(rect) => {
                        let texture = textures
                            .read()
                            .meta(rect.brush.as_ref()?.fill_texture_id)?
                            .size;
                        Some(((rect.rect.size() * scale).into(), texture))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(drawn.len(), 4, "icons drawn at {scale}: {drawn:?}");
            for (pixels, texels) in drawn {
                assert!(
                    pixels
                        .iter()
                        .zip(texels)
                        .all(|(pixels, texels)| (pixels - texels as f32).abs() < 0.1),
                    "at {scale}, {texels:?} texels on {pixels:?} pixels"
                );
            }
        }
    }

    /// Only shrunk, most of these lines cover one pixel and leave a soft one
    /// beside it, on one side or on both.
    #[test]
    fn at_100_percent_the_straight_lines_of_an_icon_cover_their_pixels_alike() {
        // (icon, how far down the row is, how many of the pixels it covers there,
        // from the left, are of upright lines)
        for (icon, down, upright) in [
            (Icon::PanelLeft, 0.5, usize::MAX),
            (Icon::PanelRight, 0.5, usize::MAX),
            (Icon::Folder, 0.5, usize::MAX),
            (Icon::Calendar, 0.5, usize::MAX),
            // Its left side, before the dot and the slope. The dot is filled,
            // which must not leave the lines as they are.
            (Icon::Tag, 0.25, 2),
        ] {
            for side in FIT_SIDES {
                let image = icon.pixels(side, FontColorTransferFunction::Off);
                let row = &image.pixels[side * (side as f32 * down) as usize..][..side];
                let lines: Vec<u8> = row
                    .iter()
                    .map(Color32::a)
                    .filter(|a| *a > 0)
                    .take(upright)
                    .collect();
                let (Some(least), Some(most)) = (lines.iter().min(), lines.iter().max()) else {
                    panic!("{icon:?} at {side}: no lines");
                };
                assert!(most - least <= 2, "{icon:?} at {side}: {lines:?}");
            }
        }
    }

    /// Lines one pixel wide, one pixel apart: half of the mask, wherever a
    /// drawn pixel falls. Reading only some of it gives black, white or bands.
    #[test]
    fn shrinking_an_icon_counts_every_pixel_of_its_mask() {
        let mut mask = [0; MASK_SIDE * MASK_SIDE];
        for (at, alpha) in mask.iter_mut().enumerate() {
            *alpha = if (at % MASK_SIDE).is_multiple_of(2) {
                255
            } else {
                0
            };
        }
        for side in [16, 18, 23, 27] {
            let image = shrink(&mask, side, FontColorTransferFunction::Off);
            assert_eq!(image.size, [side, side], "{side} pixels");
            for pixel in &image.pixels {
                assert!(
                    (108..=148).contains(&pixel.a()),
                    "{side} pixels: alpha {}",
                    pixel.a()
                );
            }
        }
    }
}
