// The light of the branch that is lit in the history graph. Each pixel of the
// Graph column measures how far the nearest stroke of the branch is, so the
// light has no seam between rows and no fold inside a curve. It is added to
// what is already drawn: it spills over the other lanes without hiding them.
//
// Distances are in points. `src/ui/branch_glow.rs` fills the uniform.

const ROWS: u32 = 128u;
const SEGMENTS: u32 = 768u;

struct Glow {
    // Red, green and blue, as the theme writes them. 1 in the last one when
    // the window's framebuffer wants linear colors.
    color: vec4<f32>,
    // Pixels in a point, top of the first row, height of a row, how many rows.
    table: vec4<f32>,
    // Height of the commit that was clicked, how far from it the light has
    // got, how much of a cycle the pulse has traveled, radius of a dot.
    light: vec4<f32>,
    // For each row: x of its commit, what the commit is to the branch (0 not
    // on it, 1 on it, 2 where it left or was merged), first segment, and the
    // one after the last.
    rows: array<vec4<f32>, ROWS>,
    // From x, y to x, y.
    segments: array<vec4<f32>, SEGMENTS>,
}

@group(0) @binding(0) var<uniform> glow: Glow;

// Where the light ends. A pixel looks at the rows next to its own, so it
// cannot be more than the height of a row.
const REACH: f32 = 18.0;
// Half of `LANE_STROKE`, in `src/ui/history.rs`.
const HALF_STROKE: f32 = 1.5;
// From one pulse to the next.
const WAVELENGTH: f32 = 560.0;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // One triangle that covers the whole column.
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn bell(distance: f32, width: f32) -> f32 {
    let share = distance / width;
    return exp(-share * share);
}

// The pulse at a height: 1 at its head, which climbs from where the branch
// left to where it was merged, and a long tail under it.
fn pulse(y: f32) -> f32 {
    let behind = fract((y - glow.light.x) / WAVELENGTH + glow.light.z) * WAVELENGTH;
    return max(exp(-behind / 95.0), bell(WAVELENGTH - behind, 16.0));
}

// How much of the light has got to a height, on its way from the commit that
// was clicked to both ends, and the flash that opens the way.
fn arrived(y: f32) -> vec2<f32> {
    let ahead = abs(y - glow.light.x) - glow.light.y;
    return vec2<f32>(1.0 - smoothstep(-70.0, 0.0, ahead), bell(ahead + 24.0, 34.0));
}

fn nearest_on(segment: vec4<f32>, at: vec2<f32>) -> vec2<f32> {
    let along = segment.zw - segment.xy;
    let share = clamp(dot(at - segment.xy, along) / max(dot(along, along), 1e-6), 0.0, 1.0);
    return segment.xy + along * share;
}

// The color of the branch with most of its white taken out: a pastel light on
// a dark background looks like milk.
fn vivid(color: vec3<f32>) -> vec3<f32> {
    let top = max(color.r, max(color.g, color.b));
    let pure = color - 0.45 * min(color.r, min(color.g, color.b));
    return pure * top / max(max(pure.r, max(pure.g, pure.b)), 1e-3);
}

@fragment
fn fs_main(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let at = pixel.xy / glow.table.x;
    let count = i32(glow.table.w);
    let row = i32(floor((at.y - glow.table.y) / glow.table.z));
    let radius = glow.light.w;

    // How far the pixel is from the middle of a stroke, and from the outline
    // of the whole branch, strokes and dots. The light follows the outline,
    // so it is as wide around a dot as along a stroke.
    var stroke = REACH;
    var outline = REACH;
    // 0 on a dot of the branch: strokes end under it.
    var open = 1.0;
    var rings = 0.0;
    var white = 0.0;
    for (var index = max(row - 1, 0); index <= min(row + 1, count - 1); index++) {
        let entry = glow.rows[index];
        for (var i = i32(entry.z); i < i32(entry.w); i++) {
            stroke = min(stroke, length(at - nearest_on(glow.segments[i], at)));
        }
        if entry.y < 0.5 {
            continue;
        }
        let center = vec2<f32>(entry.x, glow.table.y + (f32(index) + 0.5) * glow.table.z);
        let away = length(at - center);
        open *= smoothstep(radius - 0.5, radius + 0.5, away);
        outline = min(outline, away - radius);
        let there = arrived(center.y);
        let beat = pulse(center.y);
        if entry.y < 1.5 {
            // A commit of the branch: a bright rim tells it from the stroke,
            // which has the same color, and the pulse lights it inside.
            white += there.x * 0.9 * bell(away - radius, 0.9);
            white += (there.x * 0.25 * beat + 0.3 * there.y)
                * (1.0 - smoothstep(radius - 0.5, radius + 0.5, away));
        } else {
            // Where it left or was merged: a ring that touches the dot, and a
            // wave that leaves it when the pulse goes by.
            let ring = radius + 1.2;
            rings += there.x * 1.6 * bell(away - ring, 1.2);
            rings += there.x * beat * smoothstep(0.0, 0.3, beat) * 0.5
                * bell(away - ring - (1.0 - beat) * 7.0, 0.9);
        }
    }

    outline = min(outline, stroke - HALF_STROKE);
    let off_stroke = smoothstep(HALF_STROKE - 0.5, HALF_STROKE + 0.5, stroke);
    let there = arrived(at.y);
    let beat = pulse(at.y);
    // The stroke already has the color of the branch, so the light starts at
    // its edge, and weaker than it: that step is what keeps the edge sharp.
    let beside = smoothstep(-0.5, 0.5, outline) * open;
    let edge = 1.0 - smoothstep(REACH * 0.4, REACH, outline);
    // Strong at the branch and gone a few points away. What is left farther out
    // is faint: a strong haze hides the branch in fog.
    let outside = max(outline, 0.0);
    let hug = (0.55 + 0.55 * beat) * exp(-outside / 2.2) + (0.34 + 0.3 * beat) * bell(outside, 4.5);
    let haze = (0.04 + 0.05 * beat) * exp(-outside / 9.0);
    let halo = (there.x * (hug + haze) + there.y * 0.5 * exp(-outside / 3.0)) * edge * beside;
    // The stroke is hot inside, and the head of the pulse is a spark in it.
    white += (there.x * (0.13 + 0.65 * beat) + there.y * 0.4) * bell(stroke, 1.1) * open;

    // Rolls off instead of clipping, so a bright spot keeps its hue.
    var rgb = 1.0 - exp(-(vivid(glow.color.rgb) * (halo + rings * off_stroke) + vec3<f32>(white)));
    if glow.color.a > 0.5 {
        rgb = pow(rgb, vec3<f32>(2.2));
    }
    // No opacity: the blend adds the color to what is there.
    return vec4<f32>(rgb, 0.0);
}
