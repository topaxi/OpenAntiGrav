// HD's Tech De Ra gantry holograms (`oag_mesh::mesh::rcs::gantry_hologram`; modes 57 and
// 58), read off each material's fragment and vertex blocks:
//
//     n1    = smoke(Q p).y
//     s     = scanlines(Q.x, Q.y b - t m)
//     n2    = smoke(Q.x p + t a, Q.y p + t a + n1)
//     o     = overlay(s, n2)
//     glow  : rgb = C,  alpha = (o.x + B) mask(P).x
//     ramp  : rgb = probe g C3 + g C1 + o C2,  g = gradient(N.V)
//     film  : rgb = 0, alpha = a constant
//
// `Q` is `lightmap_texcoord.zw`, `P` its `.xy`; `albedo` is the gradient or the mask,
// `lightmap` the scanlines and `pad_mask` the smoke. The head entry's tint is `(b, m, p)`,
// its offset `a`, its scale `B`; the colour rows follow it. Every tap is decoded on the
// linear target as the billboard family's are (chosen, not measured), and the gradient is
// read at a clamped coordinate.

import package::bindings::{emissive_scale, emissive_tint, material_row, scene};
import package::holo::{overlay};
import package::texture_lod::{MATERIAL_ALBEDO, MATERIAL_LIGHTMAP, MATERIAL_PAD_MASK, detail_sample};
import oag_shaders::target::{gamma_to_target, linear_out};
import package::types::{VertexOutput};

fn tap(uv: vec2<f32>, unit: u32) -> vec3<f32> {
    return gamma_to_target(detail_sample(unit, uv).rgb, linear_out);
}

// Its derivative-uniformity diagnostic is off for `holo_billboard`'s reason: the only call is
// under the flat glow-table row, and the fetches below sit in no branch.
@diagnostic(off, derivative_uniformity)
fn gantry_hologram(in: VertexOutput, reflected: vec3<f32>) -> vec4<f32> {
    let entry = material_row(in.slots);
    let head = emissive_scale(entry);
    let rates = emissive_tint(entry);
    let t = scene.time.x;
    let q = in.lightmap_texcoord.zw;
    let tile = rates.z;
    let noise = tap(q * tile, MATERIAL_PAD_MASK).y;
    let scan = tap(vec2<f32>(q.x, q.y * rates.x - t * rates.y), MATERIAL_LIGHTMAP);
    let smoke = tap(q * tile + vec2<f32>(t * head.x, t * head.x + noise), MATERIAL_PAD_MASK);
    let combined = overlay(scan, smoke);
    let mask = tap(in.lightmap_texcoord.xy, MATERIAL_ALBEDO).x;
    let facing = dot(normalize(scene.fog.camera - in.world), normalize(in.normal));
    let gradient = tap(vec2<f32>(clamp(facing, 0.002, 0.998), 0.5), MATERIAL_ALBEDO);
    let ramp = head.z > 57.5;
    let c1 = emissive_tint(entry + 1u).rgb;
    // The colour rows past `C1` belong to the ramp's entry only.
    let c2 = select(vec3<f32>(0.0), emissive_tint(entry + 2u).rgb, ramp);
    let c3 = select(vec3<f32>(0.0), emissive_tint(entry + 3u).rgb, ramp);
    let letters = reflected * gradient * c3 + gradient * c1 + combined * c2;
    let glow = (combined.x + head.y) * select(1.0, mask, head.w > 0.5);
    // `w` 2 is the glass film: a constant alpha, `head.y`.
    let coverage = select(glow, head.y, head.w > 1.5);
    let lit = select(c1, letters, ramp) * scene.light.output_scale;
    let encoded = pow(clamp(lit, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(mix(encoded, lit, linear_out), select(coverage, 1.0, ramp));
}
