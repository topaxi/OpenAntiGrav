// The 2048-lineage sun lens flare: additive quads from a vertex buffer, each sampling one of
// three textures with a chromatic split, scaled by the frame's occlusion value as its kind says.
// See `sun_flare.rs`.

import oag_shaders::target::{linear_out, gamma_to_target, target_out};

struct Params {
    // `mode` (0 Omega's term, 1 2048's fraction) in x, the sprite texture's sampler LOD bias in y.
    law: vec4<f32>,
    // The sprites' world to clip matrix, the camera's right and up axes, then `Flare Radius Min`,
    // `Flare Radius`, `Max Radius Jitter` and `Flare Opacity Max` in `fit.x..w`, and `Flare Size
    // Clamp`, the craft scale, the half-width over half-height and the ratio cutoff in `clamp`.
    view_projection: mat4x4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    fit: vec4<f32>,
    clamp_law: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var rays: texture_2d<f32>;
@group(0) @binding(3) var ray2: texture_2d<f32>;
@group(0) @binding(4) var tex_sampler: sampler;
@group(0) @binding(5) var occlusion: texture_2d<f32>;
@group(0) @binding(6) var depth_tex: texture_2d<f32>;
@group(0) @binding(7) var sprite_texture: texture_2d<f32>;

const FAR: f32 = 0.99999;

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) stretch: vec2<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) split: f32,
    @location(4) rgb: vec3<f32>,
    // The quad's kind in x, its texture in y.
    @location(5) kind: vec2<u32>,
}

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) split: f32,
    @location(2) rgb: vec3<f32>,
    @location(3) @interpolate(flat) kind: vec2<u32>,
}

// What the quad's colour is multiplied by, and how far a fan ray is stretched.
fn weights(kind: u32) -> vec2<f32> {
    let v = textureLoad(occlusion, vec2<i32>(0, 0), 0).x;
    if (params.law.x < 0.5) {
        return vec2<f32>(v, 0.0);
    }
    if (kind == 2u) {
        return vec2<f32>(1.0, 0.0);
    }
    // `+0x44 < 0.01` skips the draw.
    if (v < 0.01) {
        return vec2<f32>(0.0, 0.0);
    }
    switch kind {
        case 0u: { return vec2<f32>(v * v, 0.0); }
        case 1u: { return vec2<f32>(v, 0.0); }
        case 3u: {
            if (v <= 0.15) { return vec2<f32>(0.0, 0.0); }
            return vec2<f32>(min((v - 0.15) / 0.35, 1.0) * v, 0.0);
        }
        default: {
            if (v <= 0.6) { return vec2<f32>(0.0, 0.0); }
            return vec2<f32>(v, (v - 0.6) * 2.5);
        }
    }
}

const SPRITE: u32 = 5u;

// An engine-flare sprite: `position` is the corner, `stretch` the alpha before the query's
// ratio and the jitter, `rgb` the flare's world position and `split` its slot. The ratio is the
// slot's texel of the occlusion target, drawn this frame.
fn sprite_vertex(in: VertexInput) -> VertexOutput {
    let ratio = textureLoad(occlusion, vec2<i32>(1 + i32(in.split), 0), 0).x;
    let alpha = min(in.stretch.x * ratio, params.fit.w);
    var out: VertexOutput;
    out.uv = in.uv;
    out.split = 0.0;
    out.rgb = vec3<f32>(alpha);
    out.kind = in.kind;
    out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    if (ratio <= params.clamp_law.w || alpha <= 0.0) {
        return out;
    }
    let right = params.right.xyz;
    let up = params.up.xyz;
    var hh = (params.fit.x + in.stretch.y * params.fit.z + params.fit.y * clamp(alpha, 0.0, 1.0))
        * params.clamp_law.y;
    // The bottom edge's length on screen, clamped by shrinking both axes.
    let edge = right * (hh * params.clamp_law.z);
    let a = params.view_projection * vec4<f32>(in.rgb + edge - up * hh, 1.0);
    let b = params.view_projection * vec4<f32>(in.rgb - edge - up * hh, 1.0);
    let length_ndc = length(a.xy / a.w - b.xy / b.w);
    if (length_ndc > params.clamp_law.x) {
        hh = hh * params.clamp_law.x / length_ndc;
    }
    let world = in.rgb + right * (in.position.x * hh * params.clamp_law.z) + up * (in.position.y * hh);
    out.clip = params.view_projection * vec4<f32>(world, 1.0);
    return out;
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    if (in.kind.x == SPRITE) {
        return sprite_vertex(in);
    }
    let w = weights(in.kind.x);
    var out: VertexOutput;
    out.clip = vec4<f32>(in.position + in.stretch * w.y, 0.0, 1.0);
    out.uv = in.uv;
    out.split = in.split;
    out.rgb = in.rgb * w.x;
    out.kind = in.kind;
    return out;
}

fn fetch(which: u32, uv: vec2<f32>) -> vec4<f32> {
    if (which == 1u) {
        return textureSampleLevel(rays, tex_sampler, uv, 0.0);
    }
    if (which == 2u) {
        return textureSampleLevel(ray2, tex_sampler, uv, 0.0);
    }
    return textureSampleLevel(atlas, tex_sampler, uv, 0.0);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Taken before any branch: the level comes from the quad's derivatives.
    let sprite_texel = textureSampleBias(sprite_texture, tex_sampler, in.uv, params.law.y);
    if (in.kind.x == SPRITE) {
        // Depth-tested as the engine flare's own pass is (less, no write).
        if (in.clip.z >= textureLoad(depth_tex, vec2<i32>(floor(in.clip.xy)), 0).x) {
            discard;
        }
        let texel = sprite_texel;
        // The additive blend is one-one: the source weighted by its own alpha, as the engine
        // flare's `SrcAlpha, One` blend does.
        return vec4<f32>(
            target_out(gamma_to_target(texel.rgb, linear_out)) * (in.rgb.x * texel.a),
            texel.a * in.rgb.x,
        );
    }
    // 2048's sun disc is drawn over the sky alone.
    if (params.law.x > 0.5 && in.kind.x == 2u) {
        if (textureLoad(depth_tex, vec2<i32>(floor(in.clip.xy)), 0).x < FAR) {
            discard;
        }
    }
    let split = vec2<f32>(0.0, in.split);
    let r = fetch(in.kind.y, in.uv - split).r;
    let ga = fetch(in.kind.y, in.uv).ga;
    let b = fetch(in.kind.y, in.uv + split).b;
    let texel = gamma_to_target(vec3<f32>(r, ga.x, b), linear_out);
    return vec4<f32>(target_out(texel * in.rgb), ga.y);
}
