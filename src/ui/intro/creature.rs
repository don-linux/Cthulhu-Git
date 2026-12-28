//! The figure of the application icon in color, as far as it has grown. egui
//! fills convex shapes only, so vello draws each frame into a texture. The
//! shapes are those of `assets/icon.svg`, taken from it by `build.rs`. The
//! shadow and the glow of the eyes are not among them: only the finished
//! bitmap has what the icon draws with filters.

use eframe::egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, BezPath, Join, PathEl, Point, Rect, Shape, Stroke};
use vello_cpu::peniko::Gradient;
use vello_cpu::{PaintType, Pixmap, RenderContext, Resources};

use super::ICON_SPACE;

include!(concat!(env!("OUT_DIR"), "/logo_shapes.rs"));

/// The dark line around the figure, and how far it reaches past a tentacle.
const INK: Ink = Ink::Flat([0x0b, 0x21, 0x1d, 0xff]);
const INK_REACH: f64 = 5.0;
/// The largest side drawn, in pixels. A larger window stretches it.
const MAX_PIXELS: u16 = 1024;

struct Layer {
    shape: &'static [PathEl],
    fill: Option<Ink>,
    stroke: Option<(Ink, f64)>,
}

#[derive(Clone, Copy)]
enum Ink {
    Flat([u8; 4]),
    Fade {
        from: (f64, f64),
        to: (f64, f64),
        stops: &'static [(f32, [u8; 4])],
    },
}

pub(super) struct Tentacle {
    /// Tentacles of one knot join without a line between them.
    knot: u8,
    /// `[left x, left y, right x, right y]` from the root to the tip.
    pub(super) sides: &'static [[f32; 4]],
    layers: &'static [Layer],
}

pub(super) struct Commit {
    pub(super) center: [f32; 2],
    pub(super) radius: f32,
    layers: &'static [Layer],
}

/// How much of each part there is in a frame.
pub(super) struct Growth {
    /// The head is there down to this line of the icon.
    pub(super) face_to: f32,
    pub(super) eyes: f32,
    /// One share for each of [`TENTACLES`], and one size for each of [`COMMITS`].
    pub(super) tentacles: Vec<f32>,
    pub(super) commits: Vec<f32>,
}

pub(super) struct Creature {
    context: RenderContext,
    resources: Resources,
    pixels: Pixmap,
    texture: Option<TextureHandle>,
}

impl Creature {
    pub(super) fn new() -> Self {
        Self {
            context: RenderContext::new(1, 1),
            resources: Resources::new(),
            pixels: Pixmap::new(1, 1),
            texture: None,
        }
    }

    /// The last frame drawn. It covers the whole square of the icon.
    pub(super) fn texture(&self) -> Option<TextureId> {
        self.texture.as_ref().map(TextureHandle::id)
    }

    /// Draws one frame, `pixels` on a side.
    pub(super) fn draw(&mut self, ctx: &Context, pixels: f32, growth: &Growth) {
        let side = (pixels.round() as u16).clamp(1, MAX_PIXELS);
        if self.pixels.width() != side {
            self.pixels = Pixmap::new(side, side);
        }
        self.context.reset_and_resize(side, side);
        let scale = Affine::scale(f64::from(side) / f64::from(ICON_SPACE));
        self.context.set_transform(scale);

        let icon = f64::from(ICON_SPACE);
        let face = Rect::new(0.0, 0.0, icon, f64::from(growth.face_to)).to_path(0.1);
        self.clipped(&face, FACE);
        self.tentacles(&growth.tentacles);
        if growth.eyes > 0.0 {
            self.context.push_opacity_layer(growth.eyes);
            self.layers(EYES);
            self.context.pop_layer();
        }
        self.clipped(&face, BROWS);
        for (commit, &size) in COMMITS.iter().zip(&growth.commits) {
            if size > 0.0 {
                let [x, y] = commit.center.map(f64::from);
                let grown = Affine::scale_about(f64::from(size), Point::new(x, y));
                self.context.set_transform(scale * grown);
                self.layers(commit.layers);
            }
        }

        self.context.flush();
        self.context.render(&mut self.pixels, &mut self.resources);
        let size = [usize::from(side); 2];
        let image = ColorImage::from_rgba_premultiplied(size, self.pixels.data_as_u8_slice());
        match &mut self.texture {
            Some(texture) => texture.set(image, TextureOptions::LINEAR),
            None => {
                self.texture = Some(ctx.load_texture("intro", image, TextureOptions::LINEAR));
            }
        }
    }

    fn tentacles(&mut self, shares: &[f32]) {
        let grown: Vec<(&Tentacle, BezPath)> = TENTACLES
            .iter()
            .zip(shares)
            .filter(|(_, share)| **share > 0.0)
            .map(|(tentacle, &share)| (tentacle, body(&grown(tentacle.sides, share))))
            .collect();
        for knot in grown.chunk_by(|(one, _), (next, _)| one.knot == next.knot) {
            self.context.set_paint(paint(INK));
            let around = Stroke::new(INK_REACH * 2.0).with_join(Join::Round);
            self.context.set_stroke(around);
            for (_, body) in knot {
                self.context.stroke_path(body);
            }
            for (tentacle, body) in knot {
                self.clipped(body, tentacle.layers);
            }
        }
    }

    fn clipped(&mut self, to: &BezPath, layers: &[Layer]) {
        self.context.push_clip_layer(to);
        self.layers(layers);
        self.context.pop_layer();
    }

    fn layers(&mut self, layers: &[Layer]) {
        for layer in layers {
            let shape = BezPath::from_vec(layer.shape.to_vec());
            if let Some(fill) = layer.fill {
                self.context.set_paint(paint(fill));
                self.context.fill_path(&shape);
            }
            if let Some((ink, width)) = layer.stroke {
                self.context.set_paint(paint(ink));
                self.context.set_stroke(Stroke::new(width));
                self.context.stroke_path(&shape);
            }
        }
    }
}

/// The first `share` of a tentacle, measured along its middle.
pub(super) fn grown(sides: &[[f32; 4]], share: f32) -> Vec<[f32; 4]> {
    let mut left = length(sides) * share;
    let mut grown: Vec<[f32; 4]> = Vec::with_capacity(sides.len());
    for &pair in sides {
        if let Some(&last) = grown.last() {
            let step = length(&[last, pair]);
            if step > left {
                let part = left / step;
                grown.push(std::array::from_fn(|axis| {
                    last[axis] + (pair[axis] - last[axis]) * part
                }));
                break;
            }
            left -= step;
        }
        grown.push(pair);
    }
    grown
}

/// The length of the middle of a tentacle.
pub(super) fn length(sides: &[[f32; 4]]) -> f32 {
    let middle = |[ax, ay, bx, by]: [f32; 4]| (f32::midpoint(ax, bx), f32::midpoint(ay, by));
    sides
        .windows(2)
        .map(|ends| {
            let ((fx, fy), (tx, ty)) = (middle(ends[0]), middle(ends[1]));
            (tx - fx).hypot(ty - fy)
        })
        .sum()
}

/// The outline of what has grown of a tentacle, with a round end.
fn body(sides: &[[f32; 4]]) -> BezPath {
    let left = |side: &[f32; 4]| Point::new(f64::from(side[0]), f64::from(side[1]));
    let right = |side: &[f32; 4]| Point::new(f64::from(side[2]), f64::from(side[3]));
    let mut body = BezPath::new();
    let (Some(root), Some(end)) = (sides.first(), sides.last()) else {
        return body;
    };
    body.move_to(left(root));
    for side in &sides[1..] {
        body.line_to(left(side));
    }
    // Half a circle, on the side the tentacle grows to.
    let middle = left(end).midpoint(right(end));
    let across = left(end) - middle;
    let before = sides[sides.len().saturating_sub(2)];
    let ahead = middle - left(&before).midpoint(right(&before));
    let turn = if across.cross(ahead) < 0.0 { -1.0 } else { 1.0 };
    for step in 1..6 {
        let angle = turn * std::f64::consts::PI * f64::from(step) / 6.0;
        body.line_to(Affine::rotate_about(angle, middle) * left(end));
    }
    for side in sides.iter().rev() {
        body.line_to(right(side));
    }
    body.close_path();
    body
}

fn paint(ink: Ink) -> PaintType {
    let color = |[r, g, b, a]: [u8; 4]| AlphaColor::<Srgb>::from_rgba8(r, g, b, a);
    match ink {
        Ink::Flat(flat) => color(flat).into(),
        Ink::Fade { from, to, stops } => {
            let stops: Vec<_> = stops.iter().map(|&(at, stop)| (at, color(stop))).collect();
            Gradient::new_linear(from, to)
                .with_stops(stops.as_slice())
                .into()
        }
    }
}
