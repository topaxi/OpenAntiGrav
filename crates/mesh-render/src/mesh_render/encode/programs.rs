//! The float program codes a glow-table row carries in `Emissive::program`, and the lane code
//! `ALPHA_EMISSIVE_SPECULAR_MAP`: private to the shader-row encoding.
//!
//! `encode.rs` is the only reader and writer of these (`just check-material-encoding`); a loader
//! names a [`Program`](super::Program) or a `Surface`, and the race asks
//! a laid row what it is through the same enum.

#![allow(clippy::doc_markdown)]

/// `Emissive::program`'s mode for `cf_vex_billboard`: the first texture
/// multiplied by `k * (glow.a + light * glow.rgb)` instead of the glow being
/// added. See `oag_mesh::mesh::rcs::billboard_glass`.
pub(super) const PROGRAM_BILLBOARD: f32 = 1.0;

/// `Emissive::program`'s mode for `glasstest`: the second texture
/// (`bwgradient`, at the second coordinate set) multiplies the lit sum and the
/// specular instead of being added. See `oag_mesh::mesh::rcs::billboard_glass`.
pub(super) const PROGRAM_BW_GLASS: f32 = 2.0;

/// `Emissive::program`'s mode for `cf_chevron_pulse`: the emask (fifth
/// binding) adds to an albedo-alpha-lit surface, and its alpha times the tint
/// and the wave (sixth binding, at the coordinate the vertex stage lays from
/// `scale` and the animation-table row in `offset`) adds after the light. See
/// `oag_mesh::mesh::rcs::chevron_pulse`.
pub(super) const PROGRAM_CHEVRON: f32 = 3.0;

/// `Emissive::program`'s mode for `sebenco_snow`: snow and rock mixed by a
/// painted mask (third binding, second coordinate pair), each with its own normal
/// map (fourth and sixth), the rock fifth; the entry and the two after it carry
/// the program's constants. See `oag_mesh::mesh::rcs::snow_rock`.
pub(super) const PROGRAM_SNOW: f32 = 4.0;

/// A [`PROGRAM_SNOW`] entry's second lane, in place of the rock's exponent, for `cf_icetunnel`:
/// the mask counts the snow, the rock is the constant two rows on, and a rim glows on the ice.
/// See `oag_mesh::mesh::rcs::ice_tunnel`.
pub(super) const SNOW_ICE_TUNNEL: f32 = -1.0;
/// `Emissive::program`'s mode for Tech de Ra's rock: tint the sand's (or the floor's) colour,
/// offset the specular exponent, scale 1 for the floor. See `oag_mesh::mesh::rcs::rock_blend`.
pub(super) const PROGRAM_ROCK_BLEND: f32 = 61.0;

/// `Emissive::program`'s mode for `nr_twinblend`: the first and second textures
/// cross-faded by `(1 - wipe)^4`, the wipe (third binding, at `lightmap_texcoord`) scrolled
/// by the entry's tint `x` times the clock, the result multiplied by the bars (fourth
/// binding, at the second coordinate set). See `oag_mesh::mesh::rcs::twin_blend`.
pub(super) const PROGRAM_TWIN_BLEND: f32 = 6.0;

/// `Emissive::program`'s mode for `dc_hologramwithstatic`: the second texture scrolled
/// along `u` by the entry's tint `x` and the third (the static) along `v` by its tint `y`,
/// summed, with the first texture's red times the tint `z` as the alpha. See
/// `oag_mesh::mesh::rcs::static_hologram`.
pub(super) const PROGRAM_STATIC_HOLOGRAM: f32 = 7.0;

/// `Emissive::program`'s modes for Tech De Ra's gantry holograms
/// (`oag_mesh::mesh::rcs::gantry_hologram`): the blended halo and strip, and the lettering.
pub(super) const PROGRAM_GANTRY_GLOW: f32 = 57.0;
pub(super) const PROGRAM_GANTRY_RAMP: f32 = 58.0;

/// `Emissive::program`'s mode for 2048's `diffuse_normal_specular_emmissive_alpha`: the
/// third binding's rgb, squared, times the entry's tint (`Constant1`), added after the light
/// and before the fog. With the second lane 1 the tint is the vertex's (`texcoord2`, `specular_exponent`)
/// and the Zone frame drops the term. See `oag_mesh::mesh::rcs::psp2`'s `emissive_add`.
pub(super) const PROGRAM_EMISSIVE_ADD: f32 = 8.0;

/// `Emissive::program`'s mode for HD's `uvdistortion_*plusoverlay*` banner: the entry and the
/// one after it carry the program's values, and the overlay of the Ossego logo (third binding)
/// on the distorted clouds (second binding) is added after the light. See
/// `oag_mesh::mesh::rcs::uv_overlay`.
pub(super) const PROGRAM_UV_OVERLAY: f32 = 13.0;

/// `Emissive::program`'s mode for Omega's `tarmac_markings_dirt_markingsnormal[_emis]` roads:
/// the sixth binding (dirt) and the fifth (markings) are laid over the albedo by their own alpha,
/// dirt first. See `oag_mesh::mesh::rcs::psp2`'s `tarmac`.
pub(super) const PROGRAM_TARMAC: f32 = 14.0;

/// `Emissive::program`'s mode for Omega's `road_alphaspec_normal_emissive_panelmap1[_mask]`
/// roads: the panel-map march, the sun lobe and the sky reflection, with two more entries
/// following this one. See `oag_mesh::mesh::rcs::psp2`'s `panel_map`.
pub(super) const PROGRAM_PANEL_MAP: f32 = 15.0;

/// `Emissive::program`'s mode for Omega's `crowd_sprite_diffuse_normal_alpha_shadow` and `crowd_diffuse_normal_shadow`: the light
/// sum is `tint + ambient + sun * sat(N.L)` (the tint is the material's `Ambient`) and the lit
/// picture is multiplied by `program[1]`, its `Shadowed`. See `oag_mesh::mesh::rcs::psp2`'s `crowd`.
pub(super) const PROGRAM_CROWD: f32 = 16.0;

/// `Emissive::program`'s mode for Omega's `RT_snow1`: the pixel program's normal blend (drift
/// third, small detail fourth, large detail fifth), Fresnel-weighted wrapped diffuse and sun lobe;
/// the entry and the two after it carry its constants. See `oag_mesh::mesh::rcs::psp2`'s `snow`.
pub(super) const PROGRAM_OMEGA_SNOW: f32 = 21.0;

/// `Emissive::program`'s mode for Omega's `DC_Rocks`: the colour normal third and the detail
/// normal fourth blended into the frame, the wrapped sun, the shadow-light factor and a specular
/// lobe, from one entry. See `oag_mesh::mesh::rcs::psp2`'s `snow`.
pub(super) const PROGRAM_OMEGA_ROCK: f32 = 22.0;

/// `Emissive::program`'s mode for HD's scrolled-tap water (`oag_mesh::mesh::rcs::water`): the
/// normal is the weighted sum of the third binding read at the entry's taps, `program[1]` the
/// family. The entry carries the colour, reflection weight and specular power, the next one
/// the specular colour and the tap count, then one entry per tap.
pub(super) const PROGRAM_WATER: f32 = 17.0;

/// `Emissive::program`'s mode for 2048's `fc07_blend_vertred_lambert_2diff`: the lit albedo is
/// the first texture and the third binding mixed by the vertex colour's red, which rides the
/// second coordinate pair's `x`. See `oag_mesh::mesh::rcs::psp2`'s `vertex_blend`.
pub(super) const PROGRAM_VERTEX_BLEND: f32 = 18.0;

/// `Emissive::program`'s mode for 2048's plain `diffuse_normal_specular_emmissive`: the third
/// binding's **alpha**, unsquared, times the entry's tint, added like [`PROGRAM_EMISSIVE_ADD`].
pub(super) const PROGRAM_EMISSIVE_ALPHA_MASK: f32 = 9.0;

/// [`PROGRAM_EMISSIVE_ALPHA_MASK`] for the light bars of one class of 2048's and Omega's own
/// weapon pads, in `oag_vex::pads::PadClass` order. The shader's
/// ranged test reads each as the plain mask; the engine rewrites the entry's tint per frame with
/// the class's colour cycle (`docs/rendering/pads.md`, "2048 and Omega").
pub(super) const PROGRAM_PAD_BARS: [f32; 3] = [9.1, 9.2, 9.3];

/// `Emissive::program`'s mode for 2048's `fc10_Lambert_2UV_Emissive`: the third binding (its
/// `ReflectMap`) read at `0.5 + 0.5 * R.xy`, `R` the view vector reflected about the world normal,
/// squared, times the **picture's alpha**, added after the light and before the fog. See
/// `oag_mesh::mesh::rcs::psp2`'s `emissive_add`.
pub(super) const PROGRAM_REFLECT_MAP: f32 = 19.0;

/// `Emissive::program`'s mode for 2048's `dc_diffusetexturealphaemissive`: the lit picture's
/// own square, `D^2`, added after the light and before the fog (`rgb = D^2 * (light + 1)`), the
/// output alpha the picture's. The second lane picks a sibling the Zone frame drops: 1 is `D^2 * D.a`,
/// 2 `D.a` times the vertex's tint, 3 `D^2` again. See `oag_mesh::mesh::rcs::psp2`'s `emissive_add`.
pub(super) const PROGRAM_PICTURE_ADD: f32 = 20.0;

/// `Emissive::program`'s mode for Omega's `rt_icetunnel`: the tunnel glass's refraction term
/// (`2 * Constant1 * a * grab`, `a` the vertex colour's red, carried in `colour.a`), with the
/// sample point pushed `Refraction * a` along the normal (`program[1]` is `Refraction`). See
/// `psp2::refraction::ice_layer`.
pub(super) const PROGRAM_ICE_GLASS: f32 = 10.0;

/// `Emissive::program`'s mode for Omega's `2048_shipshield_old` shield shell: the diffuse
/// colour scrolled along `u` at the tint's `y`, plus the third binding scrolled by the clock and
/// a noise (its alpha, `v` scaled by the offset and moved at the tint's `z`), times the tint's
/// `x`, at the second coordinate set. The second lane is above zero on 2048's magnetic shell, which
/// has neither tap: `1` scales the colour by the vertex alpha, `2` also squares the coverage. See
/// `psp2::shield_lightning`.
pub(super) const PROGRAM_SHIELD_LIGHTNING: f32 = 11.0;

/// `Emissive::program`'s mode for HD's emissive-in-alpha families (`diffuse_emissive_alpha*`,
/// `dn_diffuse_specular_emiss`): the **picture's own** alpha times the entry's tint, added
/// after the light and before the fog, like [`PROGRAM_EMISSIVE_ALPHA_MASK`] with no third
/// binding. See `oag_mesh::mesh::rcs::alpha_emissive` (HD) and `oag_mesh::mesh::rcs::psp2::alpha_emissive` (2048, Omega).
///
/// The entry's second lane, [`ALPHA_EMISSIVE_SPECULAR_MAP`], says the **third binding is the
/// material's specular map** (`dn_diffuse_specular_emiss`): the specular term is weighted by its
/// rgb in place of the picture's alpha.
pub(super) const PROGRAM_PICTURE_ALPHA_EMISSIVE: f32 = 12.0;

/// `Emissive::program`'s second lane on a picture-alpha-emissive entry whose
/// material binds a specular map third. See `oag_mesh::mesh::rcs::psp2::alpha_emissive`.
pub const ALPHA_EMISSIVE_SPECULAR_MAP: f32 = 1.0;

/// The same lane where the third binding is the material's normal map and the specular map
/// rides the fourth. Every vertex of such a slot carries a tangent.
pub const ALPHA_EMISSIVE_SPECULAR_FOURTH: f32 = 2.0;

/// [`ALPHA_EMISSIVE_SPECULAR_FOURTH`] where the glow is the picture's colour times its alpha
/// (`track_coloured_specular_alpha4glow`).
pub const ALPHA_EMISSIVE_SELF_GLOW: f32 = 3.0;

/// `Emissive::program`'s mode for HD's Detonator mine (`detonator_mine_normal_alpha`, both the
/// football and the spikes): an unlit Fresnel rim, `rim^(4 sat(1 - B) + 1) / (1 - 0.9 C)` per
/// channel, `rim = sat(1 - N.V)`. The entry's tint is `MineColour` `C` and its offset
/// `MineBrightness` `B`: the authored defaults at load, rewritten per instance each frame. See
/// `oag_mesh::mesh::rcs::mine_rim`.
pub(super) const PROGRAM_MINE_RIM: f32 = 23.0;

/// `Emissive::program`'s mode for HD's Detonator medal (`medal.rcsmaterial`): the entry's tint is
/// the diffuse colour and its offset the share of it added unlit, the entry after it (no program
/// code of its own) the specular colour and, as its offset, the exponent. See
/// `oag_mesh::mesh::rcs::medal`.
pub(super) const PROGRAM_MEDAL: f32 = 53.0;

/// `Emissive::program`'s mode for HD's Detonator bomb, whose second lane picks one of five unlit
/// programs: 0 the body (`detonator_bomb_normal`), 1 the equalisers
/// (`detonator_bomb_normal_equalisers`), 2 the rays (`detonator_bomb_rays_plain`), 3 the glow edges
/// (`detonator_bomb_explosion_shockwave`), 4 the plates' lamps (`detonator_bomb_emissive`). The entry's tint is the part's colour and its offset
/// the part's brightness, on the glow edges the colour times the brightness and `V_Offset`; both are
/// rewritten per instance each frame. See `oag_mesh::mesh::rcs::bomb_tint`.
pub(super) const PROGRAM_BOMB_TINT: f32 = 24.0;

/// `Emissive::program`'s mode for HD's `electricity.rcsmaterial` (the Detonator mine's
/// `Electric_Visualiser`): music-driven lightning on a camera-facing ring. The entry's tint is
/// `ElectricityColour`, its offset `MasterVolume`, its scale `Tempo` and its second lane the
/// facing exponent; the entry after it ([`PROGRAM_ELECTRICITY_AUDIO`]) holds the rest. Both are
/// rewritten per instance each frame. See `oag_mesh::mesh::rcs::electricity`.
pub(super) const PROGRAM_ELECTRICITY: f32 = 25.0;

/// `Emissive::program`'s mode for HD's Detonator cannon gauge (`detonator_bulletgaugesegments`):
/// unlit, `B * C * B.r + A * (1 - B.r)` with `B` the picture at `v + 0.5 * F` and `A` the picture
/// unshifted, `C` the entry's tint (`StandardColour`) and `F` its offset (`StandardBullets`). The
/// tint and offset are rewritten per frame. See `oag_mesh::mesh::rcs::bullet_gauge`.
pub(super) const PROGRAM_BULLET_GAUGE: f32 = 27.0;

/// `Emissive::program`'s modes for HD's Detonator plasma shells (`detonator_shield_plasma`,
/// `detonator_shield_plasma1`): the draw's alpha times the entry's offset, `Charge1` and `Charge2`.
/// The offset is rewritten per frame. See `oag_mesh::mesh::rcs::hull_charge`.
pub(super) const PROGRAM_HULL_CHARGE_1: f32 = 28.0;

/// See [`PROGRAM_HULL_CHARGE_1`].
pub(super) const PROGRAM_HULL_CHARGE_2: f32 = 29.0;

/// `Emissive::program`'s mode for HD's Detonator cannon bolt (`hd_detonator_cannonbolt_halo`):
/// unlit, the blue picture scrolled at `uv1 + 0.8 noise + 5 time` plus a Fresnel tint, its alpha
/// five times the picture's times the ring strip's (bound second, at `uv0`). The entry's offset is
/// the model's `fresnelBase`. See `oag_mesh::mesh::rcs::cannon_bolt`.
pub(super) const PROGRAM_CANNON_BOLT: f32 = 30.0;

/// `Emissive::program`'s mode for a lightmapped HD slot whose program adds its emissive after
/// the light: the picture at the diffuse coordinate times the entry's tint, ungated by the diffuse
/// alpha, on the plain program only. It is bound third, or fourth where the second lane is 1 (the
/// third holds the normal map). See `oag_mesh::mesh::rcs::lightmapped_emissive`.
pub(super) const PROGRAM_LIGHTMAPPED_ADD: f32 = 31.0;

/// As [`PROGRAM_LIGHTMAPPED_ADD`], for the scrolling families: the third binding at
/// `(u * k, (v + offset) * scale + time * rate)`, `k` the second lane, times the tint and the
/// diffuse alpha.
pub(super) const PROGRAM_LIGHTMAPPED_SCROLL: f32 = 32.0;

/// As [`PROGRAM_LIGHTMAPPED_SCROLL`], with an authored curve in the place of the clock:
/// `(u, (v + offset) * scale + k)`, `k` sampled from the [`AnimTrack::Param`](oag_mesh::mesh::AnimTrack::Param) row the
/// second lane names, which `mesh.wesl` lays in the chunk's second coordinate pair. The curve
/// runs on the scenery's animation clock: **chosen, not measured**
/// (`docs/rendering/hd-zone-recolour.md`, "The other lightmapped emissive families").
pub(super) const PROGRAM_LIGHTMAPPED_KEYED: f32 = 33.0;

/// `Emissive::program`'s mode for HD's `cf_plasma_glow2` ribbons (Anulpha Pass tower): the
/// picture read at `v + scale * time + n`, `n` its own alpha at `(u, offset * v)`, plus
/// `sat(4 (N.V - program[1])) * tint` after the light. See `oag_mesh::mesh::rcs::plasma_ribbon`.
pub(super) const PROGRAM_PLASMA_RIBBON: f32 = 34.0;

/// `Emissive::program`'s mode for HD's `nr_crowd_bustle`: the sprite is read at
/// `uv + n * program[1]`, `n` the third binding's decoded green at `uv * offset + scale *
/// time`. See `oag_mesh::mesh::rcs::crowd_bustle`.
pub(super) const PROGRAM_CROWD_BUSTLE: f32 = 36.0;

/// `Emissive::program`'s mode for a billboard layer whose opacity its material's curve plays
/// (`cf_fx350`): the second lane is the [`AnimTrack::Param`](oag_mesh::mesh::AnimTrack::Param) row, which `mesh.wesl`
/// multiplies into the colour's alpha. See `oag_mesh::mesh::rcs::layer_opacity`.
pub(super) const PROGRAM_LAYER_OPACITY: f32 = 35.0;

/// `Emissive::program`'s mode on Omega's Fresnel scenery glass, an entry of
/// [`WINDOW_REFLECTION_RATE`](super::WINDOW_REFLECTION_RATE) whose next two entries hold the Fresnel's numbers, the cube's
/// level and the specular lobe's. See `oag_mesh::mesh::rcs::psp2::glass_reflect_opacity`.
pub(super) const PROGRAM_OMEGA_GLASS_FRESNEL: f32 = 37.0;

/// `Emissive::program`'s mode for 2048's `mr_waterfall`: the third binding (`Emissive`) read at the
/// second coordinate pair moved by the tint's `xy` a second, its alpha added after the light, the
/// surface's alpha the fourth binding's (`Alpha_decal`) at the lightmap pair moved by
/// `(tint.z, offset)`. See `oag_mesh::mesh::rcs::psp2`'s `fragment_clock`.
pub(super) const PROGRAM_WATERFALL: f32 = 48.0;

/// `Emissive::program`'s mode for HD's `cf_laserrail_cap`: the third binding read at
/// `uv2 + (0, scale * time)` and gated by the diffuse alpha, added after the light. See
/// `oag_mesh::mesh::rcs::cap_scroll`.
pub(super) const PROGRAM_CAP_SCROLL: f32 = 39.0;

/// `Emissive::program`'s mode for 2048's lightmapped Phong law (`mesh::rcs::psp2::nova_phong`):
/// scales `liveLighting0diffuse` by `1 - s.w` (`ShadowLight diffuse nova scale`),
/// adds `s.w * max(0, R.L) * lightmap` to the prelit sum, and adds the
/// `liveLighting0specular * tint * gloss * mask * max(0, R.L)^p` lobe, `p` the vertex's `specular_exponent`, and the interpolated
/// vertex light joins the light sum before the albedo. The second lane says what the fourth
/// binding is (`PhongPicture`).
pub(super) const PROGRAM_VITA_PHONG_SPEC_POW: f32 = 40.0;

/// `Emissive::program`'s mode for 2048's `2048_Ship_Paint_Shiny_FINAL`:
/// samples `env_probe_tex` (`paraboloidReflectionTex`) weighted by `Ship reflect brightness * albedo.a`,
/// and adds `sun_specular * albedo.a * max(0, R.L)^ShipSpecularPower`.
pub(super) const PROGRAM_VITA_SHIP_PAINT: f32 = 41.0;

/// `Emissive::program`'s mode for 2048's `fc01_emissive_Alpha_EmisTint`: an unlit picture
/// multiplied by `emisiveTint` (`tint`) outside the square, `fog(tint * D^2)` with the picture's
/// own alpha (`docs/formats/2048-material-params.md`, "The etched glass floor"). The second lane
/// is 1 where the vertex carries the tint and 2 where the picture's alpha weighs it.
pub(super) const PROGRAM_VITA_TINTED_EMISSIVE: f32 = 42.0;

/// The second entry of an [`PROGRAM_ELECTRICITY`] material: tint `(PitchVolume, BassHit,
/// TrebleHit)`, offset `PitchOffset`.
pub(super) const PROGRAM_ELECTRICITY_AUDIO: f32 = 26.0;

/// `Emissive::program`'s mode for a PSP hull's alpha-weighted extra pass: the
/// picture (the environment map) multiplied by the **second** texture's alpha at
/// the second coordinate set, which carry the batch's own texture and its
/// authored coordinate. The original's ordinary pass blends what the extra pass
/// left by `GU_SRC_ALPHA`, its own texel's alpha; this pass draws after the hull
/// instead, so it takes the weight itself. See `super::shine_pass::masked_slot`.
pub(super) const PROGRAM_SHINE_MASK: f32 = 5.0;

/// `Emissive::program`'s mode for 2048's `videoscreen_*`: the picture is multiplied by the
/// `ScreenCellTexture` (third binding, second coordinate pair), both before the square, so
/// `fog(screen^2 * cell^2)`. See `oag_mesh::mesh::rcs::psp2`'s `emissive_add`.
pub(super) const PROGRAM_SCREEN_CELL: f32 = 43.0;

/// `Emissive::program`'s mode for Omega's glowing weapon bodies: an unlit program answered whole,
/// the second lane saying which. The entry's scale is the material's `Constant1` and its offset the
/// bomb halo's `Speed`. See `oag_mesh::mesh::rcs::psp2`'s `weapon_glow`.
pub(super) const PROGRAM_WEAPON_GLOW: f32 = 44.0;

/// `Emissive::program`'s mode for 2048's `scroller_glow_v3`/`_v4`: the third binding scrolled
/// (rate in the tint's `xy`, `u` squeezed by the tint's `z`), the fourth, where the second lane
/// is 1, screened in at `uv * (offset, scale)`, the product lit and added twice more. See
/// `oag_mesh::mesh::rcs::psp2`'s `fragment_clock`.
pub(super) const PROGRAM_SCROLLER_GLOW: f32 = 45.0;

/// `Emissive::program`'s mode for the glow bodies of HD's Zone Battle HUD effects: tint `Colour`,
/// offset `Flow_Speed`, scale the mask's shift, the second lane the widget's alpha. See
/// `oag_mesh::mesh::rcs::hud_glow`.
pub(super) const PROGRAM_HUD_GAUGE: f32 = 46.0;

/// `Emissive::program`'s mode for those effects' rays: tint `Colour`, offset `Brightness`, scale
/// `Speed`. See `oag_mesh::mesh::rcs::hud_glow`.
pub(super) const PROGRAM_HUD_RAYS: f32 = 47.0;

/// `Emissive::program`'s mode for HD's `uvdistortion_diff_vertexcol`: the albedo is resampled at
/// the entry's scale times the coordinate, and the distorted clouds (third binding) times the
/// entry's tint, `VertexColour1` and the albedo's alpha are added after the light. See
/// `oag_mesh::mesh::rcs::uv_overlay`.
pub(super) const PROGRAM_UV_DISTORT: f32 = 49.0;

/// `Emissive::program`'s mode for HD's `animhexlights`: the lit diffuse times this entry's
/// tint, plus the diffuse times the third binding (read at the second coordinate set moved by the
/// entry's offset along `u` each second) times the next entry's tint. See
/// `oag_mesh::mesh::rcs::cap_scroll`.
pub(super) const PROGRAM_HEX_LIGHTS: f32 = 50.0;

/// `Emissive::program`'s mode for HD's two scrolled unlit pictures: the albedo moved by the tint's
/// `xy` a second, the third binding by the tint's `z` and the offset. Second lane 0 multiplies the
/// albedo's alpha by the other's (`cf_waterfall`), 1 adds the two colours
/// (`dc_hologramwithstatic2`). See `oag_mesh::mesh::rcs::two_scroll`.
pub(super) const PROGRAM_TWO_SCROLL: f32 = 51.0;

/// `Emissive::program`'s mode for HD's `and_waterfall`: the albedo at `uv + time * tint.xy` and
/// at `uv + time * (0, tint.z)` multiplied and lit, its third tap at `scale` times the first added
/// after the light; alpha the two taps' times the offset. See `oag_mesh::mesh::rcs::falls`.
pub(super) const PROGRAM_BUBBLE_FALL: f32 = 54.0;

/// `Emissive::program`'s mode for HD's `wes_grassvariant`: the albedo times the sum of the third
/// binding, read at the entry's offset times the coordinate, and the entry's tint. See
/// `oag_mesh::mesh::rcs::layered_ground`.
pub(super) const PROGRAM_GRASS_GROUND: f32 = 38.0;

/// `Emissive::program`'s mode for HD's `clouds` plate: the albedo scrolled by the entry's offset
/// along `u`, the second binding's decoded mask read at the second coordinate set, the specular
/// coloured by the entry's tint times the albedo. See `oag_mesh::mesh::rcs::layered_ground`.
pub(super) const PROGRAM_CLOUD_PLATE: f32 = 52.0;

/// `Emissive::program`'s mode for HD's `tech_de_ra_cloud_effect`: the albedo and the third binding
/// overlaid on each other and on the entry's tint, scrolled along `u` by the scale and the second
/// lane and along `v` by the offset; the second binding's decoded mask at the second coordinate
/// set is the alpha. See `oag_mesh::mesh::rcs::layered_ground`.
pub(super) const PROGRAM_CLOUD_OVERLAY: f32 = 62.0;

/// `Emissive::program`'s mode for HD's `emissive_alpha_heathaze_*`: the albedo times the entry's
/// tint, at a coordinate shifted by the third binding's red. See
/// `oag_mesh::mesh::rcs::layered_ground`.
pub(super) const PROGRAM_HEAT_HAZE: f32 = 59.0;

/// `Emissive::program`'s mode for HD's `lambert_spec_*mult*`: the specular times the entry's tint,
/// the sky reflection times its offset, both times the albedo's alpha, and the third binding times
/// its scale added after the light. See `oag_mesh::mesh::rcs::spec_mult`.
pub(super) const PROGRAM_SPEC_MULT: f32 = 63.0;

/// `Emissive::program`'s mode for HD's `animating_traffic`: the albedo scrolled by the second
/// lane along `u` and multiplied by the entry's scale, the specular taken from the fourth
/// binding at the entry's offset as its exponent, and the third times the entry's tint added
/// after the light. See `oag_mesh::mesh::rcs::layered_ground`.
pub(super) const PROGRAM_TRAFFIC: f32 = 60.0;

/// `Emissive::program`'s mode for HD's `nr_greyscale2colour`: the albedo (the art) greyed and
/// multiplied by the second binding's pattern toward the eye. See `oag_mesh::mesh::rcs::banner_art`.
pub(super) const PROGRAM_GREYSCALE_COLOUR: f32 = 55.0;

/// `Emissive::program`'s mode for HD's `nr_lcd_strips_alpha`: the albedo (the art) glinted through
/// the second binding's noise, the entry's scale the output alpha. See
/// `oag_mesh::mesh::rcs::banner_art`.
pub(super) const PROGRAM_LCD_STRIPS: f32 = 56.0;
