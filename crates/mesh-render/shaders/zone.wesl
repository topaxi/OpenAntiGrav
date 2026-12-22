// Zone-race track grading: the Zone sets, their sampling and the window glow.

import oag_shaders::colour::{srgb_decode};
import package::bindings::{scene, zone_nearest_sampler, zone_sampler, zone_scene_tex, zone_tex, zone_vis_sampler, zone_vis_tex};
import package::types::{ZoneSet};

// **The Zone recolour**, read out of the Zone variant compiled into the disc's
// own materials rather than out of any engine program - see
// `docs/ghidra/functions/ps3-hdfury-eu/zone-shader.md`:
//
//     zoneUV  = zoneColourTint.xy * (1 - meshUV)
//     rim     = 1 - |dot(N, toEye)|
//     surface = zoneTex(zoneUV).rgb * zoneEffect.rgb
//             + zoneBase.rgb    * rim^10
//             + zoneBaseAlt.rgb * rim^5
//
// **The albedo is not in that sum.** On a circuit the Zone variant replaces
// the material's shading rather than tinting it, which is why the original's
// Zone frame reads near-monochrome: crowds, banners and concrete all go, and
// what is left is the stage's own two colours over the stage's own texture.
//
// A census of all 20,214 Zone-bearing fragment blocks on the disc finds
// two shapes and no block in both: this one, 20,084 blocks, which never
// carries the `blackMask` literal at all; and a `zoneAnisoPalette` shape of
// 130 blocks which always does. All twelve racing circuits are 100% this
// shape; the other lives only in `zone_1`..`zone_4`, HD's Zone arenas. The
// `albedo + zoneCol * (1 - blackMask)` rule is the arena shape's; `shade.wesl`
// takes it where `scene.zone.shape.x` is set, with `zone_aniso` below as its
// rim term.
//
// The zone texture is sampled at the *mesh's own* UV, not in screen space and
// not projected through `zoneOrigin` - which is the counter-intuitive half of
// the reading, and is confirmed from the file side by the engine's own schema
// naming the two lanes "Texture U scale" and "Texture V scale".
//
// **This returns the bare sample, not the finished term**, because the two
// shading paths below sum in different colour spaces and `pow(a * b, g)` is
// not `pow(a, g) * b`. `zoneTex` is a texture and wants the same decode every
// other sample here gets; `zoneEffect` is a shader parameter and wants none -
// it is authored well past 1.0 (to 3.0 on stage 12), which is a multiplier's
// range and not a colour's. `zoneBase*` are parameters on the same terms.
//
// **Which of the two publications a fragment reads is the chunk's own
// bit.** HD publishes the parameters twice - `zoneModeTrack*` beside the
// `Track.*` colours, `zoneMode*` beside the `Scene.*` ones - and
// `FUN_003ff860` picks per chunk on bit 0 of its render-block flags, which
// `mesh::rcs` carries here as `slots::ZONE_TRACK` (bit 9 of `in.slots`).
// Both textures are sampled and one selected, rather than branched on: a
// `textureSample` wants uniform control flow, and a flat-interpolated
// per-vertex word is not that.
//
// **Which of the Inner and Outer copies a fragment reads is a world-space
// sphere: `distance(worldPos, zoneOrigin) < zoneColourTint.w`** - read with
// opposite compiler polarity in two materials, and the same rule both times
// (`zone-shader.md`, 82). Inside it the stage that just committed, outside
// it the one before: a stage change on HD is a sphere growing out of the
// local craft that repaints the world as it passes, not a cross-fade. The
// radius and origin come from the game side every frame by the law read out
// of `Environment_UpdateStageBlend` and reproduced live - see
// `mesh_render::Zone`, "the stage-transition wavefront", for the numbers
// and for the one input still unmeasured (the radius's unit against this
// renderer's world). Before any transition the two pairs are equal and this
// selects the same colours either side, which is also every draw outside a
// Zone race.
//
// **Scope, stated because it is an approximation.** This applies to every
// surface `mesh.wesl` draws for a Zone race, and the original applies it per
// material. Craft are the exclusion that mattered and they are handled at the
// call site rather than here: `data/materials/ships/*` carries no Zone block
// at all, so `race::scene::frame` binds a default (disabled) Zone to the
// ships. The sky cube, the pads and the collision wireframe do still reach
// this path, which is the same shape of blanket approximation as the shared
// specular exponent and the blanket sun term above. **The stage texture now
// follows the sphere too**: layer 1 of `zone_tex`/`zone_scene_tex` is the
// stage being swept out's own `zoneTexInner`/`zoneTexOuter` publication,
// rebuilt on the same stage-change edge `oag_raceplay::Scene::rebind_zone_art`
// rebinds bind group 2 on rather than every frame - see
// `oag_mesh_render::mesh_render::zone::rebind`.
fn zone_is_track(slots: u32) -> bool {
    return (slots & 512u) != 0u;
}

fn zone_inside(world: vec3<f32>) -> bool {
    return distance(world, scene.zone.origin.xyz) < scene.zone.radius;
}

fn zone_set(slots: u32, world: vec3<f32>) -> ZoneSet {
    let inside = zone_inside(world);
    if zone_is_track(slots) {
        if inside {
            return scene.zone.track;
        }
        return scene.zone.track_outer;
    }
    if inside {
        return scene.zone.scene;
    }
    return scene.zone.scene_outer;
}

// One fetch, where sampling every layer of both textures and `select`ing on
// the results takes four: the layer is a per-fragment `select` on the sphere
// test, and a branch on the chunk's flat `slots` bit picks the track or the
// scene texture, so every lane of a 2x2 quad takes the same side. A layer is
// not a derivative input, so a quad that straddles the sphere keeps its
// neighbours.
//
// Its derivative-uniformity diagnostic is off for the reason `zone_glow`'s is:
// the early return in `lit_texel` makes the analysis treat everything after it
// as possibly non-uniform, and a callee's fetches are judged on the callee.
@diagnostic(off, derivative_uniformity)
fn zone_sample(uv: vec2<f32>, slots: u32, world: vec3<f32>) -> vec3<f32> {
    let zone_uv = scene.zone.uv_scale * (1.0 - uv);
    let layer = select(1i, 0i, zone_inside(world));
    if zone_is_track(slots) {
        return textureSample(zone_tex, zone_sampler, zone_uv, layer).rgb;
    }
    return textureSample(zone_scene_tex, zone_sampler, zone_uv, layer).rgb;
}

// The two rim-lit summands, `zoneBase.rgb * rim^10 + zoneBaseAlt.rgb * rim^5`.
//
// Both exponents are **inline literals** in every one of the 20,084 blocks
// that carry this shape, not parameters, so nothing per-stage drives them and
// there is no uniform for them to come from.
//
// **`max(rim, 0)` is load-bearing.** The microcode's own `ADD R3.w, -R0,
// {1, 0, 0, 0}` is *unsaturated*, so `rim` runs negative on a back-facing or
// badly-normalled fragment; the hardware's `LG2` -> `MUL` -> `EX2` chain floors
// there at zero, while WGSL's `pow` with a negative base is undefined and hands
// back NaN. A NaN here survives every arithmetic below and paints a hole no
// unit test on the formula would catch.
//
// Undecoded on both shading paths, like the set's `effect`: these are shader
// *parameters*, authored in the `.effectSettings` file's own float domain, not
// texture samples that owe an sRGB decode.
fn zone_base_term(rim: f32, colours: ZoneSet) -> vec3<f32> {
    let r = max(rim, 0.0);
    return colours.base.rgb * pow(r, 10.0) + colours.base_alt.rgb * pow(r, 5.0);
}

// The arena shape's rim term, `zoneAnisoPalette<|Outer>[pow(rim, zoneAnisoPower.<x|y>)]`
// (`docs/ghidra/functions/ps3-hdfury-eu/zone-shader.md`), from the Track or Scene
// publication by the chunk's own bit and the inner or outer ramp by the sphere, as
// `zone_set` picks the colours. The ramps are `Environment_BuildAnisoPalette`'s,
// built per stage on the CPU (`oag_tables::effectsettings::aniso::ramp`).
//
// The original samples a 17x1 FP16 texture at `u = pow(rim, power)`; this reads the
// same 17 texels out of the uniform the way a linear, clamp-to-edge fetch does
// (texel centres at `(i + 0.5) / 17`). That filter is chosen, not measured: the
// sampler state the arena materials bind for it is unread.
//
// Undecoded on both shading paths: the ramp is built from shader-parameter floats
// (`Base Colour Highlight Middle` runs to 2.85), not from texels that owe an sRGB
// decode. `max(rim, 0)` for `zone_base_term`'s reason.
fn zone_aniso(rim: f32, slots: u32, world: vec3<f32>) -> vec3<f32> {
    let ramp = select(0u, 2u, zone_is_track(slots)) + select(1u, 0u, zone_inside(world));
    let u = pow(max(rim, 0.0), scene.zone.aniso_power[ramp]);
    let x = clamp(u * 17.0 - 0.5, 0.0, 16.0);
    let i = u32(floor(x));
    let j = min(i + 1u, 16u);
    let base = ramp * 17u;
    return mix(scene.zone.aniso[base + i].rgb, scene.zone.aniso[base + j].rgb, x - f32(i));
}

// `zone_glow`'s one fetch for the two sums: `linear` goes into the authored linear sum, `gamma`
// into the stand-in path's gamma sum.
struct ZoneGlow {
    linear: vec3<f32>,
    gamma: vec3<f32>,
}

// The visualiser glow: `saturate(N.y - 0.5) * (1 - windowDepth) * E.w *
// zoneTexVis[band].rgb`, read out of the Zone shader's own fragment microcode
// - `docs/ghidra/functions/ps3-hdfury-eu/zone-shader.md`. Read
// instruction by instruction against the project's decoder as fixed by that
// page's "Two `ps3-microcode.py` defects" section (the condition-code and
// parameter-patch defects) and found **complete**: every register in the
// block traces to a named parameter, a known texture unit or the fog term
// already read elsewhere in this file, so nothing multiplies into it that
// this project has not already read. Confidence 84 on the structure.
//
//     band = zoneTex<I|O>Nearest(zoneUV).a
//     glow = max( saturate(N.y - 0.5) * (1 - windowDepth) * E.w
//                * zoneTexVis[band].rgb , 0 )
//
// `zoneUV` is the same coordinate `zone_sample` builds - the microcode reuses
// it rather than a second one. `E.w` is the chunk's set's `effect.w` - `EQ
// brightness`, `Track.` or `Scene.` per `zone_set`: the disc's own per-stage
// drive scalar, `0.0` before the race starts and `20.0` from `Sub Venom` on.
//
// **`zoneTexVis` here is not the original's own table.** HD/Fury zero-fills
// it at load and rewrites it every frame from `Environment_UpdateStageBlend`
// - confirmed, not a static ramp - but *what* it writes is a float compared
// against the recovered per-stage threshold ladder, and whether that float is
// itself audio-reactive or a plain stage-progress fraction is unread; closing
// it needs an RPCS3 watchpoint on the value the comparison reads. See
// `docs/ghidra/functions/ps3-hdfury-eu/zone-effectsettings-loader.md`'s
// twenty-sixth pass. This samples `zone_vis_tex`, which
// `oag_mesh_render::mesh_render::zone::write_vis` fills every frame from a genuine
// spectrum of this project's own mixer output - the honest reading of "feed
// the shader audio data" while the original's own feed is unread, not a
// transcription of anything on the disc. See that function's own doc
// comment.
//
// **The stage-change wavefront's white ring** is the microcode's other additive
// term, `5.0 * saturate(1 - 0.1 * |distance - zoneColourTint.w|)` (`@0x26` to
// `@0x40`): a band ten units either side of the sphere's surface, five times
// full scale on its centre line. On a title with no transition law
// (`oag_title::ZoneTransition`) the radius is `0` and the sphere never moves,
// so the ring is drawn only while the radius is positive.
// `docs/ghidra/functions/ps3-hdfury-eu/zone-shader.md`, "The wavefront ring".
//
// `frag` is `@builtin(position)`; its `.z` is the window depth - WebGPU's
// own window-space depth in `0..1`, the same convention the microcode's own
// `f[POS]` carries.
//
// **Its own derivative-uniformity diagnostic is off**, as `lit_texel`'s is.
// The attribute on a caller covers only the caller's own body, and Chrome's
// Tint (154) reports a `textureSample` in a callee against the callee, so
// without it the fetches below fail module creation and every mesh pipeline
// is invalid in a browser. The argument is `lit_texel`'s: `slots` is a flat
// varying, every lane of a 2x2 quad takes the same side of the `holo`
// early-return that makes the analysis give up, and the band sample and the
// visualiser lookup keep the neighbours they need.
@diagnostic(off, derivative_uniformity)
fn zone_glow(n: vec3<f32>, frag: vec4<f32>, uv: vec2<f32>, slots: u32, world: vec3<f32>) -> ZoneGlow {
    let zone_uv = scene.zone.uv_scale * (1.0 - uv);
    // The band comes from whichever stage texture this chunk publishes - the
    // scene set's is alpha 255 everywhere, so a scene chunk indexes the last
    // entry - on whichever side of the sphere this fragment is, and `E.w`
    // from the matching colour group: `band = zoneTex<I|O>Nearest(zoneUV).a`
    // above already names both sides. One sample, picked as `zone_sample` picks
    // its own.
    let layer = select(1i, 0i, zone_inside(world));
    var band: f32;
    if zone_is_track(slots) {
        band = textureSample(zone_tex, zone_nearest_sampler, zone_uv, layer).a;
    } else {
        band = textureSample(zone_scene_tex, zone_nearest_sampler, zone_uv, layer).a;
    }
    let vis = textureSample(zone_vis_tex, zone_vis_sampler, vec2<f32>(band, 0.5)).rgb;
    // `1 - windowDepth` is `near / viewDepth` on the original's GL projection (`near`
    // from `shape.y`); `frag.w` is the reciprocal of the view depth. Without a near it is
    // this renderer's own window depth.
    let near = scene.zone.shape.y;
    let depth_term = select(1.0 - frag.z, near * frag.w, near > 0.0);
    // 2048's program takes `max(N.y, 0)`, HD's the `0.5` off it (`oag_title::ZoneFrame::glow_up_bias`).
    let up = clamp(n.y - 0.5 + scene.zone.surface_light_cut.z, 0.0, 1.0);
    let drive = zone_set(slots, world).effect.w;
    let gain = up * depth_term * drive;
    // HD's texture unit decodes the strip's RGB with the sRGB curve (`shape.z`; the
    // address word's gamma nibble), which the authored linear sum takes. The stand-in path's
    // gamma sum keeps the stored texel: on a linear target it is decoded whole afterwards,
    // and on a gamma target it stays as stored.
    // `docs/ghidra/functions/ps3-hdfury-eu/zone-vis-gamma.md`, "The law".
    let fetched = select(vis, srgb_decode(vis), scene.zone.shape.z > 0.5);
    let edge = abs(distance(world, scene.zone.origin.xyz) - scene.zone.radius);
    let ring = select(0.0, 5.0 * clamp(1.0 - 0.1 * edge, 0.0, 1.0), scene.zone.radius > 0.0);
    return ZoneGlow(
        max(gain * fetched, vec3<f32>(0.0)) + vec3<f32>(ring),
        max(gain * vis, vec3<f32>(0.0)) + vec3<f32>(ring),
    );
}

// **2048's growing surface**, what `fc01_dummy` draws on a native Zone circuit
// (`docs/rendering/2048-zone-growing.md`): `light * palette(u)^2 * rim` in the gamma domain, with
// `u = growing texture + (distance to the craft - inner radius) / span`, so the palette's first
// texel paints everything inside the front and its last everything ahead of it. Only the road
// takes the rim, `q^2 + q` with `q = (1 - max(N.V, 0))^2`: dark straight down, bright far off.
// Fog is the caller's.
@diagnostic(off, derivative_uniformity)
fn zone_growing(uv: vec2<f32>, normal: vec3<f32>, slots: u32, world: vec3<f32>) -> vec3<f32> {
    let n = normalize(normal);
    // Layer 1 is the stage the front is sweeping out, the one the original samples until the
    // wave has passed; both layers are one stage's at rest.
    let grown = textureSample(zone_tex, zone_sampler, uv * scene.zone.growing.xy, 1i).r;
    let u = grown + (distance(world, scene.zone.origin.xyz) - scene.zone.growing.z) * scene.zone.growing.w;
    let at = clamp(u * 32.0 - 0.5, 0.0, 31.0);
    let low = u32(at);
    let track = zone_is_track(slots);
    let base = select(0u, 32u, track);
    let paint = mix(scene.zone.growing_palette[base + low].rgb, scene.zone.growing_palette[base + min(low + 1u, 31u)].rgb, fract(at));
    let sun = max(dot(n, normalize(scene.zone.stage_light[2].xyz)), 0.0);
    let light = scene.zone.stage_light[0].xyz + scene.zone.stage_light[1].xyz * sun;
    let q0 = 1.0 - max(dot(n, normalize(scene.fog.camera - world)), 0.0);
    let q = q0 * q0;
    // Both programs take the ramp's texel twice.
    return light * paint * paint * select(1.0, q * q + q, track);
}

// **2048's equaliser surface** (`zonefc09_EQ_Gradient`,
// `docs/ghidra/functions/vita-2048-eu-v104/zone-equaliser.md`): the original rebuilds a 256 x 256
// lookup every frame, column `b` (0 to 15) a bar of band `b` and column 17 the background, a
// row a height. A texel holds the weights of the stage's three colours in `.xyz` (A top, B
// middle, C bottom) and whether the bar reaches that height in `.w`; the mesh's own coordinates
// pick the texel. This evaluates the lookup where it is read instead of writing it:
// `eq_weights` is one texel's weights, `zone_equaliser` the surface's two fetches (a nearest one
// for the bar, a bilinear one for the background it shows through above the bar).
fn eq_weights(column: i32, row: i32) -> vec3<f32> {
    // Row 0 of the lookup is the top, the original writes height 0 at the bottom of memory.
    let s = f32(255 - row) / 255.0;
    var mid = 0.0;
    if column < 16 {
        mid = scene.zone.eq[6].x;
    } else if column == 17 {
        mid = scene.zone.eq[6].y;
    } else {
        return vec3<f32>(0.0);
    }
    if s <= mid {
        // C to B: bytes truncate toward zero as the original's float-to-fixed does.
        let b = floor(clamp(select(1.0, s / mid, mid > 0.0), 0.0, 1.0) * 255.0) / 255.0;
        return vec3<f32>(0.0, b, 1.0 - b);
    }
    let a = floor(clamp((s - mid) / (1.0 - mid), 0.0, 1.0) * 255.0) / 255.0;
    return vec3<f32>(a, 1.0 - a, 0.0);
}

fn eq_level(band: i32) -> f32 {
    return scene.zone.eq[7 + band / 4][band % 4];
}

fn eq_mix(rows: array<vec3<f32>, 3>, weights: vec3<f32>) -> vec3<f32> {
    return rows[0] * weights.x + rows[1] * weights.y + rows[2] * weights.z;
}

@diagnostic(off, derivative_uniformity)
fn zone_equaliser(uv: vec2<f32>) -> vec3<f32> {
    let bar = array<vec3<f32>, 3>(scene.zone.eq[0].xyz, scene.zone.eq[1].xyz, scene.zone.eq[2].xyz);
    let back = array<vec3<f32>, 3>(scene.zone.eq[3].xyz, scene.zone.eq[4].xyz, scene.zone.eq[5].xyz);
    // The lookup repeats, as a texture with no address mode set does.
    let at = fract(uv) * 256.0;
    let column = min(i32(at.x), 255);
    let row = min(i32(at.y), 255);
    // The bar's own texel: lit while the height is under `trunc(level * 256)`.
    let height = f32(255 - row);
    let lit = column < 16 && height < floor(clamp(eq_level(min(column, 15)), 0.0, 1.0) * 256.0);
    if lit {
        return eq_mix(bar, eq_weights(column, row));
    }
    // The background reads the same lookup bilinearly, texel centres at half a texel.
    let tap = at - vec2<f32>(0.5);
    let base = vec2<i32>(floor(tap));
    let f = tap - floor(tap);
    let c0 = (base.x + 256) % 256;
    let c1 = (base.x + 257) % 256;
    let r0 = (base.y + 256) % 256;
    let r1 = (base.y + 257) % 256;
    let top = mix(eq_weights(c0, r0), eq_weights(c1, r0), f.x);
    let bottom = mix(eq_weights(c0, r1), eq_weights(c1, r1), f.x);
    return eq_mix(back, mix(top, bottom, f.y));
}

// **2048's fins** (`ZoneFin2048`, `docs/rendering/2048-zone-growing.md`, "The fins"), read off
// the vertex program of `zonefc06_colour_emissive_scalar_01` (#32): `b` is a tent around
// `centre` in the distance from the eye, `1 - min(1, |d - centre| * inverse width)`, and
// the vertex rises along its world normal by `amplitude * scale * b * d * (1 - y) - lift`, `d`
// its distance from the eye before the rise. `y` is the dataset's height ramp and `lift` its
// first lane (`dataset.x`); the vertex hands `y * b` on, which the fragment squares.
// `scene.zone.fin` is `(amplitude, centre, inverse width, scale)`, zero outside a native 2048
// Zone race (no vertex is a fin there); with no front running the amplitude is zero and the centre
// far away, which lifts nothing and weights every fin by zero.
fn zone_fin(world: vec3<f32>, normal: vec3<f32>, dataset: vec2<f32>) -> vec4<f32> {
    let fin = scene.zone.fin;
    let ramp = dataset.y - 16.0;
    let d = distance(world, scene.fog.camera);
    let b = 1.0 - min(1.0, abs(d - fin.y) * fin.z);
    let rise = fin.x * fin.w * b * d * (1.0 - ramp) - dataset.x;
    return vec4<f32>(world + normal * rise, ramp * b);
}
