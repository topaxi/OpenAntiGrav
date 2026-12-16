// The wake of 2048's own craft: `TurbulenceTrail_vp` and `_fp`, read instruction by instruction
// (docs/ghidra/functions/vita-2048-eu-v104/exhaust.md, "The turbulence trail").
//
// It redraws the scene it covers. `scene_tex` is a copy of the scene as it stood before the wakes,
// and the target still holds it, so the blend replaces what the strip covers by the bent picture.

struct Params {
    view_projection: mat4x4<f32>,
    // The view's rectangle in the target: origin, then size.
    viewport: vec4<f32>,
    // The camera's near plane, in x.
    lens: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var scene_tex: texture_2d<f32>;
@group(0) @binding(2) var scene_sampler: sampler;
@group(0) @binding(3) var depth_tex: texture_2d<f32>;

// `depth_scalar`: the near fade per unit, the soft edge's gain, and its floor.
const NEAR_FADE: f32 = 0.2;
const SOFT_GAIN: f32 = 10.0;
const SOFT_FLOOR: f32 = 0.06;

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) centre: vec4<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) glow: vec2<f32>,
};

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) centre: vec3<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) glow: vec2<f32>,
) -> VertexOutput {
    var out: VertexOutput;
    out.clip = params.view_projection * vec4<f32>(position, 1.0);
    out.centre = params.view_projection * vec4<f32>(centre, 1.0);
    out.colour = colour;
    out.glow = glow;
    return out;
}

fn eased(a: f32) -> f32 {
    let rest = 1.0 - a;
    return 1.0 - rest * rest * rest * rest;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let pixel = in.clip.xy;
    let behind = textureLoad(depth_tex, vec2<i32>(pixel), 0).r;
    // The fragment stage's `clip.w` is the reciprocal of the view depth.
    let depth = 1.0 / in.clip.w;
    let near = clamp(NEAR_FADE * (depth - params.lens.x), 0.0, 1.0);
    // All that hides the wake: the original's draw has no depth test, and the floor lets a part
    // just under the hull show through it.
    let soft = clamp(SOFT_GAIN * ((behind - in.clip.z) * depth + SOFT_FLOOR), 0.0, 1.0);
    let bend = eased(in.colour.a);
    let bent_cover = near * bend;
    let glow_cover = near * eased(in.glow.y);

    let size = vec2<f32>(textureDimensions(scene_tex));
    let ndc = in.centre.xy / in.centre.w;
    let unit = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let line = params.viewport.xy + unit * params.viewport.zw;
    let low = params.viewport.xy + vec2<f32>(0.5);
    let high = params.viewport.xy + params.viewport.zw - vec2<f32>(0.5);
    let at = clamp(mix(line, pixel, bend), low, high) / size;
    let scene = textureSampleLevel(scene_tex, scene_sampler, at, 0.0).rgb;

    let rgb = in.colour.rgb * scene * bent_cover + vec3<f32>(in.glow.x * glow_cover);
    return vec4<f32>(rgb * soft, bent_cover * soft);
}

// The copy the wakes read the scene from.
@vertex
fn vs_copy(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_copy(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(scene_tex, vec2<i32>(position.xy), 0);
}
