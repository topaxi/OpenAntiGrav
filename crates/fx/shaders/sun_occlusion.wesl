// The 2048-lineage sun flare's occlusion: one value per frame into a 1x1 float target, read by
// `sun_flare.wesl`. Omega (`mode` 0): the depth in a square round the sun weighted by `SunMask`,
// `stale + scale * mean(open * mask)`. 2048 (`mode` 1): the fraction of a disc's on-screen
// samples where the primitive passes a less-equal depth test, smoothed against the previous
// value. See `sun_flare.rs`.

struct Params {
    // The probe's centre in the attachment (pixels, y down) in xy, its half-extent in z, the
    // primitive's depth in w.
    probe: vec4<f32>,
    // The viewport `x, y, width, height`.
    viewport: vec4<f32>,
    // `mode`, `stale`, `scale`, `fresh` (1.0 when the view has no previous value).
    law: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var depth_tex: texture_2d<f32>;
@group(0) @binding(2) var mask: texture_2d<f32>;
@group(0) @binding(3) var previous: texture_2d<f32>;

// The sky and an empty pixel are drawn at depth 1.0.
const FAR: f32 = 0.99999;
const GRID: i32 = 32;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn inside(at: vec2<f32>) -> bool {
    let v = params.viewport;
    return at.x >= v.x && at.y >= v.y && at.x < v.x + v.z && at.y < v.y + v.w;
}

fn depth_at(at: vec2<f32>) -> f32 {
    return textureLoad(depth_tex, vec2<i32>(floor(at)), 0).x;
}

fn cone() -> f32 {
    var sum = 0.0;
    for (var j = 0; j < GRID; j++) {
        for (var i = 0; i < GRID; i++) {
            let cell = (vec2<f32>(f32(i), f32(j)) + 0.5) / f32(GRID);
            let at = params.probe.xy + (cell * 2.0 - 1.0) * params.probe.z;
            var open = 1.0;
            if (inside(at) && depth_at(at) < FAR) {
                open = 0.0;
            }
            sum += open * textureLoad(mask, vec2<i32>(i, j), 0).r;
        }
    }
    return params.law.y + params.law.z * sum / f32(GRID * GRID);
}

fn query() -> f32 {
    var passed = 0.0;
    var total = 0.0;
    for (var j = 0; j < GRID; j++) {
        for (var i = 0; i < GRID; i++) {
            let cell = (vec2<f32>(f32(i), f32(j)) + 0.5) / f32(GRID) * 2.0 - 1.0;
            if (dot(cell, cell) > 1.0) {
                continue;
            }
            let at = params.probe.xy + cell * params.probe.z;
            if (!inside(at)) {
                continue;
            }
            total += 1.0;
            if (params.probe.w <= depth_at(at)) {
                passed += 1.0;
            }
        }
    }
    var ratio = 0.0;
    if (total > 0.0) {
        ratio = passed / total;
    }
    if (params.law.w > 0.5) {
        return ratio;
    }
    let old = textureLoad(previous, vec2<i32>(0, 0), 0).x;
    // An instant drop, then 30 % of the way back per frame.
    if (ratio < old) {
        return ratio;
    }
    return 0.3 * ratio + 0.7 * old;
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    if (params.law.x < 0.5) {
        return vec4<f32>(cone(), 0.0, 0.0, 1.0);
    }
    return vec4<f32>(query(), 0.0, 0.0, 1.0);
}
