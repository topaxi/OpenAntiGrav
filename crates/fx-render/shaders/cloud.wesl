// Draws a circuit's cloud puffs: a textured, camera-facing, per-instance
// rotating billboard - see `crate::cloud` and
// `docs/ghidra/functions/psp-pulse-usa/clouds.md`.
//
// Unlike `exhaust.wesl`, this is a **standard alpha blend**
// (`GU_SRC_ALPHA`/`GU_ONE_MINUS_SRC_ALPHA`), not additive - see
// `CloudGroup_ApplyDrawState` on the doc page. The pipeline's `BlendState`
// does the weighting; this shader returns the unpremultiplied colour and the
// alpha to weight it by, the same split `exhaust.wesl` uses for its own
// additive blend.

import oag_shaders::scene_vertex::{Uniforms, VertexInput, VertexOutput};
import oag_shaders::target::{decode, encode, linear_out, gamma_to_target, target_out};

// 1.0 where the title's fragment program multiplies the decoded texel by the
// vertex colour as it stands (Wipeout HD: `TEX; MUL COL0` with no transfer on
// either output), 0.0 where the two are gamma-authored values multiplied first.
override linear_vertex_colour: f32 = 0.0;

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(1) @binding(0) var cloud_texture: texture_2d<f32>;
@group(1) @binding(1) var cloud_sampler: sampler;

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip = uniforms.view_projection * vec4<f32>(in.position, 1.0);
    out.colour = in.colour;
    out.texcoord = in.texcoord;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(cloud_texture, cloud_sampler, in.texcoord);
    let alpha = texel.a * in.colour.a;
    if linear_vertex_colour > 0.5 {
        let light = decode(texel.rgb) * in.colour.rgb;
        if linear_out > 0.5 {
            return vec4<f32>(target_out(light), alpha);
        }
        return vec4<f32>(encode(light), alpha);
    }
    let rgb = texel.rgb * in.colour.rgb;
    let decoded = gamma_to_target(rgb, linear_out);
    return vec4<f32>(target_out(decoded), alpha);
}
