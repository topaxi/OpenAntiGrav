//! [`GpuVertex`]: one vertex in the layout `mesh.wesl` declares.
//!
//! Split out of `mesh.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.
//!
//! **The field order in here is the attribute order in
//! `mesh_render::build`'s `vertex_attr_array!`**, and the two have to be
//! changed together - see [`GpuVertex::lightmap_texcoord`] for what happens
//! when they drift.

/// A vertex as the mesh shader expects it.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 4],
    pub texcoord: [f32; 2],
    /// 1.0 to apply the viewer's light rig, 0.0 for geometry that is prelit.
    ///
    /// Track batches carry vertex colours *and* normals, and their colours are
    /// baked lighting. Lighting them again multiplies two lighting terms and the
    /// track comes out nearly black. Ship batches have no vertex colour, so they
    /// need the rig. This is the viewer's own choice, not the game's: the GE
    /// decides per draw from state we have not recovered.
    pub lit: f32,
    /// Which of [`Model::anim_tracks`] transforms this vertex's texture
    /// coordinate, plus one; `0` for a surface that does not animate.
    ///
    /// The shader looks the entry up and applies `uv * scale + offset`, the
    /// GE's own `TEXSCALE`/`TEXOFFSET` arithmetic - see
    /// `docs/ghidra/functions/psp-pulse-usa/texture-animation.md`. The curve
    /// itself is the material's authored keyframe block, sampled on the CPU
    /// once per frame per track rather than per vertex.
    ///
    /// An index rather than the scalar V rate this used to be, because the
    /// authored data is not a scalar V rate. `16_Track` alone carries 17
    /// distinct tracks, and they scroll in U as often as in V - the
    /// `col_display7` displays this project animated downwards actually run
    /// sideways - some diagonally, and the flicker panels step between held
    /// values rather than sliding at all. One `u32` carries all of that for
    /// the same four bytes per vertex the rate cost.
    pub anim: u32,
    /// Where a **lightmap** is sampled, for the surfaces that carry one.
    ///
    /// A second, separate coordinate set, because a lightmap is an atlas: its
    /// coordinates place a surface's own patch inside one texture for the whole
    /// circuit, and they have nothing to do with where the diffuse tiles. On
    /// Wipeout HD it is the `lightmapUV` attribute the chunk's vertex
    /// declaration names outright; every other title leaves it at zero and
    /// binds a white lightmap, so the multiply in `mesh.wesl` is the identity.
    ///
    /// **Field order here is attribute order, and that is load-bearing.**
    /// the renderer's `vertex_attr_array!` lays offsets out in the order the locations
    /// are written, not in field order, so a field inserted *above* an existing
    /// one silently shifts every later attribute's offset - which is exactly
    /// what putting this after `texcoord` did: the diffuse coordinates stayed
    /// right and `lit` and `anim` came out of the wrong bytes, painting the
    /// circuit in flat white. New attributes go on the end, which is why
    /// [`Self::xform`] follows this rather than sitting beside its sibling
    /// [`Self::anim`].
    pub lightmap_texcoord: [f32; 2],
    /// Which of [`Model::anim_nodes`] *moves* this vertex, plus one; `0` for
    /// geometry the file places statically.
    ///
    /// The sibling of [`Self::anim`], and deliberately the same shape: that one
    /// animates the texture coordinate, this one the position. A vertex under
    /// an `Anim Transform` is baked in that node's own space and multiplied by
    /// the node's world matrix in the shader, because the matrix changes every
    /// frame and the bake happens once.
    ///
    /// Declared last rather than next to `anim` for the reason
    /// [`Self::lightmap_texcoord`] gives: this struct's order *is* the
    /// attribute array's order.
    ///
    /// See `oag_vex::vex::anim_anchors` for the split, and
    /// `docs/rendering/scenery-animation.md` for why the class cannot simply be
    /// folded into the bake.
    pub xform: u32,
    /// HD's sun-occlusion mask, `1.0` where nothing is known to occlude it.
    ///
    /// **Not `colour.a`.** That channel is already spoken for twice over - the
    /// PSP/PS2 boost plume's baked alpha falloff, and the bloom pass's glow
    /// mask in `mesh.wesl`'s fragment output - and HD's mask means neither.
    /// `oag_rcs::rcsmodel::Mesh::vertex_light`'s fourth component for a
    /// chunk that carries a colour set, `1.0` (unmasked) for one that does
    /// not and for every non-HD title, which never reads this field at all.
    /// See `docs/ghidra/functions/ps3-hdfury-eu/renderer.md`, "The sun is real
    /// and it is masked".
    pub sun_mask: f32,
    /// Which texture the shader takes this surface's colour and coverage from,
    /// as [`slots`] packs it.
    ///
    /// **Read off the material's own fragment microcode**, not guessed from a
    /// file name: a `.rcsmaterial` variant states which unit it samples for the
    /// picture and which unit and channel it puts in the output alpha, and
    /// `oag_rcs::rcsmaterial::fragment::Program::output_texels` traces it.
    /// See [`slots::DEFAULT`] for what every title that is not Wipeout HD
    /// carries here, which is the behaviour this field replaced.
    ///
    /// Per vertex rather than per draw because the alternative is a second
    /// uniform and a second bind group, and a chunk's vertices are emitted
    /// together anyway - the same argument [`Self::anim`] makes.
    pub slots: u32,
    /// The exponent `mesh.wesl`'s specular term raises `N.H` to.
    ///
    /// **Resolved per material where it can be, off the material's own
    /// fragment microcode** -
    /// `oag_rcs::rcsmaterial::fragment::Program::specular_exponent` -
    /// rather than shared. `32.0` is only the *fallback*: for a non-HD
    /// title, which never varies this field at all; for an HD material the
    /// decoder could not resolve to a value; and for a resolved literal
    /// `0.0`, which reads as `SpecularPower` patched at draw time rather
    /// than a real shininess (`pow(x, 0) = 1` is not a plausible one) - see
    /// that method's own doc comment for the disc-wide evidence. `32.0`
    /// stays a defensible middle value in all three cases: the commonest of
    /// the disc's own round numbers, not this project's invention.
    pub specular_exponent: f32,
    /// The value this surface stamps into the bloom's glow mask, `0..=1`,
    /// where its drawable is built with `mesh_render::GlowMask::Stamped`.
    ///
    /// The original writes the mask through the stencil, never through the
    /// blend, so a surface writes a **constant** rather than its own alpha:
    /// `crate::mesh::glow` reads which one off the batch and its texture. See
    /// `docs/rendering/glow-mask.md`. `0.0` on every surface nothing reads it
    /// for. Last, for the reason [`Self::lightmap_texcoord`] gives.
    pub glow: f32,
    /// The chunk's **second** diffuse coordinate set, `Uv2` in the vertex
    /// declaration (`TC4.zw` in the programs that read it).
    ///
    /// Filled only for the surfaces whose program samples a second picture
    /// through it - HD's Sebenco ice pool, whose pond mask lives on this set
    /// (`mesh::rcs::ice`) - and `[0, 0]` everywhere else. Last, for the reason
    /// [`Self::lightmap_texcoord`] gives.
    ///
    /// **On a PSP/PS2 `.vex` model, `x` is [`ROAD_MARK`] on a road surface** (ours,
    /// not the disc's): a `.vex` authors no second set, so the lane is free, and
    /// the enhanced weather's wet road (`mesh.wesl`'s `wet_road`) reads it. It
    /// reads it only when the scene's `Fog::wet` is above zero, which is Pulse
    /// with the weather setting at `enhanced`, so no other draw looks at it.
    pub texcoord2: [f32; 2],
    /// `1.0` where the Quake's travelling displacement reaches this surface
    /// (`mesh.wesl`'s `quake::lifted`), and `0.0` everywhere else. HD marks the
    /// materials shipping a `StaticQuake` vertex program; 2048 and Omega mark
    /// only the road shapes of the materials that ship it
    /// (`rcs::psp2::quake_lift`). Every vertex of every other title is `0.0`.
    ///
    /// **Per material, read off the disc**: Wipeout HD builds a `Static` and a
    /// `StaticQuake` permutation of the vertex program for the materials the
    /// wave can deform (381 of the disc's 1,632), and the class a draw is issued
    /// under is the only thing that differs between the two. **Which** of those
    /// materials' chunks the original issues as `StaticQuake` is not
    /// established: 50 distinct chunks of a frame's 596 scene draws with the
    /// wave 190 units ahead, 8 with it 400 units away and none in a frame dumped
    /// right after the shot, so it is not "every flagged chunk while a Quake is
    /// up", and this marks every vertex of a flagged material, which lifts
    /// everything of those materials inside the 60-unit radius. See
    /// `docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "Open".
    ///
    /// **A circuit's static road vertex also names its draw's light bound here**: the value is
    /// `2 * (bound + 1) + lift`, so bit 0 is the lift above and the rest is the index plus one into
    /// [`crate::mesh::Model::light_bounds`] ([`crate::mesh::pack_quake`]), `0` for
    /// none. A vertex input is the sixteenth and last, so the lane is shared rather than widened.
    /// Last, for the reason [`Self::lightmap_texcoord`] gives.
    pub quake: f32,
    /// The authored `tangent` of a hull whose material reads a texture as a
    /// tangent-space normal, as the file holds it
    /// (`Unorm8x4` on the wire): `xyz` is `2b - 1`; `w` is the **baked bitangent
    /// scale** `(scale + 1) / 2`, read back as `2w - 1` (see [`TangentFrame`]). `0` - which no unit vector encodes - on every
    /// other vertex, which is what switches the shader's hull normal map off.
    /// See `mesh::rcs::hull_normal`. Last, for the reason
    /// [`Self::lightmap_texcoord`] gives.
    pub tangent: u32,
    /// The batch's authored depth bias, `0.0..=9.0`: `oag_vex::vex::Batch::depth_bias` on a
    /// `.vex` batch, `0.0` on every other vertex.
    ///
    /// `depth_bias.wesl` pulls the vertex toward the camera by `6 * bias` of the original's
    /// depth units, as `sceGuDepthRange(1001 + 6 * bias, 64946 + 6 * bias)` does. A float like
    /// [`Self::quake`]: four bytes on every vertex of every title (100 to 104), the price of not
    /// overloading a lane another title reads. Last, for the reason
    /// [`Self::lightmap_texcoord`] gives. See `docs/rendering/depth-bias.md`.
    pub depth_bias: f32,
}

/// Whether a material's chunks carry their authored `tangent`, and how its vertex program
/// scales the bitangent by the tangent's fourth byte `w`.
///
/// Read per material off the vertex program (`oag_rcs::rcsmaterial::vertex::Program::
/// bitangent_is_signed`), never off the circuit: the original's compile of one circuit family
/// scales `B` by `2w - 1` and another's by the raw `w`
/// (`docs/rendering/hd-track-tone.md`, "Tech de Ra's near-left wall").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TangentFrame {
    /// No tangent: the vertices carry `0`, the shader's off switch.
    #[default]
    Absent,
    /// `B = cross(N0, T) * w`: a `w = 0` vertex has no bitangent.
    Raw,
    /// `B = cross(N0, T) * (2w - 1)`: a `w = 0` vertex has `-cross(N0, T)`.
    Signed,
}

impl TangentFrame {
    /// Whether the material's chunks carry the authored tangent at all.
    #[must_use]
    pub fn carried(self) -> bool {
        self != Self::Absent
    }
}

/// [`GpuVertex::texcoord2`]`[0]` on a `.vex` vertex whose batch draws a road
/// surface; see [`road_texture`].
pub const ROAD_MARK: f32 = 1.0;

/// [`GpuVertex::lightmap_texcoord`]`[0]` on a `.vex` vertex whose batch is drawn with fog
/// disabled (`oag_vex::vex::Batch::takes_no_fog`). A `.vex` model binds a white 1x1 lightmap,
/// so the coordinate samples nothing; the slot word has no free bit. `fog.wesl` tests for a
/// value below half of this, which no authored lightmap coordinate reaches.
pub const NO_FOG_MARK: f32 = -65536.0;

/// Whether a texture's label names a road surface: the disc's own name for the
/// tarmac, `Dsurface6_1.tga` on Fort Gale, so a name test and not a guess at
/// geometry. Chosen, not measured: no field on the disc says "road", this reads
/// the artists' naming. Walls (`Dwall6_1`), pit walls and the rest do not
/// contain the word.
#[must_use]
pub fn road_texture(label: &str) -> bool {
    label.to_ascii_lowercase().contains("surface")
}

/// [`GpuVertex::specular_exponent`]'s fallback - every title but Wipeout HD,
/// and every HD material the decoder could not resolve to a real value.
pub const DEFAULT_SPECULAR_EXPONENT: f32 = 32.0;

/// [`GpuVertex::specular_exponent`] for a surface whose material program has no
/// `pow(N.H, e)` chain to read an exponent from: `mesh.wesl` draws no specular
/// term for it. `pow(x, 0)` is `1`, so no authored shininess is ever this value.
pub const NO_SPECULAR: f32 = 0.0;

/// [`GpuVertex::sun_mask`] for a chunk whose `VertexColour1` is a factor on the
/// light: `-1 - mask`, below zero, which `mesh.wesl` reads as a mode. A hull
/// ignores the mask in that mode; any other draw decodes it back.
#[must_use]
pub fn factor_sun_mask(mask: f32) -> f32 {
    -1.0 - mask
}

/// How [`GpuVertex::slots`] packs a material's texture roles.
///
/// Bit-for-bit the same layout `mesh.wesl`'s `fs_main` decodes; the two are
/// changed together.
pub mod slots {
    /// The second texture is the circuit's baked lighting atlas, so the prelit
    /// curve applies to it and its alpha is the sun mask.
    pub const SECOND_IS_LIGHTMAP: u32 = 1 << 0;
    /// The surface's colour comes from the **second** texture rather than the
    /// first.
    ///
    /// Rare and real: Talon's Junction's cloud plate samples `clouds_new.gtf`
    /// for one channel of alpha and never for colour, and takes its picture
    /// from the file its material calls a mask. See
    /// `docs/formats/rcsmaterial.md`.
    pub const ALBEDO_FROM_SECOND: u32 = 1 << 1;
    /// The output alpha comes from the second texture rather than the first.
    pub const ALPHA_FROM_SECOND: u32 = 1 << 2;
    /// This chunk's render-block flags say a Zone race keeps its plain material
    /// program: `oag_rcs::rcsmodel::Mesh::zone_plain`, bits 9 to 11 of the
    /// chunk's flags (`oag_rcs::rcsmodel::RENDER_ZONE_PLAIN`).
    ///
    /// **Per chunk, like [`ZONE_TRACK`]**, so two chunks of one material can
    /// differ.
    pub const ZONE_PLAIN: u32 = 1 << 5;

    /// The material's fragment program is **not** fed
    /// `constantAmbientColour`, so the circuit's constant ambient must not be
    /// added to it.
    ///
    /// **Set only when the declaration was actually read** and does not name
    /// the parameter. A material whose variant or `SHO` block this reader
    /// could not follow keeps the ambient, which is the direction that leaves
    /// a surface lit rather than black.
    ///
    /// **Read, and deliberately not acted on yet.** `mesh.wesl` still adds
    /// the ambient to everything, because gating on this bit alone was tried
    /// and is a regression: the materials without an ambient are three
    /// families, not one. Most declare `prelitBias`, `prelitScaleSpecular` and
    /// `directionalLight0*` and are lit by the lightmap and the sun, but
    /// `sign_emissive` and its kin declare only `fogColour` and are emissive -
    /// so removing the ambient turns those black and trades a brown circuit
    /// for a black one. This wants the per-material lighting branch, not one
    /// bit.
    ///
    /// The renderer adds `Lighting.Constant ambient color` to every
    /// surface, and the disc feeds it to a minority: **58 of Anulpha Pass's
    /// 309 drawn materials, 179 of its 1,101 chunks**; 24 of 283 on Talon's
    /// Junction. That is invisible where the authored ambient is neutral and
    /// glaring where it is not - Anulpha authors `0.557 0.322 0.184`, a strong
    /// orange, against a cyan sun, and the whole circuit came out brown where
    /// the original is cyan and white.
    pub const NO_AMBIENT: u32 = 1 << 6;

    /// The material's fragment program is **not** fed a directional light
    /// either - neither `directionalLight0Colour` nor
    /// `directionalLight0DirectionWorldSpace`.
    ///
    /// Set under the same rule as [`NO_AMBIENT`]: only where the declaration
    /// was read. Together the two make a three-way key, and it is the addition
    /// of *this* one that makes the split hold where an earlier attempt did
    /// not. That attempt keyed on the lightmap sampler and the ambient alone
    /// and put `track_wall` and `glasstest` - ordinary lit surfaces - in the
    /// "neither" bucket; asking about the directional light as well moves both
    /// into "sun only", which is what they are.
    ///
    /// **A program fed neither is emissive**, and the names that fall out say
    /// so without having been asked: on Anulpha Pass the 33 materials in that
    /// bucket are `sign_emissive`, `sign_emissive_glow`, `cf_glow_tube`,
    /// `cf_plasma_glow2`/`3`, `cf_startbeam_glow`, `mr_uvanim_em_alpha`,
    /// `cf_uvanim_emssive_glowtint`, `nr_holobowlparallax`, `nr_twinblend`;
    /// on Talon's Junction the 35 are `cf_billboard1`, `scanlinebillboard`,
    /// `sign_emissive_glow`, `cf_startbeam_glow`, `dc_lightcone`,
    /// `loopmaterial`, `nr_scalinguvs`. Two independent circuits, every name a
    /// sign or a glow.
    pub const NO_SUN: u32 = 1 << 7;

    /// Both of the above: the program is fed no scene light at all, so its
    /// albedo is the picture and the rig must not touch it.
    pub const EMISSIVE: u32 = NO_AMBIENT | NO_SUN;

    /// The second texture is a glow this material **adds** to its albedo,
    /// rather than one of the two it selects between.
    ///
    /// Wipeout HD's emissive family, and the one shape that separates it from
    /// every other two-texture material: `MAD H0.xyz, H0.wwww, H1, H0` -
    /// albedo plus diffuse-alpha times the tinted, scrolling sample from
    /// unit 1. Both [`ALBEDO_FROM_SECOND`] and [`ALPHA_FROM_SECOND`] above
    /// *replace*, so without this bit those surfaces draw their diffuse and
    /// their glow is simply absent.
    ///
    /// Read per material by `oag_rcs::rcsmaterial::fragment::Program::accumulates`,
    /// whose own doc carries the disc-wide evidence. **Never set together with
    /// [`SECOND_IS_LIGHTMAP`]**: adding the circuit's baked atlas paints a
    /// shadow map as a glow, the same refusal `skin::roles` already makes for
    /// albedo and coverage.
    ///
    /// The tint and the scroll this layer needs are floats rather than bits,
    /// and travel in the material's `Model::materials` entry, named by the index bits below.
    pub const ADD_SECOND: u32 = 1 << 8;

    /// This chunk is track surface, so an HD Zone race publishes the `Track`
    /// parameter set and `zoneModeTrack<n>.gtf` for it rather than the
    /// `Scene` set and `zoneMode<n>.gtf`.
    ///
    /// **Per chunk, not per material** - the one bit in this word that is:
    /// it is bit 0 of the chunk's own render-block flags
    /// (`oag_rcs::rcsmodel::Mesh::is_track`), authored in the `.rcsmodel`
    /// on 4,365 of the disc's 41,861 chunks, and `mesh::rcs::surface` ORs
    /// it in per chunk over the material's roles. `shaders/zone.wesl`'s `zone_set`
    /// decodes it; see `mesh_render::Zone` for the two publications.
    pub const ZONE_TRACK: u32 = 1 << 9;

    /// A vertex of a `.vex` batch that takes the scene's second fog
    /// (`oag_mesh_render::mesh_render::Scene::track_fog`) in place of the circuit's:
    /// `oag_vex::vex::Batch::takes_second_fog`. The bit is [`ZONE_TRACK`]'s, which no
    /// `.vex` vertex otherwise carries; `fog.wesl` picks the fog by it.
    pub const SECOND_FOG: u32 = ZONE_TRACK;

    /// This material's resolved fragment program is the glass family's
    /// facing-ramp combine - `mesh::rcs::glass_sheen`'s own fact-based
    /// classifier, matched once at load. Where this is set, `albedo` is the
    /// facing ramp (sampled at `dot(V, N)`, not the diffuse UV) and
    /// `lightmap`/`aux` is the grid, exactly as `mesh::rcs::skin::picks`
    /// bound them - see `mesh.wesl`'s own read of this bit for the combine
    /// `docs/formats/rcsmaterial.md` traces.
    pub const FACING_RAMP_SHEEN: u32 = 1 << 10;

    /// This material's resolved fragment program is the LeachBall's glow -
    /// `hd_leachbeam_ball_glow.rcsmaterial`'s shape, matched by
    /// `mesh::rcs::rim_glow`'s fingerprint: a noise-displaced, clock-scrolled
    /// tap, faded toward the silhouette by `(0.9 (1 - rim^5))^5` and
    /// expanded by `c / (1 - c)`. No light enters it. See
    /// `docs/rendering/hd-unlit-programs.md`.
    pub const RIM_GLOW: u32 = 1 << 11;

    /// This material's resolved fragment program is the Plasma bolt's head -
    /// `plasmasphere_subtractive_glow.rcsmaterial`'s shape: the same two
    /// taps, times `1000 rim^5`, at the alpha the material authors. See
    /// [`RIM_GLOW`] and the same page.
    pub const RIM_EDGE: u32 = 1 << 12;

    /// This batch carries the glow bits (`pass_mask & 0xc0`), the one thing
    /// the PS2's mask rule reads: such a batch stamps its fragments' own
    /// alpha and every other batch stamps nothing. Set by `mesh::build` on
    /// every `.vex` batch, and read only by a model with
    /// [`Model::glow_by_texel`](super::Model::glow_by_texel); the PSP's rule
    /// keeps carrying its constant in [`GpuVertex::glow`](super::GpuVertex::glow).
    pub const GLOW_BATCH: u32 = 1 << 13;

    /// This is one of HD's pad materials, whose fragment program reads the
    /// `_ne` mask (bound third, [`Model::pad_masks`](super::Model::pad_masks))
    /// as a tangent-space normal for its own `N.L`/`N.H` and adds
    /// `_ne.a * W_Cycle` after the light - see `mesh::rcs::pad_ne`. The
    /// colour `W_Cycle` is this material's `Surface::PadNe` colour in
    /// [`Model::materials`](super::Model::materials) (a pad material never carries
    /// [`ADD_SECOND`]).
    pub const PAD_NE: u32 = 1 << 14;

    /// This material's resolved fragment program is the Plasma explosion
    /// ring's (`hd_plasmaring_glow.rcsmaterial`, block `@0x1900`): its
    /// texture is addressed by the **model's own clock**, the declared
    /// `UV_offset` parameter - `AnimNode_GetTime`'s `node + 0xc0`, which
    /// `WeaponExplosions_Draw` sets to the blast's age - not the scene's
    /// `time`. Unlit: the tap times the vertex colour, its alpha the tap's
    /// channel sum. Matched by `mesh::rcs::rim_glow`'s fingerprint. See
    /// `docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "The blast's three
    /// programs".
    pub const CLOCK_SCROLL_RING: u32 = 1 << 15;

    /// The same for the explosion halo's program
    /// (`hd_plasmahalo_glow.rcsmaterial`, block `@0x1960`): a different
    /// set of rates over the same `UV_offset`. See [`CLOCK_SCROLL_RING`].
    pub const CLOCK_SCROLL_HALO: u32 = 1 << 16;

    /// This material's resolved fragment program takes HD's magstrip wave:
    /// the emissive picture (bound third, the same slot as [`PAD_NE`]'s mask,
    /// which no magstrip material shares) is dodged by a scrolling wave
    /// texture (bound fourth, [`Model::wave_maps`](super::Model::wave_maps)),
    /// `e / (1 - lerp(e, wave(uv * k + time), e.a) * Colour)`. The tint is
    /// `Colour`, the scale `k` and the rate 1 ride in this material's
    /// [`Model::materials`](super::Model::materials) entry. See
    /// `mesh::rcs::mag_wave`.
    pub const MAG_WAVE: u32 = 1 << 17;

    /// With [`MAG_WAVE`]: the strip-floor combine of `mag_effect_loop_opaque`
    /// and `mageffectloop`, where `albedo` is the grid, `lightmap` the facing
    /// ramp, and `d` enters as `vertexLight * grid * (ramp + c) +
    /// (grid + ramp) * d`. `c` rides in the glow-table entry's `offset`.
    pub const MAG_LOOP: u32 = 1 << 18;

    /// This material's resolved fragment program is HD's light cone -
    /// `dc_lightcone.rcsmaterial`'s shape, matched by
    /// `mesh::rcs::light_cone`'s fact-based classifier: `albedo` is the cone's
    /// facing ramp (sampled at `dot(V, N)`) and `lightmap` the noise
    /// (`Texture1`), the output being `(noise * K, noise * s * ramp)`. `K` rides
    /// in the glow-table entry's tint and `s` in its scale.
    pub const LIGHT_CONE: u32 = 1 << 19;

    /// This material reads the behind-the-glass target - `mesh::rcs::refraction`'s
    /// fact-based classifier, Vineta K's tunnel glass. Drawn as one opaque
    /// surface whose colour includes that target (the `refraction` module's
    /// own doc has the equation). The weight `W` rides in the glow-table
    /// entry's tint, the colour multiplier in its offset, the weight
    /// multiplier in its scale and whether the diffuse alpha weights the grab
    /// in its rate.
    ///
    /// Bit 21 above it marked one of the two blended passes the glass was
    /// drawn as before the target existed; [`BOMB_HALO`] has it now.
    pub const REFRACTION: u32 = 1 << 20;

    /// HD's laid-Bomb halo (`hd_bomb_halo.rcsmaterial`, block `@0x19c0`): a
    /// Fresnel shell whose alpha is `5 a^2 rim^(10 - 10 a)` over a 4x16 ramp
    /// sampled at `(u, v + Speed)`, `a` the ramp's alpha. Took bit 21, which the
    /// retired glass pass had left free.
    pub const BOMB_HALO: u32 = 1 << 21;

    /// HD's laid-Mine halo (`hd_mine_halo.rcsmaterial`, block `@0x19c0`): the [`BOMB_HALO`]
    /// program with `10` where that one has `50`, so its alpha is `a^2 rim^(10 - 10 a)`, and a
    /// `Speed` its owner drives per draw (the mesh uniform's `model_clock`) where the Bomb's is
    /// authored. [`BOMB_HALO`] and [`RIM_GLOW`] together, for [`BOMB_FIRE`]'s reason.
    pub const MINE_HALO: u32 = BOMB_HALO | RIM_GLOW;

    /// HD's Sebenco ice pool (`mesh::rcs::ice`): the albedo is a lerp of three
    /// authored colours by a facing term and a pond mask read through
    /// [`GpuVertex::texcoord2`](super::GpuVertex::texcoord2) from the third
    /// binding. The colours ride in three consecutive glow-table entries
    /// starting at this material's index.
    pub const ICE: u32 = 1 << 22;

    /// HD's `nr_billboardholographicscanlines` in its inline-literal shape
    /// (`mesh::rcs::holo_billboard`): the advert (`albedo`, at `texcoord`)
    /// times a second layer (third binding, at `lightmap_texcoord.xy`), put
    /// through an overlay combine with a scrolling scanline texture
    /// (`lightmap`, at `lightmap_texcoord.zw`). The two clock rates ride in
    /// the glow-table entry's tint (`x` the scanline layer's, `y` the second
    /// layer's `v` scroll).
    pub const HOLO_BILLBOARD: u32 = 1 << 23;

    /// HD's Bomb fireball (`hd_bombfire_glow.rcsmaterial`, block `@0x1d90`):
    /// the LeachBall's rim-glow skeleton plus a dissolve and a brightness
    /// the blast drives - `AlphaAnim` (the model's own clock) and `ColourAnim`
    /// (a per-draw scalar, the mesh uniform's `model_colour`). Carried as
    /// [`RIM_GLOW`] and [`RIM_EDGE`] **together**, which no single material
    /// earns, rather than a bit of its own: bits 24 and up are the material
    /// index. Every test of either bit
    /// alone excludes this pair. See `docs/rendering/hd-unlit-programs.md`,
    /// "The Bomb's fireball and shockwaves".
    pub const BOMB_FIRE: u32 = RIM_GLOW | RIM_EDGE;

    /// HD's Bomb shockwave ring (`hd_bombfire_shockwaves_glow.rcsmaterial`,
    /// block `@0x1950`), addressed by the model's own clock as
    /// `Shockwave_scalar`. Carried as [`CLOCK_SCROLL_RING`] and
    /// [`CLOCK_SCROLL_HALO`] together, for [`BOMB_FIRE`]'s reason.
    pub const BOMB_SHOCK: u32 = CLOCK_SCROLL_RING | CLOCK_SCROLL_HALO;

    /// HD's Missile explosion core (`hd_missile_explosion_core_glow.rcsmaterial`,
    /// block `@0x17f0`): the texture scrolled `0.5 UV_offset` in `v`, times
    /// the vertex colour. Carried as [`RIM_GLOW`] and [`CLOCK_SCROLL_RING`]
    /// together, for [`BOMB_FIRE`]'s reason: no single bit is free.
    pub const MISSILE_CORE: u32 = RIM_GLOW | CLOCK_SCROLL_RING;

    /// The Missile explosion's light rays (`hd_missile_explosion_lightrays_glow`,
    /// block `@0x17f0`): a Fresnel shell over a ramp read at `(u, UV_offset)`.
    /// [`RIM_GLOW`] and [`CLOCK_SCROLL_HALO`] together.
    pub const MISSILE_RAYS: u32 = RIM_GLOW | CLOCK_SCROLL_HALO;

    /// The Missile explosion's shockwaves (`hd_missile_explosion_shockwaves_glow`,
    /// block `@0x19b0`): [`BOMB_SHOCK`]'s rings with a `1 - Shockwave_scalar`
    /// fade on the alpha. [`RIM_EDGE`] and [`CLOCK_SCROLL_RING`] together.
    pub const MISSILE_SHOCK: u32 = RIM_EDGE | CLOCK_SCROLL_RING;

    /// The Plasma explosion's sphere (`plasmasphere_glow.rcsmaterial`, block
    /// `@0x2690`): a lit Fresnel shell whose exponent and fade are the blast's
    /// age, with a noise-modulated sun highlight read from the second binding.
    /// [`RIM_EDGE`] and [`CLOCK_SCROLL_HALO`] together, for [`BOMB_FIRE`]'s reason.
    pub const PLASMA_SPHERE: u32 = RIM_EDGE | CLOCK_SCROLL_HALO;

    /// The four bits the weapon programs are carried on, alone or in pairs: a
    /// test for one program compares the word under this mask.
    pub const WEAPON_PROGRAM_BITS: u32 =
        RIM_GLOW | RIM_EDGE | CLOCK_SCROLL_RING | CLOCK_SCROLL_HALO;

    /// Where a material's index into [`Model::materials`](super::Model::materials)
    /// sits in this word, plus one; `0` is "this material has none".
    ///
    /// **The high byte, because the roles are bit flags and the index is a
    /// number.** Putting it here rather than in a tenth vertex attribute costs
    /// nothing: the word is already `u32`, already per material, and already
    /// `@interpolate(flat)`, and every shader read of a role is a masked bit
    /// test that an index above the role bits cannot disturb. The shaders read
    /// it through `bindings.wesl`'s `material_row`. The index is into the glow
    /// table, which a model holds at most
    /// [`EMISSIVE_LIMIT`](super::rcs::EMISSIVE_LIMIT) entries of.
    pub const MATERIAL_SHIFT: u32 = 24;

    /// The material's program lights the albedo texture's **alpha** and tints
    /// the specular with its RGB (`oag_rcs::rcsmaterial::fragment::LitAlbedo::Alpha`):
    /// `light * albedo.a + spec * albedo.rgb`, where every other lit program
    /// computes `light * albedo.rgb + spec * albedo.a`. Read off the resolved
    /// fragment program's own multiply (`skin::roles`); Anulpha Pass's
    /// `reversed_diffuse_specular_normal` and `cf_chevron_pulse` walls and
    /// floor plates, whose `_sc` textures carry a blue specular tint that
    /// painted the surface cyan - `docs/rendering/hd-track-tone.md`, "The blue
    /// cast".
    ///
    /// **Bit 31, above the index**, because bits 0 to 23 are all taken.
    pub const LIT_ALPHA: u32 = 1 << 31;

    /// The bits of the glow-table index, [`MATERIAL_SHIFT`] up: seven, for the 128
    /// entries a model holds. `bindings.wesl` declares the same value.
    pub const MATERIAL_MASK: u32 = 0x7f;

    /// The mask covering every role bit - the bits below [`MATERIAL_SHIFT`] plus
    /// [`LIT_ALPHA`], with the index excluded.
    pub const ROLE_MASK: u32 = ((1 << MATERIAL_SHIFT) - 1) | LIT_ALPHA;

    /// The word every vertex of a `.vex` batch starts with.
    #[must_use]
    pub fn batch(batch: &oag_vex::vex::Batch) -> u32 {
        let mut word = DEFAULT;
        if batch.pass_mask & crate::mesh::glow::STAMP_BITS != 0 {
            word |= GLOW_BATCH;
        }
        if batch.takes_second_fog() {
            word |= SECOND_FOG;
        }
        word
    }

    /// This material's [`Model::materials`](super::Model::materials) index plus
    /// one, or `0` where it has no entry.
    #[must_use]
    pub const fn material_index(packed: u32) -> u32 {
        (packed >> MATERIAL_SHIFT) & MATERIAL_MASK
    }

    /// Which channel of that texture the alpha is, in bits 3 and 4.
    #[must_use]
    pub const fn alpha_channel(channel: u32) -> u32 {
        (channel & 3) << 3
    }
    /// The first texture's colour and the first texture's **alpha** channel.
    ///
    /// What every PSP and PS2 source carries, and what an HD material carries
    /// whose microcode this reading could not follow - so a zero-information
    /// answer leaves the picture exactly as it was rather than guessing.
    pub const DEFAULT: u32 = alpha_channel(3);
}

#[cfg(test)]
mod tests {
    use super::{road_texture, slots};

    #[test]
    fn the_glow_index_names_every_row_and_overlaps_no_role() {
        let top = u32::try_from(crate::mesh::rcs::EMISSIVE_LIMIT - 1).unwrap();
        assert_eq!(slots::MATERIAL_MASK, top);
        assert_eq!(slots::material_index(top << slots::MATERIAL_SHIFT), top);
        let index = slots::MATERIAL_MASK << slots::MATERIAL_SHIFT;
        assert_eq!(index & (slots::LIT_ALPHA | slots::ZONE_PLAIN), 0);
        assert_eq!(index & slots::ROLE_MASK, 0);
    }

    #[test]
    fn a_road_texture_is_named_for_a_surface_and_a_wall_is_not() {
        assert!(road_texture("Dsurface6_1.tga"));
        assert!(road_texture("Dsurface6_endlineB.tga"));
        assert!(!road_texture("Dwall6_1.tga"));
        assert!(!road_texture("Dpitwall6_1.tga"));
        assert!(!road_texture("Concrete01.tga"));
    }
}
