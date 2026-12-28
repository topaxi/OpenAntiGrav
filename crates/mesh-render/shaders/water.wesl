// HD's scrolled-tap water (`Emissive::program` mode 17, `oag_mesh::mesh::rcs::water`).

import package::bindings::{emissive_scale, emissive_tint, material_row, program_in, scene};
import package::hull_normal::{hull_normal};
import package::modes::{MODE_WATER};
import package::texture_lod::{MATERIAL_PAD_MASK, material_sample};

// The entry's family, `program[1]`: 1 the sea, 2 Amphiseum's pool, 3 `water_test_2`,
// 4 `water_noref`, 5 `enhanced`, 6 to 8 2048's own seas, 9 and 10 Omega's reflective sea and
// its blended edge, 12 and 13 the sea and the shore of 2048's downloadable circuits
// (`mesh::rcs::psp2::water`); 0 where the entry is not a water entry.
fn water_kind(entry: u32, row_scale: vec4<f32>) -> f32 {
    // Kind 11 is Pure's open sea, which `pure_sea.wesl` draws without the lit path.
    if entry != 0u && program_in(row_scale.z, MODE_WATER, MODE_WATER) && (row_scale.w < 10.5 || row_scale.w > 11.5) {
        return row_scale.w;
    }
    return 0.0;
}

// Where tap `i` of the entry fetches: `uv * scale + time * scroll`, the numbers laid by
// `mesh::rcs::water::entries`, `time` the scene's clock in seconds. The sea and the pool
// (`kind` 1, 2) carry one entry per tap after the header; Vineta K (3, 4) the three scales
// in the next entry and the three scrolls in the one after, both axes alike.
fn water_tap_uv(entry: u32, kind: f32, i: u32, uv: vec2<f32>) -> vec2<f32> {
    if kind < 2.5 || kind > 4.5 {
        let tap = emissive_tint(entry + 1u + min(i, 1u));
        return uv * tap.xy + scene.time.x * tap.zw;
    }
    let scale = emissive_tint(entry + 1u)[min(i, 2u)];
    let scroll = emissive_tint(entry + 2u)[min(i, 2u)];
    return uv * scale + vec2<f32>(scene.time.x * scroll);
}

// The weight of tap `i`: the tap entry's `scale` (sea, pool; two taps), the header's tint
// (Vineta K; three taps).
fn water_tap_weight(entry: u32, kind: f32, i: u32) -> f32 {
    if kind < 2.5 || kind > 4.5 {
        return select(0.0, emissive_scale(entry + 1u + min(i, 1u)).x, i < 2u);
    }
    return emissive_tint(entry)[min(i, 2u)];
}

// The sea's `SpecularColour`, in the two tap entries' `program` lanes.
fn water_specular_colour(entry: u32) -> vec3<f32> {
    return vec3<f32>(emissive_scale(entry + 1u).zw, emissive_scale(entry + 2u).z);
}

// The lighting normal: every tap of the normal map (third binding) decoded and summed by
// its weight, put through the chunk's tangent frame (`hull_normal`'s, the programs'
// `N = x T + y B + z N0`, `B = cross(N0, T) * w`). The sea and the pool decode `.ag` as
// `2x - 1` and rebuild `z = sqrt(1 - x^2 - y^2)` (the sea's `@0x00`..`@0x1f`); Vineta K
// decodes RGB (`MAD R0.xyz, tap, 2, -1`). Three taps, unrolled; the sea's third weighs zero.
fn water_normal(entry: u32, kind: f32, uv: vec2<f32>, n: vec3<f32>, tangent: vec4<f32>) -> vec3<f32> {
    // Vineta K and 2048's seas decode the map's RGB (`MAD R0.xyz, tap, 2, -1`); Omega's
    // reflective sea (`reflectplane_mid` pixel `@0x1b4`..`@0x200`) and 2048's `dc_seawater`
    // (`@9`..`@32`) decode `.ag` and rebuild `z` as HD's does.
    let rgb = (kind > 2.5 && kind < 4.5) || (kind > 5.5 && kind < 8.5);
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < 3u; i = i + 1u) {
        let texel = material_sample(MATERIAL_PAD_MASK, water_tap_uv(entry, kind, i, uv));
        let xy = vec2<f32>(texel.a, texel.g) * 2.0 - 1.0;
        let ag = vec3<f32>(xy, sqrt(max(1.0 - dot(xy, xy), 0.0)));
        let decoded = select(ag, texel.rgb * 2.0 - 1.0, rgb);
        sum = sum + decoded * water_tap_weight(entry, kind, i);
    }
    if dot(sum, sum) < 1.0e-12 || dot(tangent.xyz, tangent.xyz) < 0.25 {
        return n;
    }
    return hull_normal(vec4<f32>(normalize(sum) * 0.5 + 0.5, 0.0), n, tangent);
}

// **`enhanced` water** (kind 5, `mesh::vex_water`), in the gamma domain every Pulse-shaped
// asset is drawn in. The picture is the entry's colour (the surface's own texture's mean)
// times the vertex colour's baked light times a diffuse term from the wave normal; a sun glint
// and the sky's reflection are added. The taps read the world's `x` and `z`
// (`water_normal` is handed them), so the waves have one size wherever the surface's own
// texture coordinates run. The sun is the stand-in key light's direction and the numbers are
// chosen, not measured.
const ENHANCED_SUN: vec3<f32> = vec3<f32>(0.404, 0.808, 0.505);
const ENHANCED_DARK: f32 = 0.5;
const ENHANCED_LIT: f32 = 0.5;
const ENHANCED_GLINT: f32 = 0.5;
// The planar picture's share of the colour face on and at the horizon.
const PLANAR_FACE_ON: f32 = 0.12;
const PLANAR_GRAZING: f32 = 0.55;

fn enhanced_water(
    tint: vec4<f32>,
    power: f32,
    specular_colour: vec3<f32>,
    vertex_colour: vec3<f32>,
    n: vec3<f32>,
    to_eye: vec3<f32>,
    sky: vec3<f32>,
    planar: bool,
) -> vec3<f32> {
    let ndl = clamp(dot(n, ENHANCED_SUN), 0.0, 1.0);
    let half_vector = normalize(to_eye + ENHANCED_SUN);
    let ndh = clamp(dot(half_vector, n), 0.0, 1.0);
    let glint = specular_colour * (pow(ndh, power) * ENHANCED_GLINT * clamp(8.0 * ndl, 0.0, 1.0));
    // The sky grazes the surface at a low angle, so it is weighted by how far the eye leans
    // over: `0.4` face on, all of `tint.w` at the horizon.
    let lean = 1.0 - clamp(dot(to_eye, n), 0.0, 1.0);
    let fresnel = 0.4 + 0.6 * lean * lean * lean;
    let body = tint.rgb * vertex_colour * (ENHANCED_DARK + ENHANCED_LIT * ndl);
    // With the circuit mirrored into the planar target, `sky` is that picture and takes the
    // body's place as the eye leans over, so it shows without adding light.
    if planar {
        let grazing = PLANAR_FACE_ON + (PLANAR_GRAZING - PLANAR_FACE_ON) * lean * lean * lean;
        return mix(body, sky, grazing) + glint;
    }
    return body + glint + sky * (tint.w * fresnel);
}

// Whether the vertex's entry is `enhanced` water (kind 5), a sheet's or the open sea's.
fn is_enhanced_water(slots: u32) -> bool {
    let entry = material_row(slots);
    let row = emissive_scale(entry);
    return entry != 0u && program_in(row.z, MODE_WATER, MODE_WATER) && row.w > 4.5 && row.w < 5.5;
}

// **`enhanced` water from below** (`docs/rendering/water.md`, "Enhanced: from below"): chosen,
// not measured. The authored picture stays and takes no sky reflection and no sun glint.
// Inside Snell's window (the critical angle of water to air, 48.6 degrees off the vertical) the
// sky above is seen through the surface; outside it the surface mirrors the deep (total internal
// reflection) and darkens; a thin bright ring sits on the edge.
const CRITICAL_COS: f32 = 0.661;
const WINDOW_SOFT: f32 = 0.17;
// The window: the authored picture lifted by the sky's brightness, in the water's colour.
const THROUGH_TINT: vec3<f32> = vec3<f32>(0.18, 0.40, 0.42);
const MIRROR_TINT: vec3<f32> = vec3<f32>(0.34, 0.56, 0.66);
const RING: vec3<f32> = vec3<f32>(0.06, 0.12, 0.12);
const RING_WIDTH: f32 = 0.07;
// How much the wave normal's tilt is exaggerated, so the window's edge wobbles.
const BELOW_RIPPLE: f32 = 1.4;

// The surface normal, up, as the viewer below sees the ripples.
fn underside_normal(entry: u32, world: vec3<f32>) -> vec3<f32> {
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let wave = water_normal(entry, 5.0, world.xz, up, vec4<f32>(1.0, 0.0, 0.0, 1.0));
    return normalize(up + (wave - up) * BELOW_RIPPLE);
}

// The colour seen from below: `authored` is the surface's own picture, `sky` the sky along the
// refracted ray, `cos_i` the ray's cosine against the surface's normal.
fn underside_colour(authored: vec3<f32>, sky: vec3<f32>, cos_i: f32) -> vec3<f32> {
    let window = smoothstep(CRITICAL_COS - WINDOW_SOFT, CRITICAL_COS + WINDOW_SOFT, cos_i);
    let through = authored + THROUGH_TINT * dot(sky, vec3<f32>(0.299, 0.587, 0.114));
    let mirror = authored * MIRROR_TINT;
    let off = (cos_i - CRITICAL_COS) / RING_WIDTH;
    return mix(mirror, through, window) + RING * exp(-off * off);
}

// **Omega's reflective sea** (kinds 9 and 10): the weight of its reflection,
// `ReflectivityStrength * (ReflectivityMin + ReflectivityScale * sat(1 - N.V)^ReflectivityPower)`
// (`reflectplane_mid` pixel `@0x28c`..`@0x30c`, `@0x380`). The entry carries the two products
// with `ReflectivityStrength` in the tap entries' `rate` lanes and the power in the second's
// last `program` lane (`mesh::rcs::water::Fresnel::lanes`).
fn reflective_sea_weight(entry: u32, n: vec3<f32>, to_eye: vec3<f32>) -> f32 {
    let facing = clamp(1.0 - dot(n, to_eye), 0.0, 1.0);
    let second = emissive_scale(entry + 2u);
    return emissive_scale(entry + 1u).y + second.y * pow(facing, second.w);
}
