//! [`Emissive`]: the additive glow one Wipeout HD material carries.
//!
//! Split out of [`super`] under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. What decides
//! *which* materials get one is `super::rcs::emissive`, and the shader half is
//! `mesh_render::Emissives`.

/// One material's additive glow layer: what Wipeout HD's emissive family
/// samples from unit 1, and how it moves.
///
/// The fragment programs compute `unit1(u, (v + a) * b + time) * tint` and add
/// it to the albedo, gated by the diffuse alpha - see
/// [`slots::ADD_SECOND`](slots::ADD_SECOND) and, for the microcode,
/// `docs/formats/rcsmaterial.md`. All four numbers are authored per material
/// and none can be defaulted away: over 311 records the disc carries **37
/// distinct tints** (only 108 of them white) and **34 distinct rates**.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Emissive {
    /// The float3 the sample is multiplied by, parameter `0xe8bcd7f5`. No
    /// preimage yet; `crates/render/examples/hd_param_names.rs` is the sweep.
    pub tint: [f32; 3],
    /// `a`, parameter `0x78256a45`: what is added to `v` before the scale.
    pub offset: f32,
    /// `b`, parameter `0x78787596`: what that sum is scaled by. The clock is
    /// added *after* it, so the surface scrolls one texture unit per second
    /// whatever `b` is, and `b` is what sets how much of the texture that is.
    ///
    /// **Defaults to `1.0`, never `0.0`.** Zero is the most destructive value
    /// in the range rather than a neutral one: it annihilates the surface's own
    /// `v`, leaving every pixel on one row of the texture and that row marching
    /// down it once the clock advances.
    pub scale: f32,
    /// Whether the clock moves this layer: `1.0` where the material authored
    /// its own `a`/`b` pair and `0.0` where it did not.
    ///
    /// **Not the same question as whether the program declares `time`.** A
    /// material can read the clock and still keep its coordinate constants as
    /// the shader's own inline literals rather than in its record. Such a layer
    /// is drawn still, which under-claims rather than sliding a texture at a
    /// rate nobody read. (`nr_billboardholographicscanlines` is the example the
    /// first cut named; all three of its shapes now have their own path with
    /// the rates read, `mesh::rcs::holo_billboard`.)
    pub rate: f32,
    /// A program-shaped reading of the layer, `[mode, glow u scale]`; `[0, 0]`
    /// is the additive glow every field above describes. The mode is one of
    /// [`PROGRAM_BILLBOARD`] and [`PROGRAM_BW_GLASS`], read by `shade.wesl` off
    /// the entry the vertex's material index names; the second lane is the
    /// glow tap's `u` scale (zero means 1), which `a`/`b` have no room for.
    ///
    /// **A lane of its own rather than a `rate` band**: every band of `rate`
    /// above 1.5 is read by some test with no role bit in front of it (the
    /// Zone exemption, the hull probe), and the clock multiplies `rate` too.
    pub program: [f32; 2],
}

/// [`Emissive::program`]'s mode for `cf_vex_billboard`: the first texture
/// multiplied by `k * (glow.a + light * glow.rgb)` instead of the glow being
/// added. See `super::rcs::billboard_glass`.
pub const PROGRAM_BILLBOARD: f32 = 1.0;

/// [`Emissive::program`]'s mode for `glasstest`: the second texture
/// (`bwgradient`, at the second coordinate set) multiplies the lit sum and the
/// specular instead of being added. See `super::rcs::billboard_glass`.
pub const PROGRAM_BW_GLASS: f32 = 2.0;

/// [`Emissive::program`]'s mode for `cf_chevron_pulse`: the emask (fifth
/// binding) adds to an albedo-alpha-lit surface, and its alpha times the tint
/// and the wave (sixth binding, at the coordinate the vertex stage lays from
/// `scale` and the animation-table row in `offset`) adds after the light. See
/// `super::rcs::chevron_pulse`.
pub const PROGRAM_CHEVRON: f32 = 3.0;

/// [`Emissive::program`]'s mode for `sebenco_snow`: snow and rock mixed by a
/// painted mask (third binding, second coordinate pair), each with its own normal
/// map (fourth and sixth), the rock fifth; the entry and the two after it carry
/// the program's constants. See `super::rcs::snow_rock`.
pub const PROGRAM_SNOW: f32 = 4.0;

/// [`Emissive::program`]'s mode for `nr_twinblend`: the first and second textures
/// cross-faded by `(1 - wipe)^4`, the wipe (third binding, at `lightmap_texcoord`) scrolled
/// by the entry's tint `x` times the clock, the result multiplied by the bars (fourth
/// binding, at the second coordinate set). See `super::rcs::twin_blend`.
pub const PROGRAM_TWIN_BLEND: f32 = 6.0;

/// [`Emissive::program`]'s mode for `dc_hologramwithstatic`: the second texture scrolled
/// along `u` by the entry's tint `x` and the third (the static) along `v` by its tint `y`,
/// summed, with the first texture's red times the tint `z` as the alpha. See
/// `super::rcs::static_hologram`.
pub const PROGRAM_STATIC_HOLOGRAM: f32 = 7.0;

/// [`Emissive::program`]'s mode for 2048's `diffuse_normal_specular_emmissive_alpha`: the
/// third binding's rgb, squared, times the entry's tint (`Constant1`), added after the light
/// and before the fog. See `super::rcs::psp2`'s `emissive_add`.
pub const PROGRAM_EMISSIVE_ADD: f32 = 8.0;

/// [`Emissive::program`]'s mode for HD's `uvdistortion_*plusoverlay*` banner: the entry and the
/// one after it carry the program's values, and the overlay of the Ossego logo (third binding)
/// on the distorted clouds (second binding) is added after the light. See
/// `super::rcs::uv_overlay`.
pub const PROGRAM_UV_OVERLAY: f32 = 13.0;

/// [`Emissive::program`]'s mode for Omega's `tarmac_markings_dirt_markingsnormal[_emis]` roads:
/// the sixth binding (dirt) and the fifth (markings) are laid over the albedo by their own alpha,
/// dirt first. See `super::rcs::psp2`'s `tarmac`.
pub const PROGRAM_TARMAC: f32 = 14.0;

/// [`Emissive::program`]'s mode for Omega's `road_alphaspec_normal_emissive_panelmap1[_mask]`
/// roads: the panel-map march, the sun lobe and the sky reflection, with two more entries
/// following this one. See `super::rcs::psp2`'s `panel_map`.
pub const PROGRAM_PANEL_MAP: f32 = 15.0;

/// [`Emissive::program`]'s mode for Omega's `crowd_sprite_diffuse_normal_alpha_shadow` and `crowd_diffuse_normal_shadow`: the light
/// sum is `tint + ambient + sun * sat(N.L)` (the tint is the material's `Ambient`) and the lit
/// picture is multiplied by `program[1]`, its `Shadowed`. See `super::rcs::psp2`'s `crowd`.
pub const PROGRAM_CROWD: f32 = 16.0;

/// [`Emissive::program`]'s mode for Omega's `RT_snow1`: the pixel program's normal blend (drift
/// third, small detail fourth, large detail fifth), Fresnel-weighted wrapped diffuse and sun lobe;
/// the entry and the two after it carry its constants. See `super::rcs::psp2`'s `snow`.
pub const PROGRAM_OMEGA_SNOW: f32 = 21.0;

/// [`Emissive::program`]'s mode for Omega's `DC_Rocks`: the colour normal third and the detail
/// normal fourth blended into the frame, the wrapped sun, the shadow-light factor and a specular
/// lobe, from one entry. See `super::rcs::psp2`'s `snow`.
pub const PROGRAM_OMEGA_ROCK: f32 = 22.0;

/// [`Emissive::program`]'s mode for HD's scrolled-tap water (`super::rcs::water`): the
/// normal is the weighted sum of the third binding read at the entry's taps, `program[1]` the
/// family. The entry carries the colour, reflection weight and specular power, the next one
/// the specular colour and the tap count, then one entry per tap.
pub const PROGRAM_WATER: f32 = 17.0;

/// [`Emissive::program`]'s mode for 2048's `fc07_blend_vertred_lambert_2diff`: the lit albedo is
/// the first texture and the third binding mixed by the vertex colour's red, which rides the
/// second coordinate pair's `x`. See `super::rcs::psp2`'s `vertex_blend`.
pub const PROGRAM_VERTEX_BLEND: f32 = 18.0;

/// [`Emissive::program`]'s mode for 2048's plain `diffuse_normal_specular_emmissive`: the third
/// binding's **alpha**, unsquared, times the entry's tint, added like [`PROGRAM_EMISSIVE_ADD`].
pub const PROGRAM_EMISSIVE_ALPHA_MASK: f32 = 9.0;

/// [`PROGRAM_EMISSIVE_ALPHA_MASK`] for the light bars of one class of 2048's and Omega's own
/// weapon pads, in [`PadClass`](super::rcs::psp2::circuit_pads::PadClass) order. The shader's
/// ranged test reads each as the plain mask; the engine rewrites the entry's tint per frame with
/// the class's colour cycle (`docs/rendering/pads.md`, "2048 and Omega").
pub const PROGRAM_PAD_BARS: [f32; 3] = [9.1, 9.2, 9.3];

/// [`Emissive::program`]'s mode for 2048's `fc10_Lambert_2UV_Emissive`: the third binding (its
/// `ReflectMap`) read at `0.5 + 0.5 * R.xy`, `R` the view vector reflected about the world normal,
/// squared, times the **picture's alpha**, added after the light and before the fog. See
/// `super::rcs::psp2`'s `emissive_add`.
pub const PROGRAM_REFLECT_MAP: f32 = 19.0;

/// [`Emissive::program`]'s mode for 2048's `dc_diffusetexturealphaemissive`: the lit picture's
/// own square, `D^2`, added after the light and before the fog (`rgb = D^2 * (light + 1)`), the
/// output alpha the picture's. See `super::rcs::psp2`'s `emissive_add`.
pub const PROGRAM_PICTURE_ADD: f32 = 20.0;

/// [`Emissive::program`]'s mode for Omega's `rt_icetunnel`: the tunnel glass's refraction term
/// (`2 * Constant1 * a * grab`, `a` the vertex colour's red, carried in `colour.a`), with the
/// sample point pushed `Refraction * a` along the normal (`program[1]` is `Refraction`). See
/// `psp2::refraction::ice_layer`.
pub const PROGRAM_ICE_GLASS: f32 = 10.0;

/// [`Emissive::program`]'s mode for Omega's `2048_shipshield_old` shield shell: the diffuse
/// colour scrolled along `u` at the tint's `y`, plus the third binding scrolled by the clock and
/// a noise (its alpha, `v` scaled by the offset and moved at the tint's `z`), times the tint's
/// `x`, at the second coordinate set. See `psp2::shield_lightning`.
pub const PROGRAM_SHIELD_LIGHTNING: f32 = 11.0;

/// [`Emissive::program`]'s mode for HD's emissive-in-alpha families (`diffuse_emissive_alpha*`,
/// `dn_diffuse_specular_emiss`): the **picture's own** alpha times the entry's tint, added
/// after the light and before the fog, like [`PROGRAM_EMISSIVE_ALPHA_MASK`] with no third
/// binding. See `super::rcs::alpha_emissive` (HD) and `super::rcs::psp2::alpha_emissive` (2048, Omega).
///
/// The entry's second lane, [`ALPHA_EMISSIVE_SPECULAR_MAP`], says the **third binding is the
/// material's specular map** (`dn_diffuse_specular_emiss`): the specular term is weighted by its
/// rgb in place of the picture's alpha.
pub const PROGRAM_PICTURE_ALPHA_EMISSIVE: f32 = 12.0;

/// [`Emissive::program`]'s second lane on a [`PROGRAM_PICTURE_ALPHA_EMISSIVE`] entry whose
/// material binds a specular map third. See `super::rcs::psp2::alpha_emissive`.
pub const ALPHA_EMISSIVE_SPECULAR_MAP: f32 = 1.0;

/// [`Emissive::program`]'s mode for HD's Detonator mine (`detonator_mine_normal_alpha`, both the
/// football and the spikes): an unlit Fresnel rim, `rim^(4 sat(1 - B) + 1) / (1 - 0.9 C)` per
/// channel, `rim = sat(1 - N.V)`. The entry's tint is `MineColour` `C` and its offset
/// `MineBrightness` `B`: the authored defaults at load, rewritten per instance each frame. See
/// `super::rcs::mine_rim`.
pub const PROGRAM_MINE_RIM: f32 = 23.0;

/// [`Emissive::program`]'s mode for HD's Detonator bomb parts that carry a named colour and a
/// brightness (`detonator_bomb_normal`: `BombColour` and `BombBrightness`;
/// `detonator_bomb_normal_equalisers`: `BombEQColour` and `BombEQBrightness`): unlit, the entry's
/// tint times its offset. **Chosen, not measured**: how the programs combine the colour with the
/// normal map and the environment picture is unread; the brightness is their last multiply. The
/// tint and offset are rewritten per instance each frame. See `super::rcs::bomb_tint`.
pub const PROGRAM_BOMB_TINT: f32 = 24.0;

/// [`Emissive::program`]'s mode for HD's `electricity.rcsmaterial` (the Detonator mine's
/// `Electric_Visualiser`): music-driven lightning on a camera-facing ring. The entry's tint is
/// `ElectricityColour`, its offset `MasterVolume`, its scale `Tempo` and its second lane the
/// facing exponent; the entry after it ([`PROGRAM_ELECTRICITY_AUDIO`]) holds the rest. Both are
/// rewritten per instance each frame. See `super::rcs::electricity`.
pub const PROGRAM_ELECTRICITY: f32 = 25.0;

/// [`Emissive::program`]'s mode for HD's Detonator cannon gauge (`detonator_bulletgaugesegments`):
/// unlit, `B * C * B.r + A * (1 - B.r)` with `B` the picture at `v + 0.5 * F` and `A` the picture
/// unshifted, `C` the entry's tint (`StandardColour`) and `F` its offset (`StandardBullets`). The
/// tint and offset are rewritten per frame. See `super::rcs::bullet_gauge`.
pub const PROGRAM_BULLET_GAUGE: f32 = 27.0;

/// [`Emissive::program`]'s modes for HD's Detonator plasma shells (`detonator_shield_plasma`,
/// `detonator_shield_plasma1`): the draw's alpha times the entry's offset, `Charge1` and `Charge2`.
/// The offset is rewritten per frame. See `super::rcs::hull_charge`.
pub const PROGRAM_HULL_CHARGE_1: f32 = 28.0;
/// See [`PROGRAM_HULL_CHARGE_1`].
pub const PROGRAM_HULL_CHARGE_2: f32 = 29.0;

/// [`Emissive::program`]'s mode for HD's Detonator cannon bolt (`hd_detonator_cannonbolt_halo`):
/// unlit, the blue picture scrolled at `uv1 + 0.8 noise + 5 time` plus a Fresnel tint, its alpha
/// five times the picture's times the ring strip's (bound second, at `uv0`). The entry's offset is
/// the model's `fresnelBase`. See `super::rcs::cannon_bolt`.
pub const PROGRAM_CANNON_BOLT: f32 = 30.0;

/// [`Emissive::program`]'s mode for a lightmapped HD slot whose program adds its emissive after
/// the light: the picture at the diffuse coordinate times the entry's tint, ungated by the diffuse
/// alpha, on the plain program only. It is bound third, or fourth where the second lane is 1 (the
/// third holds the normal map). See `super::rcs::lightmapped_emissive`.
pub const PROGRAM_LIGHTMAPPED_ADD: f32 = 31.0;

/// As [`PROGRAM_LIGHTMAPPED_ADD`], for the scrolling families: the third binding at
/// `(u * k, (v + offset) * scale + time * rate)`, `k` the second lane, times the tint and the
/// diffuse alpha.
pub const PROGRAM_LIGHTMAPPED_SCROLL: f32 = 32.0;

/// As [`PROGRAM_LIGHTMAPPED_SCROLL`], with an authored curve in the place of the clock:
/// `(u, (v + offset) * scale + k)`, `k` sampled from the [`super::AnimTrack::Param`] row the
/// second lane names, which `mesh.wesl` lays in the chunk's second coordinate pair. The curve
/// runs on the scenery's animation clock: **chosen, not measured**
/// (`docs/rendering/hd-zone-recolour.md`, "The other lightmapped emissive families").
pub const PROGRAM_LIGHTMAPPED_KEYED: f32 = 33.0;

/// [`Emissive::program`]'s mode for HD's `cf_plasma_glow2` ribbons (Anulpha Pass tower): the
/// picture read at `v + scale * time + n`, `n` its own alpha at `(u, offset * v)`, plus
/// `sat(4 (N.V - program[1])) * tint` after the light. See `super::rcs::plasma_ribbon`.
pub const PROGRAM_PLASMA_RIBBON: f32 = 34.0;

/// [`Emissive::program`]'s mode for HD's `nr_crowd_bustle`: the sprite is read at
/// `uv + n * program[1]`, `n` the third binding's decoded green at `uv * offset + scale *
/// time`. See `super::rcs::crowd_bustle`.
pub const PROGRAM_CROWD_BUSTLE: f32 = 36.0;

/// [`Emissive::program`]'s mode for a billboard layer whose opacity its material's curve plays
/// (`cf_fx350`): the second lane is the [`super::AnimTrack::Param`] row, which `mesh.wesl`
/// multiplies into the colour's alpha. See `super::rcs::layer_opacity`.
pub const PROGRAM_LAYER_OPACITY: f32 = 35.0;
/// [`Emissive::program`]'s mode on Omega's Fresnel scenery glass, an entry of
/// [`WINDOW_REFLECTION_RATE`] whose next two entries hold the Fresnel's numbers, the cube's
/// level and the specular lobe's. See `super::rcs::psp2::glass_reflect_opacity`.
pub const PROGRAM_OMEGA_GLASS_FRESNEL: f32 = 37.0;

/// [`Emissive::program`]'s mode for HD's `cf_laserrail_cap`: the third binding read at
/// `uv2 + (0, scale * time)` and gated by the diffuse alpha, added after the light. See
/// `super::rcs::cap_scroll`.
pub const PROGRAM_CAP_SCROLL: f32 = 39.0;

/// [`Emissive::program`]'s mode for 2048's `fc16_phong_Alpha_normal_SpecPow`:
/// scales `liveLighting0diffuse` by `1 - s.w` (`ShadowLight diffuse nova scale`),
/// adds `s.w * max(0, R.L) * lightmap` to the prelit sum, and adds the
/// `liveLighting0specular * albedo.a * mask * max(0, R.L)^SpecPower` lobe (`tint.x`), and the
/// interpolated vertex light joins the light sum before the albedo.
pub const PROGRAM_VITA_PHONG_SPEC_POW: f32 = 40.0;

/// [`Emissive::program`]'s mode for 2048's `2048_Ship_Paint_Shiny_FINAL`:
/// samples `env_probe_tex` (`paraboloidReflectionTex`) weighted by `Ship reflect brightness * albedo.a`,
/// and adds `sun_specular * albedo.a * max(0, R.L)^ShipSpecularPower`.
pub const PROGRAM_VITA_SHIP_PAINT: f32 = 41.0;

/// [`Emissive::program`]'s mode for 2048's `fc01_emissive_Alpha_EmisTint`: an unlit picture
/// multiplied by `emisiveTint` (`tint`) outside the square, `fog(tint * D^2)` with the picture's
/// own alpha (`docs/formats/2048-material-params.md`, "The etched glass floor").
pub const PROGRAM_VITA_TINTED_EMISSIVE: f32 = 42.0;

/// The second entry of an [`PROGRAM_ELECTRICITY`] material: tint `(PitchVolume, BassHit,
/// TrebleHit)`, offset `PitchOffset`.
pub const PROGRAM_ELECTRICITY_AUDIO: f32 = 26.0;

/// [`Emissive::program`]'s mode for a PSP hull's alpha-weighted extra pass: the
/// picture (the environment map) multiplied by the **second** texture's alpha at
/// the second coordinate set, which carry the batch's own texture and its
/// authored coordinate. The original's ordinary pass blends what the extra pass
/// left by `GU_SRC_ALPHA`, its own texel's alpha; this pass draws after the hull
/// instead, so it takes the weight itself. See `super::shine_pass::masked_slot`.
pub const PROGRAM_SHINE_MASK: f32 = 5.0;

/// The `rate` an entry of [`Model::emissive`](super::Model::emissive) carries
/// to say "this surface takes no Zone grade": a value no material's own entry
/// reaches (rates are `0`, `1` and the water family's `2`), read by
/// `shade.wesl` off the entry the vertex's material index names.
///
/// **Chosen, not measured.** Wipeout HD's Zone variant of the start gantry's
/// quad material (`sign_emissive_glow`, block #7) samples no albedo at all, yet
/// the original's Zone races show the gantry's board on that quad (RPCS3,
/// 2026-10-08), so the blanket Zone recolour `shade.wesl` applies to every
/// surface is switched off for the quad that shows a card. How the original
/// keeps the board is unread; see `docs/rendering/start-gantry.md`.
pub const ZONE_EXEMPT_RATE: f32 = 4.0;

/// The `rate` of an entry that marks a hull material reading the reflection probe, with
/// the material's own reflectivity in `tint.x`: read by `shade.wesl` off the entry the
/// vertex's material index names. See `super::rcs::probe_lit`.
///
/// **A value above [`ZONE_EXEMPT_RATE`]**, so the Zone-exemption test is a band
/// (`3.5 < rate < 7.5`) and a reflective hull still takes the Zone grade.
pub const REFLECTION_RATE: f32 = 8.0;

/// The `rate` of an entry that marks scenery glass reading the circuit's sky reflection map
/// (`dc_windows_a`'s block #3), the material's own weight (`0x5e5b1937`) in `tint.x`: read by
/// `shade.wesl` off the entry the vertex's material index names. See `super::rcs::window_glass`.
pub const WINDOW_REFLECTION_RATE: f32 = 9.0;

/// The `rate` of an entry that marks a hull material carrying the iridescent overlay
/// `2 * Colour * picture * ramp(N.V)`, the material's own `Colour` in `tint.x` and the ramp
/// bound second: read by `shade.wesl` off the entry the vertex's material index names. See
/// `super::rcs::hull_overlay`.
pub const HULL_OVERLAY_RATE: f32 = 10.0;

/// [`Emissive::program`]'s mode for 2048's `videoscreen_*`: the picture is multiplied by the
/// `ScreenCellTexture` (third binding, second coordinate pair), both before the square, so
/// `fog(screen^2 * cell^2)`. See `super::rcs::psp2`'s `emissive_add`.
pub const PROGRAM_SCREEN_CELL: f32 = 43.0;

/// [`Emissive::program`]'s mode for Omega's glowing weapon bodies: an unlit program answered whole,
/// the second lane saying which. The entry's scale is the material's `Constant1` and its offset the
/// bomb halo's `Speed`. See `super::rcs::psp2`'s `weapon_glow`.
pub const PROGRAM_WEAPON_GLOW: f32 = 44.0;
