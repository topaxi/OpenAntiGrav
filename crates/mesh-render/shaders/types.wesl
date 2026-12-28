// Every struct the mesh shader shares: uniform blocks, vertex in/out, the MRT output.

struct Uniforms {
    view_projection: mat4x4<f32>,
    model: mat4x4<f32>,
    // Which layer of the per-craft sun-occlusion array this model samples,
    // **plus one** - `0.0` for none, which is every draw but a craft's hull
    // under `original` or `mapped` on a title whose hull reads the map.
    // **Negative, `-(layer + 1)`, names a layer read by its depth map alone**
    // with nine compared taps (`circuit_shade` in `shadow.wesl`). See
    // `sun_occlusion` below and `oag_render::shadow::occlusion`. It sits in
    // this slot to keep the layout `UNIFORMS_SIZE` and four other pipelines
    // mirror.
    //
    // Three trailing f32 fields rather than a vec3: WGSL aligns vec3 to 16
    // bytes, which would silently insert padding this struct's Rust mirror
    // (a flat, tightly packed repr(C)) does not have.
    sun_occlusion_layer: f32,
    // The model's own animation clock, seconds: what an HD material's
    // `UV_offset` is bound to (`slots::CLOCK_SCROLL_RING`/`_HALO`). Zero for
    // every other draw.
    model_clock: f32,
    // A second per-draw scalar: `ColourAnim` on the Bomb's fireball
    // (`slots::BOMB_FIRE`), a float the blast owns. Zero for every other draw.
    model_colour: f32,
    // Pulse's hull light scales, packed `ambient | directional << 8` as an
    // integer-valued float; `0.0` is the default `255` for both. Written for a
    // craft's hull alone.
    hull_scale: f32,
    // Which layer of the per-craft environment-probe array this model's hull is
    // lit from, **plus one** - `0.0` for none. Wipeout HD's hull draws its
    // ambient as `4 * paraboloidIblTex[n]`, a blend of the circuit's own baked
    // `.probes` (`oag_vex::probes`); `0.0` keeps the constant ambient every
    // other draw uses. The three f32s after it are padding, not a vec3, for
    // the alignment reason `sun_occlusion_layer` gives.
    env_layer: f32,
    // The probe tint `iblScalePower`: `.x` the rgb scale, `.y` the desaturation lerp.
    env_gain: f32,
    env_desat: f32,
    // A track module's `grade-sky`: how far this draw's colour is mixed toward a grey,
    // rainy one, `0.0..=1.0`. Written for the sky alone; `0.0` is the identity and
    // skips the branch.
    sky_grey: f32,
    // Pulse's point and spot lights for a hull, `oag_mesh::hull_points::HullPointLights`:
    // per slot the unit vector towards the light, `.w` its colour bytes packed
    // `r | g << 8 | b << 16` as an integer-valued float, `0.0` for none.
    hull_point: array<vec4<f32>, 2>,
    // The previous simulation tick's `view_projection * model`, premultiplied.
    // **Deliberately not symmetric with the pair above**: fog and lighting
    // need world position, so the current camera and model stay separate;
    // velocity needs only clip position, and splitting this one back into a
    // pair would add 64 bytes to every draw for nothing. Applied to the same
    // node-transformed local position `vs_main` builds `world` from - the
    // node matrices are this frame's, so scenery moved by an `Anim Transform`
    // carries camera velocity only, a recorded approximation.
    prev_mvp: mat4x4<f32>,
};

// Each material's authored texture transform, already sampled for this frame
// on the CPU - `xy` is `TEXSCALE`, `zw` is `TEXOFFSET`. Entry 0 is the
// identity, so a vertex whose `anim` is 0 costs one indexed load and no
// branch.
//
// A fixed-size array rather than a storage buffer: this has to run on the GL
// backend too, where a vertex shader may not read storage. `16_Track`, the
// heaviest circuit measured, authors 17 distinct tracks, so the ceiling is
// generous - `oag_mesh::mesh::ANIM_TRACK_LIMIT` holds the same number and
// the builder clamps against it.
struct TexAnims {
    transform: array<vec4<f32>, 64>,
};

// The authored fog of whichever `fogCube` volume the camera is inside, already
// interpolated across that volume on the CPU - see `oag_formats::fog`. Its own
// bind group rather than fields on `Uniforms`, because that struct is mirrored
// by every pipeline in this crate and by the asset viewer, and only the ones
// that fog need these.
struct Fog {
    colour: vec3<f32>,
    // Distance at which fog begins. Beyond `far` it is total. `enabled` is 0.0
    // or 1.0 rather than a branch so the sky and the viewer can bind a
    // zeroed buffer and get no fog without a second pipeline.
    near: f32,
    camera: vec3<f32>,
    far: f32,
    enabled: f32,
    // Wipeout HD's fog coefficient - see `curve`.
    density: f32,
    // 0.0: the GE's linear ramp over radial distance (Pulse). 1.0: Wipeout
    // HD's curve, read out of its own fragment microcode - every fogged
    // .rcsmaterial variant computes `exp(-(density * view_depth)^2)` (a MUL by
    // log2(e) into EX2_SAT, the product squared and negated) and lerps the fog
    // colour in by it. The distance is the clip-space w its vertex programs
    // write into the interpolant, i.e. view depth, not radial distance.
    curve: f32,
    // Levels added to the PSP slope law's - the player's TEXTURE DETAIL, see
    // `mesh_render::TextureDetail::level_shift`. 0.0 is the recovered law, and
    // what a zeroed buffer holds.
    texlod_shift: f32,
    // The enhanced weather's wet road, 0..1 - `mesh_render::Fog::wet`. Zero is
    // the original's dry road, and the only value any other title writes.
    wet: f32,
    // The camera's part of a Pulse texture's level bias, as the change from the
    // race camera's - `mesh_render::texlod::texlod_frame_shift`. 0.0 is that camera.
    texlod_frame: f32,
};

// The light rig a Wipeout HD circuit authors in its own `.envsettings`, or the
// stand-in below when nothing does. `enabled` is 0.0 or 1.0 rather than a
// branch, for the reason `Fog::enabled` is: one pipeline, not two.
//
// The direction, the sun's colour and the ambient are all the disc's,
// magnitude included - see `mesh_render::Light`. What is not the disc's is
// the tonemap: this target saturates in its place.
struct Light {
    direction: vec3<f32>,
    enabled: f32,
    ambient: vec3<f32>,
    // The lit programs' output scale: 0.5 where they end on `/2`, else 1.0.
    output_scale: f32,
    sun: vec3<f32>,
    // 1.0 where the prelit term is Wipeout: Omega Collection's - see
    // `mesh_render::Light::with_nova_prelit` and `lit_texel`.
    nova: f32,
    // The prelit (baked-lightmap) curve and the specular weight, from the
    // circuit's `.envsettings`, applied exactly where its own fragment
    // microcode applies them - see `lit_texel` and `mesh_render::Light`.
    prelit_scale: vec3<f32>,
    specular_scale: f32,
    prelit_power: vec3<f32>,
    prelit_bias: f32,
    // Pulse's GE light list for a hull - `oag_mesh::hull_lights::HullLights`. `.w` of
    // the ambient is the switch, `.w` of each direction that light's enable.
    hull_ambient: vec4<f32>,
    hull_direction: array<vec4<f32>, 4>,
    hull_diffuse: array<vec4<f32>, 4>,
    // Omega's `liveLighting0specular` (`mesh_render::Light::sun_specular`); zero elsewhere.
    sun_specular: vec4<f32>,
    // Omega's `shadowLightDirection` (`.w` 1.0 where authored) and `shadowLightSpecularDiffuse`
    // (power `.x`, scale `.y`); `mesh_render::Light::with_shadow_light`. Zero elsewhere.
    shadow_light: vec4<f32>,
    shadow_light_specular: vec4<f32>,
    // The probe gain every craft hull takes in HD's Zone frame where `.w` is 1.0, the
    // probe desaturated to its luma (`mesh_render::Light::hull_probe_tint`); zero elsewhere.
    hull_probe_tint: vec4<f32>,
    // The floor under a turned selection craft (`mesh_render::Light::viewer_fill`): direction
    // towards the viewer in `xyz`, grey level in `w`; zero everywhere else.
    viewer_fill: vec4<f32>,
};

// One of the two colour groups a Zone stage authors - `mesh_render::ZoneSet`.
struct ZoneSet {
    // `zoneEffect<Inner|Outer>`: the showing stage's `Texture Colour`. `.w`
    // is `EQ brightness`: how hard the visualiser glow drives at this stage,
    // `0.0` before the race starts and `20.0` from `Sub Venom` on for the
    // track set - see `zone_glow` below.
    effect: vec4<f32>,
    // `zoneBase<Inner|Outer>`: `Base Colour Highlight`, the `rim^10`
    // summand. `.w` unused - the exponent is a microcode literal.
    base: vec4<f32>,
    // `zoneBaseAlt<Inner|Outer>`: `Base Colour`, the `rim^5` summand.
    base_alt: vec4<f32>,
};

// The Zone effect's per-stage parameters. See `mesh_render::Zone`, which
// carries the microcode this reproduces and, more importantly, the list of
// terms deliberately left out of it for want of a source on the disc.
struct Zone {
    // `zoneColourTint.xy`, the `.effectSettings` keys `Texture U/V scale`.
    uv_scale: vec2<f32>,
    // 1.0 only when every input this path reads resolved off the disc.
    enabled: f32,
    // `zoneColourTint.w`: the stage-transition sphere's radius this frame.
    radius: f32,
    // `zoneOrigin`: the sphere's centre, the local craft's world position.
    origin: vec4<f32>,
    // The showing stage's two groups - `zone*Inner`: the `Track.*` group,
    // published beside `zone_tex` for a chunk whose `slots` carry
    // `ZONE_TRACK`; the `Scene.*` group beside `zone_scene_tex` for every
    // other chunk. Which is the file's own per-chunk bit - see `zone_set`
    // below and `mesh_render::Zone`.
    track: ZoneSet,
    scene: ZoneSet,
    // The stage being swept out - `zone*Outer` - for a fragment outside the
    // sphere. Equal to the pair above whenever no transition is in flight.
    track_outer: ZoneSet,
    scene_outer: ZoneSet,
    // `zoneAnisoPower` for `aniso`'s four ramps, in their order.
    aniso_power: vec4<f32>,
    // `.x` 1.0 on a Zone arena (the aniso shape), 0.0 on a circuit.
    // `.w` 1.0 where the Zone frame lights a Zone-program chunk by the stage's rig alone.
    shape: vec4<f32>,
    // Scene inner, Scene outer, Track inner, Track outer: 17 texels each.
    // See `mesh_render::Zone::aniso` and `zone_aniso` in `zone.wesl`.
    aniso: array<vec4<f32>, 68>,
    // 2048's `Zone_Colour<k>` (rgb) and `Zone_Colour<k>_Emissive` (w) of the
    // showing stage, and the light they take: ambient (`.w` 1.0 when the
    // stage colours are in force), sun diffuse, sun direction.
    stage_colours: array<vec4<f32>, 8>,
    stage_light: array<vec4<f32>, 3>,
    // 2048's growing surface: the scenery's 32 palette texels then the road's, and its
    // factors. See `mesh_render::Zone::growing_palette` and `zone_growing` in `zone.wesl`.
    growing_palette: array<vec4<f32>, 64>,
    growing: vec4<f32>,
    // 2048's equaliser surfaces: bar colours A, B, C, background colours A, B, C, the two
    // mid-band heights in `.xy`, then the sixteen band levels. See `mesh_render::Zone::eq`
    // and `zone_equaliser` in `zone.wesl`.
    eq: array<vec4<f32>, 11>,
    // 2048's fins: amplitude, the tent's centre, one over its half width, the rise's scale.
    // See `mesh_render::Zone::fin` and `zone_fin` in `zone.wesl`.
    fin: vec4<f32>,
    // 2048's `Zone_Background` (rgb), the showing stage's, for the pixelated surfaces.
    background: vec4<f32>,
    // 2048's cube field: the ramp's three stops and the emissive in `[0].w`. See
    // `mesh_render::Zone::cube`.
    cube: array<vec4<f32>, 3>,
    // The share of the stage ambient (`.x`) and sun (`.y`) withheld from a chunk on its Zone
    // program. `.z` is added to the visualiser glow's `N.y - 0.5` (`zone_glow`).
    surface_light_cut: vec4<f32>,
};

// Wipeout HD's SPU vertex lights, in the record layout `SpuLight_AddCandidate`
// stores: `position.xyz` and the falloff exponent `w`, then `colour.rgb` and
// the range `D`. `mesh_render::SpuLights` is the mirror; see `spu_light_sum`
// below for the formula and where the evidence for it lives. A fixed-size
// array on the same GL-backend grounds as `TexAnims`: the sum runs in the
// vertex stage, which may not read storage there. 128 is the original's own
// candidate cap; a race fills 8.
struct SpuLight {
    position: vec4<f32>,
    colour: vec4<f32>,
};

struct SpuLights {
    // `.x` is the live count; the other lanes pad to the array's alignment.
    count: vec4<u32>,
    lights: array<SpuLight, 128>,
};

struct Scene {
    fog: Fog,
    light: Light,
    // Engine parameter slot 0, `time`: a global clock in seconds, splatted to
    // four lanes as Wipeout HD's draw-state builders bind it, except that `y`
    // carries the frame-context clock a capture imposes. See `mesh_render::Scene::time`.
    time: vec4<f32>,
    zone: Zone,
    shadow: ShadowMap,
    spu_lights: SpuLights,
    // World to each craft's sun-occlusion map's clip space, one per layer of
    // `sun_occlusion_tex` - the `directionalLight0Proj` a Wipeout HD hull is
    // bound. Read only by the layer `uniforms.sun_occlusion_layer` names.
    sun_occlusion: array<mat4x4<f32>, 8>,
    // Each craft's shadow map on the road - `mesh_render::CraftShadow`. Read by
    // `craft_shadow_coverage` in the coverage mode only.
    craft_shadow: array<CraftShadow, 8>,
    // World to the behind-the-glass target's clip space, the original's
    // `refractProject`; read by the tunnel glass alone. See
    // `mesh_render::Scene::refraction`.
    refraction: mat4x4<f32>,
    // The Quake's travelling displacement - `oag_mesh_render::mesh_render::QuakeWave`,
    // read by `quake.wesl` for the surfaces whose vertex carries `quake`.
    quake: array<QuakeWave, 2>,
    // `mesh_render::Scene::sea_reflection`: `x` the sea's `distortion`, `y` 1.0 where the planar
    // reflection target is bound in `behind_glass_tex` through `refraction`, `zw` the largest
    // texture coordinate inside the rectangle that target was drawn into (1.0 at full size).
    sea_reflection: vec4<f32>,
    // `mesh_render::Scene::track_fog`.
    track_fog: TrackFog,
};

// The stage's `Lighting.Track Fog colour` and `density`, for a track chunk. `authored` is 0.0
// where the file names none, which every draw outside a Zone-family race holds.
struct TrackFog {
    colour: vec3<f32>,
    density: f32,
    authored: f32,
    linear: f32,
    near: f32,
    far: f32,
};

// One craft's map on the road: world to its orthographic sun view, and where
// its map sits in `shadow_tex` (x, y, width, height in 0..1; width 0 for none).
struct CraftShadow {
    matrix: mat4x4<f32>,
    rect: vec4<f32>,
    // The craft's centre and, in `w`, the squared radius of the sphere its map
    // can shadow within.
    centre: vec4<f32>,
};

// Wipeout HD's four `StaticQuake` registers. `point_b.w` is the amplitude
// (zero when no wave is in flight, which makes the displacement the identity)
// and `point_a.w` the radius of influence. See `quake.wesl`.
struct QuakeWave {
    point_b: vec4<f32>,
    point_a: vec4<f32>,
    offset: vec4<f32>,
    up: vec4<f32>,
};

// The shadow map's projection and how hard it darkens. See
// `mesh_render::ShadowMap`, which carries the microcode this is read from and
// the line between what Wipeout HD does and what this renderer decided.
struct ShadowMap {
    // World to the map's own clip space.
    matrix: mat4x4<f32>,
    // Zero for off, which is what every title but a shadowed one binds.
    strength: f32,
    // 1.0 = Wipeout HD's coverage map, read by the track alone. 2.0 = the
    // `mapped` tier's depth map, read by everything. See
    // `mesh_render::ShadowMap`.
    mode: f32,
    // How far a receiver is pushed towards the light before comparing, in the
    // depth map's own units. Ours; a depth comparison without it makes a lit
    // surface shadow itself.
    depth_bias: f32,
    // `depth_bias` for the far layer, in its own depth units.
    far_depth_bias: f32,
    // World to the far layer's clip space: the `mapped` tier's second cascade,
    // out past the near box's edge. See `mesh_render::ShadowMap::far_matrix`.
    far_matrix: mat4x4<f32>,
};

// The world matrix of each `Anim Transform` node the model carries, sampled for
// this frame on the CPU. Binding 1 of group 3 rather than a group of its own:
// wgpu guarantees four bind groups and 0 to 3 are already taken.
//
// Slot 0 is the identity, which is what
// `GpuVertex::xform == 0` selects, so static geometry costs one indexed load and
// no branch - the same shape as `TexAnims` above.
//
// Column-major, which is what `oag_formats::vex`'s row-major-row-vector layout
// already is when read as a `mat4x4<f32>`: `transform_point` computes
// `p.x*m[0] + p.y*m[4] + p.z*m[8] + m[12]`, which is exactly `M * v`.
struct NodeAnims {
    transform: array<mat4x4<f32>, 768>,
};

// Wipeout HD's additive glow, per material - see `oag_mesh_render::mesh_render::encode::Emissive`
// and `mesh::slots::ADD_SECOND`. The disc's emissive family samples unit 1 at
// `(u, (v + a) * b + time)`, multiplies by a tint and **adds** the result to
// the albedo gated by the diffuse alpha, where everything below *selects*
// between the two textures. Slot 0 is all zeros, which adds nothing, and is
// what `slots::material_index == 0` selects.
//
// The one table here that is not resampled every frame: `tint`, `a` and `b`
// are authored constants and `scene.time` is already a uniform, so this is
// written once at build.
struct Emissives {
    // `rgb` the tint, `w` the coordinate offset `a`.
    tint_offset: array<vec4<f32>, 128>,
    // `x` the coordinate scale `b`, `y` whether the clock moves this layer.
    scale: array<vec4<f32>, 128>,
};

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) texcoord: vec2<f32>,
    @location(4) lit: f32,
    @location(5) anim: u32,
    @location(6) lightmap_texcoord: vec2<f32>,
    @location(7) xform: u32,
    // HD's sun-occlusion mask - see `oag_mesh::mesh::GpuVertex::sun_mask`.
    // Not carried by `colour.a`, which is already the boost plume's baked
    // falloff on other titles and part of a `Written` model's glow mask.
    @location(8) sun_mask: f32,
    // Which texture this surface's colour and coverage come from - see
    // `oag_mesh::mesh::slots`, whose bit layout this file decodes and which
    // is changed together with it. Read off the material's own fragment
    // microcode; `slots::DEFAULT` is the first texture's colour and the first
    // texture's alpha, which is what every title but Wipeout HD carries.
    @location(9) slots: u32,
    // This material's specular exponent, resolved per material - see
    // `oag_mesh::mesh::vertex::GpuVertex::specular_exponent`.
    @location(10) specular_exponent: f32,
    // What this surface stamps into the bloom's glow mask - see
    // `oag_mesh::mesh::GpuVertex::glow` and `glow_stamp` below.
    @location(11) glow: f32,
    // The second diffuse coordinate set - see `oag_mesh::mesh::GpuVertex::texcoord2`.
    @location(12) texcoord2: vec2<f32>,
    // `1.0` for a surface the Quake's displacement reaches - see
    // `oag_mesh::mesh::GpuVertex::quake` and `quake.wesl`.
    @location(13) quake: f32,
    // The hull's authored tangent, `Unorm8x4` - see `oag_mesh::mesh::GpuVertex::tangent`.
    // `xyz` is `2b - 1`, `w` the factor on the binormal; all zero where the
    // material reads no normal map.
    @location(14) tangent: vec4<f32>,
    // The batch's authored depth bias, `0..9` - see `depth_bias.wesl`.
    @location(15) depth_bias: f32,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) texcoord: vec2<f32>,
    // `x` the vertex's `lit`; `yzw` Wipeout HD's `IleVertex` curve of its colour set,
    // `prelit_scale * pow(colour, prelit_power)`, which the original's vertex program computes
    // per vertex and interpolates (`LG2`/`MUL`/`EX2`/`MUL` into `o[TC0]`,
    // docs/ghidra/functions/ps3-hdfury-eu/renderer.md, "The vertex curve is per vertex").
    // One location for both: all fifteen are taken.
    @location(3) lit_light: vec4<f32>,
    @location(4) world: vec3<f32>,
    // `xy` the lightmap's coordinate, `zw` the second diffuse set
    // (`GpuVertex::texcoord2`): carried in the one location rather than a
    // fifteenth, which the GL backend has little room for.
    @location(5) lightmap_texcoord: vec4<f32>,
    // Clip-space w, which for a perspective projection is view-space depth.
    // What Wipeout HD's own vertex programs hand their fog - see `Fog::curve`.
    @location(6) view_depth: f32,
    @location(7) sun_mask: f32,
    // Flat, because it is a property of the material rather than of the
    // vertex: interpolating a bit field would produce roles nothing authored.
    @location(8) @interpolate(flat) slots: u32,
    // This vertex's clip position under the current and the previous tick's
    // cameras, for the velocity target. The current one is carried
    // explicitly rather than recovered from `@builtin(position)`, which by
    // fragment time is framebuffer coordinates; both divides happen per
    // fragment because dividing per vertex and interpolating is not
    // perspective-correct.
    @location(9) cur_clip: vec4<f32>,
    @location(10) prev_clip: vec4<f32>,
    // Flat for the same reason `slots` is: a property of the material, not
    // of the vertex.
    @location(11) @interpolate(flat) specular_exponent: f32,
    // Wipeout HD's SPU vertex-light sum at this vertex - `spu_light_sum`,
    // computed per vertex and interpolated exactly as the original's
    // `SpuVertexColours` stream is. Zero wherever no list is bound.
    @location(12) spu_light: vec3<f32>,
    // `VertexInput::glow`, flat: a batch stamps one value.
    // `x` the vertex's `glow`; `y` the draw's bound word (`quake >> 1`), which on a Wipeout HD
    // circuit names the chunk's spot lights (`spot_light.wesl`). One location for both.
    @location(13) @interpolate(flat) glow: vec2<f32>,
    // The hull's tangent in world space in `xyz` (zero where the material has
    // none) and the binormal's factor in `w` - see `shade.wesl`'s `hull_normal`.
    @location(14) tangent: vec4<f32>,
}

// What the sun added to the colour `lit_texel` returned, in that colour's own space: the amount
// the track's shadowed redraw takes back out (`shadow::shadowed`). `delta` is zero wherever the
// authored rig did not shade the fragment, which makes `shadowed` fall back to its multiply.
struct SunTerms {
    delta: vec3<f32>,
    // Whether `delta` was written for the colour returned: set only where that colour is the
    // generic combine's, so a special combine (the glass floor's facing ramp, the magstrip
    // floor, a light cone) is never charged a sun term it did not contain.
    known: f32,
    // Whether the fragment's own program lights with no sun, so `shadowed` leaves its colour
    // alone: the glass floor's facing-ramp combine (read live on Tech de Ra: neither variant,
    // `0x76fac0` nor `0x7704c0`, samples a shadow map) and the magstrip floor (its shadowed redraw
    // `0x78d0c0` draws the colour the lit pass does). The craft's shadow is absent from the
    // original's frame there.
    exempt: f32,
    // HD's SPU vertex light on a chunk drawn on its Zone program, which the program adds after
    // its fog lerp and outside the surface multiply: zero on every other fragment
    // (`docs/ghidra/functions/ps3-hdfury-eu/detonator-cannon.md`, "The blue wash of a volley").
    after_fog: vec3<f32>,
    // What the same light adds to the `ShadowToAlpha` redraw, which takes it inside its light
    // term: `output_scale * surface * spu`, in the colour's own space, before the fog.
    redraw: vec3<f32>,
}

// A lit fragment: its colour and the sun terms `shadowed` needs to match. Returned together so
// the shadowed redraw cannot be reached without the lit pass that produced its inputs.
struct Lit {
    colour: vec4<f32>,
    sun: SunTerms,
    // The normal-mapped normal of glass whose program bends its sample point by it
    // (`refraction.wesl`), zero everywhere else.
    bent: vec3<f32>,
}
;

// Colour and screen-space velocity together, for the pipelines built against
// the race's two attachments - see `mesh_render::Velocity`.
struct MrtOutput {
    @location(0) colour: vec4<f32>,
    @location(1) velocity: vec2<f32>,
}

// `MrtOutput` for a blended pass that writes its own motion: the velocity
// target blends source-alpha over, so it carries the pass's coverage in `w`.
struct BlendMrtOutput {
    @location(0) colour: vec4<f32>,
    @location(1) velocity: vec4<f32>,
}

// One light: `position.w` the outer distance, `colour.w` the specular scale,
// `falloff.x` the inverse of the outer-inner range, `rows` the world-to-cookie
// matrix, row-vector convention.
struct SpotEntry {
    position: vec4<f32>,
    colour: vec4<f32>,
    falloff: vec4<f32>,
    rows: array<vec4<f32>, 4>,
}

struct SpotTable {
    // The light count, the lights this view's frustum holds as a bit mask, then the two a craft's
    // hull takes, packed as a chunk's are (zero on every table but a hull's).
    count: vec4<u32>,
    // Which lights have a shadow map: four bits a light, the map's rank plus one.
    maps: vec4<u32>,
    lights: array<SpotEntry, 32>,
    // The circuit's cookie, 64x64 texels of one channel, four to a word.
    gobo: array<vec4<u32>, 512>,
}
