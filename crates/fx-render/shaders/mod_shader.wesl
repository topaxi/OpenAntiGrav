// The side of a mod's shader the engine writes: bindings, vertex stages and the fragment entry.
// `oag_fx_render::mod_shader` puts the mod's file in front of this text, so naga's line numbers are
// the mod's own, and renames `mod_fragment` below out of the way; this one is what a draw with
// no shader of its own runs. `docs/architecture/wasm-extensions/mod-shaders.md` is the contract.

import oag_shaders::target::{linear_out, gamma_to_target, target_in, target_out, target_to_gamma};

// What a mod's `mod_fragment` is handed.
struct ModInput {
    // 0..1 across the surface, y down: a quad's corners, a beam's length (x) and width (y),
    // the view for a screen fill.
    uv: vec2<f32>,
    // 0..1 across the view, y down.
    screen_uv: vec2<f32>,
    // Where the fragment is in the world; zero on a screen fill.
    world: vec3<f32>,
    // Straight alpha, gamma-authored: the command's colour, or a particle's.
    colour: vec4<f32>,
    // Seconds on the race's world clock.
    time: f32,
    // How far short of this tick the frame is drawn, in ticks: -1..0, and 0 on the tick itself.
    // A scalar a module steps once a tick reads smoothly as `value + rate * between`.
    between: f32,
};

struct ModFrame {
    view_projection: mat4x4<f32>,
    // The camera that drew the engine texture; identity with none.
    engine_view_projection: mat4x4<f32>,
    // The view's own craft in eye space, where it is drawn.
    craft: mat4x4<f32>,
    // A screen fill's colour.
    fill: vec4<f32>,
    params: array<vec4<f32>, 1>,
    time: f32,
    // The draw alpha minus one, as `psys.wesl` carries it.
    between: f32,
    // 1.0 where the engine texture holds a picture for this view.
    engine_bound: f32,
    // 1.0 on a frame whose tick cut the camera.
    cut: f32,
    // The tangents of half the view's field, across and up.
    lens: vec2<f32>,
    pad_lens: vec2<f32>,
    // The scene's distance fog, for a track surface (`fs_mesh`): colour and whether it is on,
    // then near, far, density and curve, then the eye and the lit programs' output scale.
    fog_colour: vec4<f32>,
    fog_range: vec4<f32>,
    fog_eye: vec4<f32>,
};

@group(0) @binding(0) var<uniform> oag_frame: ModFrame;
@group(0) @binding(1) var oag_mod_texture: texture_2d<f32>;
@group(0) @binding(2) var oag_engine_texture: texture_2d<f32>;
@group(0) @binding(3) var oag_sampler: sampler;
@group(0) @binding(4) var oag_surface_texture: texture_2d<f32>;

// The PNG the shader's header names; opaque white with none.
fn mod_texture(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(oag_mod_texture, oag_sampler, uv, 0.0);
}

// The surface's texture coordinate steps across the screen, for `surface_texture`'s mip level:
// taken in `fs_mesh`, since a derivative needs uniform control flow and a mod's own need not be.
var<private> oag_surface_step: mat2x2<f32>;

const OAG_HALF_MAX: f32 = 65504.0;
override oag_cutout: f32 = -1.0;

// A track surface's own material texture, gamma-authored; opaque white on anything else and on a
// surface with none. Filtered for where the surface is on screen, whatever `uv` is asked for.
fn surface_texture(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleGrad(oag_surface_texture, oag_sampler, uv, oag_surface_step[0], oag_surface_step[1]);
}

// The picture the engine provides, gamma-authored and opaque whatever the scene target stores
// (its alpha is the bloom's glow mask, not coverage), so a shader that returns it writes back
// what the scene holds; transparent black with no picture for this view, and for the
// `oag_uv_behind` that `engine_uv` gives a point behind the camera that drew it.
fn engine_texture(uv: vec2<f32>) -> vec4<f32> {
    if !engine_texture_bound() || any(abs(uv) >= vec2<f32>(OAG_UV_BEHIND_LIMIT)) {
        return vec4<f32>(0.0);
    }
    let stored = textureSampleLevel(oag_engine_texture, oag_sampler, uv, 0.0).rgb;
    return vec4<f32>(target_to_gamma(target_in(stored), linear_out), 1.0);
}

// Whether `engine_texture` holds a picture.
fn engine_texture_bound() -> bool {
    return oag_frame.engine_bound > 0.5;
}

// Whether this frame's tick cut the camera (a craft put elsewhere on it: a `transit`'s exit),
// so the picture is not blended with the tick before while `input.between` still runs -1..0.
fn camera_cut() -> bool {
    return oag_frame.cut > 0.5;
}

// What `engine_uv` returns for a point at or behind the camera's plane, and the magnitude from
// which `engine_texture` reads a coordinate as that.
const OAG_UV_BEHIND = 1.0e6;
const OAG_UV_BEHIND_LIMIT = 1.0e5;

// Where `world` lands in the engine texture, through the camera that drew it. A point at or
// behind the camera's plane has no place in the picture: it gets a coordinate far outside it,
// which `engine_texture` reads as transparent black.
fn engine_uv(world: vec3<f32>) -> vec2<f32> {
    let clip = oag_frame.engine_view_projection * vec4<f32>(world, 1.0);
    if clip.w <= 1.0e-4 {
        return vec2<f32>(OAG_UV_BEHIND);
    }
    return clip.xy / clip.w * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
}

// The view's own craft as it is drawn, in eye space (the eye at the origin looking down -z, x
// right, y up): the columns are its right, its up, its back and where it is, a rigid frame with
// no scale. A craft out of the world in a transit is where its camera follows it.
fn craft_frame() -> mat4x4<f32> {
    return oag_frame.craft;
}

// The ray from the eye through the point `screen_uv` of the view, in eye space, its z -1: a
// point `d` units ahead along it is `eye_ray(uv) * d`.
fn eye_ray(screen_uv: vec2<f32>) -> vec3<f32> {
    let across = (screen_uv - vec2<f32>(0.5)) * vec2<f32>(2.0, -2.0);
    return vec3<f32>(across * oag_frame.lens, -1.0);
}

// The view's width over its height: what a circle on `screen_uv`, which is 0..1 both ways,
// needs to stay round.
fn view_aspect() -> f32 {
    return oag_frame.lens.x / oag_frame.lens.y;
}

fn mod_fragment(input: ModInput) -> vec4<f32> {
    // The helpers above are the contract, so nothing may strip them from this text.
    let unused = mod_texture(vec2<f32>(0.0)) * 0.0 + engine_texture(engine_uv(vec3<f32>(0.0))) * 0.0
        + vec4<f32>(craft_frame()[3].xyz + eye_ray(vec2<f32>(0.5)), view_aspect()) * 0.0
        + surface_texture(vec2<f32>(0.0)) * 0.0;
    return input.colour + unused * select(0.0, 1.0, engine_texture_bound() || camera_cut());
}

struct Varying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) world: vec3<f32>,
    @location(3) screen: vec4<f32>,
};

// `psys.wesl`'s `ParticleInput`: an effect's particles and a beam share the one list.
struct SurfaceVertex {
    @location(0) position: vec3<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) texcoord: vec2<f32>,
    @location(5) shift_xy: vec2<f32>,
    @location(6) shift_z: f32,
};

@vertex
fn vs_surface(in: SurfaceVertex) -> Varying {
    var out: Varying;
    let world = in.position + vec3<f32>(in.shift_xy, in.shift_z) * oag_frame.between;
    out.clip = oag_frame.view_projection * vec4<f32>(world, 1.0);
    out.uv = in.texcoord;
    out.colour = in.colour;
    out.world = world;
    out.screen = out.clip;
    return out;
}

// One triangle over the viewport, as the screen flash draws.
@vertex
fn vs_fill(@builtin(vertex_index) index: u32) -> Varying {
    var out: Varying;
    let x = f32((index << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(index & 2u) * 2.0 - 1.0;
    out.clip = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x, -y) * 0.5 + vec2<f32>(0.5);
    out.colour = oag_frame.fill;
    out.world = vec3<f32>(0.0);
    out.screen = out.clip;
    return out;
}

// The largest value a half float holds: a scene target of the linear kind stores one, and a
// value past it would be infinity, which the bloom's blur spreads across the frame.
const SCENE_MAX: f32 = 65504.0;

// A shader's gamma-authored colour as the target stores it. A target that computes in linear
// light is a float one, which keeps a value above 1 for the bloom and the tonemap (a bright
// highlight read back through `engine_texture` stays bright); one that stores encoded values
// clamps at white in `target_out`, as the console's packer does. A gamma target is an
// 8-bit one and clamps here. Nothing is stored below 0.
fn scene_rgb(rgb: vec3<f32>) -> vec3<f32> {
    if linear_out > 0.5 {
        return min(gamma_to_target(max(rgb, vec3<f32>(0.0)), linear_out), vec3<f32>(SCENE_MAX));
    }
    return gamma_to_target(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), linear_out);
}

@fragment
fn fs_main(in: Varying) -> @location(0) vec4<f32> {
    let screen_uv = in.screen.xy / in.screen.w * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    let shaded = mod_fragment(ModInput(in.uv, screen_uv, in.world, in.colour, oag_frame.time, oag_frame.between));
    let rgb = scene_rgb(shaded.rgb);
    return vec4<f32>(target_out(rgb), shaded.a);
}

// A backdrop's depth: nearer than anything the pass draws at its own depth, so what is drawn
// after the backdrop is hidden where it stands, and behind the slice the view's own craft is
// drawn in (`oag_raceplay`'s `Draw::Depth`), so that craft is not.
const BACKDROP_DEPTH: f32 = 0.002;

struct Backdrop {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// How much alpha makes a backdrop's texel stand in for the world. Under it the texel is a
// fringe: a glow, a soft edge, something fading out.
const BACKDROP_ALPHA: f32 = 0.5;

// A fill drawn before the crafts (`fill = "backdrop"`): where it is at least half there it takes
// the world's depth away with it; the rest of it is `fs_fringe`'s, and the world stands.
@fragment
fn fs_backdrop(in: Varying) -> Backdrop {
    let screen_uv = in.screen.xy / in.screen.w * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    let shaded = mod_fragment(ModInput(in.uv, screen_uv, in.world, in.colour, oag_frame.time, oag_frame.between));
    if shaded.a < BACKDROP_ALPHA {
        discard;
    }
    let rgb = scene_rgb(shaded.rgb);
    return Backdrop(vec4<f32>(target_out(rgb), shaded.a), BACKDROP_DEPTH);
}

// What `fs_backdrop` left of a backdrop: its texels under `BACKDROP_ALPHA`, drawn where a fill
// is, after every world layer and over the crafts, hiding nothing.
@fragment
fn fs_fringe(in: Varying) -> @location(0) vec4<f32> {
    let screen_uv = in.screen.xy / in.screen.w * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    let shaded = mod_fragment(ModInput(in.uv, screen_uv, in.world, in.colour, oag_frame.time, oag_frame.between));
    if shaded.a >= BACKDROP_ALPHA {
        discard;
    }
    let rgb = scene_rgb(shaded.rgb);
    return vec4<f32>(target_out(rgb), shaded.a);
}

// A track surface: the mesh's own vertices where the circuit draws them, so the depth of the
// mesh's own draw, which ran first, is the one tested against.
struct MeshVertex {
    @location(0) position: vec3<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) texcoord: vec2<f32>,
};

@vertex
fn vs_mesh(in: MeshVertex) -> Varying {
    var out: Varying;
    out.clip = oag_frame.view_projection * vec4<f32>(in.position, 1.0);
    out.uv = in.texcoord;
    out.colour = in.colour;
    out.world = in.position;
    out.screen = out.clip;
    return out;
}

// `mesh-render`'s `fog.wesl` for a surface with neither a second fog nor the unfogged mark: the
// GE's linear ramp over radial distance, or HD's exponential over view depth.
fn surface_fog(rgb: vec3<f32>, world: vec3<f32>, view_depth: f32) -> vec3<f32> {
    let near = oag_frame.fog_range.x;
    let far = oag_frame.fog_range.y;
    let distance = length(world - oag_frame.fog_eye.xyz);
    let linear_factor = clamp((far - distance) / max(far - near, 1e-6), 0.0, 1.0);
    let scaled = oag_frame.fog_range.z * view_depth;
    let authored_factor = clamp(exp(-scaled * scaled), 0.0, 1.0);
    let factor = mix(linear_factor, authored_factor, oag_frame.fog_range.w);
    return mix(oag_frame.fog_colour.rgb * oag_frame.fog_eye.w, rgb, mix(1.0, factor, oag_frame.fog_colour.w));
}

@fragment
fn fs_mesh(in: Varying) -> @location(0) vec4<f32> {
    oag_surface_step = mat2x2<f32>(dpdx(in.uv), dpdy(in.uv));
    // A cut-out material's holes are the shader's too (`alpha_test.wesl`'s strict `<=`).
    if oag_cutout >= 0.0 && surface_texture(in.uv).a * in.colour.a <= oag_cutout {
        discard;
    }
    let screen_uv = in.screen.xy / in.screen.w * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    let shaded = mod_fragment(ModInput(in.uv, screen_uv, in.world, in.colour, oag_frame.time, oag_frame.between));
    // Held to what a blend and a float target can carry, so a mod's overflow or divide by zero
    // stays on its own surface.
    let held = clamp(shaded, vec4<f32>(0.0), vec4<f32>(vec3<f32>(OAG_HALF_MAX), 1.0));
    let rgb = surface_fog(scene_rgb(held.rgb), in.world, in.screen.w);
    return vec4<f32>(target_out(rgb), held.a);
}
