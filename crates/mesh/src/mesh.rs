//! Loads a `.vex` model out of an archive and flattens it for the GPU.

use anyhow::{Context, Result, bail};
use oag_assets::Container;
use oag_vex::vex;

/// How many distinct texture-transform tracks one model may carry, matching
/// `shaders/types.wesl`'s `TexAnims` array.
///
/// Slot 0 is the identity, so a model gets `ANIM_TRACK_LIMIT - 1` real tracks.
///
/// **The headroom is measured, not guessed**: swept over all 52 `.vex` files
/// the PSP disc ships that this project builds - every circuit's four layout
/// variants plus both models of all eight teams - the worst is `04_Track` at
/// **18** distinct tracks, against `16_Track`'s 17. So this is a factor of
/// three. `crates/render/tests/authored_uv_ground_truth.rs` re-measures it, and
/// fails rather than silently overflowing if a file ever exceeds it.
///
/// Exceeding it is graceful either way: the surfaces past the ceiling draw
/// unanimated rather than the build failing, in [`build_with_textures`] and in
/// [`merge`] alike.
pub const ANIM_TRACK_LIMIT: usize = 64;

/// A model flattened into one vertex and one index buffer.
///
/// `Clone` so that one mesh can back several `oag_mesh_render::mesh_render::Drawable`s -
/// eight craft on a starting grid are eight uniform buffers over the same
/// geometry, and a `Drawable` owns its buffers. Real instancing would upload the
/// vertices once instead; a ship is a few thousand triangles against a track's
/// hundred and forty thousand, so the copy is not what to optimise first.
#[derive(Debug, Clone)]
pub struct Model {
    /// Human-readable source, for the window title.
    pub label: String,
    pub vertices: Vec<GpuVertex>,
    pub indices: Vec<u32>,
    /// One per material run, in draw order. Opaque; drawn with depth write on
    /// and no blending. Neither `is_transparent()` nor `is_alpha_tested()`.
    pub draws: Vec<DrawCall>,
    /// Cutout batches, indexing the same `vertices`/`indices` as
    /// [`Self::draws`]. Drawn with a `discard` below a threshold rather than a
    /// hardcoded alpha of 1.0, but otherwise opaque - depth write stays on, so
    /// overlapping cutout surfaces still occlude each other and the geometry
    /// behind them correctly.
    ///
    /// **Two titles' batches, reaching it two different ways.** A Pulse or
    /// Pure batch is tagged `is_alpha_tested()` in its own `pass_mask` (see
    /// [`build_with_textures`]) and carries no reference of its own; a Wipeout
    /// HD chunk is here because its material is
    /// `oag_rcs::rcsmodel::Transparency::Mode2`, and *does* carry one -
    /// see [`Self::alpha_test_ref`] and `mesh::rcs::cutout`.
    pub alpha_tested_draws: Vec<DrawCall>,
    /// Batches tagged `is_transparent()` (see [`build_with_textures`]),
    /// indexing the same `vertices`/`indices` as [`Self::draws`]. Meant to be
    /// drawn after every other list, blended and with depth write off.
    pub transparent_draws: Vec<DrawCall>,
    /// Textures embedded in the model, one slot per `Texture` node.
    ///
    /// `None` where the node exists but this build cannot decode it. The slots
    /// are positional because materials name a texture by its ordinal, so
    /// compacting them would re-skin the model.
    pub textures: TextureSlots,
    /// Each material's **second** texture, positionally beside
    /// [`Self::textures`], under whatever role it plays there.
    ///
    /// Named for the common case, not the only one: most of the time this is
    /// the circuit's baked lighting atlas (`oag_rcs::rcsmodel::Material::lightmap`),
    /// but it is loaded whenever the material names one at all, and
    /// [`Self::material_slots`] is what says which role a given entry
    /// actually plays - see `mesh::rcs::skin::skin` and [`slots`].
    ///
    /// **Parallel and never compacted**, for the same reason `textures` is: a
    /// draw names its material by ordinal, so a missing entry has to stay a
    /// hole. Empty on every title but Wipeout HD, and `None` on the majority of
    /// its materials.
    pub lightmaps: TextureSlots,
    /// Each HD pad material's `_ne` mask, bound third (`mesh::rcs::pad_ne`), and each
    /// magstrip material's emissive picture in the same slot (`mesh::rcs::mag_wave`).
    pub pad_masks: TextureSlots,
    /// Each magstrip material's scrolling wave texture, bound fourth; empty elsewhere.
    pub wave_maps: TextureSlots,
    /// Each material's fifth picture, bound fifth, for an HD program that samples
    /// more than four units. Empty elsewhere.
    pub fifth_maps: TextureSlots,
    /// Each material's sixth picture, bound sixth. Empty elsewhere.
    pub sixth_maps: TextureSlots,
    /// What each material slot's own microcode says its two texture units are
    /// for, packed as [`slots`], in the same order as [`Self::textures`].
    ///
    /// Empty for every title but Wipeout HD, whose materials are the only ones
    /// carrying a shader table to read. A slot with no entry draws as
    /// [`slots::DEFAULT`], which is what this renderer did before the reading
    /// existed. See `mesh::rcs::skin::roles`.
    pub material_slots: Vec<u32>,
    /// Each material slot's specular exponent, positionally beside
    /// [`Self::textures`] exactly as [`Self::material_slots`] is - the
    /// per-material `pow(N.H, e)` value read off the same resolved fragment
    /// program, in place of `mesh.wesl`'s shared fallback.
    ///
    /// Empty for every title but Wipeout HD, the only one with a shader
    /// table to read this from. See `mesh::rcs::skin::roles` and
    /// `oag_rcs::rcsmaterial::fragment::Program::specular_exponent`.
    pub material_specular_exponent: Vec<f32>,
    /// Per material slot: whether the material's vertex program writes `1 - v`
    /// into the diffuse coordinate it hands the fragment program, so the build
    /// flips it once per vertex. Read per material off the vertex microcode
    /// (`mesh::rcs::skin::flips`); it never reaches a shader. Empty for every
    /// title but Wipeout HD.
    pub material_flip_v: Vec<bool>,
    /// Per material slot: whether the material ships a `StaticQuake` vertex
    /// program, which is what makes its vertices carry
    /// [`GpuVertex::quake`]. Empty for every title but Wipeout HD.
    pub material_quake: Vec<bool>,
    /// Per static submesh of a circuit: the box its vertices fill, which the vertex stage
    /// selects engine lights by (`mesh_render::light_select`). A vertex names its box through
    /// [`GpuVertex::quake`]. Empty for every model a loader does not stamp.
    pub light_bounds: Vec<LightBound>,
    /// Wipeout HD's authored spot lights of the circuit and their cookie, `None` for every
    /// other model. A vertex names its chunk's two through [`GpuVertex::quake`].
    pub spot_lights: Option<std::sync::Arc<SpotSet>>,
    /// Per material slot: whether its chunks carry the authored `tangent`
    /// ([`GpuVertex::tangent`]), because the material's program reads a normal
    /// map bound third - see `rcs::hull_normal` - and how its vertex program scales
    /// the bitangent.
    pub material_tangent: Vec<TangentFrame>,
    /// Which shader variant each material slot resolves to, positionally
    /// beside [`Self::textures`], or `None` where the material could not be
    /// read or ships no row for the key.
    ///
    /// **Read, not yet acted on.** `mesh.wesl` still shades every surface one
    /// way; this is what a per-material path would key on, and what
    /// `mesh/rcs.rs`'s report counts so a reading that reaches most of a
    /// circuit can be told from one that does not. Empty on every title but
    /// Wipeout HD - see `oag_rcs::rcsmaterial`.
    pub material_variants: Vec<Option<oag_rcs::rcsmaterial::Variant>>,
    /// Which of [`Self::anim_tracks`] each material slot drives, plus one -
    /// positionally beside [`Self::textures`] exactly as [`Self::material_slots`]
    /// is, and `0` (no track) for a material with nothing authored to animate.
    ///
    /// Empty for every title but Wipeout HD: on the PSP/PS2 path
    /// [`GpuVertex::anim`] is assigned per **batch** as [`build_class`] walks
    /// them (a Pulse/Pure material's own `TEXOFFSET` block), not per material
    /// slot, so this table has nothing to hold there. On HD it is what
    /// [`mesh::rcs`] resolves an [`oag_rcs::rcsmodel::material::Curve`]
    /// through - see `mesh::rcs::curve_track`.
    pub material_anim: Vec<u32>,
    /// The `0x2000` **extra pass**'s draws: every batch whose `pass_mask` has
    /// that bit and whose material names a second texture
    /// (`oag_vex::vex::Material::second_texture`), as a copy of the batch's own
    /// draw - the same index range, so the same vertices - with
    /// [`DrawCall::texture`] the **second** texture.
    ///
    /// The original draws each such batch twice: first `FUN_0890db54` under
    /// `TEXMAPMODE` 2 (environment mapping) with this texture, then the
    /// batch's own pass. Nothing in [`Self::draws`], [`Self::alpha_tested_draws`]
    /// or [`Self::transparent_draws`] changes; this list is for the caller that
    /// draws the second pass - see `oag_render::shine`. Empty for a model that
    /// authors none, which is every model but a Pulse hull. Only the `.vex`
    /// path fills it.
    pub shine_draws: Vec<DrawCall>,
    /// The **caustic pass**'s draws: every batch whose header flags carry `0x04`, with what the
    /// pass needs of its mesh node (`caustic_pass`). Only the `.vex` path fills it; empty for all
    /// but Vostok Reef's PS2 circuit files.
    pub caustic: caustic_pass::Caustic,
    /// Whether [`GpuVertex::colour`] holds a **baked light** rather than a tint.
    ///
    /// True only for a Wipeout HD `.rcsmodel`, whose fragment programs *add*
    /// the interpolated colour to the lightmap term before multiplying the
    /// albedo - so multiplying by it, as every other title's assets intend,
    /// darkens instead of tinting. `mesh.wesl` reads it as a pipeline override.
    ///
    /// **A property of the model, not of the render target.** Keying it off the
    /// target's colour space was tried and was wrong both ways: HD's capture
    /// and viewer paths draw these models into a *gamma* target, where the
    /// guard never fired and they rendered dark, and on the linear target it
    /// over-fired onto every other model including the sky cube. a one-off model render
    /// is what caught the first half.
    pub vertex_colour_is_light: bool,
    /// Whether this model's draws stamp the bloom's glow mask the way the
    /// original's stencil does - see `mesh_render::GlowMask::Stamped`, which
    /// a drawable of this model is built with whatever its caller asked for.
    ///
    /// Set by a race loader for Pulse on the PSP, the one source measured;
    /// `false` everywhere else, and for a model cloned into another effect.
    pub stamps_glow: bool,
    /// The PS2's rule, see `mesh_render::GlowMask::StampedByTexel`. With
    /// [`Self::stamps_glow`]: the mask value is the fragment's own alpha,
    /// the texel's times the vertex colour's, on a batch with the glow bits,
    /// and nothing anywhere else - the **PS2**'s rule, read off GS dumps, in
    /// place of the PSP's constant-per-batch stencil reference. See
    /// `mesh_render::GlowMask::StampedByTexel`. **Without** `stamps_glow` it
    /// means a PS2 model that writes no mask at all, whatever its call site asks.
    pub glow_by_texel: bool,
    /// Wipeout HD's rule: the mask is what each material's own fragment
    /// program writes into the output alpha, carried per vertex in
    /// [`GpuVertex::glow`]. Takes the place of the two rules above where set.
    /// See `mesh_render::GlowMask::StampedByProgram`.
    pub glow_from_program: bool,
    /// Wipeout HD's engine-flare shading, for the one model that is one, and
    /// `None` for every other model of every title. See [`Flame`].
    pub flame: Option<Flame>,
    /// Wipeout HD's absorb shell program (`hd_absorbinternal`), for the one
    /// model that is one. See `oag_fx::absorb_shell`.
    pub absorb_shell: bool,
    /// Wipeout HD's shield shell: the drawn colour is multiplied by the vertex
    /// colour, which the caller sets each frame to the shield's `ShieldColour`
    /// (on an HD model the vertex colour is otherwise a light term the generic
    /// path ignores as a tint).
    pub shield_shell: bool,
    /// Beside [`Self::shield_shell`]: the shell's own lit program,
    /// `ShieldColour * texture * (ambient + sun * sat(N.L))` on the light's output scale, off
    /// the scene block's rig instead of the stand-in light
    /// (`oag_title::Looks::shield_shell_lit`). The caller hands it a block that carries one.
    pub shield_lit: bool,
    /// Our own HD/Fury-style shield (`graphics.own_shield`): the model is drawn by
    /// `own_shield.wesl`, with the vertex colour carrying the shield's animated colour as
    /// `shield_shell`'s does. Set only on the models `oag_livery::own_shield` builds for it.
    pub own_shield: bool,
    /// A selection screen's craft the player can turn: its pipelines compile the floor
    /// `Light::viewer_fill` sets ([`crate::turned_craft`]).
    pub viewer_floor: bool,
    /// The sampler clamps both texture axes instead of repeating them: a `.vex` sky, whose
    /// six faces would otherwise bleed their opposite edge into each seam
    /// (`docs/ghidra/functions/psp-pure-usa/clouds.md`, "The sky cube clamps"). `false` on
    /// a sky with a drifting texture track, which needs the wrap.
    pub clamp_textures: bool,
    /// Levels added to the sampler's own selection for this model's material
    /// textures (negative reads finer), `0.0` for none. A title's own number -
    /// Wipeout HD's is `-1.5` on a circuit's albedo, normal and lightmap units
    /// (`oag_title::effects::MATERIAL_LOD_BIAS`) - set by the loader that knows
    /// the title, and pushed as the `material_lod_bias` pipeline constant.
    pub material_lod_bias: f32,
    /// Per material slot: the `.rcsmodel` material record's render-state word
    /// (`oag_rcs::rcsmodel::Material::state`), as the file authors it. Filled by
    /// Wipeout HD's PS3 builder only; empty for every other model, including the
    /// Vita/PS4 container (`rcs::psp2`), whose materials carry the same word.
    ///
    /// **Recorded, not acted on by the decode.** Which of its bits the renderer
    /// honours is a title's rule (`oag_title::Looks::material_render_state`),
    /// applied by [`Self::honour_render_state`].
    pub material_state: Vec<u32>,
    /// Whether each draw's own [`DrawCall::culled`] picks the culling twin of the
    /// opaque and cutout pipelines (`mesh_render::Built::culled`) although the
    /// model records no [`Self::material_state`].
    ///
    /// **A `.vex` circuit's batches author their own cull bit**
    /// (`oag_vex::vex::Batch::is_culled`, `pass_mask & 0x20 == 0`), and a board
    /// built as a front copy and a back copy lies in one plane: drawn two-sided the
    /// copies z-fight. Whether a title's circuit may act on the bit is its rule
    /// (`oag_title::Looks::batch_back_face_cull`); the loader sets this where it
    /// does. `false` leaves a model two-sided except under HD's material rule.
    pub per_batch_cull: bool,
    /// The circuit's sky as a reflection map, a [`sky_paraboloid`] mip chain, where the sky's
    /// loader found one beside it: Omega's `skyCube.gnf`, which the circuit loader opens next to
    /// `skycube.rcsmodel` (`docs/ghidra/functions/ps4-omega-eu/panel-displacement.md`, "The CPU
    /// side"). `None` on every other model; HD's sky map comes from its cube faces instead.
    pub sky_reflection: Option<std::sync::Arc<Vec<u8>>>,
    /// The alpha-test reference [`Self::alpha_tested_draws`] is compared
    /// against, when the model's own materials author one.
    ///
    /// **The disc's number, not this renderer's.** A Wipeout HD material in
    /// `oag_rcs::rcsmodel::Transparency::Mode2` carries an
    /// `alpha_func`/`alpha_ref` pair the RSX programs into
    /// `NV4097_SET_ALPHA_FUNC`/`SET_ALPHA_REF`, and every one of the disc's is
    /// `GL_GREATER`/`0.5` - see `mesh::rcs::cutout`, which reads it and
    /// reports anything else. `mesh.wesl` takes it as the `alpha_test_ref`
    /// pipeline override, the same way [`Self::flame`]'s numbers reach it.
    ///
    /// `None` for every PSP and PS2 model, whose alpha-tested batches carry no
    /// reference of their own that this project has recovered - the shader's
    /// own default stands there, and `shaders/alpha_test.wesl`'s `ALPHA_TEST_THRESHOLD`
    /// carries the evidence for it.
    pub alpha_test_ref: Option<f32>,
    /// Centre of the bounding box, so the camera can frame the model.
    pub centre: [f32; 3],
    /// Radius of the bounding sphere.
    pub radius: f32,
    /// How many meshes contributed.
    pub mesh_count: usize,
    /// The two authored airbrake flaps, left then right, when this model has
    /// them. `None` on a track, on a ship whose file carries no `Airbrake`
    /// node, and on either side that is absent.
    pub airbrakes: [Option<Flap>; 2],
    /// The distinct texture-transform tracks this model's materials author,
    /// indexed by [`GpuVertex::anim`] minus one.
    ///
    /// Deduplicated: `16_Track`'s 90 animated meshes author 17 distinct
    /// tracks, and identical tracks share an entry so the per-frame table the
    /// shader reads stays small. Order is first-seen, which keeps a rebuild of
    /// the same file byte-identical.
    pub anim_tracks: Vec<AnimTrack>,
    /// One vertex range per node of the class this model was built for, in
    /// the same node-file order [`oag_vex::pads::volumes`] walks the same
    /// file with the same class id - [`Flap::vertices`] generalised from two
    /// fixed slots to however many nodes a class authors, for a caller that
    /// wants trigger *i*'s own geometry and has only its position to reach it
    /// by. Populated by [`build_class`] and `mesh::rcs::build_pad_class`;
    /// empty otherwise (a ribbon, a collision overlay, a merge).
    pub node_vertex_ranges: Vec<std::ops::Range<u32>>,
    /// The glow entry each weapon pad of a 2048 or Omega circuit draws its light bars from,
    /// whose pads are part of the circuit model; empty on every other model.
    pub pad_bars: Vec<rcs::psp2::circuit_pads::PadBar>,
    /// The `Anim Transform` nodes this model's geometry hangs under, indexed by
    /// [`GpuVertex::xform`] minus one.
    ///
    /// Not deduplicated, unlike [`Self::anim_tracks`]: two nodes authoring the
    /// same channels still sit at different places in the tree, so they are
    /// different matrices and cannot share a slot.
    pub anim_nodes: Vec<AnimNode>,
    /// The matrices that turn a joint's world matrix into the one a skinned vertex draws
    /// through: `(index into [`Self::anim_nodes`], matrix)`, multiplied in front of that entry
    /// once the chain has composed. See `rcs::psp2`'s `banner_skin`.
    pub skin_binds: Vec<(u32, [f32; 16])>,
    /// The surfaces the glow table describes, indexed by [`slots::material_index`] minus one:
    /// `oag-mesh-render` lowers entry `i` to the table's row `i + 1`.
    ///
    /// Deduplicated by value, like [`Self::anim_tracks`] and for the same reason: a circuit's
    /// animated materials collapse to a handful of distinct surfaces and the shader's table
    /// stays small. A program of several rows takes consecutive entries. At most
    /// [`rcs::EMISSIVE_LIMIT`] minus one, the slot word's index range.
    pub materials: Vec<material::Material>,
    /// The whole [`material::Material`]s the draws name by [`DrawCall::look`]: what a vertex's
    /// role bits, light inputs, glow and colour-factor mode are. Written into the vertices by
    /// `oag-mesh-render` (`encode::lower`), never by a loader.
    ///
    /// For a model with [`Self::material_slots`] (Wipeout HD's), entry `i` is material slot `i`'s,
    /// and its role and light bits go into that slot's word too.
    ///
    /// Not [`Self::materials`]: that list is the glow table, whose entries the slot word's 7-bit
    /// index names and which only surfaces with a row join. A look is often role or light bits
    /// alone (ice, a billboard, a weapon look, an unlit 2048 planner) with no row, and a
    /// vertex can carry a row from `materials` and bits from its look at once. Folding the looks
    /// into `materials` would add rows, spend the index range and change every digest.
    pub looks: Vec<material::Material>,
    /// The looks of draws a pass dropped whose vertices stay in the buffer (a coarser LOD tier,
    /// [`Self::keep_nearest`]): written in like a draw's, so the vertex buffer is the same
    /// whichever draws remain.
    pub stray_looks: Vec<Look>,
    /// The authored `LodGroup`s and which child each node sits under, for the
    /// per-frame switch - see [`LodGroups`]. Empty after
    /// [`Model::keep_nearest`].
    pub lod_groups: LodGroups,
    /// The mesh objects a craft's sun-occlusion map may be drawn from, in the original's
    /// order - see [`sun_occlusion`]. Empty where the file authors no such list (every title
    /// but 2048), and the pass then picks by each draw's own bounds.
    pub sun_occlusion_chunks: Vec<sun_occlusion::SunOcclusionChunk>,
}

impl Model {
    /// A model with no geometry, named so a report can still say which file it
    /// came from.
    ///
    /// Not a `Default` impl: "no geometry" is a *result* here - the file authors
    /// none, or its class id is unrecovered for this version - and every caller
    /// already reads `indices.is_empty()` as exactly that. A `Default` would also
    /// be constructible by accident, which this must not be.
    #[must_use]
    pub fn none(label: &str) -> Self {
        Self::from_draws(label, Vec::new(), Vec::new(), Vec::new(), [0.0; 3], 0.0, 0)
    }

    /// A model of synthetic geometry: `draws` over `vertices` and `indices`, bounded by
    /// `centre` and `radius`, `mesh_count` meshes. No textures, materials, animation or
    /// flags: the caller sets the few a synthetic model does want (the sky cube's textures).
    ///
    /// The one literal of every field a synthetic model leaves empty, so a field added to
    /// [`Model`] is a compile error here and nowhere else. A parsed model builds its own
    /// literal, because it sets most of them.
    #[must_use]
    pub fn from_draws(
        label: &str,
        vertices: Vec<GpuVertex>,
        indices: Vec<u32>,
        draws: Vec<DrawCall>,
        centre: [f32; 3],
        radius: f32,
        mesh_count: usize,
    ) -> Self {
        Self {
            stray_looks: Vec::new(),
            clamp_textures: false,
            label: label.to_string(),
            vertices,
            indices,
            draws,
            alpha_tested_draws: Vec::new(),
            transparent_draws: Vec::new(),
            textures: Vec::new(),
            lightmaps: Vec::new(),
            pad_masks: Vec::new(),
            wave_maps: Vec::new(),
            fifth_maps: Vec::new(),
            sixth_maps: Vec::new(),
            material_slots: Vec::new(),
            material_specular_exponent: Vec::new(),
            material_flip_v: Vec::new(),
            material_quake: Vec::new(),
            light_bounds: Vec::new(),
            spot_lights: None,
            material_tangent: Vec::new(),
            material_variants: Vec::new(),
            material_anim: Vec::new(),
            shine_draws: Vec::new(),
            caustic: caustic_pass::Caustic::default(),

            vertex_colour_is_light: false,
            stamps_glow: false,
            glow_by_texel: false,
            glow_from_program: false,

            flame: None,
            absorb_shell: false,
            shield_shell: false,
            shield_lit: false,
            own_shield: false,
            material_lod_bias: 0.0,
            material_state: Vec::new(),
            per_batch_cull: false,
            viewer_floor: false,
            sky_reflection: None,
            alpha_test_ref: None,
            centre,
            radius,
            mesh_count,
            airbrakes: [None, None],
            anim_tracks: Vec::new(),
            node_vertex_ranges: Vec::new(),
            pad_bars: Vec::new(),
            anim_nodes: Vec::new(),
            skin_binds: Vec::new(),
            materials: Vec::new(),
            looks: Vec::new(),
            lod_groups: LodGroups::default(),
            sun_occlusion_chunks: Vec::new(),
        }
    }
}

mod lod;
pub use lod::{LodEye, LodGroups, LodSwitch, ModelDetail, REFERENCE_FOV_DEGREES};

mod anim_track;
pub use anim_track::AnimTrack;

pub mod node_blend;
mod vertex;
pub use vertex::{
    DEFAULT_SPECULAR_EXPONENT, GpuVertex, NO_FOG_MARK, NO_SPECULAR, ROAD_MARK, TangentFrame,
    factor_sun_mask, road_texture, slots,
};

mod anim_node;
pub use anim_node::{
    AnimNode, AnimSlots, Motion, NODE_ANIM_LIMIT, collect as collect_anim_nodes,
    compose_anim_nodes, compose_anim_nodes_where,
};

pub mod keyed;
pub use keyed::{Cue, KeyTrack, Keyed, Start, slerp};

mod flap;
pub use flap::{Flap, swing_about};

mod batch_placement;
pub use batch_placement::{BatchPlacement, batch_placements};

pub mod caustic_pass;
pub mod own_hull;
pub mod rcs;
pub mod shine_pass;
pub mod ship_skin;
pub mod sky_cube;
pub mod sky_paraboloid;
pub mod sun_occlusion;
pub mod track_shadow;
pub mod vex_falls;
pub mod vex_sea;
pub mod vex_water;
pub mod water_normal;

/// Reads one named blob out of an archive inside a disc image.
///
/// `spec` is `<image>:<path-on-disc>`, matching `oag-wad`. Either container
/// opens - a WAD wants the game's own `Data\...` spelling, a PS3 `.psarc` its
/// own stored path - and which it is comes off the archive's magic rather than
/// its extension. See [`oag_assets::Container`], whose errors name the archive.
pub fn read_blob(spec: &str, name: &str) -> Result<Vec<u8>> {
    Ok(Container::open(spec)?.read_entry(name)?)
}

/// Reads one `.vex` entry out of an archive inside a disc image.
pub fn load(spec: &str, name: &str) -> Result<Model> {
    let data = read_blob(spec, name)?;
    build(name, &data)
}

/// Flattens every mesh in a `.vex` into one buffer pair, keeping only the
/// finest tier of every authored `LodGroup`.
///
/// For a model with no race camera to switch it - a front-end preview, a HUD
/// model, a probe: [`Model::keep_nearest`] drops the coarse tiers, which is
/// what the original shows up close. A race model that switches per frame
/// comes from [`build_with_textures`] instead.
pub fn build(label: &str, data: &[u8]) -> Result<Model> {
    let mut model = build_with_textures(label, data, None)?;
    model.keep_nearest();
    Ok(model)
}

/// As [`build`], with an external texture set replacing the embedded one, and
/// every `LodGroup` tier kept with the [`LodGroups`] table the per-frame
/// switch reads - a race model, switched per drawn instance by [`LodSwitch`].
///
/// PS2 models need the texture set: their embedded texture block is empty by
/// design, so there is nothing for a material to resolve to unless the set is
/// supplied from outside. Passing `None` uses whatever the file embeds, which
/// is what every PSP model wants.
pub fn build_with_textures(
    label: &str,
    data: &[u8],
    external: Option<&Ps2TextureSet>,
) -> Result<Model> {
    let mut model = build_class(label, data, external, |c| c.mesh, None)?;
    vex_sea::append(&mut model, label, data);
    Ok(model)
}

/// The track's sky, as a model in its own right.
///
/// A [`vex::CLASS_SKYCUBE`] node's payload *is* a mesh payload - same header,
/// same bounding-box pair, same material array - so this is
/// [`build_with_textures`] pointed at a different class, not a second decoder.
/// The sky comes out separate from [`build`]'s track model on purpose: it is
/// drawn camera-centred and without depth, which is a different draw rather than
/// a different mesh.
///
/// The sky's textures are the track file's own, indexed by the same ordinals, so
/// this must be built from the same `data` the track model was, and - on PS2,
/// where the file embeds no texture block at all - from the same `external`
/// set the caller resolved for the track model too. Passing `None` uses
/// whatever the file embeds, which is what every PSP model wants.
///
/// Returns a model with no meshes when the file authors no sky. That is not an
/// error: 4 of the 40 PSP track files have no `fogCube` and a `.vex` that is not
/// a track has neither.
pub fn build_sky(label: &str, data: &[u8], external: Option<&Ps2TextureSet>) -> Result<Model> {
    let mut sky = build_optional_class(label, data, external, |c| c.skycube, None)?;
    // A sky whose texture drifts needs the wrap: clamping would smear its edge across it.
    sky.clamp_textures = sky.anim_tracks.is_empty();
    Ok(sky)
}

/// A `.vex` sky's vertices that author no colour, drawn as the GE draws them: lighting
/// off, so the texel is modulated by the material colour, which is white. Measured on
/// Pure's Chenghou Project, whose sky cube is six 81-vertex faces with neither colour
/// nor normals: in a recorded GE list every one draws with `LIGHTINGENABLE` 0 and
/// `MATERIALAMBIENT` `0xffffff` (`docs/ghidra/functions/psp-pure-usa/hull-shine.md`,
/// "The sky"). A vertex with no normals already builds unlit and white (`mesh::build`, the
/// same GE rule for every batch); one with normals and no colour took the stand-in rig and
/// its grey, and the sky read 72 grey where the original reads about 110, so it is made
/// unlit here too. A sky vertex that authors a colour is prelit already and is left alone.
pub fn unlit_sky(sky: &mut Model, report: &mut Vec<String>) {
    let mut unlit = 0usize;
    for vertex in &mut sky.vertices {
        if vertex.lit > 0.5 {
            vertex.lit = 0.0;
            vertex.colour = [1.0; 4];
            unlit += 1;
        } else if vertex.lit == 0.0 && vertex.colour == [1.0; 4] {
            unlit += 1;
        }
    }
    if unlit > 0 {
        report.push(format!(
            "sky: {unlit} vertices author no colour, drawn unlit at the GE's white material"
        ));
    }
}

/// The track's speedup pads, as a model in their own right.
///
/// A [`vex::CLASS_SPEEDUP_PAD`] node's payload is a mesh payload for the same
/// reason a `Skycube`'s is (the pad's bind handler calls the `Mesh` bind first),
/// so this is [`build_with_textures`] pointed at a third class, not a third
/// decoder. See [`oag_vex::pads`] for the trigger volume that shares those
/// bytes.
///
/// Separate from [`build`]'s track model on purpose, and not because it is a
/// different kind of draw: it is the same pipeline and the same textures. The
/// track model's draw calls are what `oag_mesh::pvs` indexes its per-section
/// visibility against, and pads belong to no `section`, so folding them in would
/// put geometry into that mapping that the mapping cannot describe.
///
/// The textures are the track file's own, indexed by the same ordinals, so this
/// must be built from the same `data` the track model was, and from the same
/// `external` set on PS2 - see [`build_sky`].
///
/// Returns a model with no meshes when the file authors no pads, which is
/// ordinary: every Pure track and every `.vex` that is not a track.
pub fn build_pads(label: &str, data: &[u8], external: Option<&Ps2TextureSet>) -> Result<Model> {
    build_optional_class(label, data, external, |c| c.speedup_pad, None)
        .map(Model::without_texture_clock)
}

/// The track's `Weapon Pad` geometry, the same way as [`build_pads`].
///
/// A separate model rather than a second class in the same buffer, because the
/// two are separate *gameplay* objects: a speed pad pushes and a weapon pad
/// hands something out, and a renderer that merged them could not later show one
/// without the other. They share everything else - the same pipeline, the same
/// textures, the same absence from the visibility partition.
///
/// `Weapon Pad` `0x3be` is a `Mesh` subclass exactly as `Speedup Pad` `0x3bd`
/// is, so its geometry ships inside the track file and this is the mesh builder
/// pointed at a different class id. See `docs/formats/pads.md`.
pub fn build_weapon_pads(
    label: &str,
    data: &[u8],
    external: Option<&Ps2TextureSet>,
) -> Result<Model> {
    build_optional_class(label, data, external, |c| c.weapon_pad, None)
        .map(Model::without_texture_clock)
}

/// The first `Speedup Pad` of `data`, drawn once at each matrix of `places`
/// (row-major, row-vector, as `oag_vex::pads::PadVolume::to_world`): a circuit's
/// own pad art, its materials, texture coordinates and blends, set on pads that are not its own. The model carries one
/// [`Model::node_vertex_ranges`] entry per placement, in order, as
/// [`build_pads`] does per node. Empty when `data` authors no such pad.
///
/// A pad payload is one authored size and shape (`docs/formats/pads.md`), so
/// the first node stands for the circuit's kind; a circuit with more than one
/// payload shape is named by the caller, not decided here.
///
/// # Errors
///
/// As [`build_pads`].
pub fn build_pads_placed(
    label: &str,
    data: &[u8],
    external: Option<&Ps2TextureSet>,
    places: &[[f32; 16]],
) -> Result<Model> {
    build_optional_class(label, data, external, |c| c.speedup_pad, Some(places))
        .map(Model::without_texture_clock)
}

/// [`build_pads_placed`] for the `Weapon Pad` class.
///
/// # Errors
///
/// As [`build_pads`].
pub fn build_weapon_pads_placed(
    label: &str,
    data: &[u8],
    external: Option<&Ps2TextureSet>,
    places: &[[f32; 16]],
) -> Result<Model> {
    build_optional_class(label, data, external, |c| c.weapon_pad, Some(places))
        .map(Model::without_texture_clock)
}

/// [`build_class`] for a node type whose absence is ordinary.
///
/// The sky and the two pad classes are all optional geometry: plenty of shipped
/// `.vex` files author none, and every caller already treats an empty model as
/// "there is none here". **An id this project has not recovered for the file's
/// version is folded into that same empty answer**, deliberately, because the
/// alternative is failing a whole race over a sky - and the caller is the one
/// holding the class table, so it is the caller that can tell the two apart and
/// word its report accordingly. `oag_raceplay::load` does exactly that.
///
/// [`build`] itself does **not** go through this: a track or ship whose `Mesh`
/// id is unrecovered has no geometry at all, and returning an empty model there
/// would be a black screen reported as a success.
fn build_optional_class(
    label: &str,
    data: &[u8],
    external: Option<&Ps2TextureSet>,
    pick: fn(vex::classes::Classes) -> Option<u32>,
    placements: Option<&[[f32; 16]]>,
) -> Result<Model> {
    let Ok(classes) = vex::classes_of(data) else {
        // Let `build_class` produce the real complaint about the file rather
        // than swallowing it as "authors none".
        return build_class(label, data, external, pick, placements).map(|mut model| {
            model.keep_nearest();
            model
        });
    };
    let Some(id) = pick(classes) else {
        return Ok(Model::none(label));
    };

    // **A file that authors no node of the class has none of this geometry, and
    // that is the empty answer rather than an error.** Every doc comment above
    // says so and every caller already reads an empty model that way; until a
    // Zone circuit was loaded, nothing exercised it, because `build_class`
    // bails on empty indices and each of the three classes had been met only on
    // files that author it. `Data\Environments\16_Track\zone_track.vex` is the
    // counter-example: it authors a `Skycube` and 17 `Speedup Pad`s and **no
    // `Weapon Pad` at all**, which is the disc agreeing with
    // `oag_race::Mode::weapons_enabled` being false for Zone - and it made a
    // whole Zone race fail to load with `decoded to no triangles`.
    //
    // Checked by walking the tree rather than by catching that error, so the
    // two stay distinguishable: a class nothing authors returns empty here, and
    // a class that *is* authored but decodes to nothing still fails loudly in
    // `build_class`, which is a decoder problem and should not be quiet.
    if vex::nodes(data).is_ok_and(|nodes| !nodes.iter().any(|node| node.class_id == id)) {
        return Ok(Model::none(label));
    }

    // No race camera switches these models per frame, so they keep the
    // finest tier of any `LodGroup` they sit under, as the track model does
    // up close. Chosen, not measured: none has been seen under a group.
    let mut model = build_class(label, data, external, pick, placements)?;
    model.keep_nearest();
    Ok(model)
}

/// Flattens every node of one class into one buffer pair.
///
/// The class is a parameter because `Skycube` and `Mesh` share a payload layout
/// exactly; see [`build_sky`].
fn build_class(
    label: &str,
    data: &[u8],
    external: Option<&Ps2TextureSet>,
    pick: fn(vex::classes::Classes) -> Option<u32>,
    placements: Option<&[[f32; 16]]>,
) -> Result<Model> {
    if !vex::has_magic(data) {
        bail!("{label} is not a .vex file (no VEXX magic)");
    }

    // **The ids come from the file's own version word, not from a constant.**
    // Every `vex::CLASS_*` spells version 6's numbering, and a class id is a
    // table index rather than a stable enum - so comparing one against a
    // version-4 file matches nothing at best and the wrong node type at worst.
    // Not hypothetical: this function's `CLASS_MESH` is exactly why a Pure ship
    // reported `decoded to no triangles` while its node tree parsed perfectly.
    // See [`vex::classes`], which states the rule and the evidence for it.
    let classes = vex::classes_of(data).with_context(|| format!("{label}: class table"))?;
    let Some(class_id) = pick(classes) else {
        bail!(
            "{label} is .vex version {}, and the class id for this node type has not \
             been recovered for it - see docs/formats/pure-status.md",
            classes.version
        );
    };

    let nodes = vex::nodes(data).context("walking the node tree")?;
    let glow_bytes = glow::texture_bytes(data);

    // Positional: materials name a texture by its ordinal among the `Texture`
    // nodes, so an entry this build cannot decode has to stay in place as `None`
    // rather than shift every later index.
    let embedded = embedded_texture_slots(label, data)?;
    // The original resolves every `Texture` node by its own declared name,
    // never by position - see [`Ps2TextureSet::resolve`] and
    // `docs/formats/ps2-texture.md`. A node whose name resolves to nothing
    // stays `None` rather than falling back to a neighbour's texture, the way
    // a flat ordinal index used to.
    let mut textures = match external {
        Some(set) => ps2_textures::resolve_texture_slots(data, &nodes, classes.texture, set),
        None => embedded,
    };

    // Mesh vertices are in the local space of whichever transform encloses them,
    // nested up to 25 deep on a track, so a model is only assembled once these
    // are composed. A ship has one transform and looks the same either way,
    // which is why this was not missed sooner.
    //
    // **Anchored, not absolute**: geometry under an `Anim Transform` is baked in
    // that node's own space and moved by the shader, because the node's matrix
    // changes every frame while the bake happens once. For everything else
    // `Anchored::local` *is* the world matrix, so the two cases share one array.
    // See `vex::anim_anchors`.
    let anchors = vex::anim_anchors(data, &nodes);
    let (anim_nodes, anim_slot) = anim_node::collect(data, &nodes, &anchors, classes);
    // Where each anchor sits at time zero, for the draw-call bounds below: the
    // vertices are in anchor space, and a bounding sphere has to be in the
    // space the frustum test is done in.
    let anchor_world = vex::anchor_world(data, &nodes, 0.0);
    // Every tier is built; which one draws is chosen per frame. See `lod`.
    let lod_groups = LodGroups::collect(data, &nodes, classes, &anchors, &anchor_world);

    let mut vertices: Vec<GpuVertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut draws: Vec<DrawCall> = Vec::new();
    let mut looks: Vec<material::Material> = Vec::new();
    let mut alpha_tested_draws: Vec<DrawCall> = Vec::new();
    let mut transparent_draws: Vec<DrawCall> = Vec::new();
    let mut shine_draws: Vec<DrawCall> = Vec::new();
    let mut caustic_draws: Vec<caustic_pass::CausticDraw> = Vec::new();
    // Beside `textures` only for the extra pass's alpha-weighted slots - see
    // `shine_pass::masked_slot`.
    let mut lightmaps: TextureSlots = Vec::new();
    let mut mesh_count = 0;
    let mut airbrakes: [Option<Flap>; 2] = [None, None];
    let mut anim_tracks: Vec<AnimTrack> = Vec::new();
    let mut node_vertex_ranges: Vec<std::ops::Range<u32>> = Vec::new();

    // One entry per node drawn: its index and, for an instanced build, the world
    // matrix it is drawn at instead of its own chain's.
    let class_nodes: Vec<(usize, Option<[f32; 16]>)> = match placements {
        None => nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.class_id == class_id)
            .map(|(i, _)| (i, None))
            .collect(),
        Some(places) => nodes
            .iter()
            .position(|n| n.class_id == class_id)
            .map(|first| places.iter().map(|m| (first, Some(*m))).collect())
            .unwrap_or_default(),
    };
    for (index, placed) in class_nodes {
        let node = &nodes[index];
        let payload = &data[node.payload()];
        let anim_node::Placement {
            to_world,
            xform,
            bounds_matrix,
        } = match placed {
            // An instance is a rest-pose copy of the first node, set where the
            // caller says: no anchor, so it never moves.
            Some(to_world) => anim_node::Placement {
                to_world,
                xform: 0,
                bounds_matrix: None,
            },
            None => anim_node::placement(&anchors, &anchor_world, &anim_slot, index),
        };
        let mut contributed = false;
        // **A vertex normal is authored in the node's own space, like its
        // position**, and the original carries both through the node's world
        // matrix: `FUN_0890f288` and `Mesh_DrawBatchSet` pack `*(mesh + 0x30)`,
        // the full 4x3 world matrix, into GE `WORLDMATRIXDATA` words per mesh,
        // and the GE takes a normal through that matrix's 3x3 for lighting and
        // for environment-map coordinates. 75,750 of Pulse PSP's 7.1 M normals
        // sit under a rotated node (the airbrake flaps, circuit scenery and
        // some of its shine batches); left local they face the wrong way - see
        // `vex_node_normals_ground_truth.rs` and `docs/formats/vex.md`.
        // Under an `Anim Transform` the matrix is the one from the anchor to
        // the node, and the vertex shader applies the anchor's.
        let turns_normals = !vex::leaves_directions(&to_world);
        // Where this node's own vertices start, for the airbrake flaps below.
        // Taken per *node* rather than per batch: a flap is one mesh node and
        // has to move as one, whatever it is split into for drawing.
        let node_first_vertex = vertices.len() as u32;

        // A batch belongs to list A while `pass_mask & 1` is set, and to list B
        // while `pass_mask & 2` is set - one bit split of one contiguous batch
        // array, not two independent passes over the same geometry (see
        // `docs/formats/vex.md`, "Geometry is pre-batched GE display lists").
        // `vex::mesh_batches` already stops at the first batch tagged for the
        // other list, so reading both here never draws a shared batch twice;
        // a mesh made up entirely of list-B batches has nothing in list A at
        // all, so skipping either list would drop that mesh's geometry
        // completely rather than avoid a duplicate.
        //
        // Which list a batch is *in* is not the same question as which pipeline
        // it needs: on `16_Track`'s PSP build every blended batch happens to
        // live in list B alone, but the PS2 build tags its tree billboards
        // `is_alpha_tested()` while leaving them in list A. Destination is
        // decided from the batch's own attributes, not from which list produced
        // it - `is_transparent()` and `is_alpha_tested()` were never observed
        // set together on the same batch, but transparent takes priority if
        // they ever are, since blending is the more permissive of the two.
        // Which render layer this mesh's batches are drawn in. The original
        // derives it once at load from the payload header and it is the top
        // twelve bits of the sort key every batch set is queued with, so it is
        // a property of the mesh rather than of a batch - see
        // `vex::mesh_layer` and `Model::sort_by_layer`.
        let layer = vex::mesh_layer(payload, vex::LAYER_SCENE).unwrap_or(vex::LAYER_DEFAULT);
        let materials = vex::mesh_materials(payload);
        // One authored keyframe block per material, and a material without one
        // is simply not animated - the engine's own identity default. Read
        // here rather than per batch because several batches share a material.
        let transforms = vex::mesh_tex_transforms(payload);
        let mesh_flags = u16::from_le_bytes([payload[0], payload[1]]);
        // List B is queued apart from list A: `Mesh_SubmitNode` enqueues it at
        // `mesh+0xc8` with a view depth, not at the bare layer a batch set
        // takes - see `vex::list_b_layer`. The point the depth is taken from
        // is the mesh's box centre, lifted like the draws' bounds below.
        let box_centre = vex::mesh_box_centre(payload);

        for batch_list in [0u8, 1u8] {
            for batch in vex::mesh_batches(payload, batch_list).context("decoding batches")? {
                let out: &mut Vec<DrawCall> = if batch.is_transparent() {
                    &mut transparent_draws
                } else if batch.is_alpha_tested() {
                    &mut alpha_tested_draws
                } else {
                    &mut draws
                };
                let base = vertices.len() as u32;
                let first_index = indices.len() as u32;

                // material index -> texture ordinal -> a texture we decoded. Any
                // link in that chain can be missing, and a missing one draws
                // untextured rather than borrowing a neighbour's skin.
                let material_texture = materials
                    .get(usize::from(batch.material_index))
                    .copied()
                    .flatten()
                    .map(|m| m.texture);
                let second_texture = materials
                    .get(usize::from(batch.material_index))
                    .copied()
                    .flatten()
                    .map(|m| m.second_texture);
                let texture = material_texture
                    .map(|t| t as usize)
                    .filter(|&t| textures.get(t).is_some_and(Option::is_some));
                // The material's own authored track, deduplicated into
                // `anim_tracks`. `0` means "no transform", so a real track is
                // its index plus one.
                let anim = transforms
                    .get(usize::from(batch.material_index))
                    .and_then(Option::as_ref)
                    .and_then(|transform| {
                        anim_tracks
                            .iter()
                            .position(|seen| matches!(seen, AnimTrack::Psp(t) if t == transform))
                            .or_else(|| {
                                // Past the shader's array, the surface draws
                                // unanimated rather than the build failing.
                                (anim_tracks.len() + 1 < ANIM_TRACK_LIMIT).then(|| {
                                    anim_tracks.push(AnimTrack::Psp(transform.clone()));
                                    anim_tracks.len() - 1
                                })
                            })
                    })
                    .map_or(0, |at| u32::try_from(at + 1).unwrap_or(0));

                let road = texture
                    .and_then(|t| textures.get(t))
                    .and_then(Option::as_ref)
                    .is_some_and(|t| road_texture(&t.label));
                let mut lo = [f32::MAX; 3];
                let mut hi = [f32::MIN; 3];
                for v in &batch.vertices {
                    let position = vex::transform_point(&to_world, v.position);
                    for k in 0..3 {
                        lo[k] = lo[k].min(position[k]);
                        hi[k] = hi[k].max(position[k]);
                    }
                    vertices.push(GpuVertex {
                        quake: 0.0,
                        position,
                        // A batch without normals is prelit, so face it at the
                        // camera rather than leaving it black.
                        normal: v.normal.map_or([0.0, 0.0, 1.0], |n| {
                            if turns_normals {
                                vex::transform_direction(&to_world, n)
                            } else {
                                n
                            }
                        }),
                        colour: v.colour.map_or_else(
                            || {
                                if v.normal.is_some() {
                                    [0.75, 0.78, 0.82, 1.0]
                                } else {
                                    [1.0; 4]
                                }
                            },
                            |c| {
                                [
                                    f32::from(c[0]) / 255.0,
                                    f32::from(c[1]) / 255.0,
                                    f32::from(c[2]) / 255.0,
                                    f32::from(c[3]) / 255.0,
                                ]
                            },
                        ),
                        texcoord: v.texcoord.unwrap_or([0.0, 0.0]),
                        // No PSP or PS2 model authors a lightmap; the white 1x1
                        // bound for them makes the shader's multiply identity.
                        lightmap_texcoord: [
                            if batch.takes_no_fog() {
                                NO_FOG_MARK
                            } else {
                                0.0
                            },
                            0.0,
                        ],
                        lit: if v.colour.is_some() || v.normal.is_none() {
                            0.0
                        } else {
                            1.0
                        },
                        anim,
                        xform,
                        sun_mask: 1.0,
                        slots: crate::mesh::slots::batch(&batch),
                        specular_exponent: crate::mesh::DEFAULT_SPECULAR_EXPONENT,
                        glow: 0.0,
                        texcoord2: [if road { ROAD_MARK } else { 0.0 }, 0.0],
                        tangent: 0,
                        depth_bias: f32::from(batch.depth_bias),
                    });
                }
                for tri in batch.triangles() {
                    indices.extend([base + tri[0], base + tri[1], base + tri[2]]);
                    contributed = true;
                }

                let last_index = indices.len() as u32;
                if last_index > first_index {
                    let centre = [
                        (lo[0] + hi[0]) * 0.5,
                        (lo[1] + hi[1]) * 0.5,
                        (lo[2] + hi[2]) * 0.5,
                    ];
                    // The AABB's own circumscribing sphere: not the tightest
                    // possible fit, but cheap, always conservative, and exact
                    // from data already being walked for the vertices above.
                    let radius = (0..3)
                        .map(|k| (hi[k] - centre[k]).powi(2))
                        .sum::<f32>()
                        .sqrt();
                    // The vertices are in anchor space when this batch moves,
                    // so the sphere is too. Lifting it by the anchor's own
                    // time-zero matrix makes it a world-space statement about
                    // one instant - which is all it can ever be, and why
                    // `moving` turns the tests off rather than trusting it.
                    let centre = bounds_matrix.map_or(centre, |m| vex::transform_point(&m, centre));
                    // The PSP's list-B key, **inherited from PSP** for PS2 VIF
                    // batches too: the PS2 executable's submit was not read, and
                    // file order drew Talon's Junction's Zone grid out of depth order.
                    // Transparent ones only: the depth key reorders list B, but
                    // an opaque or cutout batch is depth-tested with depth
                    // written and lands the same picture in any order.
                    let depth_point = (batch_list == 1 && batch.is_transparent())
                        .then_some(box_centre)
                        .flatten()
                        .map(|c| vex::transform_point(&to_world, c))
                        // Lifted like `centre` above: under an `Anim Transform` the
                        // point is in anchor space. The time-zero pose, **chosen,
                        // not measured**: whether the original refreshes `mesh+0xb0`
                        // as the node moves turns on the `0x40000` flag, whose
                        // setter was not read.
                        .map(|c| bounds_matrix.map_or(c, |m| vex::transform_point(&m, c)))
                        .map(DepthPoint::ViewDepth);
                    let draw = DrawCall {
                        // The batch's glow, one value for every vertex it emitted.
                        look: Look::of(
                            &mut looks,
                            material::Material::of(material::Surface::Lit).glowing(
                                material::Glow::Constant(glow::batch_value(
                                    &batch,
                                    material_texture,
                                    &glow_bytes,
                                )),
                            ),
                            base..vertices.len() as u32,
                        ),
                        writes_depth: batch.blends_by_its_tag(),
                        range: first_index..last_index,
                        texture,
                        bounds: Bounds { centre, radius },
                        moving: xform != 0,
                        culled: batch.is_culled(),
                        blend: batch.blend_class(),
                        // A batch names a class and no factor pair; the PS2 one that names
                        // neither carries its own state so that it writes depth.
                        blend_state: batch.blends_by_its_tag().then_some(Blend::ALPHA_OVER),
                        // The reference the batch's own two flag bits ask for,
                        // recovered from `Gfx_BuildBatchStateList` - see
                        // `vex::Batch::alpha_test_reference`. Read for every
                        // batch and not only the cutout ones, because the
                        // method already answers `None` for a batch the
                        // original draws with the test off; the cutout
                        // pipeline is the only one that reads it.
                        alpha_test_ref: batch.alpha_test_reference().map(|r| f32::from(r) / 255.0),
                        layer: if depth_point.is_some() {
                            vex::list_b_layer(vex::LAYER_SCENE)
                        } else {
                            layer
                        },
                        depth_point,
                        node: Some(index as u32),
                        // Not a `.rcsmodel` chunk - see `DrawCall::chunk`.
                        chunk: None,
                    };
                    // The extra pass: the same indices again under the
                    // material's second texture - see `Model::shine_draws`.
                    // Gated as `Mesh_CompileDisplayLists` and `FUN_0890db54`
                    // gate it: the mesh word and the batch's own `0x2000`.
                    if mesh_flags & 0x2000 != 0
                        && batch.pass_mask & 0x2000 != 0
                        && let Some(second) = second_texture
                            .map(|t| t as usize)
                            .filter(|&t| textures.get(t).is_some_and(Option::is_some))
                    {
                        let second = match texture {
                            Some(base) if batch.weights_extra_pass_by_alpha() => {
                                shine_pass::masked_slot(&mut textures, &mut lightmaps, second, base)
                            }
                            _ => second,
                        };
                        shine_draws.push(DrawCall {
                            texture: Some(second),
                            ..draw.clone()
                        });
                    }
                    if batch.draws_in_caustic_pass() {
                        caustic_draws.push(caustic_pass::CausticDraw {
                            draw: draw.clone(),
                            origin: [to_world[12], to_world[13], to_world[14]],
                            scale: vex::mesh_caustic_scale(payload).unwrap_or(0),
                        });
                    }
                    out.push(draw);
                }
            }
        }
        if contributed {
            mesh_count += 1;
        }

        // See `Model::node_vertex_ranges`'s own doc comment.
        node_vertex_ranges.push(node_first_vertex..vertices.len() as u32);

        Flap::collect(
            &mut airbrakes,
            &nodes,
            classes,
            &anchors,
            node,
            node_first_vertex..vertices.len() as u32,
        );
    }

    if indices.is_empty() {
        if oag_vex::vex::geometry_is_external(data) {
            bail!(
                "{label}: a PS3 .vex carries no render geometry - it is in the .rcsmodel \
                 beside it, which nothing here decodes"
            );
        }
        bail!("{label} decoded to no triangles");
    }

    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for v in &vertices {
        for i in 0..3 {
            lo[i] = lo[i].min(v.position[i]);
            hi[i] = hi[i].max(v.position[i]);
        }
    }
    let centre = [
        (lo[0] + hi[0]) * 0.5,
        (lo[1] + hi[1]) * 0.5,
        (lo[2] + hi[2]) * 0.5,
    ];
    let radius = (0..3)
        .map(|i| (hi[i] - lo[i]) * 0.5)
        .fold(0.0f32, f32::max)
        .max(0.001);

    let mut model = Model {
        stray_looks: Vec::new(),
        clamp_textures: false,
        anim_nodes,
        skin_binds: Vec::new(),
        // A PSP or PS2 material selects its textures and never adds one; the
        // additive glow is Wipeout HD's, and `mesh::rcs` fills this in.
        materials: Vec::new(),
        looks,
        label: label.to_string(),
        vertices,
        indices,
        draws,
        alpha_tested_draws,
        transparent_draws,
        shine_draws,
        caustic: caustic_pass::Caustic {
            draws: caustic_draws,
            level_code: 0.0,
            frames: Vec::new(),
            underwater_fog: None,
        },
        textures,
        lightmaps,
        pad_masks: Vec::new(),
        wave_maps: Vec::new(),
        fifth_maps: Vec::new(),
        sixth_maps: Vec::new(),
        material_slots: Vec::new(),
        material_specular_exponent: Vec::new(),
        material_flip_v: Vec::new(),
        material_quake: Vec::new(),
        light_bounds: Vec::new(),
        spot_lights: None,
        material_tangent: Vec::new(),
        material_variants: Vec::new(),
        material_anim: Vec::new(),

        vertex_colour_is_light: false,
        stamps_glow: false,
        glow_by_texel: false,
        glow_from_program: false,

        flame: None,
        absorb_shell: false,
        shield_shell: false,
        shield_lit: false,
        own_shield: false,
        material_lod_bias: 0.0,
        material_state: Vec::new(),
        per_batch_cull: false,
        viewer_floor: false,
        sky_reflection: None,
        alpha_test_ref: None,
        centre,
        radius,
        mesh_count,
        airbrakes,
        anim_tracks,
        node_vertex_ranges,
        pad_bars: Vec::new(),
        lod_groups,
        sun_occlusion_chunks: Vec::new(),
    };
    // The order the original's render queue dispatches these in, and the last
    // thing done to the lists: `pvs::DrawSections` is built from them and is
    // index-parallel, so it has to see them already sorted.
    model.sort_by_layer();
    // A PS2 build's textures come from `external` and carry no code, so its
    // vertices keep the 0.0 they were made with.
    assign_lod_codes(
        &model.textures,
        &model.indices,
        &mut model.vertices,
        model
            .draws
            .iter()
            .chain(&model.alpha_tested_draws)
            .chain(&model.transparent_draws),
    );
    Ok(model)
}

/// A `.vex`'s embedded textures, one slot per `Texture` node in node order,
/// `None` where this build cannot decode one: the positional table a material
/// names its texture in. Empty slots on a PS2 file, whose textures live in the
/// [`Ps2TextureSet`] beside it. `model` is the entry `data` was read as, which a mod's texture
/// file can narrow a name to.
///
/// # Errors
///
/// A texture block that will not walk.
pub fn embedded_texture_slots(model: &str, data: &[u8]) -> Result<TextureSlots> {
    // The active packs' pictures (`oag_texture::replacer`), by name or by the key of the stored
    // texture, which is in node order. Nothing is read when no pack is on but one lock.
    let pack = oag_texture::replacer::active();
    let tree = pack.as_ref().and_then(|_| vex::nodes(data).ok());
    let stored = tree
        .as_deref()
        .and_then(|tree| vex::stored_textures(data, tree).ok());
    let replacement = |index: usize, path: Option<&str>| {
        let pack = pack.as_ref()?;
        let picture = path
            .map_or_else(
                oag_texture::replacer::Picture::unnamed,
                oag_texture::replacer::Picture::path,
            )
            .in_model(Some(model));
        match stored.as_ref()?.get(index)?.as_ref() {
            Some(t) => pack.find(
                &picture,
                &oag_texture::replacement::Stored::from_vex(
                    (t.width, t.height),
                    t.bits_per_pixel,
                    t.mip_count,
                    t.flags,
                    t.palette,
                    t.texels,
                ),
            ),
            None => pack.find_named(&picture),
        }
    };
    let lods = vex::texture_lods(data).context("reading the texture headers")?;
    Ok(vex::textures(data)
        .context("extracting textures")?
        .into_iter()
        .enumerate()
        .map(|(index, slot)| {
            slot.map(|t| {
                let label = t
                    .asset_path
                    .as_deref()
                    .or(t.name.as_deref())
                    .and_then(|n| n.rsplit(['/', '\\']).next())
                    .unwrap_or("?")
                    .to_string();
                let (width, height) = (u32::from(t.width), u32::from(t.height));
                // The levels the disc authors, when they were read: the chain
                // is the game's and so is the rule that picks among them -
                // see `Texels::Chain`. A texture whose levels are not read (a
                // pre-swizzled Pure one) keeps the box-filtered chain, capped
                // at the depth it declares; `.max(1)`: a 0 would upload no
                // base level at all.
                let chained = t.levels.len() + 1 == usize::from(t.mip_count.max(1));
                let mut texture = if let Some(image) = replacement(index, t.asset_path.as_deref()) {
                    ModelTexture::replaced(label, &image, (width, height), t.mip_count, chained)
                } else if chained {
                    ModelTexture::chain(label, width, height, t.levels_rgba())
                } else {
                    ModelTexture::rgba8(
                        label,
                        width,
                        height,
                        t.to_rgba(),
                        Some(u32::from(t.mip_count).max(1)),
                    )
                };
                let lod = lods.get(index).copied().flatten();
                texture.lod_code = texlod_code::texlod_vertex_code(lod, texture.width);
                std::sync::Arc::new(texture)
            })
        })
        .collect())
}

mod ps2_textures;
pub use ps2_textures::{Ps2TextureSet, resolve_texture_slots};

mod blend;
pub use blend::{Blend, BlendFactor, BlendTerm};

mod track_fog;
pub use track_fog::TrackFog;

mod light_bound;
pub use light_bound::{LightBound, Overlap, UNLIT_BOUND, pack_quake, unpack_quake};
mod spot_set;
pub use spot_set::{COOKIE_SIZE as SPOT_COOKIE_SIZE, MAX_SPOTS, SpotSet, spot_bound};

pub mod texlod_code;
pub mod texture_offer;

pub mod material;
pub use material::{Material, MixedDraw, Reflection, Surface, WeaponLook, ZoneRole};

mod draw_call;
pub use draw_call::{Bounds, DepthPoint, DrawCall, Look};

mod model_texture;
#[cfg(not(target_arch = "wasm32"))]
pub use model_texture::UploadedTexture;
pub use model_texture::{
    BlockFormat, GnfCounts, GnfForm, ModelTexture, Texels, TextureSlots, assign_lod_codes,
    mip_chain,
};

mod flame;
pub mod groups;
pub use flame::Flame;
mod debug_tint;
pub mod glow;
mod merge;
pub use debug_tint::{Unit as DebugTintUnit, requested as debug_tint_requested};
mod order;
pub use order::{BlendedOrder, BlendedView, LIST_B_LAYER, draw_key, flare_key};
pub mod render_state;
pub use merge::merge;

#[cfg(test)]
mod tests {
    use super::*;

    fn vertex(x: f32) -> GpuVertex {
        GpuVertex {
            quake: 0.0,
            position: [x, 0.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            colour: [1.0; 4],
            texcoord: [0.0; 2],
            lightmap_texcoord: [0.0; 2],
            lit: 1.0,
            anim: 0,
            xform: 0,
            sun_mask: 1.0,
            slots: slots::DEFAULT,
            specular_exponent: DEFAULT_SPECULAR_EXPONENT,
            glow: 0.0,
            texcoord2: [0.0; 2],
            tangent: 0,
            depth_bias: 0.0,
        }
    }

    /// Every argument lands in its own field and every other field is the empty model's, so
    /// a synthetic model built through `from_draws` is the one the literals built.
    #[test]
    fn from_draws_places_each_argument_and_leaves_the_rest_empty() {
        let draw = DrawCall {
            look: Default::default(),
            writes_depth: false,
            moving: false,
            blend: None,
            blend_state: None,
            depth_point: None,
            layer: oag_vex::vex::LAYER_DEFAULT,
            culled: false,
            range: 0..3,
            texture: None,
            bounds: Bounds {
                centre: [1.0, 2.0, 3.0],
                radius: 4.0,
            },
            node: None,
            chunk: None,
            alpha_test_ref: None,
        };
        let built = Model::from_draws(
            "synthetic",
            vec![vertex(0.0), vertex(1.0), vertex(2.0)],
            vec![0, 1, 2],
            vec![draw],
            [5.0, 6.0, 7.0],
            8.0,
            9,
        );
        assert_eq!(built.label, "synthetic");
        assert_eq!(built.vertices.len(), 3);
        assert_eq!(built.indices, [0, 1, 2]);
        assert_eq!(built.draws.len(), 1);
        assert_eq!(built.centre, [5.0, 6.0, 7.0]);
        assert_eq!(built.radius, 8.0);
        assert_eq!(built.mesh_count, 9);

        // Everything but those seven fields is the empty model's.
        let mut expected = Model::none("synthetic");
        expected.vertices.clone_from(&built.vertices);
        expected.indices.clone_from(&built.indices);
        expected.draws.clone_from(&built.draws);
        expected.centre = built.centre;
        expected.radius = built.radius;
        expected.mesh_count = built.mesh_count;
        assert_eq!(format!("{built:?}"), format!("{expected:?}"));
    }

    #[test]
    fn the_empty_model_has_no_geometry_and_no_extent() {
        let none = Model::none("empty");
        assert!(none.vertices.is_empty() && none.indices.is_empty() && none.draws.is_empty());
        assert_eq!(
            (none.centre, none.radius, none.mesh_count),
            ([0.0; 3], 0.0, 0)
        );
    }
}
