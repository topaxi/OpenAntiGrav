// Wipeout 2048's race post chain, the `wo_*` programs its executable registers
// (PostFx_RegisterPrograms, 0x8103d2ae) and runs in PostFx_RenderChain
// (0x810387b4), read off Vita3K's translation of each program -
// docs/ghidra/functions/vita-2048-eu-v104/exposure.md. Four passes and the
// exposure step, the original's own order: the gate into a quarter-resolution
// 8-bit target (wo_bloom_gate_fp), two diagonal blurs (wo_blur_fp), the
// composite (wo_composite_nocc_fp), then the step the CPU takes over the gate
// target's alpha (Exposure_AdaptFromReadback, 0x8103d148). The composite is
// drawn as the vignette mesh, not the full-screen triangle. `law.rs` is the same
// arithmetic in Rust; its tests hold this file to it.

import oag_shaders::fullscreen::{VertexOutput, fullscreen_triangle};

struct Params {
    // The drawn rectangle of the scene target (`post::sub_rectangle_at`).
    scene_offset: vec2<f32>,
    scene_scale: vec2<f32>,
    scene_max: vec2<f32>,
    // One texel of the scene target, in uv.
    scene_texel: vec2<f32>,
    // The drawn rectangle of the quarter targets, which start at their corner.
    quarter_scale: vec2<f32>,
    quarter_max: vec2<f32>,
    // One texel of a quarter target, in uv.
    quarter_texel: vec2<f32>,
    // The drawn rectangle of a quarter target, in pixels, for the readback.
    quarter_pixels: vec2<u32>,
    bloom_factor: f32,
    bloom_gate: f32,
    exposure_scale: f32,
    exposure_max: f32,
    exposure_speed: f32,
    // The scene blur's amount `a` (0x8151c6a0): 0 on a race frame.
    scene_blur: f32,
    // The share of the picture's columns and rows the drawn rectangle has (below 1 on the
    // axis a packed stereo eye halves): the taps' offsets are scaled by it, so the glow
    // reaches as far in the eye as in the whole picture. 1.0 otherwise.
    reach: vec2<f32>,
    // A Zone frame's program in `w`: 0 the race composite, 1 wo_composite_zone_fp with
    // `zoneEdgeColour` in `rgb`, 2 wo_composite_zone_hdfury_fp with `HDFuryUvScaleOffset` in `xy`.
    zone_edge: vec4<f32>,
    // `luminanceFactor`, which a Zone race's stage table authors.
    luminance: vec4<f32>,
    // The drawn rectangle of `alphaTex`, which starts at its corner.
    layer_scale: vec2<f32>,
    layer_max: vec2<f32>,
}

// One picture's exposure, kept from frame to frame.
struct State {
    exposure: f32,
    // 0 until the first frame has set the exposure straight to its target.
    primed: u32,
    // The last readback, `a`, for a test to read.
    readback: f32,
    _pad: f32,
}

// `luminanceFactor`, seeded at 0x816af030/0x816af040: the race composite's. The gate reads
// `params.luminance`, the same three numbers outside a Zone race.
const LUMINANCE: vec3<f32> = vec3<f32>(0.3, 0.59, 0.11);

@group(0) @binding(0) var source_tex: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> params: Params;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    return fullscreen_triangle(index);
}

// `vignetteTint`, `0x816aef08..0x816aef14`: the half4 `PostFx_RegisterPrograms` seeds.
const VIGNETTE_TINT: vec3<f32> = vec3<f32>(1.0, 1.0, 0.97);
// The vignette mesh `PostFx_RenderChain` draws the composite as (0x8103ae80..):
// 32 sectors of nine vertices, `A B C | B C D | C D E`, round clip-space
// `(0, VIGNETTE_CENTRE_Y)`. A is the centre, B and C the inner circle's two ends of the
// sector, D and E the outer circle's; `pos.w` is 0 on A, B and C and VIGNETTE_STRENGTH on D
// and E, and `wo_composite_vp` turns it into `t = vignetteTint * w`.
const VIGNETTE_CENTRE_Y: f32 = -0.885;
const VIGNETTE_INNER: f32 = 1.5;
const VIGNETTE_OUTER: f32 = 2.1500000953674316;
const VIGNETTE_STRENGTH: f32 = 1.0;
const VIGNETTE_SECTORS: u32 = 32u;
const TAU: f32 = 6.283185307179586;

struct VignetteOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // The mesh's `pos.w`, interpolated across the triangle.
    @location(1) w: f32,
}

@vertex
fn vs_vignette(@builtin(vertex_index) index: u32) -> VignetteOutput {
    let sector = index / 9u;
    let local = index % 9u;
    // C (local 2, 4, 6) and E (8) sit at the sector's far angle; A has no angle.
    let angle = (f32(sector) + f32(local % 2u == 0u && local != 0u)) * (TAU / f32(VIGNETTE_SECTORS));
    // 0 for A, 1 for B and C (the inner circle), 2 for D and E (the outer); the nine are
    // A B C, B C D, C D E.
    let outer = local == 5u || local >= 7u;
    let ring = select(select(1u, 2u, outer), 0u, local == 0u);
    let radius = f32(min(ring, 1u)) * VIGNETTE_INNER + f32(ring / 2u) * (VIGNETTE_OUTER - VIGNETTE_INNER);
    let clip = vec2<f32>(radius * sin(angle), VIGNETTE_CENTRE_Y + radius * cos(angle));
    var out: VignetteOutput;
    out.position = vec4<f32>(clip, 0.0, 1.0);
    // The picture's V runs down, clip-space Y up.
    out.uv = vec2<f32>(clip.x * 0.5 + 0.5, 0.5 - clip.y * 0.5);
    out.w = f32(ring / 2u) * VIGNETTE_STRENGTH;
    return out;
}

// A coordinate inside the drawn rectangle of the scene.
fn scene_uv(uv: vec2<f32>) -> vec2<f32> {
    return min(uv * params.scene_scale + params.scene_offset, params.scene_max);
}

// A gate tap kept inside the drawn rectangle of the scene, half a texel in from
// either edge, so a split view's glow never reads across the cut. At the
// frame's own edges it reads what the sampler's clamp would.
fn scene_tap(uv: vec2<f32>) -> vec2<f32> {
    return clamp(uv, params.scene_offset + params.scene_texel * 0.5, params.scene_max);
}

// A coordinate inside the drawn rectangle of a quarter target.
fn quarter_uv(uv: vec2<f32>) -> vec2<f32> {
    return min(uv * params.quarter_scale, params.quarter_max);
}

@group(1) @binding(0) var<storage, read> exposed: State;

// wo_bloom_gate_fp over the four taps wo_bloom_gate_vp places one scene texel
// out on each diagonal (`offset0..3` = (+-1/w, +-1/h)): the taps' summed colour
// `s`, their mean luminance `Lg`, and
//   rgb = (E * clamp(Lg - Gate, 0, 1))^2 * s,   alpha = Lg * 0.25
// (`exposure = half2(E, Gate)`; the 0.25 is the program's literal 0x3400).
@fragment
fn fs_gate(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = scene_uv(in.uv);
    let d = params.scene_texel * params.reach;
    let s = textureSampleLevel(source_tex, source_sampler, scene_tap(uv + vec2<f32>(-d.x, -d.y)), 0.0).rgb
        + textureSampleLevel(source_tex, source_sampler, scene_tap(uv + vec2<f32>(d.x, -d.y)), 0.0).rgb
        + textureSampleLevel(source_tex, source_sampler, scene_tap(uv + vec2<f32>(-d.x, d.y)), 0.0).rgb
        + textureSampleLevel(source_tex, source_sampler, scene_tap(uv + d), 0.0).rgb;
    let lg = dot(s, params.luminance.xyz * 0.25);
    let k = exposed.exposure * clamp(lg - params.bloom_gate, 0.0, 1.0);
    return vec4<f32>(k * k * s, lg * 0.25);
}

// wo_blur_fp over wo_blur_vp's six taps at +-1, +-3 and +-5 `offset`s, where
// `offset` is half a quarter-target texel along one diagonal: weights 1.0,
// 0.7998 and 0.5 a pair (the program's halves 0x3c00, 0x3a66, 0x3800), the sum
// times 0.21704 (0x32f2, 1 / 4.6), alpha 0.
fn blur(uv: vec2<f32>, direction: vec2<f32>) -> vec4<f32> {
    let step = direction * params.quarter_texel * 0.5 * params.reach;
    let at = quarter_uv(uv);
    var sum = vec3<f32>(0.0);
    let weights = array<f32, 3>(1.0, 0.7998046875, 0.5);
    for (var k = 0u; k < 3u; k = k + 1u) {
        let reach = step * f32(2u * k + 1u);
        let pair = textureSampleLevel(source_tex, source_sampler, min(at - reach, params.quarter_max), 0.0).rgb
            + textureSampleLevel(source_tex, source_sampler, min(at + reach, params.quarter_max), 0.0).rgb;
        sum = sum + pair * weights[k];
    }
    return vec4<f32>(sum * 0.217041015625, 0.0);
}

// The first blur: `offset = (0.5/w, 0.5/h)`.
@fragment
fn fs_blur_first(in: VertexOutput) -> @location(0) vec4<f32> {
    return blur(in.uv, vec2<f32>(1.0, 1.0));
}

// The second, over the first's output: `offset = (-0.5/w, 0.5/h)`.
@fragment
fn fs_blur_second(in: VertexOutput) -> @location(0) vec4<f32> {
    return blur(in.uv, vec2<f32>(-1.0, 1.0));
}

@group(2) @binding(0) var bloom_tex: texture_2d<f32>;
// The original's `alphaTex`, the half-resolution premultiplied target the shockwave rings are
// drawn into (`wo_rings.wesl`). Bound only on a frame that has one.
@group(3) @binding(0) var layer_tex: texture_2d<f32>;

// No ring this frame: `alphaTex` is empty, so `c = main`.
@fragment
fn fs_composite(in: VignetteOutput) -> @location(0) vec4<f32> {
    return composite(in, vec4<f32>(0.0));
}

@fragment
fn fs_composite_layered(in: VignetteOutput) -> @location(0) vec4<f32> {
    let uv = min(in.uv * params.layer_scale, params.layer_max);
    return composite(in, textureSampleLevel(layer_tex, source_sampler, uv, 0.0));
}

// wo_composite_nocc_fp:
//   c = alpha.rgb + (1 - alpha.a) * main,  e = E * c,  L = dot(e, LUMINANCE),
//   out = sqrt(e * L / (1 + L) + BloomFactor * bloom) * v + screenTint
// with the tint at 0, which is unread (exposure.md, "Open"). `v = 1 - t * t` per channel,
// `t = vignetteTint * w` from the mesh (`vs_vignette`).
fn composite(in: VignetteOutput, layer: vec4<f32>) -> vec4<f32> {
    if params.zone_edge.w > 1.5 {
        return vec4<f32>(zone_hd_composite(in.uv, layer), 1.0);
    }
    if params.zone_edge.w > 0.5 {
        return vec4<f32>(zone_composite(in.uv, layer), 1.0);
    }
    let main = layer.rgb + (1.0 - layer.a) * textureSampleLevel(source_tex, source_sampler, scene_uv(in.uv), 0.0).rgb;
    let bloom = textureSampleLevel(bloom_tex, source_sampler, quarter_uv(in.uv), 0.0).rgb;
    let e = exposed.exposure * max(main, vec3<f32>(0.0));
    let l = dot(e, LUMINANCE);
    let t = VIGNETTE_TINT * in.w;
    let v = vec3<f32>(1.0) - t * t;
    return vec4<f32>(sqrt(e * l / (1.0 + l) + params.bloom_factor * bloom) * v, 1.0);
}

// wo_composite_zone_vp's two taps, one Vita pixel right and one below, and
// wo_composite_zone_fp's bias on the edge strength (`law::ZONE_EDGE_*`).
const ZONE_EDGE_TAPS: vec2<f32> = vec2<f32>(0.00104141235, 0.00183868408);
const ZONE_EDGE_BIAS: f32 = -0.0999755859375;
const ZONE_RING: f32 = 0.75;

// wo_composite_zone_fp, for a Zone race on one of 2048's own circuits
// (docs/rendering/2048-zone-composite.md): the scene holds display values there, so there is no
// exposure, tone curve, root or vignette. An outline in the edge colour, the bloom, then the
// channels rotated towards the corners:
//   e = clamp(sum(|right - main| + |below - main|) * zoneEdgeColour + bias, 0, 1)
//   c = main + e + BloomFactor * bloom,   out = mix(c, c.yzx, w * w) + screenTint
// `w` is the mesh's third texture coordinate, a fan from 0 at the centre to 0.75 at the middle
// of an edge, and the tint reads 0 live. `alphaTex` lies over the scene and its outline:
// `(1 - alpha.a) * (main + e) + alpha.rgb` in their place.
fn zone_composite(uv: vec2<f32>, layer: vec4<f32>) -> vec3<f32> {
    let main = textureSampleLevel(source_tex, source_sampler, scene_uv(uv), 0.0).rgb;
    let right = textureSampleLevel(source_tex, source_sampler, scene_uv(uv + vec2<f32>(ZONE_EDGE_TAPS.x, 0.0)), 0.0).rgb;
    let below = textureSampleLevel(source_tex, source_sampler, scene_uv(uv + vec2<f32>(0.0, ZONE_EDGE_TAPS.y)), 0.0).rgb;
    let bloom = textureSampleLevel(bloom_tex, source_sampler, quarter_uv(uv), 0.0).rgb;
    let strength = dot(abs(right - main) + abs(below - main), vec3<f32>(1.0));
    let edge = clamp(strength * params.zone_edge.rgb + ZONE_EDGE_BIAS, vec3<f32>(0.0), vec3<f32>(1.0));
    let c = (1.0 - layer.a) * (main + edge) + layer.rgb + params.bloom_factor * bloom;
    let clip = uv * 2.0 - 1.0;
    return mix(c, c.yzx, ZONE_RING * ZONE_RING * dot(clip, clip));
}

// wo_composite_zone_hdfury_fp, for a Zone race on a circuit ported from HD. The scene holds
// what a race's does, and the program takes the root with no exposure, tone curve or vignette:
//   base = alpha.rgb + (1 - alpha.a) * main
//   out = sqrt(base + w * w * (second * base - base) + screenTint) + BloomFactor * bloom
// `second` is the scene at the pixel's UV scaled about the frame's centre
// (wo_composite_zone_hdfury_vp), `w` the mesh's third texture coordinate as above, and the tint
// 0 in a race.
fn zone_hd_composite(uv: vec2<f32>, layer: vec4<f32>) -> vec3<f32> {
    let main = textureSampleLevel(source_tex, source_sampler, scene_uv(uv), 0.0).rgb;
    let base = layer.rgb + (1.0 - layer.a) * main;
    let at = (uv - 0.5) * params.zone_edge.xy + 0.5;
    let second = textureSampleLevel(source_tex, source_sampler, scene_tap(scene_uv(at)), 0.0).rgb;
    let bloom = textureSampleLevel(bloom_tex, source_sampler, quarter_uv(uv), 0.0).rgb;
    let clip = uv * 2.0 - 1.0;
    let lit = base + ZONE_RING * ZONE_RING * dot(clip, clip) * (second * base - base);
    return sqrt(max(lit, vec3<f32>(0.0))) + params.bloom_factor * bloom;
}

// The scene blur (`PostFx_SceneBlur`, 0x8103b632, what a 2048 pause screen's `<SceneBlur>`
// switches on; docs/ghidra/functions/vita-2048-eu-v104/scene-blur.md) reads the finished
// picture back, held in a target laid out as the scene target is. wo_blur_ds_fp over the four
// taps wo_bloom_gate_vp places one texel out on each diagonal, with the gate's offsets:
// their mean (the program's literal 0x3400), squared back to linear.
@fragment
fn fs_downsample(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = scene_uv(in.uv);
    let d = params.scene_texel * params.reach;
    let s = textureSampleLevel(source_tex, source_sampler, scene_tap(uv + vec2<f32>(-d.x, -d.y)), 0.0).rgb
        + textureSampleLevel(source_tex, source_sampler, scene_tap(uv + vec2<f32>(d.x, -d.y)), 0.0).rgb
        + textureSampleLevel(source_tex, source_sampler, scene_tap(uv + vec2<f32>(-d.x, d.y)), 0.0).rgb
        + textureSampleLevel(source_tex, source_sampler, scene_tap(uv + d), 0.0).rgb;
    let mean = s * 0.25;
    return vec4<f32>(mean * mean, 1.0);
}

// wo_composite_notonemap_fp as the scene blur binds it, over a full-screen quad whose `pos.w`
// is 0 (no vignette of its own: the held picture already carries the race's):
// `bloomFactor = (a, 1 - a, 0, 0)`, `accumFactor` 0, the screen tint at 0 (unread, as in
// fs_composite), so `out = sqrt((1 - a) * main^2 + a * blur)`.
@fragment
fn fs_scene_blur(in: VertexOutput) -> @location(0) vec4<f32> {
    let main = textureSampleLevel(source_tex, source_sampler, scene_uv(in.uv), 0.0).rgb;
    let blurred = textureSampleLevel(bloom_tex, source_sampler, quarter_uv(in.uv), 0.0).rgb;
    let a = params.scene_blur;
    return vec4<f32>(sqrt(max((1.0 - a) * main * main + a * blurred, vec3<f32>(0.0))), 1.0);
}

@group(1) @binding(0) var<storage, read_write> state: State;

const READBACK_LANES: u32 = 256u;

var<workgroup> partial: array<u32, 256>;

// One sampled pixel's alpha byte, or 0 past the end of the sample grid.
fn readback_byte(i: u32, n: u32, columns: u32) -> u32 {
    if i >= n {
        return 0u;
    }
    let at = vec2<u32>(i % columns, i / columns) * 4u;
    return u32(round(textureLoad(source_tex, at, 0).a * 255.0));
}

// The mean of every fourth pixel of every fourth row of the gate target's alpha
// byte, times 1/64 (0x3c800000), as Exposure_AdaptFromReadback reads it. The
// sampled grid is flattened and dealt to 256 invocations, four independent
// loads in flight per step, then summed in a tree. Every sum is a whole number
// held in a `u32`, so the order of the additions cannot change the mean.
fn readback(lane: u32) -> f32 {
    let columns = (params.quarter_pixels.x + 3u) / 4u;
    let rows = (params.quarter_pixels.y + 3u) / 4u;
    let n = columns * rows;
    var sum = vec4<u32>(0u);
    for (var i = lane; i < n; i = i + 4u * READBACK_LANES) {
        sum = sum + vec4<u32>(
            readback_byte(i, n, columns),
            readback_byte(i + READBACK_LANES, n, columns),
            readback_byte(i + 2u * READBACK_LANES, n, columns),
            readback_byte(i + 3u * READBACK_LANES, n, columns),
        );
    }
    partial[lane] = sum.x + sum.y + sum.z + sum.w;
    workgroupBarrier();
    for (var stride = READBACK_LANES / 2u; stride > 0u; stride = stride / 2u) {
        if lane < stride {
            partial[lane] = partial[lane] + partial[lane + stride];
        }
        workgroupBarrier();
    }
    return f32(partial[0]) / max(f32(n), 1.0) * (1.0 / 64.0);
}

// Exposure_AdaptFromReadback: above a readback of 0.01,
// `E += (ExposureScale / a - E) * ExposureSpeed`, then `E = min(E, ExposureMax)`.
// Once a frame, not scaled by the frame's length.
@compute @workgroup_size(256)
fn cs_adapt(@builtin(local_invocation_index) lane: u32) {
    let a = readback(lane);
    if lane != 0u {
        return;
    }
    state.readback = a;
    if a > 0.01 {
        let e = state.exposure + (params.exposure_scale / a - state.exposure) * params.exposure_speed;
        state.exposure = min(e, params.exposure_max);
    }
}

// The first frame's exposure, set straight to the step's fixed point
// `min(ExposureScale / a, ExposureMax)` rather than walked there from the reset
// value: a single captured frame would otherwise show an exposure no player
// sees once the race is a second old. Chosen, not measured.
@compute @workgroup_size(256)
fn cs_prime(@builtin(local_invocation_index) lane: u32) {
    let a = readback(lane);
    if lane != 0u {
        return;
    }
    state.readback = a;
    if a > 0.01 {
        state.exposure = min(params.exposure_scale / a, params.exposure_max);
    }
    state.primed = 1u;
}
