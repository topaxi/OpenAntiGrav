// The 2048-lineage sun flare's occlusion: one value per frame into a 1x1 float target, read by
// `sun_flare.wesl`. Omega (`mode` 0): the depth in a square round the sun weighted by `SunMask`,
// `stale + scale * mean(open * mask)`. 2048 (`mode` 1): the fraction of a disc's on-screen
// samples where the primitive passes a less-equal depth test, smoothed against the previous
// value. See `sun_flare.rs`.
//
// The target is 9 texels wide: texel 0 is the sun, texel `1 + slot` the visible fraction of that
// craft's engine-flare sprite, the share of a sphere's picture where its near face passes a
// less-equal depth test (2048's `VisQuery_GetRatio`, read here on the frame it is drawn;
// `docs/ghidra/functions/vita-2048-eu-v104/engine-flare.md`, "The query's primitive").

struct Params {
    // The probe's centre in the attachment (pixels, y down) in xy, its half-extent in z, the
    // primitive's depth in w.
    probe: vec4<f32>,
    // The viewport `x, y, width, height`.
    viewport: vec4<f32>,
    // `mode`, `stale`, `scale`, `fresh` (1.0 when the view has no previous value).
    law: vec4<f32>,
    // The projection's `m00, m11, m20, m21`: view space to normalised device coordinates.
    lens: vec4<f32>,
    // The projection's `m22, m32`: view space to depth. z is the sun probe's half-width over
    // its half-height in attachment pixels (`Placement::squeeze`).
    depth_row: vec4<f32>,
    // One sphere per craft slot: view-space centre, radius in w (0 for a craft with no sprite).
    spheres: array<vec4<f32>, 8>,
    // The part of the frame each spans, `x0, y0, x1, y1` in normalised device coordinates.
    bounds: array<vec4<f32>, 8>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var depth_tex: texture_2d<f32>;
@group(0) @binding(2) var mask: texture_2d<f32>;
@group(0) @binding(3) var previous: texture_2d<f32>;

// The sky and an empty pixel are drawn at depth 1.0.
const FAR: f32 = 0.99999;
const GRID: i32 = 32;
// A sphere's grid, about 200 rays in its picture. Coarser than the sun's because this loop runs
// after the sun's in the same wave, so its length is added to the pass.
const SPHERE_GRID: i32 = 16;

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

// The sun probe's half-extent per axis in attachment pixels, from its half-height.
fn extent(half_height: f32) -> vec2<f32> {
    return vec2<f32>(half_height * params.depth_row.z, half_height);
}

fn cone() -> f32 {
    var sum = 0.0;
    for (var j = 0; j < GRID; j++) {
        for (var i = 0; i < GRID; i++) {
            let cell = (vec2<f32>(f32(i), f32(j)) + 0.5) / f32(GRID);
            let at = params.probe.xy + (cell * 2.0 - 1.0) * extent(params.probe.z);
            var open = 0.0;
            if (inside(at) && depth_at(at) >= FAR) {
                open = 1.0;
            }
            sum += open * textureLoad(mask, vec2<i32>(i, j), 0).r;
        }
    }
    return params.law.y + params.law.z * sum / f32(GRID * GRID);
}

// The fraction of the disc's on-screen samples that the probe's depth passes.
fn disc(probe: vec4<f32>) -> f32 {
    var passed = 0.0;
    var total = 0.0;
    for (var j = 0; j < GRID; j++) {
        for (var i = 0; i < GRID; i++) {
            let cell = (vec2<f32>(f32(i), f32(j)) + 0.5) / f32(GRID) * 2.0 - 1.0;
            if (dot(cell, cell) > 1.0) {
                continue;
            }
            let at = probe.xy + cell * extent(probe.z);
            total += 1.0;
            if (inside(at) && probe.w <= depth_at(at)) {
                passed += 1.0;
            }
        }
    }
    if (total > 0.0) {
        return passed / total;
    }
    return 0.0;
}

// The share of the sphere's on-screen picture whose near face is not behind the scene. The grid
// spans the sphere, not the pixels, so the share does not depend on the target's size.
fn sphere(slot: i32) -> f32 {
    let ball = params.spheres[slot];
    let span = params.bounds[slot];
    let v = params.viewport;
    var passed = 0.0;
    var total = 0.0;
    for (var j = 0; j < SPHERE_GRID; j++) {
        for (var i = 0; i < SPHERE_GRID; i++) {
            let cell = (vec2<f32>(f32(i), f32(j)) + 0.5) / f32(SPHERE_GRID);
            let ndc = mix(span.xy, span.zw, cell);
            let ray = vec3<f32>((ndc + params.lens.zw) / params.lens.xy, -1.0);
            // The ray's closest approach to the centre, then back to the near face.
            let along = dot(ray, ball.xyz) / dot(ray, ray);
            let miss = ball.xyz - ray * along;
            let room = ball.w * ball.w - dot(miss, miss);
            if (room <= 0.0) {
                continue;
            }
            let distance = along - sqrt(room / dot(ray, ray));
            if (distance <= 0.0) {
                continue;
            }
            let depth = params.depth_row.y / distance - params.depth_row.x;
            if (depth < 0.0) {
                continue;
            }
            total += 1.0;
            let at = v.xy + vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * v.zw;
            if (depth <= depth_at(min(at, v.xy + v.zw - 0.5))) {
                passed += 1.0;
            }
        }
    }
    if (total > 0.0) {
        return passed / total;
    }
    return 0.0;
}

fn query() -> f32 {
    let ratio = disc(params.probe);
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
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let texel = i32(frag.x);
    if (texel > 0) {
        if (params.spheres[texel - 1].w <= 0.0) {
            return vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }
        return vec4<f32>(sphere(texel - 1), 0.0, 0.0, 1.0);
    }
    if (params.law.x < 0.5) {
        return vec4<f32>(cone(), 0.0, 0.0, 1.0);
    }
    return vec4<f32>(query(), 0.0, 0.0, 1.0);
}
