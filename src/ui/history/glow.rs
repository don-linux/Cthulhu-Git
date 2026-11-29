//! The graph column's lanes and commit dots, and the light that travels
//! down a lit branch. It paints with a `Painter` and meshes only: no widgets,
//! no input. A golden digest pins the meshes bit for bit.

use cthulhu_git::git::GraphRow;
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Stroke, Vec2};

use super::{Palette, lane_center};

const LANE_STROKE: f32 = 3.0;
/// A lane stroke or a ribbon of light shorter than this is not drawn.
const MIN_SEGMENT: f32 = 0.5;
const DOT_OUTER: f32 = 8.0;
const DOT_INNER: f32 = 6.0;
/// Halo around a lit lane, measured from the stroke's center. On the narrowest
/// lane the next stroke starts 5.5 points away, so this does not reach it.
const GLOW_RADIUS: f32 = 5.0;
/// One crest travels this far down the branch. About sixteen rows, so a
/// typical window shows a single crest.
const GLOW_WAVELENGTH: f32 = 640.0;
/// How wide the crest is. A couple of rows stay bright, then it fades.
const GLOW_SIGMA: f32 = 110.0;
/// Seconds for the crest to travel one [`GLOW_WAVELENGTH`], from newer
/// commits toward older ones.
const GLOW_PERIOD: f64 = 3.2;
/// Alpha at the stroke's edge when the crest is elsewhere. The opaque stroke
/// covers the center of the ribbon, so this is the glow that actually shows.
const GLOW_ALPHA_BASE: u8 = 96;
/// Alpha at the stroke's edge where the crest is.
const GLOW_ALPHA_PEAK: u8 = 188;
/// Middle of the falloff outside the stroke. Full alpha holds to the stroke
/// edge; the halo is clear at [`GLOW_RADIUS`].
const GLOW_SHOULDER: f32 = 3.2;
/// Share of the local alpha at [`GLOW_SHOULDER`].
const GLOW_EDGE_SHARE: f32 = 0.45;
/// Distance between samples along a segment, so a diagonal lane change
/// carries the crest instead of wearing one flat tint.
const GLOW_SAMPLE: f32 = 10.0;
/// The spark in front of the traveling light. Narrow, so it reads as a spot
/// on the line rather than a wash over the whole branch.
const GLOW_CREST_FRONT: f32 = 18.0;
/// Tail the spark leaves behind it. Longer than the front, so the light is
/// clearly moving down the branch.
const GLOW_CREST_TAIL: f32 = 46.0;
/// How far the spark reaches from the stroke center. Short of the next lane,
/// whose stroke starts 5.5 points away on the narrowest lane.
const GLOW_CREST_RADIUS: f32 = 4.0;
/// Mix toward white at the spark's center. The stroke is already the lane
/// color, so a same-color glow painted on top of it would not show.
const GLOW_CREST_WHITE: f32 = 0.45;
/// Alpha at the spark's center. The edges fade to clear.
const GLOW_CREST_ALPHA: u8 = 210;
/// A spark weaker than this is not drawn.
const CREST_VISIBLE: f32 = 0.02;
/// Across the halo: offset from the stroke center, and the share of the local
/// alpha. Full alpha out to the stroke edge, since the stroke is painted on
/// top of the center, then a falloff that clears before the next lane.
const HALO_STOPS: [(f32, f32); 6] = [
    (-GLOW_RADIUS, 0.0),
    (-GLOW_SHOULDER, GLOW_EDGE_SHARE),
    (-LANE_STROKE / 2.0, 1.0),
    (LANE_STROKE / 2.0, 1.0),
    (GLOW_SHOULDER, GLOW_EDGE_SHARE),
    (GLOW_RADIUS, 0.0),
];
/// Across the spark: offset from the stroke center, and the share of its alpha.
const CREST_STOPS: [(f32, f32); 5] = [
    (-GLOW_CREST_RADIUS, 0.0),
    (-LANE_STROKE / 2.0, 0.7),
    (0.0, 1.0),
    (LANE_STROKE / 2.0, 0.7),
    (GLOW_CREST_RADIUS, 0.0),
];

/// The lit lane. `origin + screen_y` is how far a point sits down the branch.
#[derive(Clone, Copy)]
pub(super) struct LaneGlow {
    pub(super) time: f64,
    pub(super) color: usize,
    pub(super) origin: f32,
    /// How far the lane has lit up, from 0 (out) to 1. Every alpha scales by it.
    pub(super) fade: f32,
}

/// [`LaneGlow::origin`] of the row `row_index` drawn at `row_top`: plus a
/// screen Y, it gives the content Y, so the crest stays on the same commits
/// when the table scrolls.
pub(super) fn glow_origin(row_index: usize, row_height: f32, row_top: f32) -> f32 {
    row_index as f32 * row_height - row_top
}

/// The commit dot's center, the radius of the background ring it sits in,
/// and its own radius. At the narrowest lanes the dots shrink so neighbors
/// do not touch. A lane is at least [`LANE_MIN`](super::LANE_MIN) wide, so
/// both stay positive.
fn commit_dot(graph: Rect, row: &GraphRow, lane_width: f32) -> (Pos2, f32, f32) {
    let center = Pos2::new(
        lane_center(graph, row.commit_lane, lane_width),
        graph.center().y,
    );
    let outer = DOT_OUTER.min(lane_width / 2.0 - 1.0);
    (center, outer, DOT_INNER.min(outer - 1.5))
}

/// Returns whether the row carried any of the lit lane's light.
pub(super) fn paint_lanes(
    painter: &egui::Painter,
    graph: Rect,
    row: &GraphRow,
    palette: &Palette,
    lane_width: f32,
    fill: Color32,
    glows: &[LaneGlow],
) -> bool {
    let (dot, outer, inner) = commit_dot(graph, row, lane_width);
    let (mut halo, mut crest) = (Mesh::default(), Mesh::default());
    for &glow in glows {
        let color = palette.graph_color(glow.color);
        let (lane_halo, lane_crest) = lane_glow(graph, row, lane_width, glow, color);
        halo.append(lane_halo);
        crest.append(lane_crest);
    }
    let glowed = !halo.is_empty() || !crest.is_empty();
    if !halo.is_empty() {
        painter.add(halo);
    }
    for trace in &row.traces {
        let (start, end) = trace_ends(graph, trace.from_lane, trace.to_lane, dot, lane_width);
        if start.distance(end) < MIN_SEGMENT {
            continue;
        }
        painter.line_segment(
            [start, end],
            Stroke::new(LANE_STROKE, palette.graph_color(trace.color)),
        );
    }
    painter.circle_filled(dot, outer, fill);
    painter.circle_filled(dot, inner, palette.graph_color(row.commit_color));
    // After the stroke and the dot, so the spark sits on the line the eye
    // follows. The halo underneath stays the steady glow.
    if !crest.is_empty() {
        painter.add(crest);
    }
    glowed
}

/// The light on the lit lane in one row, in `color`: the halo, painted under
/// the strokes and the dot, and the spark, painted over them.
fn lane_glow(
    graph: Rect,
    row: &GraphRow,
    lane_width: f32,
    glow: LaneGlow,
    color: Color32,
) -> (Mesh, Mesh) {
    let (dot, outer, inner) = commit_dot(graph, row, lane_width);
    let alpha_at = |point: Pos2| glow_alpha(glow.time, glow.origin + point.y);
    let lobe_at = |point: Pos2| crest_lobe(glow.time, glow.origin + point.y);
    let halo_tint = |alpha: u8, share: f32| glow_color(color, glow_share(alpha, share * glow.fade));
    let crest_tint = |lobe: f32, share: f32| crest_color(color, lobe, share * glow.fade);
    let (mut halo, mut crest) = (Mesh::default(), Mesh::default());
    for trace in row.traces.iter().filter(|trace| trace.color == glow.color) {
        let (start, end) = trace_ends(graph, trace.from_lane, trace.to_lane, dot, lane_width);
        let on_edge = [trace.from_lane.is_some(), trace.to_lane.is_some()];
        ribbon(
            &mut halo,
            [start, end],
            on_edge,
            &HALO_STOPS,
            alpha_at,
            |_| true,
            halo_tint,
        );
        let shows = |lobe: f32| lobe > CREST_VISIBLE;
        ribbon(
            &mut crest,
            [start, end],
            on_edge,
            &CREST_STOPS,
            lobe_at,
            shows,
            crest_tint,
        );
    }
    if row.commit_color == glow.color {
        // The commit circle is opaque, so the aura is the band outside it,
        // from the circle's edge out to `edge`. `gap` is measured from the
        // dot's edge, and it stops short of the next lane's stroke.
        let gap = lane_width / 2.0 - outer - 0.5;
        if gap >= 1.0 {
            let peak = alpha_at(dot);
            let edge = outer + GLOW_RADIUS.min(gap);
            let aura = [
                (outer, halo_tint(peak, 1.0)),
                (f32::midpoint(outer, edge), halo_tint(peak, GLOW_EDGE_SHARE)),
                (edge, halo_tint(peak, 0.0)),
            ];
            // On a base of 1, each scale is exactly the radius it names.
            rings(&mut halo, dot, 1.0, 16, &aura);
        }
        // The dot's light is a soft spot that fades at the colored circle's
        // edge, so it does not reach the next lane.
        let lobe = lobe_at(dot);
        if lobe > CREST_VISIBLE {
            let tint = |share| crest_tint(lobe, share);
            let spot = [(0.0, tint(1.0)), (0.55, tint(0.45)), (1.0, tint(0.0))];
            rings(&mut crest, dot, inner, 12, &spot);
        }
    }
    (halo, crest)
}

fn trace_ends(
    graph: Rect,
    from_lane: Option<usize>,
    to_lane: Option<usize>,
    dot: Pos2,
    lane_width: f32,
) -> (Pos2, Pos2) {
    let start = match from_lane {
        Some(lane) => Pos2::new(lane_center(graph, lane, lane_width), graph.top()),
        None => dot,
    };
    let end = match to_lane {
        Some(lane) => Pos2::new(lane_center(graph, lane, lane_width), graph.bottom()),
        None => dot,
    };
    (start, end)
}

/// How far the bright point has traveled down the branch. The cycle stays in
/// f64 so a long session does not hitch the light.
fn glow_travel(time: f64) -> f32 {
    let cycles = (time / GLOW_PERIOD).rem_euclid(1.0);
    (cycles as f32) * GLOW_WAVELENGTH
}

/// Alpha of the halo at `distance` points down the branch. `time` is seconds.
/// The bright band is a wide gaussian, so the tube stays lit between passes.
fn glow_alpha(time: f64, distance: f32) -> u8 {
    let along = (distance - glow_travel(time)).rem_euclid(GLOW_WAVELENGTH);
    let delta = along.min(GLOW_WAVELENGTH - along);
    let lobe = (-0.5 * (delta / GLOW_SIGMA).powi(2)).exp();
    let alpha = f32::from(GLOW_ALPHA_BASE) + lobe * f32::from(GLOW_ALPHA_PEAK - GLOW_ALPHA_BASE);
    alpha
        .round()
        .clamp(f32::from(GLOW_ALPHA_BASE), f32::from(GLOW_ALPHA_PEAK)) as u8
}

/// Strength of the spark at `distance`. One in front of the head, and a longer
/// tail behind it, where the light has already passed.
fn crest_lobe(time: f64, distance: f32) -> f32 {
    let travel = glow_travel(time);
    let ahead = (distance - travel).rem_euclid(GLOW_WAVELENGTH);
    let behind = (travel - distance).rem_euclid(GLOW_WAVELENGTH);
    let (delta, sigma) = if ahead <= behind {
        (ahead, GLOW_CREST_FRONT)
    } else {
        (behind, GLOW_CREST_TAIL)
    };
    (-0.5 * (delta / sigma).powi(2)).exp()
}

pub(super) fn glow_color(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn glow_share(alpha: u8, share: f32) -> u8 {
    (f32::from(alpha) * share).round() as u8
}

/// A band along `start`→`end`, sampled every [`GLOW_SAMPLE`] or closer. Each
/// sample reads its `light` once; `shade` colors each stop across the band
/// from that light and the stop's share. A segment with no length, or with
/// no sample that `shows`, adds nothing.
fn ribbon<T: Copy>(
    mesh: &mut Mesh,
    [start, end]: [Pos2; 2],
    on_edge: [bool; 2],
    stops: &[(f32, f32)],
    light: impl Fn(Pos2) -> T,
    shows: impl Fn(T) -> bool,
    shade: impl Fn(T, f32) -> Color32,
) {
    let delta = end - start;
    let length = delta.length();
    if length < MIN_SEGMENT {
        return;
    }
    let intervals = (length / GLOW_SAMPLE).ceil() as usize;
    let tangent = delta / length;
    let normal = Vec2::new(-tangent.y, tangent.x);
    let samples: Vec<(Pos2, T)> = (0..=intervals)
        .map(|step| {
            let point = start + delta * (step as f32 / intervals as f32);
            (point, light(point))
        })
        .collect();
    let crosses = samples.iter().any(|&(_, light)| shows(light));
    if !crosses {
        return;
    }
    let first = mesh.vertices.len() as u32;
    for (step, (point, light)) in samples.into_iter().enumerate() {
        // An end on the row's top or bottom edge is cut along that edge, where
        // the next row's ribbon starts square to its own lane. A cut square to
        // a lane change would leave a notch without light at the joint. Such
        // a segment always runs down the row, so `normal.x` is never zero.
        let along_edge = (step == 0 && on_edge[0]) || (step == intervals && on_edge[1]);
        for &(offset, share) in stops {
            let across = if along_edge {
                Vec2::new(offset / normal.x, 0.0)
            } else {
                normal * offset
            };
            mesh.colored_vertex(point + across, shade(light, share));
        }
    }
    stitch(mesh, first, intervals as u32, stops.len() as u32, false);
}

/// Rings of `steps` vertices around `center`, each `base * scale` from it in
/// one color, and the bands between neighboring rings.
fn rings(mesh: &mut Mesh, center: Pos2, base: f32, steps: usize, rings: &[(f32, Color32)]) {
    let first = mesh.vertices.len() as u32;
    for &(scale, color) in rings {
        for step in 0..steps {
            let angle = step as f32 / steps as f32 * std::f32::consts::TAU;
            let (sin, cos) = angle.sin_cos();
            mesh.colored_vertex(center + Vec2::new(cos, sin) * base * scale, color);
        }
    }
    let bands = rings.len().saturating_sub(1) as u32;
    stitch(mesh, first, bands, steps as u32, true);
}

/// Two triangles for each pair of neighbors in `bands` + 1 rows of `width`
/// vertices from `first`, joining each row to the next. A `closed` row also
/// joins its last vertex to its first.
fn stitch(mesh: &mut Mesh, first: u32, bands: u32, width: u32, closed: bool) {
    let pairs = if closed {
        width
    } else {
        width.saturating_sub(1)
    };
    for band in 0..bands {
        let row = first + band * width;
        let next = row + width;
        for index in 0..pairs {
            let right = (index + 1) % width;
            mesh.add_triangle(row + index, next + index, row + right);
            mesh.add_triangle(row + right, next + index, next + right);
        }
    }
}

fn crest_color(lane: Color32, lobe: f32, share: f32) -> Color32 {
    let mix = (lobe * GLOW_CREST_WHITE).clamp(0.0, 1.0);
    let channel = |value: u8| -> u8 {
        let colored = f32::from(value);
        (colored + (255.0 - colored) * mix).round() as u8
    };
    let alpha = (lobe * f32::from(GLOW_CREST_ALPHA) * share)
        .round()
        .clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(
        channel(lane.r()),
        channel(lane.g()),
        channel(lane.b()),
        alpha,
    )
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use cthulhu_git::git::{GraphTrace, Person};

    use super::super::{LANE_MAX, LANE_MIN};
    use super::*;

    #[test]
    fn glow_alpha_holds_a_floor_and_a_crest_that_travels_down_the_branch() {
        let mut time = 0.0;
        while time < GLOW_PERIOD * 2.0 {
            let mut distance = 0.0;
            while distance <= GLOW_WAVELENGTH {
                let alpha = glow_alpha(time, distance);
                assert!(
                    (GLOW_ALPHA_BASE..=GLOW_ALPHA_PEAK).contains(&alpha),
                    "alpha {alpha} at time {time}, distance {distance}"
                );
                distance += 20.0;
            }
            time += 0.1;
        }

        assert_eq!(glow_alpha(0.0, 0.0), GLOW_ALPHA_PEAK);
        assert_eq!(glow_alpha(GLOW_PERIOD, GLOW_WAVELENGTH), GLOW_ALPHA_PEAK);
        // Half a period moves the crest half a wavelength down the branch.
        assert_eq!(
            glow_alpha(GLOW_PERIOD / 2.0, GLOW_WAVELENGTH / 2.0),
            GLOW_ALPHA_PEAK
        );

        // Half a wavelength is the far side of the wave. The tail sits on the
        // floor, or one step above it when the gaussian rounds up.
        let dim = glow_alpha(0.0, GLOW_WAVELENGTH / 2.0);
        assert!(
            (GLOW_ALPHA_BASE..=GLOW_ALPHA_BASE + 1).contains(&dim),
            "half a wavelength should be the floor, got {dim}"
        );
        let shoulder = glow_alpha(0.0, GLOW_SIGMA);
        assert!(
            dim < shoulder && shoulder < GLOW_ALPHA_PEAK,
            "the crest should fall off between the peak and the floor"
        );
    }

    #[test]
    fn crest_lobe_is_a_spark_that_travels_down_the_branch() {
        assert!((crest_lobe(0.0, 0.0) - 1.0).abs() < 1.0e-5);
        assert!(
            crest_lobe(0.0, GLOW_WAVELENGTH / 2.0) < 0.01,
            "half a wavelength should be dark"
        );
        assert!(
            (crest_lobe(GLOW_PERIOD / 2.0, GLOW_WAVELENGTH / 2.0) - 1.0).abs() < 1.0e-5,
            "after half a period the spark is half a wavelength further down"
        );
        // The same distance behind the spark is brighter than ahead of it.
        let ahead = crest_lobe(0.0, 36.0);
        let behind = crest_lobe(0.0, -36.0);
        assert!(
            behind > ahead && ahead > 0.0,
            "the tail should outlast the front, ahead {ahead}, behind {behind}"
        );
    }

    type Trace = (Option<usize>, Option<usize>, usize);
    type GlowRow = (&'static str, f32, f64, f32, [usize; 2], &'static [Trace]);
    const STRAIGHT: &[Trace] = &[(Some(0), Some(0), 0), (Some(1), None, 2)];
    const LANE_CHANGE: &[Trace] = &[(Some(1), Some(0), 0)];
    /// Into the dot and out to both parents, past another color's lane, and
    /// a trace with no length.
    const MERGE: &[Trace] = &[
        (Some(0), None, 0),
        (None, Some(0), 0),
        (None, Some(1), 0),
        (Some(2), Some(2), 3),
        (None, None, 0),
    ];
    const DOT: &[Trace] = &[(Some(1), None, 0), (None, Some(1), 0)];
    /// Rows lit on lane color 0, whose dot sits 140 points down the branch:
    /// (case, lane width, seconds, fade, dot lane and color, traces as from
    /// lane, to lane and color). At 0.7 s the crest is on the dot, at 0.425 s
    /// its front reaches only the upper half, at 2.3 s it is half a
    /// wavelength away. On 20-point lanes the aura is narrower than the halo;
    /// on the narrowest there is no room for it. Half lit is the dot halfway
    /// through its fade.
    const GLOW_ROWS: [GlowRow; 8] = [
        ("straight", LANE_MAX, 0.7, 1.0, [1, 2], STRAIGHT),
        ("lane change", LANE_MAX, 0.7, 1.0, [2, 2], LANE_CHANGE),
        ("merge", 20.0, 0.7, 1.0, [0, 0], MERGE),
        ("dot", LANE_MAX, 0.7, 1.0, [1, 0], DOT),
        ("narrow", LANE_MIN, 0.7, 1.0, [1, 0], DOT),
        ("crest edge", LANE_MAX, 0.425, 1.0, [1, 0], DOT),
        ("crest away", LANE_MAX, 2.3, 1.0, [1, 0], DOT),
        ("half lit", LANE_MAX, 0.7, 0.5, [1, 0], DOT),
    ];
    /// Per row above: the halo's and the crest's vertex and index counts,
    /// then a digest of each mesh's exact bits. One row per line, as the
    /// test prints them.
    #[rustfmt::skip]
    #[expect(
        clippy::unreadable_literal,
        reason = "the digests are pasted as the test prints them, with `{:#018x}`"
    )]
    const GOLDEN: [([[usize; 2]; 2], [u64; 2]); 8] = [
        ([[30, 120], [25, 96]], [0xd7e20f28027a9a35, 0x43f38e51d12d739a]), // straight
        ([[36, 150], [30, 120]], [0x96903933ab41dd26, 0x3de8a17a1344d847]), // lane change
        ([[108, 402], [86, 312]], [0xe4bc37ab4ec5b458, 0x3b0028a3706a8351]), // merge
        ([[84, 312], [66, 240]], [0x1aaa1a4a360d428d, 0xa97ffe770013a1c9]), // dot
        ([[36, 120], [66, 240]], [0x11281c45b3196845, 0xf7cad7d9de74f997]), // narrow
        ([[84, 312], [15, 48]], [0xb61e34c53fef13b9, 0x239961336da8b433]), // crest edge
        ([[84, 312], [0, 0]], [0x8a735e8ee3cdcab1, 0xcbf29ce484222325]), // crest away
        ([[84, 312], [66, 240]], [0x22a1d5b5c9f8f2ed, 0xc7b7a38f1a4a5066]), // half lit
    ];

    /// FNV-1a over each vertex's position, UV and color bits, then the indices.
    fn mesh_digest(mesh: &Mesh) -> u64 {
        let words = |vertex: &egui::epaint::Vertex| {
            let [x, y, u, v] = [vertex.pos.x, vertex.pos.y, vertex.uv.x, vertex.uv.y];
            let color = u32::from_le_bytes(vertex.color.to_array());
            [x, y, u, v].map(f32::to_bits).into_iter().chain([color])
        };
        (mesh.vertices.iter().flat_map(words))
            .chain(mesh.indices.iter().copied())
            .flat_map(u32::to_le_bytes)
            .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            })
    }

    /// The graph cell of a row lit on lane color 0 at `time` and `fade`, and
    /// the row with that dot and `traces`. It is the fourth row of 40 points,
    /// drawn at y 50, so its dot sits 140 points down the branch.
    fn lit_row(
        [lane, color]: [usize; 2],
        traces: &[Trace],
        time: f64,
        fade: f32,
    ) -> (Rect, GraphRow, LaneGlow) {
        let traces = traces
            .iter()
            .map(|&(from_lane, to_lane, color)| GraphTrace {
                from_lane,
                to_lane,
                color,
            });
        let row = GraphRow {
            oid: String::new(),
            summary: String::new(),
            author: Person::default(),
            co_authors: Vec::new(),
            branches: Vec::new(),
            commit_lane: lane,
            commit_color: color,
            traces: traces.collect(),
        };
        let graph = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(150.0, 40.0));
        let glow = LaneGlow {
            time,
            color: 0,
            origin: glow_origin(3, graph.height(), graph.top()),
            fade,
        };
        (graph, row, glow)
    }

    /// Every vertex, color and index of the lit lane's light at fixed times.
    /// The digests hold the exact bits of glibc's `expf` and `sinf`; another
    /// libm may round a last bit differently, so other systems check counts.
    #[test]
    fn lane_glow_meshes_match_the_golden() {
        let exact = cfg!(all(target_os = "linux", target_env = "gnu"));
        let (mut now, mut changed) = (String::new(), String::new());
        for ((case, lane_width, time, fade, dot, traces), golden) in
            GLOW_ROWS.into_iter().zip(GOLDEN)
        {
            let (graph, row, glow) = lit_row(dot, traces, time, fade);
            let color = Color32::from_rgb(64, 160, 224);
            let meshes = lane_glow(graph, &row, lane_width, glow, color);
            let meshes = [("halo", meshes.0), ("crest", meshes.1)];
            let counts = meshes
                .each_ref()
                .map(|(_, mesh)| [mesh.vertices.len(), mesh.indices.len()]);
            let digests = meshes.each_ref().map(|(_, mesh)| mesh_digest(mesh));
            let [halo, crest] = digests;
            let _ = writeln!(
                now,
                "({counts:?}, [{halo:#018x}, {crest:#018x}]), // {case}"
            );
            if counts == golden.0 && (!exact || digests == golden.1) {
                continue;
            }
            let _ = writeln!(changed, "\n{case}: counts {:?}, now {counts:?}", golden.0);
            for (name, mesh) in &meshes {
                for (index, vertex) in mesh.vertices.iter().enumerate() {
                    let (x, y, color) = (vertex.pos.x, vertex.pos.y, vertex.color.to_array());
                    let _ = writeln!(changed, "{name} {index}: ({x:?}, {y:?}) {color:?}");
                }
                let _ = writeln!(changed, "{name} indices: {:?}", mesh.indices);
            }
        }
        assert!(
            changed.is_empty(),
            "the glow changed:{changed}\nGOLDEN is now:\n{now}"
        );
    }

    /// The halo goes under the strokes and the dots, the crest over them. A
    /// trace with no length paints no stroke.
    #[test]
    fn paint_lanes_puts_the_halo_under_the_strokes_and_the_crest_on_top() {
        let palette = &crate::ui::theme::DEFAULT_THEME.palette;
        let (graph, row, glow) = lit_row([0, 0], MERGE, 0.7, 1.0);
        let (halo, crest) = lane_glow(graph, &row, 20.0, glow, palette.graph_color(0));
        let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
            let fill = Color32::BLACK;
            paint_lanes(ui.painter(), graph, &row, palette, 20.0, fill, &[glow]);
        });
        output.textures_delta.clear();
        let painted: Vec<&str> = (output.shapes.iter())
            .map(|clipped| match &clipped.shape {
                egui::Shape::Mesh(mesh) if **mesh == halo => "halo",
                egui::Shape::Mesh(mesh) if **mesh == crest => "crest",
                egui::Shape::LineSegment { .. } => "stroke",
                egui::Shape::Circle(_) => "dot",
                _ => "other",
            })
            .collect();
        let order = [
            "halo", "stroke", "stroke", "stroke", "stroke", "dot", "dot", "crest",
        ];
        assert_eq!(painted, order);
    }
}
