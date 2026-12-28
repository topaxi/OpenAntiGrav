// Vineta K's tunnel glass (`slots::REFRACTION`, `mesh::rcs::refraction`):
// out = fog(C + grab * W), one opaque draw, where the grab is the
// behind-the-glass target read at the point one unit along the surface normal (the
// normal-mapped one where the program bends it), projected through `scene.refraction`.

import oag_shaders::target::{decode, encode, encoded_out, linear_out, square_decode, target_in};
import package::bindings::{behind_glass_tex, emissive_scale, emissive_tint, material_row, program_in, scene, shadow_sampler, sky_probe_tex};
import package::fog::{fogged, plus_after_fog};
import package::modes::{MODE_ICE_GLASS};
import package::pure_sea::{is_enhanced_pure_sea, is_pure_sea, pure_sea, sea_fogged};
import package::shade::{env_probe_uv};
import package::shadow::{shadowed};
import package::texture_lod::{MATERIAL_ALBEDO, material_sample};
import package::types::{Lit, VertexOutput};
import package::water::{is_enhanced_water, underside_colour, underside_normal};
import package::wet::{is_wet_road, wet_road};

// `slots::REFRACTION`.
const SLOT_REFRACTION: u32 = 1048576u;

// `enhanced` water seen from below, in the target's domain before fog: the authored picture
// (the surface's own texture and vertex colour, or the open sea's flat colour) under
// `water.wesl`'s window. The fetch runs inside a branch the caller takes on a flat property and
// the eye's height, so its derivative-uniformity diagnostic is off, as `pure_sea`'s is.
@diagnostic(off, derivative_uniformity)
fn underside(in: VertexOutput) -> vec3<f32> {
    let entry = material_row(in.slots);
    let sheet = material_sample(MATERIAL_ALBEDO, in.texcoord).rgb * in.colour.rgb;
    let authored = select(sheet, emissive_tint(entry).rgb, is_enhanced_pure_sea(in.slots));
    let ray = normalize(in.world - scene.fog.camera);
    let n = underside_normal(entry, in.world);
    // Water to air bends the ray away from the normal; past the critical angle `refract`
    // returns zero, where the window's weight is zero too.
    let out_ray = refract(ray, -n, 1.333);
    let sky = encode(textureSampleLevel(sky_probe_tex, shadow_sampler, env_probe_uv(normalize(out_ray + vec3<f32>(0.0, 1.0e-3, 0.0))), 0.0).rgb);
    let colour = underside_colour(authored, sky, dot(ray, n));
    return mix(colour, decode(colour), linear_out);
}

// An opaque surface's fogged colour from its lit texel: the glass's equation
// where the material is one, the ordinary `fog(shadow(C))` everywhere else.
fn opaque_colour(in: VertexOutput, lit_pixel: Lit) -> vec3<f32> {
    // Pure's open sea takes none of the lit path: its own fog, no shadow.
    if is_pure_sea(in.slots) {
        return pure_sea(in);
    }
    // `enhanced` water under the eye has a look of its own: no sky mirror, no glint.
    if is_enhanced_water(in.slots) && scene.fog.camera.y < in.world.y {
        return fogged(underside(in), in.world, in.view_depth, in.slots, in.lightmap_texcoord.x);
    }
    let shaded = lit_pixel.colour;
    let shade_out = shadowed(shaded.rgb, lit_pixel.sun, in.world);
    // The enhanced open sea takes the sea's fog, not the circuit's.
    if is_enhanced_pure_sea(in.slots) {
        return plus_after_fog(sea_fogged(shade_out.colour, in.view_depth), shade_out.after_fog);
    }
    if (in.slots & SLOT_REFRACTION) == 0u {
        if is_wet_road(in) {
            return plus_after_fog(fogged(wet_road(shade_out.colour, in), in.world, in.view_depth, in.slots, in.lightmap_texcoord.x), shade_out.after_fog);
        }
        return plus_after_fog(fogged(shade_out.colour, in.world, in.view_depth, in.slots, in.lightmap_texcoord.x), shade_out.after_fog);
    }
    let lit = shade_out.colour;
    let slot = material_row(in.slots);
    let tint = emissive_tint(slot);
    let weight = emissive_scale(slot);
    // `mt_tunnelrefraction` weights the grab by its picture's alpha (rate 1),
    // `cl_tunnelrefraction` by a constant (scale) and its lit term by
    // `DiffuseColour` (offset).
    // Omega's `rt_icetunnel` (`Program::IceGlass`, mode 10) weights the grab by the vertex
    // colour's red (carried in `colour.a`) instead, and pushes the sample point
    // `Refraction * a` along the normal (`weight.w`) rather than one unit.
    let ice = program_in(weight.z, MODE_ICE_GLASS, MODE_ICE_GLASS);
    let alpha_weight = select(select(1.0, shaded.a, weight.y > 0.5), in.colour.a, ice);
    let w = tint.rgb * weight.x * alpha_weight;
    let reach = select(1.0, weight.w * in.colour.a, ice);
    // The point the program projects: the surface pushed one unit along its
    // normal (`distortion.z` = -1 negating a negated normal, live on the
    // capture). `mt_tunnelrefraction` takes the normal-mapped normal, so its sample point
    // waves with the map (`Lit::bent`).
    let flat = in.normal * inverseSqrt(max(dot(in.normal, in.normal), 1e-12));
    let n = select(flat, lit_pixel.bent, dot(lit_pixel.bent, lit_pixel.bent) > 0.5);
    let clip = scene.refraction * vec4<f32>(in.world + n * reach, 1.0);
    let ndc = clip.xy / max(clip.w, 1e-6);
    // Kept inside the rectangle the target was drawn into (`scene.sea_reflection.zw`).
    let uv = min(vec2<f32>(0.5 + 0.5 * ndc.x, 0.5 - 0.5 * ndc.y), scene.sea_reflection.zw);
    let stored = target_in(textureSampleLevel(behind_glass_tex, shadow_sampler, uv, 0.0).rgb);
    // 2048's target is a plain 8-bit surface its programs write linear light to, and the glass
    // squares the texel it reads there as it squares every texel
    // (docs/ghidra/functions/vita-2048-eu-v104/refraction-pass.md, "The target holds linear
    // light and the glass squares it").
    let clamped = clamp(stored, vec3<f32>(0.0), vec3<f32>(1.0));
    // HD's target holds sRGB-encoded values and its glass reads them as they are, as its sea does
    // (docs/formats/rcsmaterial.md, "The tunnel glass reads encoded values along a bent normal").
    let raw = select(stored, encode(clamped), encoded_out > 0.5);
    let grab = select(raw, clamped * clamped, square_decode > 0.5);
    return plus_after_fog(fogged(lit * tint.w + grab * w, in.world, in.view_depth, in.slots, in.lightmap_texcoord.x), shade_out.after_fog);
}
