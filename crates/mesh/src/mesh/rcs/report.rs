//! What a `.rcsmodel` build found, for the loader report.
//!
//! Split out of `mesh/rcs.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

/// What a build found, for the loader report.
///
/// **Every field here is a way the picture is incomplete**, which is why they
/// are counted rather than logged and forgotten: a circuit that silently drew
/// two thirds of itself would look like a working feature.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Report {
    /// Spot lights the model authors (`docs/rendering/hd-spot-lights.md`).
    pub spot_lights: usize,
    /// Its spot lights will not read or their cookie is missing, so none is drawn.
    pub spots_undrawn: bool,
    /// Mesh nodes of the wanted class in the `.vex`.
    pub nodes: usize,
    /// Of those, the ones whose hash found a chunk in the `.rcsmodel` **and**
    /// which the node pass actually attempts - see [`Self::world_baked`] for
    /// the third bucket a found hash can fall into.
    pub addressed: usize,
    /// Of the nodes whose hash found a chunk, the ones baked in world space
    /// despite the node naming them - `super::is_world_baked`. Left out of
    /// [`Self::addressed`] deliberately: they are not a stride or a fitting
    /// failure, they were never the node pass's chunk to draw, and folding
    /// them into "addressed no chunk" would call a chunk missing that the
    /// world-space pass draws one line down.
    pub world_baked: usize,
    /// Of those, the ones whose vertex stride the authored box settled.
    pub drawn: usize,
    /// Of those, the ones no rule could settle a vertex stride for.
    ///
    /// Counted rather than derived from `addressed - drawn`, which that
    /// difference used to be: it silently absorbed every other reason a mesh
    /// contributes nothing - a chunk whose submeshes are all strays among them -
    /// and so read as a stride failure whatever went wrong.
    pub no_stride: usize,
    /// Triangles emitted.
    pub triangles: usize,
    /// Chunks on a pad material that no pad node of either class names, which
    /// [`build_scene`]'s world-space pass draws: where the speed pads of the
    /// four original circuits are, because their `Speedup Pad` nodes name a
    /// hash no chunk carries. Only the pad passes count it - see
    /// [`pads::world_pass_pad_chunks`].
    pub routed_chunks: usize,
    /// Triangles in [`Self::routed_chunks`].
    pub routed_triangles: usize,
    /// Submeshes dropped because they do not share their mesh's vertex stride.
    pub strays: usize,
    /// Chunks no `.vex` node references, drawn in world space. On a circuit
    /// this is the circuit; see [`build_scene`].
    ///
    /// **Excludes both pad classes' chunks.** A `Weapon Pad`/`Speedup Pad`
    /// node's chunk is drawn separately, through its own node-ordered pass -
    /// see [`pads::build_pads`]/[`pads::build_weapon_pads`] - so a caller can
    /// gate or tint it apart from the rest of the circuit, and this count
    /// stays a statement about the *ordinary* world-space geometry.
    pub unreferenced: usize,
    /// Vertices whose normal came out of the file rather than off the
    /// triangles. Reported because the difference is visible and the fallback
    /// is silent: see [`face_normals`].
    pub authored_normals: usize,
    /// Chunks whose material says the surface is not drawn solid, and which are
    /// therefore drawn blended rather than in the opaque pass. See [`surface`].
    ///
    /// **Blended only**, since the mode-2 cutouts split off into
    /// [`Self::cutout`]: they are see-through too, and they are not blended.
    pub see_through: usize,
    /// Chunks drawn as an alpha-test **cutout** rather than blended - Wipeout
    /// HD's `Transparency::Mode2`. See `super::cutout`.
    ///
    /// Counted beside [`Self::see_through`] rather than inside it because the
    /// two are different GPU features and this crate drew all of them as the
    /// other one until the state word was read: a circuit reporting zero here
    /// and a full count there is the old, wrong picture.
    pub cutout: usize,
    /// Mode-2 materials whose alpha test this build will not reproduce, and
    /// which are therefore drawn **opaque**: a comparison other than
    /// `cutout::GL_GREATER`, or a reference disagreeing with the one the model
    /// already settled on.
    ///
    /// Zero on every circuit measured. Non-zero is a fact about a disc this
    /// reading has not seen, and is reported rather than guessed at - drawing
    /// a `GL_LESS` cutout through a `GL_GREATER` shader inverts it.
    pub cutout_unread: usize,
    /// Chunks whose own render-block flags call them track surface
    /// (`oag_rcs::rcsmodel::Mesh::is_track`), and which an HD Zone race
    /// therefore draws through the `Track` parameter set and
    /// `zoneModeTrack<n>.gtf`; every other chunk takes the `Scene` set. 124
    /// of Talon's Junction's 983. Counted per chunk, whichever pass drew it.
    pub track_surface: usize,
    /// Materials whose `.gtf` this build could not paint with - no path in the
    /// record, no such entry in the archive, or a container
    /// `oag_texture::gtf::Texture::to_rgba` refuses.
    ///
    /// **The one to watch**, because its failure mode is the one this module
    /// has spent the most effort removing: a draw call with no texture binds
    /// `mesh_render::build`'s white 1x1 and paints a white sheet, which is
    /// exactly what a *working* surface looks like at a glance. See
    /// [`decode_texture`].
    pub untextured: usize,
    /// Materials whose resolved program samples no colour texture - every
    /// texture they name is a normal map or the lightmap - so nothing is bound
    /// as their picture and they draw as constants and light alone.
    ///
    /// `constantdiffuse_specular_normal`, `m_diffuse_normal_constantspecular`
    /// and `ds_booth_glass` are this on Talon's Junction. Their normal-and-
    /// specular map is read by no pass here, so the surface is drawn without
    /// its bump and its specular, stated rather than painted as colour.
    pub picture_unsampled: usize,
    /// Materials whose fragment program writes an output alpha (the bloom's glow
    /// mask) that this reading could not follow or this renderer cannot
    /// reproduce: a texel with a bias or an inversion, a dot product, a product
    /// of two samples. They write no mask rather than a guess.
    pub glow_unread: usize,
    /// Of [`Self::picture_unsampled`], the materials whose authored constant
    /// diffuse colour is bound as a one-texel picture.
    pub constant_diffuse: usize,
    /// Materials whose picture is multiplied by an authored tint the program
    /// reads (`picture_tint`): the product is bound as the picture.
    pub picture_tinted: usize,
    /// Materials that carry the circuit's baked lighting atlas in their second
    /// texture slot, and are therefore drawn multiplied by it.
    ///
    /// Counted because it is the one use of that slot this project identifies
    /// and the other three are left unsampled: a circuit reporting zero here is
    /// drawing its surfaces unlit by the artists' bake, which is a visible
    /// absence and should be a stated one. See
    /// `oag_rcs::rcsmodel::Material::lightmap`.
    pub lightmapped: usize,
    /// Materials naming a lightmap whose `.gtf` did not load or decode.
    pub lightmap_undecoded: usize,
    /// Materials whose second texture names a `.gtf` that is not the
    /// circuit's baked lighting atlas, and which decodes.
    ///
    /// **Loaded, and not yet drawn.** `docs/formats/rcsmaterial.md`'s
    /// "traced, not solved" section is why: which texture unit the resolved
    /// shader actually samples it through, and by what operation, is read
    /// only on `glass_texture_customr`'s own block and not confirmed there
    /// either. Counted so the loader report says a second slot exists and is
    /// unread, rather than that nothing does - the same asymmetry
    /// [`Self::lightmapped`] exists for.
    pub second_texture_loaded: usize,
    /// Materials whose second texture names a `.gtf` that is not the
    /// lighting atlas and which did not decode.
    pub second_texture_unread: usize,
    /// Chunks whose vertex declaration names no texture coordinate at all.
    ///
    /// 984 of the disc's chunks. They draw at the origin of their texture,
    /// which is the honest answer: `rcsmodel::Mesh::texcoords` refuses rather
    /// than picking an attribute that is not one, and this counts the refusals
    /// so a flat-coloured surface is a reported absence and not a mystery.
    pub no_texcoord: usize,
    /// Material slots whose shader variant the lit-race key resolved to a row
    /// the file actually ships.
    ///
    /// See `super::variants`. Nothing shades differently for it yet; the count
    /// is here because a reading that reaches 90 % of a circuit and one that
    /// reaches 20 % look identical from the picture.
    pub variants_resolved: usize,
    /// Slots whose material was read but which ship no row for the key.
    ///
    /// Expected rather than alarming for now: the pass half of the key is a
    /// single reading of an ordinary lit race, and a material that only ever
    /// draws in some other pass ships no row for this one.
    pub variants_unshipped: usize,
    /// Slots whose `.rcsmaterial` could not be read from the archive at all.
    pub materials_unread: usize,
    /// Chunks drawn by a slot whose variant resolved.
    ///
    /// **The number that means something.** A slot count treats a material used
    /// once the same as one used eighty times; this weights each by what it
    /// actually draws, and the two diverge sharply - on Talon's Junction the
    /// key resolves for the materials that draw most of the circuit and misses
    /// a long tail of rare ones.
    pub variant_chunks: usize,
    /// Chunks drawn by a slot that ships no row for the key.
    pub variant_chunks_missed: usize,
    /// Materials whose resolved fragment program has no `rcsmaterial::fragment
    /// ::Program::specular_exponent` chain, and therefore draw with the shared
    /// `mesh::DEFAULT_SPECULAR_EXPONENT` stand-in rather than a value read off
    /// the file.
    ///
    /// **Not necessarily wrong** - most materials genuinely have no specular
    /// term to read, and a default there is the correct answer, not a gap.
    /// Counted anyway, because the two look identical from this field alone:
    /// `docs/ghidra/functions/ps3-hdfury-eu/renderer.md`'s "Ships have no
    /// Lambert diffuse either" found `Program::dp3_feeding`'s writer search
    /// lane-unsound in both directions (crediting a `DP3` that wrote the
    /// wrong lane, and missing a real one behind an unrelated write to a
    /// different lane) - fixed 2026-09-04, moving the disc-wide resolved
    /// count from 6,141 to 10,087 fragment blocks - and still, separately,
    /// found `op3B` a real, minority cause of the population that remains
    /// unresolved after that fix (`23.0 %` of it, re-measured post-fix). A
    /// material landing here may be
    /// unlit, or may be exactly that residual false negative - a silent
    /// fallback would make both look the same, which is the failure mode
    /// every other counter on this struct exists to avoid. **422 of Talon's
    /// Junction's 442 materials (95 %)** land here as of 2026-09-04, after
    /// the `dp3_feeding` fix (down from 426 before it) - still too large a
    /// population to be all false negative, but too large to wave off as
    /// "mostly unlit" without checking either; unread, deliberately, rather
    /// than assumed.
    /// Since 2026-10-26 a material whose program has no `LG2` reading a dot product
    /// (`Program::has_dot_power`) takes [`crate::mesh::NO_SPECULAR`] before this counter,
    /// so the share above has dropped by that population (the figure is unrecounted).
    pub specular_exponent_unresolved: usize,
    /// Materials whose fragment program structurally accumulates its second
    /// texture (see [`crate::mesh::slots::ADD_SECOND`]) but whose *actually
    /// loaded* second texture - `Pick::aux`'s own choice, the same one
    /// [`Self::second_texture_loaded`] counts - is a sampler this project has
    /// disc-measured to be a normal or specular map and never a picture.
    ///
    /// **The bug this counts.** A ship hull's raw ordinal fallback is
    /// routinely its own normal map; adding that at full weight as a tinted
    /// glow is what painted a blue-purple cast over `feisar_c1`'s hull. See
    /// `mesh::rcs::emissive`'s own doc comment and
    /// `docs/rendering/hd-ship-materials.md`, "a ship's own second texture is
    /// added to the hull as a glow". Refused rather than drawn, so this
    /// counts an absence the picture would otherwise show as a colour cast.
    pub emissive_surface_map_excluded: usize,
    /// Accumulating materials refused an additive glow because the second binding is a
    /// 1-D ramp their program reads at a scalar (`emissive::SHIP_FACING_RAMP_SAMPLERS`) or
    /// is the picture itself.
    pub emissive_lookup_excluded: usize,
    /// Hull materials that carry the iridescent overlay (`super::hull_overlay`).
    pub hull_overlay_bound: usize,
    /// Materials that structurally accumulate but whose loaded second
    /// texture's own sampler hash this project has no disc-measured role
    /// for - not a known glow, not a known surface map.
    ///
    /// **Kept on the pre-existing path, deliberately**: per `CLAUDE.md`'s
    /// rule against inventing a role from a plausible-looking name alone, a
    /// hash with no disc-wide binding census stays exactly as it drew before
    /// this reading existed, so a real gap in this counter is invisible in
    /// the picture rather than guessed at. See
    /// [`Self::emissive_surface_map_excluded`] for the population this *is*
    /// acted on.
    pub emissive_role_unresolved: usize,
    /// HD pad materials whose `_ne` mask was bound and whose program's
    /// `_ne`-alpha term was wired - see `super::pad_ne`.
    pub pad_ne_bound: usize,
    /// HD pad materials that name the `_ne` sampler and were left without it:
    /// the file did not decode, or the material authors no value for the
    /// parameter the program multiplies the mask's alpha by. Drawn without
    /// the term rather than with an invented colour.
    pub pad_ne_unread: usize,
    /// HD materials whose picture's alpha times their emissive colour is drawn -
    /// see `super::alpha_emissive`.
    pub alpha_emissive_bound: usize,
    /// HD materials whose program has that term and that draw without it: the
    /// material authors no colour, the slot holds another family's reading, or
    /// the glow table is full.
    pub alpha_emissive_unread: usize,
    /// Of [`Self::alpha_emissive_bound`], the materials whose `SpecularTexture` is bound third and
    /// weights the specular.
    pub alpha_emissive_specular_maps: usize,
    /// Detonator mine materials drawn as their program's own rim glow, `MineColour` and
    /// `MineBrightness` riding the glow-table entry - see `super::mine_rim`.
    pub mine_rim_bound: usize,
    /// Detonator medal materials given their program's entries - see `super::medal`.
    pub medal_bound: usize,
    /// Electricity materials (the Detonator mine's visualiser ring) drawn as their program's
    /// lightning - see `super::electricity`.
    pub electricity_bound: usize,
    /// Electricity materials whose pictures or authored values could not be read (drawn without).
    pub electricity_unread: usize,
    /// Lightmapped slots whose family's emissive is bound third or fourth - see
    /// `super::lightmapped_emissive`.
    pub lightmapped_emissive_bound: usize,
    /// Such slots whose emissive could not be bound (drawn without).
    pub lightmapped_emissive_unread: usize,
    /// Detonator bomb materials drawn as their colour times their brightness - see
    /// `super::bomb_tint`.
    pub bomb_tint_bound: usize,
    /// Detonator cannon-gauge materials given their segment program. See `super::bullet_gauge`.
    pub bullet_gauge_bound: usize,
    /// Detonator cannon-bolt materials given their ring program. See `super::cannon_bolt`.
    pub cannon_bolt_bound: usize,
    /// Zone Battle HUD effect materials given their program. See `super::hud_glow`.
    pub hud_glow_bound: usize,
    /// Detonator plasma-shell materials whose alpha is the hull's charge. See `super::hull_charge`.
    pub hull_charge_bound: usize,
    /// Magstrip materials whose emissive picture and wave were bound - see
    /// `super::mag_wave`.
    pub mag_wave_bound: usize,
    /// Magstrip materials that declare the wave and could not be bound: a
    /// texture did not decode or an authored value is missing. Drawn without.
    pub mag_wave_unread: usize,
    /// Chevron-pulse materials whose emask, wave and offset curve were bound - see
    /// `super::chevron_pulse`.
    pub chevron_pulse_bound: usize,
    /// Chevron-pulse materials left without the term: a texture did not decode, a value is
    /// missing, the slot is not lit by its albedo's alpha or already names a glow entry, or a
    /// table is full. Drawn without.
    pub chevron_pulse_unread: usize,
    /// Snow-capped rock materials whose six pictures and constants were bound - see
    /// `super::snow_rock`.
    pub snow_rock_bound: usize,
    /// Snow-capped rock materials left as the generic reading drew them: a picture did not
    /// decode, a value is missing, the slot names a glow entry, or the table is full.
    pub snow_rock_unread: usize,
    /// `super::ice_tunnel`: materials bound, and left as the generic reading.
    pub ice_tunnel_bound: usize,
    pub ice_tunnel_unread: usize,
    /// Tech de Ra's rock materials drawn through their own programs - see `super::rock_blend`.
    pub rock_blend_bound: usize,
    /// Rock materials left as the generic reading drew them: a picture or value did not read.
    pub rock_blend_unread: usize,
    /// `nr_twinblend` materials whose two pictures, wipe, bars and wipe rate were bound - see
    /// `super::twin_blend`.
    pub twin_blend_bound: usize,
    /// `nr_twinblend` materials whose resolved program is not the fogged unlit combine (the
    /// unfogged and lit variants): drawn as the generic reading draws them.
    pub twin_blend_other_shape: usize,
    /// `nr_twinblend` materials left as the generic reading drew them: a picture did not
    /// decode, the rate is not the vertex block's literal, the slot names another family's
    /// glow entry, or the table is full.
    pub twin_blend_unread: usize,
    /// `hexagonalshield_rich` materials whose colour scroll was bound - see
    /// `super::shield_scroll`.
    pub shield_scroll_bound: usize,
    /// `hexagonalshield_rich` materials whose scroll could not be read or placed (the shell
    /// stands still).
    pub shield_scroll_unread: usize,
    /// `cf_plasma_glow2` slots drawn as the scrolled, noise-warped ribbon - see
    /// `super::plasma_ribbon`.
    pub plasma_ribbon_bound: usize,
    /// `cf_plasma_glow2` slots left still: the program did not read, or the glow table was
    /// full or taken.
    pub plasma_ribbon_unread: usize,
    /// HD's `animhexlights` slots whose diffuse, scrolling glow and values were bound - see
    /// `super::cap_scroll`.
    pub hex_lights_bound: usize,
    /// Those left still: a program, value or picture that did not read.
    pub hex_lights_unread: usize,
    /// HD's `animlights` slots whose picture, scrolling gradient and speed were bound - see
    /// `super::cap_scroll`.
    pub gradient_lights_bound: usize,
    /// Those left still: a program, value or picture that did not read.
    pub gradient_lights_unread: usize,
    /// HD's `cf_waterfall` slots whose foam, spray and rates were bound - see `super::two_scroll`.
    pub water_veils_bound: usize,
    /// Those left still: a program, value or picture that did not read.
    pub water_veils_unread: usize,
    /// HD's `and_waterfall` and `mr_waterfall` slots whose pictures and rates were bound - see
    /// `super::falls`.
    pub falls_bound: usize,
    /// Those left still: a program, value or picture that did not read.
    pub falls_unread: usize,
    /// HD's `dc_hologramwithstatic2` slots whose two scrolled pictures were bound - see
    /// `super::two_scroll`.
    pub static_holograms2_bound: usize,
    /// Those left to the generic reading: a program, value or picture that did not read.
    pub static_holograms2_unread: usize,
    /// HD's one-pair and two-pair sign slots whose scrolling picture was bound - see
    /// `super::cap_scroll` and `super::vertex_scroll`.
    pub pair_signs: usize,
    /// Those signs left still: a program or picture that did not read.
    pub pair_signs_unread: usize,
    /// `cf_laserrail_cap` slots whose second-UV glow scroll was bound - see `super::cap_scroll`.
    pub cap_scroll_bound: usize,
    /// Cloud plate and grass slots given their own law - see `super::layered_ground`.
    pub layered_ground_bound: usize,
    /// And those whose program or pictures did not read.
    pub layered_ground_unread: usize,
    /// `lambert_spec_mult` family slots given their own specular colour, sky reflection and
    /// emissive - see `super::spec_mult`.
    pub spec_mult_bound: usize,
    /// And those whose program or pictures did not read.
    pub spec_mult_unread: usize,
    /// `cf_laserrail_cap` slots left still: the program did not read, the picture did not decode,
    /// or the glow table or third binding was full or taken.
    pub cap_scroll_unread: usize,
    /// `nr_crowd_bustle` slots drawn with the noise-shifted sprites - see
    /// `super::crowd_bustle`.
    pub crowd_bustle_bound: usize,
    /// `nr_crowd_bustle` slots left still: the program did not read, the noise did not
    /// decode, or the glow table was full or taken.
    pub crowd_bustle_unread: usize,
    /// `cf_fx350` slots whose opacity curve was bound - see `super::layer_opacity`.
    pub layer_opacity_bound: usize,
    /// `cf_fx350` slots left at full opacity: no curve channel drives `Constant1`, or the glow or
    /// animation table was full or taken.
    pub layer_opacity_unread: usize,
    /// `dc_hologramwithstatic` materials whose three pictures and rates were bound - see
    /// `super::static_hologram`.
    pub static_hologram_bound: usize,
    /// `super::gantry_hologram`.
    /// `super::alpha_emissive::specular_reflection`.
    pub specular_reflection_bound: usize,
    pub specular_reflection_unread: usize,
    pub gantry_hologram_bound: usize,
    pub gantry_hologram_unread: usize,
    /// `dc_hologramwithstatic` materials on a program variant other than the unlit combine.
    pub static_hologram_other_shape: usize,
    /// `dc_hologramwithstatic` materials left as the generic reading drew them: a picture or a
    /// rate did not read, the slot names another family's glow entry, or the table is full.
    pub static_hologram_unread: usize,
    /// Material slots the curved banners' programs drew (`super::banner_art`).
    pub banner_art_bound: usize,
    /// Slots of those families left to the generic reading.
    pub banner_art_unread: usize,
    /// `uvdistortion_*plusoverlay*` materials whose screens, clouds, Ossego logo and
    /// distortion values were bound - see `super::uv_overlay`.
    pub uv_overlay_bound: usize,
    /// `uvdistortion_diff_vertexcol` materials whose diffuse, clouds and values were bound.
    pub uv_distort_bound: usize,
    /// `uvdistortion_*plusoverlay*` materials on a program variant that does not declare the
    /// three pictures (the shadow-mapped and lightmapped variants): drawn as the generic reading.
    pub uv_overlay_other_shape: usize,
    /// `uvdistortion_*plusoverlay*` materials left as the generic reading drew them: a picture
    /// or a value did not read, the slot names another family's glow entry, or the table is full.
    pub uv_overlay_unread: usize,
    /// Zone-mode light cells (`dg_zonelights1`) whose blue and mask were bound - see
    /// `super::damage_lights`.
    pub damage_lights_bound: usize,
    /// Light-cell materials whose textures or authored colour could not be read (drawn without).
    pub damage_lights_unread: usize,
    /// Materials whose vertex program scrolls their one texture off `time`
    /// and an authored rate - see `super::vertex_scroll`.
    pub vertex_scrolls: usize,
    /// `cf_startbeam_glow` materials scrolled by the clock their vertex block adds to `v`.
    pub start_beams: usize,
    /// `cf_startbeam_glow` materials whose blocks did not read (drawn still).
    pub start_beams_unread: usize,
    /// HD light-cone materials whose noise and ramp were bound - see
    /// `super::light_cone`.
    pub light_cone_bound: usize,
    /// Lit billboards drawn as the picture times `k * (glow.a + light * glow.rgb)`
    /// rather than with the glow added - see `super::billboard_glass`.
    pub billboard_multiplied: usize,
    /// Stand glass whose `bwgradient` multiplies the lit sum rather than being
    /// added; its probe reflection and its facing-ratio alpha are NOT drawn - see
    /// `super::billboard_glass`.
    pub glass_bw_multiplied: usize,
    /// Billboards and stand glass that matched but found the glow table full.
    pub billboard_glass_unbound: usize,
    /// Hull materials whose `IBL` variant reads the reflection probe, tagged in
    /// the glow table - see `super::probe_lit`.
    pub probe_lit_bound: usize,
    /// Ship hull materials whose `_n` normal map was bound and whose chunks
    /// carry their tangent - see `super::hull_normal`.
    pub hull_normal_bound: usize,
    /// Of those, the maps stored two lanes wide (`x` in the alpha, `y` in the
    /// green) and unpacked at load - see `super::hull_normal`.
    pub hull_normal_packed: usize,
    /// Hull materials that read a normal map whose picture did not decode.
    pub hull_normal_unread: usize,
    /// Reflective materials left untagged because their glow index was taken or
    /// the table was full.
    pub probe_lit_blocked: usize,
    /// Reflective materials whose reflectivity parameter was missing.
    pub probe_lit_unread: usize,
    /// Scenery glass materials tagged to read the sky reflection map - see `super::window_glass`.
    pub window_glass_bound: usize,
    /// Scenery glass left untagged: its glow index was taken or the table was full.
    pub window_glass_blocked: usize,
    /// Scenery glass whose reflection weight parameter was missing.
    pub window_glass_unread: usize,
    /// HD holographic billboards whose three textures were bound, and the
    /// materials of the family left on the generic emissive reading: one whose
    /// program is another one (`scanlinebillboard*`), or whose texture did not
    /// decode.
    /// See `super::holo_billboard`.
    pub holo_billboard_bound: usize,
    /// See [`Self::holo_billboard_bound`].
    pub holo_billboard_other_shape: usize,
    /// See [`Self::holo_billboard_bound`].
    pub holo_billboard_unread: usize,
    /// Water materials whose picture is a normal map (`super::water`), drawn
    /// as lit vertex colour: the program's reflection term is not drawn.
    pub water_lit_colour: usize,
    /// Water materials whose only colour is the reflection and a sun glint:
    /// drawn black plus the generic specular, the reflection not drawn.
    pub water_glint_only: usize,
    /// The law the player chose for the water materials counted above
    /// (`graphics.water`). Every value draws the constant reading until its
    /// law is wired (see `super::water::reading`).
    pub water_law: oag_display::display::Water,
    /// Chunks of each water family `super::water` classifies, whatever the law draws:
    /// `reflectplane_dc_seawater`, Amphiseum's `water`, `water_test_2` and `water_noref`.
    pub water_chunks: crate::mesh::rcs::WaterChunks,
    /// Water materials drawn with their scrolled taps (`graphics.water` `original` on HD).
    pub water_taps_drawn: usize,
    /// Water materials under such a law whose taps were not drawn: the material does not
    /// author what the program reads (`unread`), or the slot's glow index is taken or the
    /// table is full (`blocked`). They keep the reading they had before.
    pub water_taps_unread: usize,
    pub water_taps_blocked: usize,
    /// Of the drawn ones, slots whose generic additive glow (a normal map read as one) the
    /// taps replaced.
    pub water_glow_replaced: usize,
    /// Sebenco ice materials drawn as their authored water and ice lerp, and
    /// ones whose textures or colours could not be read (drawn as before).
    pub ice_bound: usize,
    pub ice_unread: usize,
    /// Lightmapped glass-sheen materials whose grid texture could not be read
    /// (drawn with no coverage).
    pub glass_grid_unread: usize,
    /// Glass-sheen materials whose reflection weight or weight instruction could not be read
    /// (drawn without the sky reflection).
    pub glass_reflection_unread: usize,
    /// Refraction materials bound to the behind-the-glass target, and ones whose weight or table
    /// entry could not be read (drawn as an ordinary lit surface).
    pub refraction_bound: usize,
    /// See [`Self::refraction_bound`].
    pub refraction_unread: usize,
    /// Chunks a **diagnostic** environment filter took out of this build.
    ///
    /// Always zero in an ordinary run. Non-zero means `OAG_SKIP_MATERIAL` or
    /// `OAG_ONLY_MATERIAL` is set and the frame is an isolation render, not a
    /// picture of the game - see `super::isolate`. Counted, and said out loud
    /// in [`Self::describe`], because a mutilated frame read as the real one
    /// is exactly the mistake this diagnostic is meant to prevent.
    pub isolated: usize,
    /// Chunks the original draws only into its behind-the-glass target
    /// (`rcsmodel::RENDER_BEHIND_GLASS`): left out of the main view as the
    /// original leaves them. [`super::build_scene_views`] builds them into the
    /// target's own models; [`super::build_scene`] alone does not.
    pub behind_glass: usize,
}

impl Report {
    /// One line for a load report.
    #[must_use]
    pub fn describe(&self) -> String {
        let lead = if self.drawn == 0 && self.routed_chunks > 0 {
            format!(
                "{} node(s) address no chunk, so the pad is the {} chunk(s) on a pad \
                 material that no pad node names, drawn in the circuit's world-space \
                 pass ({} triangle(s))",
                self.nodes - self.addressed - self.world_baked,
                self.routed_chunks,
                self.routed_triangles,
            )
        } else {
            format!(
                "{} of {} mesh node(s) drawn from the .rcsmodel ({} triangle(s)); \
                 {} addressed no chunk, {} had no recoverable vertex stride",
                self.drawn,
                self.nodes,
                self.triangles,
                self.nodes - self.addressed - self.world_baked,
                self.no_stride,
            )
        };
        let lead = lead
            + &match (self.spots_undrawn, self.spot_lights) {
                (true, _) => ", its spot lights not drawn (warned above)".to_string(),
                (false, 0) => String::new(),
                (false, n) => format!(", {n} spot light(s)"),
            };
        lead + &match self.world_baked {
            0 => String::new(),
            n => format!(", {n} baked in world space despite a node naming them"),
        } + &match self.strays {
            0 => String::new(),
            n => format!(", {n} submesh(es) dropped as strays"),
        } + &match self.unreferenced {
            0 => String::new(),
            n => format!(", plus {n} chunk(s) no node references, drawn in world space"),
        } + &match self.see_through {
            0 => String::new(),
            n => format!(", {n} chunk(s) drawn see-through"),
        } + &match self.cutout {
            0 => String::new(),
            n => format!(", {n} chunk(s) drawn as an alpha-test cutout"),
        } + &match self.cutout_unread {
            0 => String::new(),
            n => format!(", {n} cutout material(s) whose alpha test is unread, drawn opaque"),
        } + &match self.track_surface {
            0 => String::new(),
            n => format!(", {n} chunk(s) flagged track surface for Zone's Track set"),
        } + &match self.untextured {
            0 => String::new(),
            n => format!(", {n} material(s) whose .gtf did not paint"),
        } + &match self.picture_unsampled {
            0 => String::new(),
            n => format!(
                ", {n} material(s) whose program samples no colour texture (normal map and lightmap only), drawn without a picture ({} of them with their authored constant diffuse)",
                self.constant_diffuse
            ),
        } + &match self.picture_tinted {
            0 => String::new(),
            n => format!(", {n} material(s) whose picture is multiplied by its authored tint"),
        } + &match self.glow_unread {
            0 => String::new(),
            n => format!(
                ", {n} material(s) whose alpha (the bloom's glow mask) is unread, writing none"
            ),
        } + &match self.lightmapped {
            0 => String::new(),
            n => format!(", {n} material(s) lit through the circuit's lightmap"),
        } + &match self.lightmap_undecoded {
            0 => String::new(),
            n => format!(", {n} lightmap(s) named but not loaded"),
        } + &match self.second_texture_loaded {
            0 => String::new(),
            n => format!(", {n} second texture(s) loaded but not drawn (role unread)"),
        } + &match self.second_texture_unread {
            0 => String::new(),
            n => format!(", {n} second texture(s) named but not loaded"),
        } + &match (
            self.variants_resolved,
            self.variants_unshipped,
            self.materials_unread,
        ) {
            (0, 0, 0) => String::new(),
            (ok, none, unread) => format!(
                ", {ok} of {} drawn material(s) resolved to a shipped shader \
                 variant for the lit race pass, covering {} of {} chunk(s) \
                 ({unread} unread)",
                ok + none,
                self.variant_chunks,
                self.variant_chunks + self.variant_chunks_missed,
            ),
        } + &match self.no_texcoord {
            0 => String::new(),
            n => format!(", {n} chunk(s) declaring no texture coordinate"),
        } + &match self.authored_normals {
            0 => ", lit off face normals computed from the triangles".to_string(),
            n => format!(", {n} authored vertex normal(s)"),
        } + &match self.specular_exponent_unresolved {
            0 => String::new(),
            n => format!(", {n} material(s) with no specular_exponent chain read (default used)"),
        } + &match self.emissive_surface_map_excluded {
            0 => String::new(),
            n => format!(
                ", {n} material(s) refused an additive glow whose second texture is a \
                 known normal/specular map"
            ),
        } + &match self.emissive_lookup_excluded {
            0 => String::new(),
            n => format!(
                ", {n} material(s) refused an additive glow whose second texture is a \
                 facing ramp or the picture itself"
            ),
        } + &match self.hull_overlay_bound {
            0 => String::new(),
            n => format!(", {n} hull material(s) with the iridescent facing-ramp overlay"),
        } + &match self.emissive_role_unresolved {
            0 => String::new(),
            n => format!(
                ", {n} accumulating material(s) with no disc-measured role for their \
                 second texture (kept as before)"
            ),
        } + &match self.pad_ne_bound {
            0 => String::new(),
            n => {
                format!(", {n} pad material(s) with their _ne mask bound as normal and light bars")
            }
        } + &match self.pad_ne_unread {
            0 => String::new(),
            n => format!(
                ", {n} pad material(s) whose _ne mask or its colour could not be read (drawn without)"
            ),
        } + &match self.alpha_emissive_bound {
            0 => String::new(),
            n => format!(
                ", {n} material(s) glowing by their picture's alpha times their emissive colour"
            ),
        } + &match self.alpha_emissive_specular_maps {
            0 => String::new(),
            n => format!(", {n} of them weighting their specular by a bound specular map"),
        } + &match self.alpha_emissive_unread {
            0 => String::new(),
            n => format!(
                ", {n} material(s) whose picture-alpha emissive could not be bound (drawn without)"
            ),
        } + &match self.mine_rim_bound {
            0 => String::new(),
            n => format!(", {n} Detonator mine material(s) drawn as their rim glow"),
        } + &match self.electricity_bound {
            0 => String::new(),
            n => format!(", {n} electricity material(s) drawn as their program's lightning"),
        } + &match self.electricity_unread {
            0 => String::new(),
            n => format!(", {n} electricity material(s) that could not be read (drawn without)"),
        } + &match self.lightmapped_emissive_bound {
            0 => String::new(),
            n => format!(", {n} lightmapped material(s) drawn with their emissive"),
        } + &match self.lightmapped_emissive_unread {
            0 => String::new(),
            n => format!(
                ", {n} lightmapped material(s) whose emissive could not be bound (drawn without)"
            ),
        } + &match self.medal_bound {
            0 => String::new(),
            n => format!(", {n} Detonator medal material(s) drawn by their own program"),
        } + &match self.bomb_tint_bound {
            0 => String::new(),
            n => format!(
                ", {n} Detonator bomb material(s) drawn as their colour times their brightness (the flash `b+0x154` has no recovered writer: brightness stays at its resting value)"
            ),
        } + &match self.bullet_gauge_bound {
            0 => String::new(),
            n => format!(", {n} Detonator cannon-gauge material(s) drawn as their segments"),
        } + &match self.cannon_bolt_bound {
            0 => String::new(),
            n => format!(", {n} Detonator cannon-bolt material(s) drawn as their rings"),
        } + &match self.hud_glow_bound {
            0 => String::new(),
            n => format!(", {n} HUD effect material(s) drawn by their own glow program"),
        } + &match self.hull_charge_bound {
            0 => String::new(),
            n => format!(", {n} Detonator plasma-shell material(s) drawn at the EMP's charge"),
        } + &match self.mag_wave_bound {
            0 => String::new(),
            n => format!(", {n} magstrip material(s) with their scrolling wave bound"),
        } + &match self.mag_wave_unread {
            0 => String::new(),
            n => format!(", {n} magstrip material(s) whose wave could not be read (drawn without)"),
        } + &match self.chevron_pulse_bound {
            0 => String::new(),
            n => {
                format!(", {n} chevron-pulse material(s) with their emask and swept outline bound")
            }
        } + &match self.chevron_pulse_unread {
            0 => String::new(),
            n => format!(
                ", {n} chevron-pulse material(s) whose emask or wave could not be read (drawn without)"
            ),
        } + &match self.ice_tunnel_bound + self.ice_tunnel_unread {
            0 => String::new(),
            _ => format!(
                ", {} ice tunnel material(s) bound, {} left as the generic reading",
                self.ice_tunnel_bound, self.ice_tunnel_unread
            ),
        } + &match self.snow_rock_bound {
            0 => String::new(),
            n => format!(
                ", {n} snow-capped rock material(s) with their mask, rock and normals bound"
            ),
        } + &match self.snow_rock_unread {
            0 => String::new(),
            n => format!(
                ", {n} snow-capped rock material(s) whose pictures or values could not be read (drawn as bare rock)"
            ),
        } + &match self.rock_blend_bound {
            0 => String::new(),
            n => format!(", {n} rock material(s) blended or tinted by their vertex"),
        } + &match self.rock_blend_unread {
            0 => String::new(),
            n => format!(
                ", {n} rock material(s) whose pictures or values could not be read (drawn with the vertex colour as light)"
            ),
        } + &match self.twin_blend_bound {
            0 => String::new(),
            n => format!(
                ", {n} twin-blend material(s) with both pictures, the wipe and the bars bound"
            ),
        } + &match self.twin_blend_other_shape {
            0 => String::new(),
            n => format!(
                ", {n} twin-blend material(s) on an unread program variant (drawn as the generic reading)"
            ),
        } + &match self.twin_blend_unread {
            0 => String::new(),
            n => format!(
                ", {n} twin-blend material(s) whose pictures or rate could not be read (drawn as the generic reading)"
            ),
        } + &match self.shield_scroll_bound {
            0 => String::new(),
            n => format!(", {n} shield material(s) with the colour scroll bound"),
        } + &match self.shield_scroll_unread {
            0 => String::new(),
            n => format!(
                ", {n} shield material(s) whose scroll could not be read (they stand still)"
            ),
        } + &match self.plasma_ribbon_bound {
            0 => String::new(),
            n => {
                format!(", {n} plasma-ribbon material(s) with the scroll and the noise warp bound")
            }
        } + &match self.plasma_ribbon_unread {
            0 => String::new(),
            n => format!(
                ", {n} plasma-ribbon material(s) whose program could not be read (they stand still)"
            ),
        } + &match self.hex_lights_bound {
            0 => String::new(),
            n => format!(", {n} hex-light material(s) bound"),
        } + &match self.hex_lights_unread {
            0 => String::new(),
            n => {
                format!(", {n} hex-light material(s) on an unread program or picture, drawn still")
            }
        } + &match self.gradient_lights_bound {
            0 => String::new(),
            n => format!(", {n} scrolling light-strip material(s) bound"),
        } + &match self.gradient_lights_unread {
            0 => String::new(),
            n => format!(
                ", {n} light-strip material(s) on an unread program or picture, drawn still"
            ),
        } + &match self.water_veils_bound {
            0 => String::new(),
            n => format!(", {n} scrolling waterfall material(s) bound"),
        } + &match self.water_veils_unread {
            0 => String::new(),
            n => {
                format!(", {n} waterfall material(s) on an unread program or picture, drawn still")
            }
        } + &match self.falls_bound {
            0 => String::new(),
            n => format!(", {n} lit waterfall material(s) bound"),
        } + &match self.falls_unread {
            0 => String::new(),
            n => format!(
                ", {n} lit waterfall material(s) on an unread program or picture, drawn still"
            ),
        } + &match self.static_holograms2_bound {
            0 => String::new(),
            n => format!(", {n} two-scroll hologram material(s) bound"),
        } + &match self.static_holograms2_unread {
            0 => String::new(),
            n => format!(", {n} two-scroll hologram material(s) on an unread program, drawn still"),
        } + &match self.pair_signs {
            0 => String::new(),
            n => format!(", {n} scrolling sign material(s) bound"),
        } + &match self.pair_signs_unread {
            0 => String::new(),
            n => format!(", {n} sign material(s) on an unread program or picture, drawn still"),
        } + &match self.layered_ground_unread {
            0 => String::new(),
            n => format!(", {n} cloud or grass slot(s) NOT DRAWN by their own law"),
        } + &match self.spec_mult_unread {
            0 => String::new(),
            n => format!(", {n} specular-colour slot(s) drawn at full gloss"),
        } + &match self.cap_scroll_bound {
            0 => String::new(),
            n => format!(", {n} laser-rail cap material(s) with the glow scroll bound"),
        } + &match self.cap_scroll_unread {
            0 => String::new(),
            n => format!(", {n} laser-rail cap material(s) whose glow could not be bound"),
        } + &match self.crowd_bustle_bound {
            0 => String::new(),
            n => format!(", {n} crowd material(s) with the scrolling noise bound"),
        } + &match self.crowd_bustle_unread {
            0 => String::new(),
            n => format!(
                ", {n} crowd material(s) whose program or noise could not be read (they stand still)"
            ),
        } + &match self.layer_opacity_bound {
            0 => String::new(),
            n => format!(", {n} billboard layer(s) with their opacity curve bound"),
        } + &match self.layer_opacity_unread {
            0 => String::new(),
            n => format!(
                ", {n} billboard layer(s) whose opacity curve could not be bound (drawn at full strength)"
            ),
        } + &match self.specular_reflection_bound + self.specular_reflection_unread {
            0 => String::new(),
            _ => format!(
                ", {} material(s) with the specular map bound, {} left as the generic reading",
                self.specular_reflection_bound, self.specular_reflection_unread
            ),
        } + &match self.gantry_hologram_bound + self.gantry_hologram_unread {
            0 => String::new(),
            _ => format!(
                ", {} gantry hologram material(s) bound, {} with a picture or parameter missing",
                self.gantry_hologram_bound, self.gantry_hologram_unread
            ),
        } + &match self.static_hologram_bound {
            0 => String::new(),
            n => format!(
                ", {n} static-hologram material(s) with the advert, the static and the scanline mask bound"
            ),
        } + &match self.static_hologram_other_shape + self.static_hologram_unread {
            0 => String::new(),
            n => format!(
                ", {n} static-hologram material(s) on an unread variant or with a picture or rate missing (drawn as the generic reading)"
            ),
        } + &match self.banner_art_bound {
            0 => String::new(),
            n => format!(", {n} curved banner material(s) with their art and pattern bound"),
        } + &match self.banner_art_unread {
            0 => String::new(),
            n => format!(
                ", {n} curved banner material(s) with a picture or value missing (drawn as the generic reading)"
            ),
        } + &match self.uv_overlay_bound {
            0 => String::new(),
            n => format!(
                ", {n} UV-distortion banner material(s) with their screens, clouds and logo bound"
            ),
        } + &match self.uv_distort_bound {
            0 => String::new(),
            n => format!(", {n} vertex-colour UV-distortion material(s) with their clouds bound"),
        } + &match self.uv_overlay_other_shape + self.uv_overlay_unread {
            0 => String::new(),
            n => format!(
                ", {n} UV-distortion banner material(s) on an unread variant or with a picture or value missing (drawn as the generic reading)"
            ),
        } + &match self.damage_lights_bound {
            0 => String::new(),
            n => format!(", {n} Zone light-cell material(s) with their scrolling flash bound"),
        } + &match self.damage_lights_unread {
            0 => String::new(),
            n => format!(
                ", {n} Zone light-cell material(s) whose flash could not be read (drawn without)"
            ),
        } + &match self.vertex_scrolls {
            0 => String::new(),
            n => format!(", {n} material(s) scrolling their texture off an authored rate"),
        } + &match self.start_beams {
            0 => String::new(),
            n => format!(", {n} start beam material(s) scrolling with the clock"),
        } + &match self.start_beams_unread {
            0 => String::new(),
            n => format!(", {n} start beam material(s) whose program did not read (drawn still)"),
        } + &match self.holo_billboard_bound {
            0 => String::new(),
            n => format!(", {n} holographic billboard material(s) drawn by their overlay combine"),
        } + &match self.holo_billboard_other_shape + self.holo_billboard_unread {
            0 => String::new(),
            n => format!(
                ", {n} holographic billboard material(s) left on the generic emissive reading \
                 (another program, such as `scanlinebillboard`, or an unreadable texture)"
            ),
        } + &match self.probe_lit_bound {
            0 => String::new(),
            n => format!(", {n} hull material(s) reading the reflection probe"),
        } + &match self.window_glass_bound {
            0 => String::new(),
            n => format!(
                ", {n} scenery glass material(s) reflecting the circuit's sky (the program's normal map \
                 is not applied)"
            ),
        } + &match self.window_glass_blocked + self.window_glass_unread {
            0 => String::new(),
            n => format!(
                ", {n} scenery glass material(s) NOT tagged (glow index taken, table full or no weight)"
            ),
        } + &match (self.hull_normal_bound, self.hull_normal_packed) {
            (0, _) => String::new(),
            (n, 0) => format!(", {n} hull material(s) sampling their normal map"),
            (n, packed) => format!(
                ", {n} hull material(s) sampling their normal map ({packed} unpacked from two lanes)"
            ),
        } + &match self.hull_normal_unread {
            0 => String::new(),
            n => format!(", {n} hull material(s) whose normal map did not decode (drawn without)"),
        } + &match self.probe_lit_blocked + self.probe_lit_unread {
            0 => String::new(),
            n => format!(
                ", {n} reflective hull material(s) NOT tagged (glow index taken, table full \
                 or no reflectivity)"
            ),
        } + &match self.billboard_multiplied {
            0 => String::new(),
            n => format!(", {n} lit billboard material(s) drawn as the picture times the glow"),
        } + &match self.glass_bw_multiplied {
            0 => String::new(),
            n => format!(
                ", {n} stand-glass material(s) with bwgradient multiplied in (probe reflection and \
                 facing-ratio alpha NOT drawn)"
            ),
        } + &match self.billboard_glass_unbound {
            0 => String::new(),
            n => format!(
                ", {n} billboard or stand-glass material(s) left additive (glow table full)"
            ),
        } + &match self.light_cone_bound {
            0 => String::new(),
            n => format!(", {n} light-cone material(s) with their facing ramp bound"),
        } + &match self.water_lit_colour + self.water_glint_only + self.water_taps_drawn {
            0 => String::new(),
            _ if self.water_taps_drawn > 0 => format!(
                ", {} water material(s) drawn with their scrolled normal taps ({} sea, {} sky-lit, \
                 {} lit-colour, {} glint chunks); the sea samples the planar reflection target where a race draws one (water setting: {})",
                self.water_taps_drawn,
                self.water_chunks.sea,
                self.water_chunks.sky,
                self.water_chunks.lit_colour,
                self.water_chunks.glint,
                self.water_law
            ),
            n => format!(
                ", {n} water material(s) whose picture is a normal map, not painted \
                 ({} as lit vertex colour, {} as black plus a glint); their reflection \
                 (the engine's paraboloid probe) is NOT drawn (water setting: {})",
                self.water_lit_colour, self.water_glint_only, self.water_law
            ),
        } + &match self.water_taps_unread + self.water_taps_blocked {
            0 => String::new(),
            _ => format!(
                ", {} water material(s) whose taps are unread and {} blocked (glow index taken or table full)",
                self.water_taps_unread, self.water_taps_blocked
            ),
        } + &match self.ice_bound {
            0 => String::new(),
            n => format!(", {n} ice material(s) drawn as their authored water and ice colours"),
        } + &match self.ice_unread {
            0 => String::new(),
            n => format!(", {n} ice material(s) whose mask or colours could not be read"),
        } + &match self.glass_grid_unread {
            0 => String::new(),
            n => format!(", {n} lightmapped glass material(s) whose grid could not be read"),
        } + &match self.glass_reflection_unread {
            0 => String::new(),
            n => format!(", {n} glass material(s) whose reflection weight could not be read"),
        } + &match self.refraction_bound {
            0 => String::new(),
            n => format!(", {n} refraction material(s) reading the behind-the-glass target"),
        } + &match self.refraction_unread {
            0 => String::new(),
            n => format!(
                ", {n} refraction material(s) whose weight could not be read (drawn lit, opaque)"
            ),
        } + &match self.behind_glass {
            0 => String::new(),
            n => format!(
                ", {n} chunk(s) the original draws only behind the glass, left out of the \
                 main view"
            ),
        } + &match self.isolated {
            0 => String::new(),
            n => format!(
                ". DIAGNOSTIC: an OAG_SKIP_MATERIAL/OAG_ONLY_MATERIAL filter took \
                 {n} chunk(s) out of this build, so this frame is an isolation \
                 render and not the picture"
            ),
        }
    }
}
