// Draws a decoded .vex model.
//
// Lighting is a fixed two-light rig rather than the game's own: the point here
// is to see the geometry clearly and spot decoding errors, not to reproduce
// Pulse's look. A single light leaves faces pointing away from it unreadably
// black.

import package::alpha_test::{alpha_test_ref};
import package::bindings::{anims, emissive_scale, emissive_tint, material_row, node_anims, program_in, scene, uniforms, viewer_floor};
import package::depth_bias::{biased_clip};
import package::fog::{fogged, plus_after_fog};
import package::glow::{stamp_discards, stamp_value, stamped_alpha};
import package::modes::{MODE_CHEVRON, MODE_LAYER_OPACITY, MODE_LIGHTMAPPED_KEYED};
import package::quake::{quake_lifted};
import package::refraction::{opaque_colour};
import package::shade::{lit_texel};
import package::shadow::{shadowed};
import package::texture_lod::{MATERIAL_ALBEDO, material_sample};
import package::spu_light::{light_select_mask, spu_light_sum};
import package::zone::{zone_fin};
import package::types::{BlendMrtOutput, MrtOutput, VertexInput, VertexOutput};
import package::velocity::{velocity_of};
import oag_shaders::target::{target_out};

// Binding arrays, for the `bindless` variant's group 1 - see `bindings.wesl`.
@if(bindless) enable wgpu_binding_array;

// The node matrix of `GpuVertex::xform`: one slot, or for a skinned vertex
// (bit 31) the weighted sum of two, `oag_mesh::mesh::node_blend`'s packing.
fn node_of(xform: u32) -> mat4x4<f32> {
    if (xform & 0x80000000u) == 0u {
        return node_anims.transform[xform];
    }
    let first = node_anims.transform[xform & 0x3ffu];
    let second = node_anims.transform[(xform >> 10u) & 0x3ffu];
    let weight = f32((xform >> 20u) & 0xffu) / 255.0;
    return first * weight + second * (1.0 - weight);
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    return vertex(in);
}

fn vertex(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    // The `Anim Transform` above this vertex, if any. Slot 0 is the identity,
    // so static geometry passes through unchanged. Applied *before* the model
    // matrix because it is part of the file's own scene-graph chain: the
    // vertex is baked in the anim node's space, and this is the matrix that
    // takes it back to the model's. See `oag_formats::vex::anim_anchors`.
    let node = node_of(in.xform);
    let placed = node * vec4<f32>(in.position, 1.0);
    var world = uniforms.model * placed;
    // The Quake wave lifts the surfaces the loader marks (`GpuVertex::quake`);
    // the identity with no wave in flight.
    // The lane's bit 0 is the lift; the rest names the draw's light bound (`spu_light.wesl`).
    let quake_word = u32(max(in.quake, 0.0) + 0.5);
    if (quake_word & 1u) != 0u {
        world = vec4<f32>(quake_lifted(world.xyz), world.w);
    }
    // A fin (`texcoord2.y` at the fin lane) rises with the growing front and hands `y * b` on.
    var fin_weight = 0.0;
    let is_fin = in.texcoord2.y >= 16.0 && scene.zone.fin.w > 0.0;
    if is_fin {
        let lifted = zone_fin(world.xyz, (uniforms.model * (node * vec4<f32>(in.normal, 0.0))).xyz, in.texcoord2);
        world = vec4<f32>(lifted.xyz, world.w);
        fin_weight = lifted.w;
    }
    out.clip = biased_clip(uniforms.view_projection * world, in.depth_bias);
    // **The normal goes through the node matrix's inverse transpose**, not the
    // matrix itself: a per-axis scale skews a normal turned by the plain
    // matrix. The model matrix is uniform-scale, so it needs none. The cofactor
    // matrix (columns `c1 x c2`, `c2 x c0`, `c0 x c1`) is the inverse transpose
    // times the determinant, so only its sign is kept - a mirroring node must
    // not flip the normal - and the fragment stage renormalises. Identity for
    // slot 0 (and for a rotation or a uniform scale it is the matrix's own
    // direction), so static geometry and every uniformly-scaled node draw as
    // they did. Wipeout 2048 is the title that needed it: 51 moving, lit
    // meshes across its fourteen race circuits sit under a non-uniformly
    // scaled skeleton node. `tests/moving_normal_inverse_transpose.rs` is the
    // pixel check against the baked path.
    let c0 = node[0].xyz;
    let c1 = node[1].xyz;
    let c2 = node[2].xyz;
    let handed = select(-1.0, 1.0, dot(c0, cross(c1, c2)) >= 0.0);
    let cofactor = mat3x3<f32>(cross(c1, c2), cross(c2, c0), cross(c0, c1));
    let turned = (cofactor * in.normal) * handed;
    out.normal = (uniforms.model * vec4<f32>(turned, 0.0)).xyz;
    // The authored tangent turned like a direction (the node, then the model);
    // an all-zero tangent stays zero, which is the fragment stage's off switch.
    if dot(in.tangent.xyz, in.tangent.xyz) > 0.0 {
        let t = in.tangent.xyz * 2.0 - 1.0;
        out.tangent = vec4<f32>((uniforms.model * (node * vec4<f32>(t, 0.0))).xyz, in.tangent.w);
    }
    out.colour = in.colour;
    out.lit_light.x = min(in.lit, 1.0);
    // **A PSP hull (Pulse, Pure), lit the way the GE lights it**: per vertex, the circuit's
    // own ambient plus each directional light's `N . L`, clamped to `0..1` and
    // carried to the fragment as the vertex colour the texel is modulated by.
    // The material is white, so nothing else multiplies it. It replaces both
    // the stand-in rig and the grey an uncoloured vertex otherwise carries,
    // which is why `lit` is cleared. See `oag_mesh::hull_lights::HullLights` and
    // docs/ghidra/functions/psp-pulse-usa/scene-light.md.
    // `w` is 1.0 in the craft's scene (every lit vertex takes the rig) and 2.0 in the track's
    // (only a vertex marked `lit` 2.0 does).
    if scene.light.hull_ambient.w > 0.5 && in.lit > scene.light.hull_ambient.w - 0.5 {
        let n = normalize(out.normal);
        // The craft's own scales, `(byte * scale) >> 8` per colour byte as
        // `SceneLight_BuildLightingList` packs them. The rig holds the bare
        // bytes; `0.0` in the uniform is the default `255`, and a tunnel's
        // spline points author `127`, which is what darkens the hull there.
        let packed = u32(uniforms.hull_scale);
        let ambient_scale = select(f32(packed & 255u), 255.0, packed == 0u);
        let directional_scale = select(f32(packed >> 8u), 255.0, packed == 0u);
        var sum = floor(floor(scene.light.hull_ambient.rgb * 255.0 + 0.5) * ambient_scale / 256.0) / 255.0;
        for (var i = 0u; i < 4u; i = i + 1u) {
            let l = scene.light.hull_direction[i];
            let diffuse = floor(floor(scene.light.hull_diffuse[i].rgb * 255.0 + 0.5) * directional_scale / 256.0) / 255.0;
            sum = sum + diffuse * max(dot(n, l.xyz), 0.0) * l.w;
        }
        // The slots the directionals leave: the strongest wopoint/wospot at the
        // craft, handed to the GE as one more directional light. Its colour is
        // already the bytes the list holds, scale and strength applied.
        for (var i = 0u; i < 2u; i = i + 1u) {
            let p = uniforms.hull_point[i];
            let packed = u32(p.w);
            let colour = vec3<f32>(f32(packed & 255u), f32((packed >> 8u) & 255u), f32((packed >> 16u) & 255u)) / 255.0;
            sum = sum + colour * max(dot(n, p.xyz), 0.0);
        }
        out.colour = vec4<f32>(clamp(sum, vec3<f32>(0.0), vec3<f32>(1.0)), in.colour.a);
        out.lit_light.x = 0.0;
    }
    // The `IleVertex` curve of the colour set, per vertex as the original's vertex program runs
    // it (see `VertexOutput::lit_light`); the fragment reads it only where the colour set is a
    // baked light.
    out.lit_light = vec4<f32>(
        out.lit_light.x,
        scene.light.prelit_scale * pow(out.colour.rgb, scene.light.prelit_power),
    );
    // Not run through the texture-animation transform below: an animated
    // surface scrolls its diffuse across itself, while its patch in the
    // circuit's lightmap atlas stays where the bake put it.
    out.lightmap_texcoord = vec4<f32>(in.lightmap_texcoord, in.texcoord2);
    // **HD's chevron pulse** (`slots::LIT_ALPHA` with a `Program::Chevron` entry,
    // `oag_mesh::mesh::rcs::chevron_pulse`): the wave's coordinate `uv * k + offset`, `k`
    // the entry's scale and `offset` the animation-table row its offset names, which plays
    // the material's own curve. Laid here into the chunk's unused second pair because the
    // table is a vertex-stage binding and the coordinate is linear in `uv`.
    let chevron_entry = material_row(in.slots);
    // 2048's and Omega's centre lane takes the entry without `LIT_ALPHA` (`program[1]` 2).
    if ((in.slots & 2147483648u) != 0u || emissive_scale(chevron_entry).w > 1.5)
        && chevron_entry != 0u
        && program_in(emissive_scale(chevron_entry).z, MODE_CHEVRON, MODE_CHEVRON) {
        let row = u32(emissive_tint(chevron_entry).w + 0.5);
        let offset = anims.transform[min(row, 63u)].z;
        out.lightmap_texcoord = vec4<f32>(
            in.lightmap_texcoord,
            in.texcoord * emissive_scale(chevron_entry).x + vec2<f32>(offset),
        );
    }
    // **HD's keyed lightmapped emissive** (`Program::LightmappedKeyed`, mode 33): the `k` its
    // curve plays, from the animation-table row the entry's second lane names, in the second
    // pair's first lane.
    let key_entry = material_row(in.slots);
    if key_entry != 0u && program_in(emissive_scale(key_entry).z, MODE_LIGHTMAPPED_KEYED, MODE_LIGHTMAPPED_KEYED) {
        let row = u32(emissive_scale(key_entry).w + 0.5);
        out.lightmap_texcoord = vec4<f32>(in.lightmap_texcoord, anims.transform[min(row, 63u)].z, 0.0);
    }
    // **HD's billboard layer opacity** (`Program::LayerOpacity`, mode 35,
    // `oag_mesh::mesh::rcs::layer_opacity`): the program ends `MUL H0.w, H0, Constant1`, and
    // `Constant1` plays the material's curve, on the animation-table row the entry's second
    // lane names. The alpha it scales is the texel's times this colour's.
    if key_entry != 0u && program_in(emissive_scale(key_entry).z, MODE_LAYER_OPACITY, MODE_LAYER_OPACITY) {
        let row = u32(emissive_scale(key_entry).w + 0.5);
        out.colour.a *= anims.transform[min(row, 63u)].z;
    }
    // `uv * scale + offset`, the GE's own `TEXSCALE`/`TEXOFFSET` arithmetic -
    // the four words `TexAnim_CompileTransformList` (`0x08927358`) writes into
    // each animated material's display list. The direction is the authored
    // sign and is not negated here: a ship's blink lights author `v` running
    // 0 to -1, which is the backward sweep through the palette's rows that a
    // real capture confirmed, and the arrows on `16_Track` author `v` running
    // 0 to +1, which runs the other way on purpose.
    let anim = anims.transform[in.anim];
    out.texcoord = in.texcoord * anim.xy + anim.zw;
    if is_fin {
        // `w` marks a fin to the fragment stage: no other lane holds a value near it.
        out.lightmap_texcoord = vec4<f32>(0.0, 0.0, fin_weight, 1.0e6);
    }
    out.world = world.xyz;
    out.view_depth = out.clip.w;
    out.sun_mask = in.sun_mask;
    out.slots = in.slots;
    out.specular_exponent = in.specular_exponent;
    out.cur_clip = out.clip;
    out.prev_clip = uniforms.prev_mvp * placed;
    // A node-bound or skinned circuit draw is given no light (`oag_mesh::mesh::UNLIT_BOUND`,
    // one past the index it packs).
    let bound_word = quake_word >> 1u;
    out.glow = vec2<f32>(in.glow, f32(bound_word));
    out.spu_light = vec3<f32>(0.0);
    if bound_word != 0x400000u {
        out.spu_light = spu_light_sum(out.world, out.normal, light_select_mask(bound_word));
    }
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return opaque_out(in);
}

fn opaque_out(in: VertexOutput) -> vec4<f32> {
    let lit = lit_texel(in);
    let shaded = lit.colour;
    // This pipeline is opaque (`blend: None`), so the alpha channel is never
    // blended with - but it is still written to whatever render target is
    // bound, so it stays a hardcoded 1.0 here rather than the texture's and
    // vertex colour's combined alpha, matching every prior opaque render
    // exactly. `fs_main_blend` below is the one that actually reads it.
    var rgb = target_out(opaque_colour(in, lit));
    // **A turned selection craft's floor** (`Light::viewer_fill`): the Ship Select hull
    // authors an all but black back and underside, so surfaces facing the viewer never read
    // darker than their own picture under this light. Grey joins in only where the picture is
    // near black itself, or it would cover the livery and the engine. Opaque draws alone, so
    // the plume's black quads stay clear.
    if viewer_floor > 0.5 && scene.light.viewer_fill.w > 0.0 {
        let towards = max(dot(normalize(in.normal), scene.light.viewer_fill.xyz), 0.0);
        let picture = material_sample(MATERIAL_ALBEDO, in.texcoord).rgb;
        let brightest = max(picture.r, max(picture.g, picture.b));
        let seen = picture * 2.0 + 0.5 * saturate(1.0 - 3.0 * brightest);
        rgb = max(rgb, scene.light.viewer_fill.w * towards * seen);
    }
    return vec4<f32>(rgb, stamped_alpha(in, shaded.a));
}

const FOLIAGE_DEPTH_ALPHA: f32 = 0.5;

// Used only by the blended pipeline - see
// `oag_mesh::mesh::Model::transparent_draws`. Identical to `fs_main` except
// it outputs the texture's alpha times the vertex colour's alpha instead of a
// hardcoded 1.0, which is what lets the blend state built around this entry
// point actually blend rather than replace.
@fragment
fn fs_main_blend(in: VertexOutput) -> @location(0) vec4<f32> {
    return blend_out(in);
}

fn blend_out(in: VertexOutput) -> vec4<f32> {
    let lit = lit_texel(in);
    let shaded = lit.colour;
    let shade_out = shadowed(shaded.rgb, lit.sun, in.world);
    if scene.zone.fin.w > 0.0 && in.lightmap_texcoord.w > 5.0e5 {
        // A fin adds its lit colour times `(y * b)^2`, faded by the fog rather than towards it
        // (`zone_fin`).
        let weight = in.lightmap_texcoord.z * in.lightmap_texcoord.z;
        let clear = fogged(shade_out.colour, in.world, in.view_depth, in.slots, in.lightmap_texcoord.x)
            - fogged(vec3<f32>(0.0), in.world, in.view_depth, in.slots, in.lightmap_texcoord.x);
        return vec4<f32>(target_out(clear * weight), 1.0);
    }
    return vec4<f32>(
        target_out(plus_after_fog(fogged(shade_out.colour, in.world, in.view_depth, in.slots, in.lightmap_texcoord.x), shade_out.after_fog)),
        shaded.a
    );
}

// `fs_main_blend` for a model that rides a craft (`Velocity::Attached`): the
// same colour, and the surface's own motion in the velocity target weighted by
// the same alpha, so a plume or shield follows its craft rather than the track
// behind it. Chosen, not measured: the originals have no motion blur.
@fragment
fn fs_main_blend_velocity(in: VertexOutput) -> BlendMrtOutput {
    let lit = lit_texel(in);
    let shaded = lit.colour;
    let shade_out = shadowed(shaded.rgb, lit.sun, in.world);
    return BlendMrtOutput(
        vec4<f32>(
            target_out(plus_after_fog(fogged(shade_out.colour, in.world, in.view_depth, in.slots, in.lightmap_texcoord.x), shade_out.after_fog)),
            shaded.a
        ),
        vec4<f32>(velocity_of(in), 0.0, shaded.a),
    );
}

// The depth half of a foliage draw - `mesh_render::FoliageDepth`. Every target's write mask is
// empty; what it leaves is the depth of the texels whose alpha is at least one half, so a
// blended mesh's solid body occludes what a farther mesh draws after it while its soft edge
// still blends. The colour pass is `fs_main_blend` against that depth.
@fragment
fn fs_blend_cutout_depth(in: VertexOutput) -> @location(0) vec4<f32> {
    if lit_texel(in).colour.a < FOLIAGE_DEPTH_ALPHA {
        discard;
    }
    return vec4<f32>(0.0);
}

// Used only by the cutout pipeline - see
// `oag_mesh::mesh::Model::alpha_tested_draws`. Unlike `fs_main_blend`, this
// keeps depth write on (see `mesh_render::build`): a batch tagged
// `is_alpha_tested()` is meant to be treated as opaque wherever its texel
// clears the threshold, and fully absent everywhere else, not smoothly
// blended - `discard` is what lets the pixels below the threshold contribute
// neither colour nor depth, so surfaces behind a cutout's "empty" corners
// still show through and still get occluded correctly by whatever the
// cutout's solid pixels do draw. `shaded.a` is the texture's alpha times
// the vertex colour's, per `lit_texel` above; measured directly against every
// alpha-tested batch on `01_Track`/`16_Track` that no vertex reference in
// this path carries baked alpha at or below `ALPHA_TEST_THRESHOLD`, so this
// fold-in discards no fragment the texture's alpha alone would pass on real
// track data.
@fragment
fn fs_main_alpha_test(in: VertexOutput) -> @location(0) vec4<f32> {
    return alpha_test_out(in);
}

fn alpha_test_out(in: VertexOutput) -> vec4<f32> {
    let lit = lit_texel(in);
    let shaded = lit.colour;
    if shaded.a <= alpha_test_ref {
        discard;
    }
    let shade_out = shadowed(shaded.rgb, lit.sun, in.world);
    return vec4<f32>(
        target_out(plus_after_fog(fogged(shade_out.colour, in.world, in.view_depth, in.slots, in.lightmap_texcoord.x), shade_out.after_fog)),
        stamped_alpha(in, shaded.a)
    );
}

@fragment
fn fs_main_stamp(in: VertexOutput) -> @location(0) vec4<f32> {
    let shaded = lit_texel(in).colour;
    let glow = stamp_value(in, shaded.a);
    if stamp_discards(shaded, glow) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, glow);
}

@fragment
fn fs_main_stamp_velocity(in: VertexOutput) -> MrtOutput {
    let shaded = lit_texel(in).colour;
    let glow = stamp_value(in, shaded.a);
    if stamp_discards(shaded, glow) {
        discard;
    }
    return MrtOutput(vec4<f32>(0.0, 0.0, 0.0, glow), velocity_of(in));
}

// The velocity-writing twins of `fs_main` and `fs_main_alpha_test`, for the
// pipelines built against the race's two attachments (`mesh_render::Velocity`).
// The blended pipelines have no twin by default: they write no depth, so the
// velocity at their pixels belongs to the surface behind them - their second
// target carries an empty write mask instead, keeping velocity and depth
// describing the same surface at every pixel. `fs_main_blend_velocity` above is
// the opt-in for a model attached to a craft.
@fragment
fn fs_main_velocity(in: VertexOutput) -> MrtOutput {
    let lit = lit_texel(in);
    let shaded = lit.colour;
    return MrtOutput(
        vec4<f32>(target_out(opaque_colour(in, lit)), stamped_alpha(in, shaded.a)),
        velocity_of(in),
    );
}

@fragment
fn fs_main_alpha_test_velocity(in: VertexOutput) -> MrtOutput {
    let lit = lit_texel(in);
    let shaded = lit.colour;
    if shaded.a <= alpha_test_ref {
        discard;
    }
    let shade_out = shadowed(shaded.rgb, lit.sun, in.world);
    return MrtOutput(
        vec4<f32>(
            target_out(plus_after_fog(fogged(shade_out.colour, in.world, in.view_depth, in.slots, in.lightmap_texcoord.x), shade_out.after_fog)),
            stamped_alpha(in, shaded.a)
        ),
        velocity_of(in),
    );
}

// The depth prepass's fragment stage - `mesh_render::prepass`. Every target's
// write mask is empty, so what this returns reaches nothing; it exists only
// because a pass with colour attachments wants a fragment stage that names
// them.
@fragment
fn fs_depth_only() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}

@fragment
fn fs_depth_only_velocity() -> MrtOutput {
    return MrtOutput(vec4<f32>(0.0), vec2<f32>(0.0));
}

// The original's coarse depth, for the craft a selection screen draws where its glints are
// reproduced (`mesh_render::stepped`; `docs/ui/selection-screens.md`, "Where the glints come
// from"). The GE's screen depth is `scale * z_ndc + centre` (an OpenGL `z_ndc` in -1..1, from this
// renderer's 0..1) truncated to an integer at each vertex, interpolated across the triangle and
// truncated again per fragment, so every batch on one step compares equal. A negative
// `depth_step_scale`, as the PSP's, puts the near plane on the larger step.
override depth_step_scale: f32 = -240.0;
override depth_step_centre: f32 = 65241.0;

// A step's distance below the next integer still taken as that integer: the interpolation of
// three equal integer steps comes back a rounding error short of it.
const STEP_SLACK: f32 = 1.0 / 256.0;

fn step_of(z: f32) -> f32 {
    return depth_step_scale * (2.0 * z - 1.0) + depth_step_centre;
}

// `vs_main` with the vertex's depth moved onto its integer step.
@vertex
fn vs_main_stepped(in: VertexInput) -> VertexOutput {
    var out = vertex(in);
    let step = floor(step_of(out.clip.z / out.clip.w) + STEP_SLACK);
    let z = ((step - depth_step_centre) / depth_step_scale + 1.0) * 0.5;
    out.clip.z = z * out.clip.w;
    return out;
}

struct SteppedOutput {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// The fragment's step, written back in an order-keeping 0..1 form.
fn stepped_depth(z: f32) -> f32 {
    let step = floor(step_of(z) + STEP_SLACK);
    return (65535.0 - step) / 65536.0;
}

@fragment
fn fs_main_stepped(in: VertexOutput) -> SteppedOutput {
    return SteppedOutput(opaque_out(in), stepped_depth(in.clip.z));
}

@fragment
fn fs_main_alpha_test_stepped(in: VertexOutput) -> SteppedOutput {
    return SteppedOutput(alpha_test_out(in), stepped_depth(in.clip.z));
}

@fragment
fn fs_main_blend_stepped(in: VertexOutput) -> SteppedOutput {
    return SteppedOutput(blend_out(in), stepped_depth(in.clip.z));
}
