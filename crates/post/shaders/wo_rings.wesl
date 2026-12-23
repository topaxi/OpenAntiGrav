// Wipeout 2048's shockwave rings, `Shockwave_vp` and `Shockwave_fp` read off the executable
// (docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md, "The shockwave ring").
// Each ring is four circles of 32 points, square to the view, that shows the scene twice, each
// time from a place pushed along the ring's own radius. Drawn into the composite's `alphaTex`.
//
// HD / Fury's vertex program is the same law, so `oag_post::hd_rings` shares `vs_ring` and takes
// `fs_ring_hd` (docs/ghidra/functions/ps3-hdfury-eu/plasma.md, "The program and where it draws").

import oag_shaders::colour::{srgb_decode, srgb_encode};

// `wo_composite::rings` sizes its buffer by these two.
const MAX_RINGS: u32 = 24u;
const SEGMENTS: u32 = 32u;

struct Ring {
    // The centre in view space, and `depthBias`.
    centre: vec4<f32>,
    // The four circles' radii, from the innermost out.
    radii: vec4<f32>,
    // The colour, and the alpha the two middle circles carry.
    colour: vec4<f32>,
    // `dist1` and `dist2`, which the two middle circles carry.
    dist: vec4<f32>,
}

struct Frame {
    projection: mat4x4<f32>,
    // The view's rectangle in the scene target, in pixels: corner and size.
    rect: vec4<f32>,
    // One texel of the scene target, in uv; `z`, where positive, is the picture's height over
    // width for a view whose rectangle is not of its shape.
    texel: vec4<f32>,
    rings: array<Ring, MAX_RINGS>,
}

@group(0) @binding(0) var scene_tex: texture_2d<f32>;
@group(0) @binding(1) var scene_sampler: sampler;
@group(0) @binding(2) var<uniform> frame: Frame;
@if(msaa) @group(1) @binding(0) var depth_tex: texture_multisampled_2d<f32>;
@if(!msaa) @group(1) @binding(0) var depth_tex: texture_2d<f32>;

struct RingOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) first: vec2<f32>,
    @location(2) second: vec2<f32>,
    @location(3) colour: vec4<f32>,
    // The biased depth, in normalised device coordinates from -1 to 1.
    @location(4) @interpolate(flat) depth: f32,
}

// Where in the view a point of the ring samples, `V` down as a texture's.
fn down(uv: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(uv.x, 1.0 - uv.y);
}

@vertex
fn vs_ring(@builtin(vertex_index) index: u32) -> RingOutput {
    let ring = frame.rings[index / (SEGMENTS * 18u)];
    let segment = (index / 18u) % SEGMENTS;
    let band = (index % 18u) / 6u;
    let corner = index % 6u;
    // Two triangles between two circles and two spokes: 0 1 2, 2 1 3.
    let circle = band + u32(corner == 1u || corner == 4u || corner == 5u);
    let spoke = segment + u32(corner == 2u || corner == 3u || corner == 5u);
    let angle = f32(spoke) * (6.283185307179586 / f32(SEGMENTS));
    var dir = vec2<f32>(sin(angle), cos(angle));
    let clip = frame.projection * vec4<f32>(ring.centre.xyz + vec3<f32>(dir * ring.radii[circle], 0.0), 1.0);
    let ndc = clip.xyz / clip.w;
    // `1 - z / w` of a depth from -1 to 1; the projection here runs 0 to 1.
    let near = 2.0 - 2.0 * ndc.z;
    dir.x = dir.x * select(frame.rect.w / frame.rect.z, frame.texel.z, frame.texel.z > 0.0);
    let middle = f32(circle == 1u || circle == 2u);
    let dist = ring.dist.xy * middle;
    let uv = ndc.xy * 0.5 + 0.5;
    var out: RingOutput;
    out.position = clip;
    out.uv = down(uv);
    out.first = down(uv - dir * dist.x * near);
    out.second = down(uv - dir * dist.y * near);
    out.colour = vec4<f32>(ring.colour.rgb, ring.colour.a * middle);
    out.depth = 1.0 - near + ring.centre.w * near;
    return out;
}

// The scene at `uv` of the view, kept half a texel inside the view's own rectangle.
fn scene(uv: vec2<f32>) -> vec3<f32> {
    let corner = (frame.rect.xy + 0.5) * frame.texel.xy;
    let far = (frame.rect.xy + frame.rect.zw - 0.5) * frame.texel.xy;
    let at = (frame.rect.xy + uv * frame.rect.zw) * frame.texel.xy;
    return textureSampleLevel(scene_tex, scene_sampler, clamp(at, corner, far), 0.0).rgb;
}

// The scene's stored depth, 0 to 1, at `uv` of the view.
fn depth_at(uv: vec2<f32>) -> f32 {
    let at = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)) * frame.rect.zw;
    return textureLoad(depth_tex, vec2<i32>(frame.rect.xy + min(at, frame.rect.zw - 1.0)), 0).x;
}

// The depth difference is taken times 10000 (the program's literal): the stored depth runs 0 to
// 1 and the ring's -1 to 1, so with no bias a ring shows over what lies past half its distance.
@fragment
fn fs_ring(in: RingOutput) -> @location(0) vec4<f32> {
    let shown = clamp((depth_at(in.uv) - in.depth) * 10000.0, 0.0, 1.0) * in.colour.a;
    return vec4<f32>((scene(in.first) + scene(in.second)) * in.colour.rgb * shown, shown);
}

// How much of an HD ring shows at a pixel: its depth difference is taken times 1e7.
fn shown_hd(in: RingOutput) -> f32 {
    return clamp((depth_at(in.uv) - in.depth) * 1.0e7, 0.0, 1.0) * in.colour.a;
}

// HD's `Shockwave_fp`: the two samples are clamped before the blend scales them by the alpha,
// which is written too. The texture unit decodes each sample (address word `0x60730303`, gamma
// nibble 7) and the packer encodes the sum before the blend unit (`SET_SHADER_PACKER` 1), so it
// is light that is added and stored values that are blended (docs/ghidra/functions/ps3-hdfury-eu/
// plasma.md, "The rings add light").
@fragment
fn fs_ring_hd(in: RingOutput) -> @location(0) vec4<f32> {
    let first = srgb_decode(clamp(scene(in.first), vec3<f32>(0.0), vec3<f32>(1.0)));
    let second = srgb_decode(clamp(scene(in.second), vec3<f32>(0.0), vec3<f32>(1.0)));
    let light = min((first + second) * in.colour.rgb, vec3<f32>(1.0));
    return vec4<f32>(srgb_encode(light), shown_hd(in));
}

// The same over a scene that stores linear light: nothing to decode or encode.
@fragment
fn fs_ring_hd_linear(in: RingOutput) -> @location(0) vec4<f32> {
    let light = min((scene(in.first) + scene(in.second)) * in.colour.rgb, vec3<f32>(1.0));
    return vec4<f32>(light, shown_hd(in));
}

// Omega's rings, `Shockwave_vp` and `Shockwave_fp` of its 1.07 executable
// (docs/ghidra/functions/ps4-omega-eu/shockwave.md, "The programs"): a pixel writes how far to
// move the composite's read of the scene. `Ripple::ring` packs the record: the colour holds the
// strength, the wave number and the damping, `dist.x` the phase, and the alpha stands.

struct RippleOutput {
    @builtin(position) position: vec4<f32>,
    // The point in the original's view space: `x` right, `y` up, `z` the depth.
    @location(0) at: vec3<f32>,
    // Where on the ring, from its centre.
    @location(1) from_centre: vec2<f32>,
    // The vertex alpha, and the radial coordinate from the innermost circle out.
    @location(2) shape: vec2<f32>,
    @location(3) @interpolate(flat) ring: u32,
}

@vertex
fn vs_ripple(@builtin(vertex_index) index: u32) -> RippleOutput {
    let number = index / (SEGMENTS * 18u);
    let ring = frame.rings[number];
    let segment = (index / 18u) % SEGMENTS;
    let band = (index % 18u) / 6u;
    let corner = index % 6u;
    let circle = band + u32(corner == 1u || corner == 4u || corner == 5u);
    let spoke = segment + u32(corner == 2u || corner == 3u || corner == 5u);
    let angle = f32(spoke) * (6.283185307179586 / f32(SEGMENTS));
    let local = vec2<f32>(sin(angle), cos(angle)) * ring.radii[circle];
    let point = ring.centre.xyz + vec3<f32>(local, 0.0);
    var out: RippleOutput;
    out.position = frame.projection * vec4<f32>(point, 1.0);
    out.at = vec3<f32>(point.xy, -point.z);
    out.from_centre = local;
    out.shape = vec2<f32>(ring.colour.a * f32(circle == 1u || circle == 2u), f32(circle) / 3.0);
    out.ring = number;
    return out;
}

// The depth of the scene at `pixel`, as a distance ahead of the camera. A cleared pixel would
// divide by nothing: kept just short of it, which reads as very far.
fn distance_at(pixel: vec2<f32>) -> f32 {
    let stored = textureLoad(depth_tex, vec2<i32>(pixel), 0).x;
    return frame.projection[3][2] / min(stored + frame.projection[2][2], -1.0e-7);
}

// Where a point of the original's view space falls in the view, `v` down.
fn on_screen(point: vec3<f32>) -> vec2<f32> {
    let clip = frame.projection * vec4<f32>(point.xy, -point.z, 1.0);
    return vec2<f32>(0.5, -0.5) * clip.xy / clip.w + 0.5;
}

@fragment
fn fs_ripple(in: RippleOutput) -> @location(0) vec4<f32> {
    let ring = frame.rings[in.ring];
    let phase = ring.dist.x;
    let gap = distance_at(in.position.xy) - (in.at.z + ring.centre.w);
    if in.shape.y > phase || gap < 0.001 {
        discard;
    }
    let behind = phase - in.shape.y;
    let wave = ring.colour.y;
    let damping = ring.colour.z;
    // The slope of a damped ripple.
    let slope = in.shape.x * ring.colour.x * exp(damping * behind)
        * (wave * cos(wave * behind) + damping * sin(wave * behind));
    let normal = normalize(cross(in.at, vec3<f32>(in.from_centre, 0.0)));
    let ray = normalize(in.at - slope * cross(normal, in.at));
    let offset = on_screen(in.at + ray * gap) - on_screen(in.at);
    return vec4<f32>(clamp(offset, vec2<f32>(-1.0), vec2<f32>(1.0)), 0.0, 0.0);
}
