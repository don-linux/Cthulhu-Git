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
const REACH: f32 = 32.0;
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

@fragment
fn fs_main(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let at = pixel.xy / glow.table.x;
    let count = i32(glow.table.w);
    let row = i32(floor((at.y - glow.table.y) / glow.table.z));

    var distance = REACH;
    var nearest = at;
    var dots = 0.0;
    // 0 on a dot of the branch: strokes end under it, and it has its own light.
    var open = 1.0;
    var white = 0.0;
    for (var index = max(row - 1, 0); index <= min(row + 1, count - 1); index++) {
        let entry = glow.rows[index];
        for (var i = i32(entry.z); i < i32(entry.w); i++) {
            let point = nearest_on(glow.segments[i], at);
            let away = length(at - point);
            if away < distance {
                distance = away;
                nearest = point;
            }
        }
        if entry.y < 0.5 {
            continue;
        }
        let center = vec2<f32>(entry.x, glow.table.y + (f32(index) + 0.5) * glow.table.z);
        let away = length(at - center);
        let radius = glow.light.w;
        open *= smoothstep(radius - 1.5, radius + 0.5, away);
        let there = arrived(center.y);
        let beat = pulse(center.y);
        if entry.y < 1.5 {
            // A commit of the branch: an aura, and a lamp the pulse turns up.
            let outside = max(away - radius + 2.0, 0.0);
            dots += there.x * (0.34 + 0.6 * beat) * bell(outside, 7.0)
                * smoothstep(radius * 0.45, radius, away);
            white += there.x * (0.06 + 0.5 * beat + 0.4 * there.y) * bell(away, radius * 0.5);
        } else {
            // Where it left or was merged: a ring, and a wave that leaves it
            // when the pulse goes by.
            let ring = radius + 2.2;
            dots += there.x * (0.85 + 0.6 * beat) * bell(away - ring, 1.15);
            dots += there.x * (0.30 + 0.35 * beat) * bell(max(away - ring, 0.0), 6.5)
                * smoothstep(radius - 2.0, ring, away);
            let wave = ring + (1.0 - beat) * 13.0;
            dots += there.x * beat * (1.0 - smoothstep(0.75, 1.0, 1.0 - beat)) * 0.55
                * bell(away - wave, 1.6);
        }
    }

    let there = arrived(nearest.y);
    let beat = pulse(nearest.y);
    let edge = 1.0 - smoothstep(REACH * 0.45, REACH, distance);
    // The stroke already has the color of the branch: more of it there would
    // only wash it out. The light is what comes out of its sides.
    let beside = smoothstep(0.6, 2.6, distance) * open;
    let body = (0.52 + 0.55 * beat) * bell(distance, 5.2) * beside;
    let haze = (0.36 + 0.34 * beat) * exp(-distance / 11.0) * edge * beside;
    let light = there.x * (body + haze) + there.y * 0.7 * bell(distance, 7.0) * beside + dots;
    white += (there.x * (0.05 + 0.55 * beat) + there.y * 0.5) * bell(distance, 1.2) * open;

    // Rolls off instead of clipping, so a bright spot keeps its hue.
    var rgb = 1.0 - exp(-(glow.color.rgb * light + vec3<f32>(white)));
    // Breaks up the bands that eight bits make in a slow falloff.
    let noise = fract(52.9829189 * fract(dot(pixel.xy, vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    rgb = max(rgb + noise / 255.0, vec3<f32>(0.0));
    if glow.color.a > 0.5 {
        rgb = pow(rgb, vec3<f32>(2.2));
    }
    // No opacity: the blend adds the color to what is there.
    return vec4<f32>(rgb, 0.0);
}
