// **Pure's open sea** (`mesh::vex_sea`, `docs/rendering/water.md`, "Pure: the `sea` node"): the
// original's four passes as one opaque sum, in the gamma domain the GE adds them in. Every
// literal is a value of those passes' display list.

import oag_shaders::target::{decode, linear_out};
import package::bindings::{emissive_scale, emissive_tint, material_row, program_in, scene};
import package::modes::{MODE_WATER};
import package::texture_lod::{MATERIAL_ALBEDO, MATERIAL_PAD_MASK, MATERIAL_WAVE_MAP, material_sample, material_sample_grad};
import package::types::{VertexOutput};

// The two surface layers' material colour, and the glint's.
const SURFACE: vec3<f32> = vec3<f32>(107.0 / 255.0, 216.0 / 255.0, 255.0 / 255.0);
const GLINT: f32 = 128.0 / 255.0;
// The second layer's material alpha, and the mask pass's alpha reference.
const SECOND_ALPHA: f32 = 178.0 / 255.0;
const MASK_REFERENCE: f32 = 128.0 / 255.0;
// The sea's own fog, which is not the circuit's: a colour and a ramp over view depth.
const FOG: vec3<f32> = vec3<f32>(1.0, 252.0 / 255.0, 237.0 / 255.0);
const FOG_END: f32 = 1270.0;
const FOG_SPAN: f32 = 770.0;
// The layers' texture matrices: tiles per world unit at the first layer's scale (the second is
// 1.5 times it and the mask 2 times), the turn about world `y`, and the scroll in `v` per second.
const TILES: vec2<f32> = vec2<f32>(0.011, 0.02);
const TURN: f32 = 0.75;
const SCROLL: f32 = 0.3;
const SECOND_SCROLL: f32 = 0.438;
// The glint's matrix, taken about the eye, and how far its `v` runs per unit of eye height.
const GLINT_TILES: vec2<f32> = vec2<f32>(0.005, 0.000315);
const GLINT_TURN: f32 = 0.941;
const GLINT_RISE: f32 = 10.0;
// Half a texel of the glint's 64-texel base level.
const GLINT_EDGE: f32 = 0.5 / 64.0;

// Whether the vertex's entry is the open sea: a water entry of kind 11.
fn is_pure_sea(slots: u32) -> bool {
    let entry = material_row(slots);
    let row = emissive_scale(entry);
    return entry != 0u && program_in(row.z, MODE_WATER, MODE_WATER) && row.w > 10.5 && row.w < 11.5;
}

// Whether the vertex's entry is the open sea drawn as enhanced water (kind 5 with the header's
// `rate` set, `mesh::vex_water`).
fn is_enhanced_pure_sea(slots: u32) -> bool {
    let entry = material_row(slots);
    let row = emissive_scale(entry);
    return entry != 0u && program_in(row.z, MODE_WATER, MODE_WATER) && row.w > 4.5 && row.w < 5.5 && row.y > 0.5;
}

// The sea's own fog over a lit colour in the target's domain.
fn sea_fogged(colour: vec3<f32>, view_depth: f32) -> vec3<f32> {
    let clear = clamp((FOG_END - view_depth) / FOG_SPAN, 0.0, 1.0);
    return mix(mix(FOG, decode(FOG), linear_out), colour, clear);
}

fn sea_uv(p: vec2<f32>, tiles: vec2<f32>, turn: f32, offset: vec2<f32>) -> vec2<f32> {
    let c = cos(turn);
    let s = sin(turn);
    return tiles * vec2<f32>(c * p.x + s * p.y, s * p.x - c * p.y) + offset;
}

// Every tap runs unconditionally, so the fetches stay in uniform control flow whatever the
// setting; its derivative-uniformity diagnostic is off for `material_sample`'s reason.
@diagnostic(off, derivative_uniformity)
fn pure_sea(in: VertexOutput) -> vec3<f32> {
    let row = emissive_tint(material_row(in.slots));
    let held = row.y > 0.5;
    let t = select(scene.time.x, 0.0, held);
    let p = in.world.xz;
    let eye = scene.fog.camera;

    let first = material_sample(MATERIAL_ALBEDO, sea_uv(p, TILES, TURN, vec2<f32>(0.0, -SCROLL * t)));
    let second = material_sample(
        MATERIAL_ALBEDO,
        sea_uv(p, 1.5 * TILES, TURN, vec2<f32>(1.0 / 3.0, -SECOND_SCROLL * t)),
    );
    let mask = material_sample(
        MATERIAL_PAD_MASK,
        sea_uv(p, 2.0 * TILES, TURN, vec2<f32>(2.0 / 3.0, -SCROLL * t)),
    );
    let rise = GLINT_RISE * GLINT_TILES.y * (eye.y - row.x);
    // The glint's pass alone clamps its texture: one blob about the eye, not a tiling. The fetch
    // is clamped here, the level still taken from the unclamped coordinate; its edge texels are
    // black, so what a coarse level bleeds across the edge is black too.
    let around = sea_uv(p - eye.xz, GLINT_TILES, GLINT_TURN, vec2<f32>(0.5, 0.5 + rise));
    let glint = material_sample_grad(
        MATERIAL_WAVE_MAP,
        clamp(around, vec2<f32>(GLINT_EDGE), vec2<f32>(1.0 - GLINT_EDGE)),
        dpdx(around),
        dpdy(around),
    );

    let clear = clamp((FOG_END - in.view_depth) / FOG_SPAN, 0.0, 1.0);
    let layers = mix(first.rgb, second.rgb, second.a * SECOND_ALPHA) * SURFACE;
    let weight = select(MASK_REFERENCE, 1.0, mask.a > MASK_REFERENCE);
    let lit = clamp(mix(FOG, layers, clear) + glint.rgb * GLINT * weight, vec3<f32>(0.0), vec3<f32>(1.0));
    let colour = select(lit, mix(FOG, first.rgb * SURFACE, clear), held);
    return mix(colour, decode(colour), linear_out);
}
