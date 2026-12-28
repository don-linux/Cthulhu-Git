//! The startup animation. Lines trace the figure of the application icon in the
//! middle of the window and its color grows behind them, until the finished icon
//! takes their place. It then flies to its place on Home, or fades out over the
//! repository that opened meanwhile.

mod creature;

use std::ops::RangeInclusive;

use eframe::egui::emath::{easing, lerp, remap_clamp};
use eframe::egui::{
    Area, Color32, Context, CornerRadius, Event, Id, LayerId, Order, Painter, Pos2, Rect, Sense,
    Stroke, Vec2,
};

use super::icons;
use super::theme;
use creature::{COMMITS, Commit, Creature, EYE_LINES, Growth, HEAD_LINE, TENTACLES};

/// Side of the icon's `viewBox`, which the lines are measured in.
const ICON_SPACE: f32 = 512.0;
/// The icon's own frame in that space: its inset, and the corner radius.
const FRAME_INSET: f32 = 8.0;
const FRAME_RADIUS: f32 = 94.0;

/// Seconds until the icon is finished and leaves the middle of the window.
const DRAW: f32 = 1.0;
/// Seconds of the flight to Home, with the screen appearing around it.
const LAND: f32 = 0.55;
/// Seconds of the fade that uncovers a repository.
const FADE: f32 = 0.4;
/// The most one frame moves the animation. The first ones compile shaders and
/// follow a window that is being maximized.
const MAX_STEP: f32 = 0.1;

/// Seconds the head takes to be traced, and the longest tentacle.
const HEAD: f32 = 0.4;
const TENTACLE: f32 = 0.35;
/// Seconds the color comes after its line.
const COLOR_LAG: f32 = 0.12;
/// Where the color of the head starts and ends, in the icon.
const FACE: RangeInclusive<f32> = 24.0..=350.0;
/// How much of the head's outline is traced: down to the cheeks. The jaw is
/// behind the tentacles.
const HEAD_SHARE: f32 = 0.66;

/// Side of the icon in the middle of the window, and the most of the window's
/// shorter side it takes.
const SIDE: f32 = 320.0;
const MAX_SHARE: f32 = 0.6;

const TILE: Color32 = Color32::from_rgb(0x04, 0x1b, 0x1d);
const SKIN: Color32 = Color32::from_rgb(0xa9, 0xbf, 0x80);
const EMBER: Color32 = Color32::from_rgb(0xf0, 0x50, 0x32);

/// How far a launch is into its animation. Whoever owns it drops it once
/// [`Intro::advance`] says it is over.
pub struct Intro {
    seconds: f32,
    started: bool,
    exit: Option<Exit>,
    /// When each of [`TENTACLES`] is traced, and when each of [`COMMITS`] appears.
    tentacles: Vec<RangeInclusive<f32>>,
    commits: Vec<f32>,
    creature: Creature,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// Home is the first screen: the icon flies to its place there.
    Land,
    /// A repository is: the icon stays where it is and fades out.
    Fade,
}

impl Intro {
    pub fn new() -> Self {
        let tentacles = traced();
        let reached = |commit| reached(commit, &tentacles);
        Self {
            seconds: 0.0,
            started: false,
            exit: None,
            commits: COMMITS.iter().map(reached).collect(),
            tentacles,
            creature: Creature::new(),
        }
    }

    /// Moves on by one frame. `exit` is how it would end if it ended now; the
    /// one that holds when the icon is finished stays. `false` once it is
    /// over, or when a click or a key skips it.
    pub fn advance(&mut self, ctx: &Context, exit: Exit) -> bool {
        let (step, skipped) = ctx.input(|input| {
            let skipped = input.events.iter().any(is_press);
            (input.unstable_dt.min(MAX_STEP), skipped)
        });
        if skipped {
            return false;
        }
        // The first frame is drawn while the window is still hidden.
        if self.started {
            self.seconds += step;
        }
        self.started = true;
        if self.seconds >= DRAW {
            match self.exit {
                None => self.exit = Some(exit),
                // The repository arrived late, while the icon flew to Home.
                Some(Exit::Land) if exit == Exit::Fade => return false,
                Some(_) => {}
            }
        }
        let leaving = match self.exit {
            None => {
                if self.finished() < 1.0 {
                    let pixels = middle(ctx).width() * ctx.pixels_per_point();
                    self.creature.draw(ctx, pixels, &self.growth());
                }
                return true;
            }
            Some(Exit::Land) => LAND,
            Some(Exit::Fade) => FADE,
        };
        self.seconds < DRAW + leaving
    }

    fn growth(&self) -> Growth {
        let now = self.seconds;
        let head = self.head(COLOR_LAG);
        Growth {
            face_to: lerp(FACE, head),
            eyes: smooth(ramp(now, 0.5, 0.7)),
            tentacles: self.tentacles(COLOR_LAG).collect(),
            commits: self
                .commits
                .iter()
                .map(|&start| easing::back_out(ramp(now, start, start + 0.16)))
                .collect(),
        }
    }

    /// How much of the head there was `lag` seconds ago, from 0 to 1.
    fn head(&self, lag: f32) -> f32 {
        smooth(ramp(self.seconds - lag, 0.05, 0.05 + HEAD))
    }

    /// The same of each of [`TENTACLES`].
    fn tentacles(&self, lag: f32) -> impl Iterator<Item = f32> {
        let then = self.seconds - lag;
        self.tentacles
            .iter()
            .map(move |traced| smooth(ramp(then, *traced.start(), *traced.end())))
    }

    /// How much of the finished icon shows, with its water, shadow and glow.
    fn finished(&self) -> f32 {
        smooth(ramp(self.seconds, 0.72, 0.95))
    }

    /// How much of the screen around the icon has appeared, from 0 to 1.
    /// `order` staggers its parts.
    pub fn arrival(&self, order: usize) -> f32 {
        let delay = 0.12 + 0.05 * order.min(6) as f32;
        smooth(ramp(self.leaving(LAND), delay, delay + 0.5))
    }

    fn leaving(&self, length: f32) -> f32 {
        ramp(self.seconds, DRAW, DRAW + length)
    }

    /// Draws one frame over the screen. `home` is where the icon goes on Home.
    pub fn paint(&self, ctx: &Context, home: Option<Rect>) {
        ctx.request_repaint();
        let window = ctx.content_rect();
        let layer = LayerId::new(Order::Foreground, Id::unique("intro"));
        let mut painter = ctx.layer_painter(layer);
        if self.exit.is_none() {
            // Nothing under the cover can be clicked before it is seen.
            Area::new(Id::unique("intro-cover"))
                .order(Order::Foreground)
                .fixed_pos(window.min)
                .fade_in(false)
                .show(ctx, |ui| {
                    ui.allocate_rect(window, Sense::click_and_drag());
                });
        }
        // Home keeps its parts unseen until they arrive, so there the cover
        // only has the lines between its panels to uncover.
        let cover = match self.exit {
            None => 1.0,
            Some(Exit::Land) => 1.0 - smooth(self.leaving(LAND * 0.4)),
            Some(Exit::Fade) => 1.0 - smooth(self.leaving(FADE)),
        };
        painter.set_opacity(cover);
        let background = theme::current(ctx).palette.background;
        painter.rect_filled(window, 0.0, background);
        if self.exit == Some(Exit::Land) {
            painter.set_opacity(1.0);
        }

        let middle = middle(ctx);
        let place = match home {
            Some(home) if self.exit == Some(Exit::Land) => {
                middle.lerp_towards(&home, smooth(self.leaving(LAND)))
            }
            _ => middle,
        };
        self.paint_icon(&painter, place);
    }

    fn paint_icon(&self, painter: &Painter, place: Rect) {
        let finished = self.finished();
        if finished < 1.0 {
            let scale = place.width() / ICON_SPACE;
            painter.rect_filled(
                place.shrink(FRAME_INSET * scale),
                CornerRadius::same((FRAME_RADIUS * scale) as u8),
                TILE.gamma_multiply(smooth(ramp(self.seconds, 0.0, 0.12))),
            );
            if let Some(creature) = self.creature.texture() {
                let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                painter.image(creature, place, whole, Color32::WHITE);
            }
            self.paint_lines(painter, place);
        }
        if finished > 0.0 {
            icons::paint_logo(painter, place, finished);
        }
    }

    /// Each line goes away as the color catches up with it.
    fn paint_lines(&self, painter: &Painter, place: Rect) {
        let scale = place.width() / ICON_SPACE;
        let at = |x: f32, y: f32| place.min + Vec2::new(x, y) * scale;
        let width = (3.0 * scale).max(1.2);
        let line = |points: Vec<Pos2>, color: Color32, colored: f32| {
            painter.line(
                points,
                Stroke::new(width, color.gamma_multiply(1.0 - colored)),
            );
        };

        let head: Vec<Pos2> = HEAD_LINE.iter().map(|&[x, y]| at(x, y)).collect();
        let colored = self.head(COLOR_LAG);
        for side in from_both_ends(&head, self.head(0.0) * HEAD_SHARE) {
            line(side, SKIN, colored);
        }
        let shares = self.tentacles(0.0).zip(self.tentacles(COLOR_LAG));
        for (tentacle, (traced, colored)) in TENTACLES.iter().zip(shares) {
            let sides = creature::grown(tentacle.sides, traced);
            line(
                sides.iter().map(|side| at(side[0], side[1])).collect(),
                SKIN,
                colored,
            );
            line(
                sides.iter().map(|side| at(side[2], side[3])).collect(),
                SKIN,
                colored,
            );
        }
        for eye in EYE_LINES {
            let eye: Vec<Pos2> = eye.iter().map(|&[x, y]| at(x, y)).collect();
            let traced = smooth(ramp(self.seconds, 0.35, 0.6));
            for side in from_both_ends(&eye, traced) {
                line(side, EMBER, smooth(ramp(self.seconds, 0.5, 0.7)));
            }
        }
    }
}

/// Where the icon is drawn, in the middle of the window.
fn middle(ctx: &Context) -> Rect {
    let window = ctx.content_rect();
    let side = SIDE.min(window.size().min_elem() * MAX_SHARE);
    Rect::from_center_size(window.center(), Vec2::splat(side))
}

fn is_press(event: &Event) -> bool {
    matches!(
        event,
        Event::Key {
            pressed: true,
            repeat: false,
            ..
        } | Event::PointerButton { pressed: true, .. }
    )
}

/// When each of [`TENTACLES`] is traced. The longer it is the more it takes,
/// and the lower its root the later it starts: a branch leaves once the
/// tentacle it comes from has got there.
fn traced() -> Vec<RangeInclusive<f32>> {
    let lengths = TENTACLES
        .iter()
        .map(|tentacle| creature::length(tentacle.sides));
    let longest = lengths.clone().fold(1.0, f32::max);
    TENTACLES
        .iter()
        .zip(lengths)
        .map(|(tentacle, length)| {
            let start = 0.2 + 0.35 * ramp(tentacle.sides[0][1], 220.0, 475.0);
            start..=start + TENTACLE * length / longest
        })
        .collect()
}

/// When the first tentacle that passes by a commit gets to it.
fn reached(commit: &Commit, traced: &[RangeInclusive<f32>]) -> f32 {
    let center = Pos2::from(commit.center);
    TENTACLES
        .iter()
        .zip(traced)
        .filter_map(|(tentacle, traced)| {
            let sides = tentacle.sides;
            let distance = |step: &usize| {
                let [ax, ay, bx, by] = sides[*step];
                Pos2::new(ax, ay)
                    .lerp(Pos2::new(bx, by), 0.5)
                    .distance(center)
            };
            let nearest =
                (0..sides.len()).min_by(|one, other| distance(one).total_cmp(&distance(other)))?;
            let share = creature::length(&sides[..=nearest]) / creature::length(sides);
            (distance(&nearest) <= commit.radius)
                .then(|| lerp(traced.clone(), smooth_inverse(share)))
        })
        .fold(DRAW, f32::min)
}

/// The first `share` of an outline, as two lines that leave its ends at once.
fn from_both_ends(outline: &[Pos2], share: f32) -> [Vec<Pos2>; 2] {
    let length: f32 = outline
        .windows(2)
        .map(|ends| ends[0].distance(ends[1]))
        .sum();
    let reach = length * share * 0.5;
    [
        first_stretch(outline.iter().copied(), reach),
        first_stretch(outline.iter().rev().copied(), reach),
    ]
}

/// The line through `points`, cut `reach` after its start.
fn first_stretch(points: impl Iterator<Item = Pos2>, reach: f32) -> Vec<Pos2> {
    let mut left = reach;
    let mut line: Vec<Pos2> = Vec::new();
    for point in points {
        if let Some(&last) = line.last() {
            let step = last.distance(point);
            if step >= left {
                line.push(last.lerp(point, if step > 0.0 { left / step } else { 0.0 }));
                break;
            }
            left -= step;
        }
        line.push(point);
    }
    line
}

/// 0 before `from`, 1 after `to`, and even in between.
fn ramp(now: f32, from: f32, to: f32) -> f32 {
    remap_clamp(now, from..=to, 0.0..=1.0)
}

/// Starts and ends slowly.
fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// The `t` for which [`smooth`] is `value`.
fn smooth_inverse(value: f32) -> f32 {
    0.5 - ((1.0 - 2.0 * value).clamp(-1.0, 1.0).asin() / 3.0).sin()
}
