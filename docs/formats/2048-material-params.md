# Wipeout 2048's material instance table: the uniforms and samplers a model hands its shader

**2026-10-05.** `oag_rcs::rcsmodel::psp2::material` read a Vita `.rcsmodel`'s
materials for a year as a name, a technique and a list of `.gxt` paths found by
scanning, because the table of shader inputs after each header "changes shape
with entry count". It does not. It is one table of one entry size, with two
kinds of entry, and reading it is what makes 2048's scrolling surfaces and its
Zone colours readable at all.

## Layout (confidence 92)

Per material header (`+0x00` to `+0x3f`, see [2048-rcsmodel.md](2048-rcsmodel.md)):

```text
+0x20 u32  count of 32-bit floats      +0x24 u32  offset of the float pool
+0x28 u32  count of half floats        +0x2c u32  offset of the half pool
+0x30 u32  entry count                 +0x34 u32  offset of the entries
```

Each entry is `0x18` bytes:

```text
+0x00 u32  name hash, ~crc32(name)  (the hash Wipeout HD's records use)
+0x04 u32  kind: 0x12 a sampler, 1 a uniform
sampler:  +0x10 u32  offset of the .gxt path
uniform:  +0x0c u32  offset of the value
          +0x14 u32  its pool: 0x1000 the float pool, 0x2000 the half pool
```

A value runs to the next entry's value in the same pool, at most four
components. Halves are IEEE binary16.

**What the numbers say**, `crates/rcs/tests/psp2_material_param_ground_truth.rs`
over the three EU packages:

- **52,637 sampler entries**, every one a `.gxt` path the older address-order
  scan also finds - the very 52,637 `.gxt` strings the corpus counted before
  this table was read. 52,609 of them are names the material's own shader
  declares; the other 28 are HD materials ported into 2048 (`and_waterfall`'s
  `0xa2d555b9` is HD's `Texture2`).
- **15,565 uniform entries**, 15,561 of them a name one of the material's own
  GXP programs declares in the clear ([gxp.md](gxp.md)). The four others are one
  uniform on Tech de Ra's `tech_de_ra_cloud_effect`, in both directions of the
  circuit.
- **Zone colours agree with the materials' names**: `C_Red` reads `1 0 0`,
  `C_Pink` `1 0 1`; the eight `Zone_Colour1`..`8` files read eight colours.

The names are preimages (`~crc32(name)` equals the hash), found by hashing the
uniform and sampler names the GXP programs declare:
`oag_rcs::rcsmaterial::names::KNOWN_PSP2_PARAMETER_NAMES` carries them -
`Zone_Colour1..8`, `Zone_Colour1..8_Emissive`, `TimeScaler`,
`Emissive_UV_Offset`, `Emissive_UV_Scale`, `GlowTint`, `speed_multipliaer` (sic),
`time`, `frameRate`.

**Omega reads the same table**, widened to 64-bit pointers and `0x28`-byte
entries, with each uniform stating its component count
([omega-status.md](omega-status.md#the-material-uniform-and-sampler-table-2026-10-05-omega-uv-scroll)).
Omega's `uv_anim` materials are 2048's shaders, and the glow layer below plays
them unchanged.

## What a Zone circuit is made of

**A 2048 Zone race draws `trackZone.rcsmodel`**, not `track.rcsmodel` with a
filter. `altima`'s is 37 MB against the race model's 17, with its own skeleton
(966 nodes), clip (7 tracks at 30 Hz, a 6.7 s loop), PVS (1.27 MB against 428 KB)
and probes. Its 6,349 submeshes:

| Materials | Submeshes | What the file says |
| --- | ---: | --- |
| `zonefc07_cube_animation_1` | 2,406 | node-bound, 2,302 hidden at bind; nothing in the 7-track clip shows them |
| `fc01_dummy` | 1,716 | the road and walls; a fragment program with one uniform (`fogColour`) and no sampler; draws that colour flat |
| `zonefc06_colour_emissive_scalar_01..08` | 1,587 | `Zone_ColourN` (rgb) and `Zone_ColourN_Emissive` (`0.5` on every one) |
| `zonefc09_eq_gradient`, `_pixelated` | 371 | textured |

**What is drawn, and what is chosen, not measured:**

- **Revised 2026-10-27: not flat** (the road is `fogColour * (1 - visibility)`, see "The Zone surface"). The instruction listing ([gxp.md](gxp.md#the-instruction-stream)) reads
  the setup op as `-fogColour + 0`, not a clamp, so the pixel is `fogColour * (1 - f)` with `f` the vertex
  program's exponential-squared fog visibility (1 near, 0 far): black near, `fogColour` in the distance.
  The paragraph below is the 2026-10-19 reading and is wrong on this point; the renderer's `FOG_FLAT`
  draw has not been re-read against it.
- **`fc01_dummy` draws a flat fog colour (2026-10-19, corrected above).** Its fragment program is a
  phase marker, two arithmetic instructions and a closing scale, in two
  variants that differ in one swizzle (which component of the interpolant
  multiplies; 1 and 8 copies per package, byte-identical across `data`,
  `data1` and `data2`, absent from DLC1/DLC2). In plain terms: the setup block
  clamps the negated `fogColour` at zero, which is zero for any non-negative
  colour; the one multiply-add is that clamped value times the interpolant's
  component plus `fogColour`, so the colour is `fogColour` whatever the
  interpolant holds; the closing scale (taken as 1.0, the constant every
  fragment program ends with) writes alpha 0. **The pixel is `fogColour`**:
  no texture, no light, no fog lerp. Method: the operand fields of those words
  were matched by eye against a few hundred labelled words from two Vita3K
  shader logs (an emulator's own disassembly was read for behaviour under the
  2026-10-19 allowance; nothing of its text or tables is copied
  here, and the instruction set is still not named). Confidence 70 on the
  arithmetic: no frame of Altima's Zone was captured (the HD campaign's Zone
  event on Vineta K runs DLC `zone_N` circuits and never this program; 2048's
  own Zone event needs campaign progress the capture recipe cannot reach).
  **Which value the engine binds as `fogColour` is chosen, not measured**: the
  circuit's `Lighting.Fog colour` (Altima `0.129 0.110 0.165`), fixed at load.
  Two known divergences: (1) the Zone grade replaces the scene fog per stage
  and this colour does not follow it (a road pixel stays `34 29 43` at 960x544
  while distant geometry fogs toward the graded colour); (2) our pipeline
  fogs these draws like any other, where the original's program has no fog
  lerp. The Vita3K reference frame of a Zone race (Vineta K, zone 0 and 5)
  shows a near-black road, which the authored colour matches and the graded
  scene fog (light grey in our Altima Zone 0) does not; that picture is the
  only evidence for the choice. Open lead: the binding is CPU-side in
  `/vita-2048-eu-v104` (Ghidra) and would settle both. `oag_mesh` marks the
  vertices (`psp2::FOG_FLAT`), `oag_raceplay::load` writes the colour in and
  reports `fc01_dummy: N vertices drawn as fogColour`; the game's Zone race
  now draws `trackZone.rcsmodel` (`Options::zone_model`, a reversal of the
  2026-10-05 off-by-default decision, for the lead). **Omega: checked, applies in part, not
  wired (2026-10-19).** An earlier line of this page said Omega has no
  `fc01_dummy`; that was wrong, it only held outside `trackZone`. Census over
  Omega's psarcs (`data00`, `data04`, patch `data08`): the ten 2048 circuits'
  `trackZone.rcsmodel` ship re-cooked under `Data/environments2048/`, with
  `fc01_dummy` on most of their materials (altima 173 of 239, subway 919 of
  1,037, bridge 612 of 680, sol 148 of 228) beside 22 to 63 `Zone_ColourN`
  ones each. Omega's own `fc01_Dummy.rcsmaterial` is not Vita's program
  family: its pixel programs, read off the GCN words by hand (no tool of this
  project decodes them), are one 24-byte program that exports zero and no
  constant, seven 216-byte programs reading `fogColour` and `fadeResCoeffs`
  that export three render targets (a deferred-style pack, not a colour), and
  two 440 and 532-byte `zoneGrowing*` programs reading ambient, light and the
  palette textures. So the Vita law (flat `fogColour`) is **not confirmed and
  not applied on Omega**: the output is packed, has a fade term, and the
  `zoneGrowing` variants are the runtime Zone look this page lists as unread.
  Omega's Zone race is not wired (`is_ps4` passes the Zone model over), so
  nothing draws it; reading the 216-byte program through to its packed
  channels is the open step.
- **`Zone_ColourN` is `Colour * (ambient + sun * max(N.L, 0) + Emissive)`, with the stage's own
  colour** - see "The Zone surface" below. (The 2026-10-05 reading drew the material's static colour
  unlit, "chosen, not measured".)
- **`zonefc07_cube_animation_1`'s 2,302 hidden nodes stay hidden.** Their
  visibility is the skeleton's own, and the clip shows none of them. Read
  2026-12-21: nothing in the executable shows them either (the animator's
  visibility pass, the draw's mask test, triggers and name flags read, confidence 88); the visible
  ones take the stage's `Cube Animation Colour 1` gradient and emissive, with no
  clock or music ([2048-animation.md](2048-animation.md), "A Zone race";
  [zone-paint.md](../ghidra/functions/vita-2048-eu-v104/zone-paint.md), "The cube field's colour"). Wired 2026-12-21: the visible cubes draw that program and Tower's 100 blinking
  nodes play on the clip. Omega: checked, applies, not wired (ours passes its `trackZone` over).

Every 2048 material also declares `zoneGrowingPaletteScene`,
`zoneGrowingPaletteTrack` and `zoneGrowingTexture` samplers and
`zoneGrowingTextureFactors`, `zoneShipPos` uniforms: 2048's Zone look has a
runtime term that recolours the circuit around the craft, which no file here
authors. It is not read.

**Nothing outside `trackZone` meets the placeholder or a Zone colour**: 0
`fc01_dummy` and 0 `Zone_ColourN` submeshes over the 983 Vita models (base,
DLC1, DLC2, ships and skies included) and Omega's 1,150, so `build`'s skip and
colour reach no other model (`the_placeholder_and_the_zone_colours_exist_only_in_the_zone_models`).
Likewise the 355 glow-layer materials' sampler-named diffuse is always the
diffuse the older scan already picked, so the layer changes no texture.

## The Zone surface (2026-11-19, `zone-road-2048-omega`)

What a Zone race on `altima` draws for the 1,587 `zonefc06_colour_emissive_scalar_0N`
submeshes, and what it does not know. Read with `scripts/vita-usse.py disasm` on
`base/PSP2/data.psarc:zonefc06_colour_emissive_scalar_07.rcsmaterial`.

**The law (confidence 85).** The unlightmapped fragment variants (the ones the Zone model needs:
none of its 1,587 submeshes carries `lightmapUV` or a vertex colour, measured) compute, per fragment:

```text
#1  (ambient only; pri 3, sec 4)          #62 (live lighting; pri 13)
secondary: sa4 = ambient * Zone_ColourN   r0 = max(N.L, 0) * liveLighting0diffuse + ambient
           sa0 = Zone_ColourN * Emissive  pa0 = r0 * Zone_ColourN
                 + sa4                    r0 = Zone_ColourN * Emissive + pa0
           sa0 = sa0 - fogColour          pa0 = (r0 - fogColour) * visibility + fogColour
primary:   pa0 = vis * sa0 + fogColour
```

So `Zone_ColourN * (ambient + sun * sat(N.L) + Emissive)` under the exponential-squared fog. The
lightmapped variants (#14, #16, #20, #22) add `novaScaleBiasPower`; the Zone model never takes them.

**Where the values come from (confidence 75: by name, plus the frame).** Each parameter has a
same-named key per stage in `ZoneMode2048.effectSettings`: `"Zone 2 Flash.Colour 7.Colour"` and
`".Emissive"` are the stage's `Zone_Colour7` and `Zone_Colour7_Emissive` (eight each; `Colour 8` is
black, emissive 0), and the three title-wide keys `Lighting.Constant Ambient Colour` (0.60 0.59
0.59), `Lighting.Sun diffuse colour` (0.98) and `Lighting.Sun direction` are `constantAmbientColour`,
`liveLighting0diffuse` and `liveLighting0direction`. The material's own `Zone_ColourN` (Colour 7 is
yellow `1 1 0`, 817 of the 1,587 submeshes) is the default the stage overrides: at Flash (zone 5) it
is red `1 0.035 0.125` with emissive 0.1. Evidence: the `altima` Zone frame (`2048-vita/zone-altima-z5`)
shows a pink-ringed tower and cyan bands where the static colours drew blue and yellow.
Per-region mean absolute grey difference to the original, hills and tower box (0,60)-(460,250):
62.3 before, 46.4 after; the whole frame's mean grey difference 112.94 before, 48.50 after.
The old "lit blows out to white" was the circuit's own sun (2.0 1.8 1.7) on the lit law; the Zone
light is the title-wide block above.

**Wired:** `oag_tables::effectsettings::EffectSettings::zone_colours`/`zone_lighting`,
`oag_raceplay::zone_grade::ZoneGrade::zone_uniform` (`stage_colours`, `stage_light`), a
`Zone_ColourN` vertex's `colour.a = 1 + N` (`oag_mesh::mesh::rcs::psp2::zone_tags::ZONE_COLOUR_ALPHA`) and
`shade.wesl`'s early return. It follows the showing stage; HD tables spell none of the keys, so
no HD draw takes it (`hd/zone-vineta-k-z5` is pixel-identical, 0 of 2,073,600).

**Wired 2026-12-11** for a native circuit's Zone race: black under the stage's `Track Fog` on the road
shapes and its `Environment Fog` on the rest ([2048-zone-frame.md](../rendering/2048-zone-frame.md)). The
paragraph below is the state before.

**Superseded 2026-12-16: `fc01_dummy` is the growing surface.** The technique a Zone race draws it with is
`ZoneTrack2048` or `ZoneScene2048`, whose programs paint it from the stage's `Track Paint` and
`Background` colours: [2048-zone-growing.md](../rendering/2048-zone-growing.md). The fog-only program below is its
ordinary technique, and `zone_tags::FOG_FLAT` is what ours draws where a table authors no paint.

**`fc01_dummy` (the road and walls) is `fogColour * (1 - visibility)`**, as `gxp.md` reads it: black
near, the fog colour far. Our flat colour (the circuit's authored fog, fixed at load) stays; which of the
stage's two fogs the engine binds as `fogColour` (`Fog.Environment Fog Colour` or `Fog.Track Fog Colour`,
density in the fourth lane) is unread. The original's far road strip reads `(214, 245, 18)`, the stage's
`Track Paint.Primary Colour` (0.83 1.0 0.16) to the digit, which no fog explains: open.

**The `zoneGrowing*` programs are not the Zone look of these materials.** Every 2048 material also
declares `zoneGrowingTexture`, `zoneGrowingPaletteScene`/`Track` and `zoneGrowingTextureFactors`, and
the base package carries fragment variants that sample them (e.g. `Weapon_Pads` #59/#61, the
no-diffuse road-family #37/#64 on `zonefc06_colour_emissive_scalar_07`: a palette lookup of the growing
texture, lit). They are the "growing" accent the stage table's `Growing Texture.Colour/Scale
Bias/Factors` drives; their palette textures' source is unread (HD's `Aniso` keys are not in 2048's
table), and the `zonefc06` variants above are what the surfaces named here run.

**An HD-lineage circuit on 2048 or Omega** (DLC1's Vineta K, Omega's `01_vineta_k`) is another case:
DLC1's fragment programs declare HD's Zone family (`zoneEffectInner`, `zoneTexInner`, `zoneOrigin`,
`zoneColourTint`, `zoneAnisoLookupTex`: counts 2,600 / 1,228 / 1,889 / 4,717 / 2,672 over the
package) and none of `zoneGrowing*`, so HD's recolour (`docs/rendering/hd-zone-recolour.md`) is the
right family there, and what was missing was HD's per-chunk Scene/Track choice. See that page, "On 2048's
container". **The visualiser glow is not HD's law on 2048** (2026-12-11): DLC1's road program takes
`max(N.y, 0)` where HD takes `saturate(N.y - 0.5)`, samples a baked 256x256 target as
`zoneTexInnerNearest`, and decodes no gamma on it
([zone-glow-bake.md](../ghidra/functions/vita-2048-eu-v104/zone-glow-bake.md)).

**Omega, checked.** `Data/environments2048/altima/ZoneMode2048.effectSettings` is byte-identical to
the Vita file (md5 `fe2e1314576fd8b94ab764581e2499cd`, 43,812 bytes), and the ten `trackZone` models
carry the same `zonefc06` material names with `Zone_ColourN` (above). The GCN fragment programs of
those materials are unread (the `fc01_Dummy` ones are listed above as packed three-target exports), and
Omega's Zone model is passed over by the loader, so this is **checked, applies, not wired**: same data,
program arithmetic unread on GCN.

## The picture is the sampler named `DiffuseMap`, then the first in file order

2026-10-19, `omega-pink-road-sun`. Name hashes of the sampler entries resolve
(`name_hash`, `~crc32`): `0x38c2e35a` `DiffuseMap`, `0x48f37f5a` `NormalMap`,
`0x19d166c1` `EmissiveMap`, `0x9ee31012` `Diffuse`, `0xd9d6922d` `Normal`,
`0x739a786e` `NormalTexture`, `0xb90df195` `RockColour`, `0x37b5db58` `lightmap`.
`Material::diffuse_texture` takes the first of `DiffuseTexture`, `DiffuseAlphaMap`,
`DiffuseMap` the material binds, and the first non-lightmap texture otherwise.
The file-order answer was right for 7,340 of the 7,419 `DiffuseMap` entries over
Omega's circuit models and wrong for the other 79: `road_alphaspec_normal_emissive_panelmap1`
lists `track_a_floor_panel_df` (`0x4736b3bf`, a 1024x256 single-channel `R16F` panel
map the decoder refuses) first, and Altima's whole road drew untextured. Omega: **ported**
(altima unresolved draws 690 to 449). 2048's Vita road is
`fc16_phong_alphaspec_normal_emissive` with `track_a_floor_ds` as `DiffuseMap`: **checked,
differs**, unchanged. The R16F map is a signed distance field the pixel program ray-marches (read 2026-11-16,
[panel-displacement.md](../ghidra/functions/ps4-omega-eu/panel-displacement.md)).

## What scrolls, and what is acted on

Census over every race and Zone circuit's model, in submeshes:

| Shape | Names the material authors | Submeshes | Acted on |
| --- | --- | ---: | --- |
| glow layer | `Emissive_UV_Offset`, `Emissive_UV_Scale`, `TimeScaler` or `time`, `GlowTint`, an emissive and a diffuse sampler | about 790 (`fc09`/`fc10_effects_vscroll_lambertalpha_emissive` 474, `mt_uvanim_*` 179, `uvanim_diffuse_emissive*` 131) | yes |
| plain V scroll | `speed_multipliaer` on one sampler | 113 (`fc01_effects_vscroll_emissive` 41, `fc06_effects_vscroll_emissive_alpha` 72) | yes |
| `TimeScaler` alone | `fc02_effects_uscroll_scanlines_emissive` 85, `videoscreen_..._scrolling` 66 | 151 | yes ("The scanline sheet", "The scrolling variant") |
| flipbook | `frameRate`, `fc07_lambert_alpha_uvanim_5x5colume` | 167 | yes ("The flipbook") |
| vertex clocks | 17 families whose vertex program adds `time` to a diffuse coordinate, with a literal or a named uniform as the rate | 436 | all 17 families ("The vertex clocks"); the second-pair, sign and waterfall stems in "The second-pair clocks" and "The waterfall" |
| fragment `time` | `mageffect08` 115, `fc08_effects_crowd` 98, `scanlinebillboard` 60, `scroller_glow_v3` 47, ... | | `mageffect*` yes ("The magstrip wave"); `scroller_glow_v3`/`_v4` yes ("The scrolling glow"); `scanlinebillboard` yes ("The scanline billboards"); `fc08_effects_crowd` yes ("The crowd") |

**The glow layer is Wipeout HD's**, and the uniforms are HD's own hashes: the
same three (`Emissive_UV_Offset` `0x78256a45`, `Emissive_UV_Scale`
`0x78787596`, `GlowTint` `0xe8bcd7f5`) that HD's `uvanim_diffuse_emissive` reads
([rcsmaterial.md](rcsmaterial.md), "A surface scrolls off an engine `time`"),
now with their names. So the layer is `oag_mesh_render::mesh_render::encode::Emissive` and
`mesh::slots::ADD_SECOND`, sampled at `(u, (v + offset) * scale + time * rate)`,
added to the albedo and gated by the diffuse alpha, with the emissive texture
bound beside the diffuse the way HD binds its second one.

**What the glow layer's rate is, as of 2026-10-06 (`psp2-scroll`):**

- **No `TimeScaler`: the engine clock, `1.0`, inherited from HD.** The
  `mt_uvanim_diffuse_emissive*` and `and_anim_spec` records are HD's own
  materials carried into 2048's DLC1: the same `Emissive_UV_Offset` and
  `Emissive_UV_Scale` values and the same `GlowTint` to three decimals on
  Anulpha Pass, Vineta K and Chenghou (`crates/render/examples/psp2_scroll_census.rs`). HD's matching fragment program was
  read at instruction level (`MAD R0.w, R0.zzzz, {b}, R0` with `R0.w = time`:
  `(v + a) * b + time`, rcsmaterial.md, "A surface scrolls off an engine
  `time`"), and the engine clock enters at coefficient one. HD's records never
  author `time`; 2048's author `0.0`, `1.0`, `1.0144`, `1.1448` and, on
  `nr_twinblend`, `19992.0` on the same shader, which reads as a leftover
  tool-side snapshot of a clock rather than a rate. **The authored `time` is
  therefore no longer read as the rate** (it was, until this change: a `time`
  of `0.0` froze a layer, `1.1448` slowed it). No 2048 instruction was read:
  **inherited by name and by identical authored values, not measured on 2048.**
- **`TimeScaler` authored: the rate is `TimeScaler`, chosen, not measured.**
  The three families that author it (`fc09`/`fc10_effects_vscroll_lambertalpha_emissive`,
  `fc02_effects_*vscroll*`) are 2048's own, no HD material shares the name, so
  HD's law has nothing to say. What can be said is structural: the GXP parameter
  tables put `time` and `TimeScaler` (and `time` and `speed_multipliaer`) in the
  **same stage** on every such shader (`crates/render/examples/psp2_scroll_stages.rs`: fragment for `fc09`/`fc10`, vertex for
  `fc01`, `fc02`, `fc06`), the shape of HD's `uv + time * rate`. At
  `TimeScaler 1.0` the choice equals HD's coefficient of one.
- **The plain scroll runs `+v` at `speed_multipliaer` per second** (measured,
  confidence 85: the `fc01`/`fc06` vertex programs add it, "The vertex clocks"
  below). The same-stage evidence above supports the shape (a rate times
  the clock added to the coordinate) and says nothing about the axis or the
  sign. The earlier note pointing at Talon's Junction's `-1` was a glow layer's
  `Emissive_UV_Scale`, not a plain-scroll sign, and is withdrawn.
- **The unit stays seconds**, inherited from HD (`time` is one tile a second at
  rate one there); not measured on 2048.

## Inherited from HD: the vertex scroll (2026-10-06, `psp2-scroll`)

HD's vertex programs add `time * rate` to the coordinate with the rate **authored
on the material** ([rcsmaterial.md](rcsmaterial.md), "HD's vertex programs scroll
the texture coordinate"). **2048 and Omega author the very same rate hashes on
the same shader names** (`crates/render/examples/psp2_hd_rate_census.rs`):

| Shader | HD rate hashes | 2048 records (base, DLC1, DLC2) | Omega records |
| --- | --- | ---: | ---: |
| `cf_uvanim_emssive*` | `0x87d769dc` x, `0x2481ef75` y | 103 | 70 |
| `basic_uv_scroll` | `USpeed`, `VSpeed` | 6 | 6 |
| `emissive_bloom`, `emissive_lights` | `0x68292521` (v) | 60 | 92 |
| `hologram` | `Speed` (u) | 16 | 22 |
| `uv_anim_diffuse_alpha` | `0x33d51367` (u) | 0 | 8 |

(Records are `.rcsmodel` material entries, so one shader repeats per circuit.)

On 2048 the shader's vertex program also **declares `time`** (`cf_uvanim_emssive*`
and `emissive_lights`: `time:V` in the stage census), the same stage as HD. So
`oag_mesh::mesh::rcs::vertex_scroll::inherited_rate` admits a material on a
name HD ships, a record that authors the rate hashes (all of a shape's, never a partial set), exactly one texture besides
its lightmap (HD's own rule), and, **where the programs can be listed**, a vertex
program that declares `time`. On Omega the programs are GCN and unread, so the
name and the hashes alone admit it. It reaches the existing
`AnimTrack::Scroll`, deduplicated with the plain scrolls.

**Reach**, the report's `inherited_scrolls` (`psp2_scroll_reach`):
Anulpha Pass 18 (2048) and 11 (Omega), Ubermall 10 and 11, Amphiseum 6 and 15,
Modesto Heights 4 and 7, Tech de Ra 3 and 5, Moa Therma 3 and 7-9, Vineta K 2
and 6, Sol 2 1 and 1, Chenghou 0 and 2; **0 on every 2048 circuit of its own** (and Altima's frames are byte-identical on main and this branch, on 2048 and on Omega),
which is the guard that nothing switched on beyond the families checked.
`crates/mesh-render/tests/psp2_glow_ground_truth.rs` pins Anulpha Pass on both titles.

**Checked, differs:** 2048's `mr_uvanim_em_*`, `cf_chenghou_sign*`, `nr_twinblend`
and the like declare `time` and author no HD rate hash, so their constants are
inline in bytecode: still. HD's values also differ per circuit (Anulpha's
`cf_uvanim_emssive_glowtint` pair is `1,0` on some copies and `0,0.066` on
another), so nothing was copied across: each record's own authored rate plays.

**Still, with the reason:**

| Family | Submeshes | Why it stays still |
| --- | ---: | --- |
| inline-`time` families | about 60 | the constants are literals in bytecode; the listing tooling reads them, nobody has yet |

The instruction stream is decodable (`gxp.md`, "The instruction stream"). `TimeScaler`-alone and
the flipbook were the first two families read off it ("The scanline sheet", "The flipbook").

**Omega: ported.** The glow layer's clock rule and the inherited vertex scroll
reach Omega through the same plan; Omega's `scrollingalpha` `V_Offset` is on no
circuit material (weapons and muzzle flash only), as on HD.

`crates/mesh-render/tests/psp2_glow_ground_truth.rs` holds what the build does with
`arena`'s three glow layers (rates `0.05`, `1.0`, `3.0`) and two plain scrolls
(`0.3`), and `altima`'s twelve plain scrolls.

## The scanline sheet (2026-12-21, `zone-still-materials-2048`)

`fc02_effects_uscroll_scanlines_emissive` (85 submeshes: Cathedral 14, Unity Square 71; the
ad panels' `videocell_scanlinesweep*` overlay) is the video screens' scrolling program under
another name. Its 138 vertex programs that declare `TimeScaler` (base `data.psarc`) all add
`-time * TimeScaler` to the first coordinate pair's `v`: 126 compute it in the secondary
program (`mov i0.-y, sa(t+1).-y` then `mad sa(d).-y, i0.-y, -sa(t).-x, i0.-0`, with `primary: add
pa(u).-y, pa(u).-y, sa(d).-y`, the destination register matching in every one), and the 12
lightmapped, vertex-lit permutations compute it inline (`or.u32 pa0, sa(t+1)`; `mad pa8.-y,
pa0.-x, -sa(t).-x, pa8.-y`). The remaining 6 vertex programs of the file do not declare it.
The fragment program (`fc02` #1: `mul r0, D, D; mul pa0, E, E; mad pa0, r0, pa0, -fog; mad pa0,
vis, pa0, fog`) is `fog(D^2 * E^2)`: the diffuse picture on the second coordinate pair, the
scanline sweep (`EmissiveMap`) on the first, which scrolls. **So the sheet scrolls along its
second coordinate (`v`), downward, at `TimeScaler` per second; the name's "U" is not what the
program does** (confidence 85; the units of `time` as for the other 2048 scrolls: the scenery
clock's seconds). `python3 scripts/vita-material-clock-census.py <data.psarc> <dlc1.psarc> <dlc2.psarc>` re-runs both censuses; the
file has no DLC copy.

**Wired:** `emissive_add::kind_of` admits the file on Vita as the scrolling variant of
`PROGRAM_SCREEN_CELL` (mode 43, `EmissiveMap` third, rate in the entry's `scale`). Test:
`psp2_material_clock_ground_truth::cathedrals_scanline_sheets_scroll_at_their_authored_time_scaler`
(red with the `kind_of` arm off); Unity Square's panels at `--anim-seconds` 0 to 0.75 show the
sweep band move (mean absolute difference over the panel, 0.25 s steps: 4.7, 5.1, 3.8 levels).
**Omega: checked, applies, not wired.** Omega ships `fc02_effects_uscroll_scanlines_emissive`
(shared, `_1` and `_2` copies) and `fc09_effects_uscroll_scanlines_emissive` on Mall; its programs
are GCN, unread, and `emissive_add` admits the family on Vita only.

## The flipbook (2026-12-21, `zone-still-materials-2048`)

`fc07_lambert_alpha_uvanim_5x5colume` (167 submeshes) is the team flags on Altima 22, Arena 18,
Bridge 18, Mall 5, Park 48 (and the same 48 on Park's `trackZone`), Sol 8. 78 fragment programs
of the file declare `frameRate` (13 permutations, the six circuits' copies byte-equal), and every
one runs the same eight secondary instructions
(`scripts/vita-usse.py disasm <data.psarc>:altima/materials/fc07_Lambert_Alpha_UVAnim_5x5Colume 1`):

```text
secondary:  sa14 = frameRate; sa14.y = frameRate * time           ; n = frameRate * time
            sa6 = (time, K)           K = the literal 0.2          ; K is literal 0.2 in every program
            sa0.xy = sa14.xy * sa6.xy ; frc ; sa0.xy = sa14.xy * sa6.xy - frc   ; floor(n, 0.2 n)
primary:    pa0.xy = (pa0.xy + sa0.xy) * 0.2        ; (uv + floor(n, 0.2 n)) * 0.2, the sheet's scale
```

So frame `k = floor(frameRate * time)` samples cell `(k mod 5, floor(k / 5) mod 5)` of the 5 by 5
sheet, a column a frame and a row every five, 25 frames then the first again (the program leans on
the sampler wrapping; the mesh's `v` is not flipped on this file, `uv_flip` reads none). Confidence
85. `frameRate` is authored per instance (18, 20 on Park's flags). Before this the quad drew the whole sheet at scale one,
so every flag showed 25 small flags (main versus branch at Park's grid flags, `--camera-pose
600,38,-2790,0,0,1,0,1,0 --camera-fov 30`).

**Wired:** `AnimTrack::Flipbook` (`sample(t)` = scale `0.2`, offset `(k mod 5, floor(k/5) mod 5) * 0.2`)
through `glow::plan`, only where the file's programs are listable and one declares `frameRate`.
Tests: `the_flipbook_steps_a_column_a_frame_and_a_row_every_five_and_wraps_at_twenty_five` (the
law), `parks_zone_model_steps_every_flipbook_submesh_at_its_authored_frame_rate` (red with the
plan arm off) and, over the 78 programs, `gxp_ground_truth`'s
`every_flipbook_program_steps_the_sheet_the_same_way`. **Omega: checked, applies, not wired.**
Omega ships the name with `_1` and `_2` copies; its programs are GCN and unread, so the gate that
needs a listable `frameRate` program keeps it still.

## The vertex clocks (2026-12-21, `inline-time-2048`)

**Method.** `scripts/vita-material-clock-census.py` runs each vertex program's secondary and
primary listing symbolically and keeps the terms of its outputs that carry `time`. Every program
of a family that declares `time` agreed (base, DLC1 and DLC2 packages; 4,100-odd programs, the
counts it prints). The anchor for axis and sign is that the same evaluation reproduces
`v - TimeScaler * time` for the scanline sheet, read independently ("The scanline sheet").
Confidence **85**: listed arithmetic, not compared with a running original.

| Family | `u` per second | `v` per second |
| --- | --- | --- |
| `fc01_effects_vscroll_emissive_alpha` (+`_glow`), `cf_startbeam_glow` | | `1.0` |
| `fc01_emissive_simple_uscroll` | `1.0` | |
| `mr_uvanim_em_alpha`, `mr_uvanim_em_glow`, `jd_uvanim_emissivealphamultiply` | `U_offest_per_second` | `V_offest_per_second` |
| `mr_uvanimdiffusealphaemissive` (diffuse pair; the emissive pair runs at `Emissive_*_offest_per_second1`) | `Diffuse_U_offest_per_second` | `Diffuse_V_offest_per_second` |
| `animating_traffic_cheaper`, `outerstripeseffect`, `scanlinetext`, `aimi_text` | `Time_Mult` | |
| `dc_hologramsigns` | `TymeConstant` | |
| `dc_hologramstars` | | `-TymeConstant` |
| `fc02_effects_vscroll_emissive_alpha_vertexcol` | | `Speed` |
| `fc02_effects_vscroll_colour_emissive_alpha` | | `TimeScaler` |
| `fc02_effects_uscroll_vscroll_colour_emissive_alpha` | `TimeScaler` | `TimeScaler` |

The two `fc02` colour families also multiply `v` by `Emissive_UV_Scale` (`0.01` on Altima's
arrows), carried by `AnimTrack::ScaledScroll`. `fc02_effects_vscroll_emissive_alpha_vertexcol`
has 22 programs that declare `time` and write it to no output; which pass they are is not read.

Wired in `rcs::psp2`'s `glow::vertex_clock`. It stays off where a file's programs cannot be
listed, so Omega does not switch on (its circuit builds report no plain scroll).

**Omega: checked, applies, not wired** for 14 of the 17 stems above: its circuits ship them with
the same parameter names (census of the 37 circuit models). Its programs are GCN and the clock
arithmetic is not read there. `animating_traffic_cheaper`, `fc01_emissive_simple_uscroll` and
`fc02_effects_vscroll_emissive_alpha_vertexcol` are on none of its circuit models.

`fc01_effects_vscroll_emissive_alpha` (and `_glow`) draw `start_grid_laser_da`, whose rows are
close to uniform along `v` (row means within a few levels of each other, 64x64), so their scroll
is barely visible on screen.

**Submeshes newly animated by the second wiring** (12 stems; the Zone laser pair, the unscaled
`fc02` banner and `mr_uvanim_em_alpha` were already on), counted over the 40 track models with one
copy per circuit, only submeshes whose authored rate is non-zero (counted off the parsed models;
the ground truths check the built tracks on six of these circuits, not all): Talon's Junction 117, Moa Therma
75, Altima 35, Amphiseum 17, Tech de Ra 8, Anulpha Pass 7, Sebenco Climb 4, Chenghou 2, Sol 2,
Metropia, Modesto Heights and Ubermall 1 each, the four DLC Zone circuits 1 each: 273.

**Shown moving (2026-12-21).** One frame pair per family at `--anim-seconds` 10.0 and 10.5, in the
game and with `OAG_ONLY_MATERIAL=/<stem>.rcsmaterial` so that the change is the family's own.
Control: on the build without these 12 clocks the isolated pair is pixel-identical for every stem
in the table but `mr_uvanimdiffusealphaemissive`, which already changed there (2,349 pixels, some
other track it carries, not identified); its clock shows as a different picture at the same time
(2,838 pixels at 10.0 s). Command:
`oag-game data/extracted/vita/PCSF00007 --race --mode single_race --track 'Data\art\published\<circuit>.vex' --camera-pose=<pose> --camera-fov=45 --pvs false --anim-seconds=<t> --no-hud --ticks 0 --size 960x544 --screenshot out.png`
(`--mode zone` for a Zone model). `--pvs false` because several poses are off the track.

| Family | Circuit | Pose | Between the two frames |
| --- | --- | --- | --- |
| `animating_traffic_cheaper` | `DLC1/environments/talons_junction/track` | `-200.786,-7.979,-302.677,-0.060,-0.942,0.331,0.998,-0.057,0.020` | the cars drive on |
| `outerstripeseffect` | as above | `665.107,-101.374,-387.510,-0.553,0.184,0.813,0.104,0.983,-0.152` | thin rails change brightness (faint) |
| `scanlinetext` | as above | `93.021,22.063,-307.278,0.719,-0.243,0.651,0.180,0.970,0.163` | the lettering slides |
| `cf_startbeam_glow` | as above | `-6.104,-43.724,-186.000,0.970,-0.243,0.000,0.243,0.970,0.000` | a glow moves along the thin beam (faint) |
| `mr_uvanimdiffusealphaemissive` | `DLC1/environments/Moa_Therma/track` | `-3579.319,123.337,-2010.948,-0.211,-0.976,-0.060,0.977,-0.211,-0.013` | the stripe's edge streaks move (0.04 of a tile; faint, and part of the change predates the clock) |
| `dc_hologramsigns` | as above | `-618.298,37.991,-353.561,0.877,-0.466,0.119,0.462,0.885,0.063` | the chevrons sweep |
| `dc_hologramstars` | as above | `596.480,140.546,23.592,0.384,-0.718,0.580,0.396,0.696,0.599` | the dots move (dim; best seen isolated) |
| `fc01_emissive_simple_uscroll` | as above | `-647.539,537.276,918.641,-0.915,-0.243,-0.321,-0.229,0.970,-0.080` | the beam goes from lit to dark |
| `jd_uvanim_emissivealphamultiply` | `DLC1/environments/Sebenco_Climb/track` | `-371.611,396.403,-416.000,0.970,-0.243,0.000,0.243,0.970,0.000` | the dim panel pattern shifts |
| `aimi_text` | `DLC1/environments/tech_de_ra/track` | `-543.472,127.898,-426.964,-0.651,-0.297,0.699,-0.202,0.955,0.217` | the lettering slides |
| `fc02_effects_vscroll_emissive_alpha_vertexcol` | as above | `499.504,67.071,-1631.931,0.010,-0.987,0.160,1.000,0.010,-0.002` | the floor cloud drifts (0.02 of a tile; faint) |
| `fc02_effects_uscroll_vscroll_colour_emissive_alpha`, `ScaledScroll` | `environments/altima/track` | `331.136,65.063,559.454,-0.445,-0.243,0.862,-0.111,0.970,0.215` | the triangle colours run |
| same stem, unscaled (`arrow_da2`) | `DLC1/environments/amphiseum/track`, `--camera-fov=75` | `143.671,45.425,-119.226,-0.967,-0.243,-0.077,-0.242,0.970,-0.019` | a lit band runs along the arrows |

Amphiseum's `ScaledScroll` draws of the same stem (`dc_gradient_c`, `v_scale` 0.522) were not
caught moving from any pose tried (11 pixels differ at the pose above with `arrow_da2` skipped).

`mr_uvanim_em_glow` is wired like the other two stems of its row, and barely shows: its one draw
(Anulpha Pass, 512 triangles) samples `and_powerstreak2_glow` (64 x 32), uniform along `u`, the
axis it moves, over a vertex colour of about 0.1. Frames a fraction of a second apart differ by at
most 2 grey levels of 255 on the isolated draw.

**Left still.**

- `fc15_effects_vscroll_water`: it belongs to the water reader (`rcs::psp2`'s `water`,
  [water.md](../rendering/water.md)), as do the `fc17_*` stems; not read here.
- `2uv_offset_lights` (344 submeshes, Vineta K): read, "The offset light blocks".

## The second-pair clocks (2026-12-22, `moving-textures-2048`)

The stems whose vertex program moves a coordinate other than the drawn picture's first pair.
Vertex programs read with `scripts/vita-material-clock-census.py` (every program of a stem that
declares `time` agrees; literal words resolved at the default buffer's base, [gxp.md](gxp.md),
"The literal record resolved"), fragment combines off the USSE listing. Confidence **85**: listed
arithmetic, not compared with a running original. `Uv1_Uv2.xy` is the first pair and `.zw` the
second.

| Stem | Moving | Rate per second | Fragment combine |
| --- | --- | --- | --- |
| `cf_laserrail_cap`, `cf_blimplights_anim`, `jd_landinglights` | `Texture2` at `.zw` | `v 1.0` (literal) | `D.a * E^2 + light * D^2` |
| `cf_offset_animated_lights` | `Texture2` at `.zw` | `v loops_per_sec` | as above |
| `mr_2nduvanimdiffuseemissive` | `EmissiveTexture` at `.zw` | `u U_offest_per_second1` | `D.a * E.a * E^2 + light * D^2` |
| `animlights` | `TextureGradient` at `.zw` | `u Speed` | `D^2 * G^2`, unlit, alpha `D.a` |
| `cf_chenghou_sign_2uv`, `sign_emissive_glow2uv` | `Texture1` at `.xy` | `v 0.2` (literal) | `VertexColour1 * T1^2 + light * T2^2`, `T2` at `.zw` |
| `cf_chenghou_sign` (one pair) | its own picture | `v 0.2` (literal) | `VertexColour1 * T1^2`, unlit |

`D` is the drawn picture (`Texture1` or `DiffuseTexture`), `E` the moving one, `G` the gradient.
`nr_twinblend`'s `barsUV_blendUV.z += 1.875 * time` reads on 2048's own programs what the port
inherited from HD (`psp2::twin_blend`).

Wired in `rcs::psp2`'s `pair_scroll` (the glow rides `cap_scroll`'s shader mode; `animlights`
the screen cell's), in `glow::vertex_clock` for `cf_chenghou_sign`, with no new vertex bytes:
the two-pair signs carry `VertexColour1` in the colour lane, where it interpolates as the
program's varying does (Sebenco's signs author three colours that differ inside a triangle). On a `NOVAColor`
vertex (Chenghou's one such submesh, whose `VertexColour1` is one colour) the colour lane is that
light and the tint rides the flat specular lane. `light` is each
permutation's own (ambient, `liveLighting0*`, lightmap or `NOVAColor`); the signs take the
ordinary lit path's. Modesto's sign sweeps a picture that
runs from dark brown to pale yellow along `v`, so it is dim at some times of its cycle.
`cf_chenghou_sign`'s combine is "The one-pair sign".

## The one-pair sign (2026-12-22, `lights-2048`)

`cf_chenghou_sign`, Chenghou Project (`track` and `track_reversed`, one submesh each). Every race
permutation's fragment program (`scripts/vita-usse.py disasm ... :cf_chenghou_sign.rcsmaterial`
#1, #3, #5, #12, #14, #16, #18, #20, #22, the same nine in DLC1 and the v1.04 patch; parameters
`fogColour` and `Texture1` alone) is (some take the fog visibility from another interpolant)

```text
mul.f16 pa0.xyz, pa0.xyz, pa2.xyz          ; VertexColour1.rgb * T1
mad.f16 pa2, pa0, pa2, -fogColour          ; VertexColour1 * T1 * T1 - fog
mad.f16 pa0, <visibility>, pa2, fogColour  ; then the alpha is written as 0
```

so `rgb = fog(VertexColour1 * T1^2)`: no ambient, no sun, no lightmap, and **`NOVAColor` is not
used** although one submesh carries it (the vertex programs #0 and #11 pass `VertexColour1` to
interpolant 0 and add `0.2 * time` to `Uv1.v`). Confidence **85**: listed arithmetic, no frame of
the original shows this sign. The vertex colours are cyan, `(0, 0.443, 0.443)` and `(0, 1, 1)`, so
the lettering is darker than under the generic lit reading this replaced, and the sign no longer
adds a bloom halo.

Both the DLC1 package and the v1.04 patch also ship Zone permutations of the file (#33 and up,
`zoneEffect*` and `constantAmbientColour` parameters; the patch's #33, #35, #37, #38 listed, not
reduced). No Zone model draws the sign, so they are not wired. #10 is a two-instruction pass that
writes no colour of the sign's.

**Wired:** `mesh::rcs::psp2` puts `VertexColour1` in the colour lane and draws the material unlit
on `Program::VitaTintedEmissive` with the per-vertex flag, which `shade.wesl` mode 42 reads as
"tint is `in.colour`". Tests: `psp2_material_clock_ground_truth::chenghous_one_pair_sign_is_unlit_and_tinted_by_its_vertex_colour`,
`vita_emistint_lit_path::a_per_vertex_entry_multiplies_the_picture_by_the_vertex_colour`.

**HD: checked, applies, not wired.** HD's Chenghou carries the name with `Texture1` and one
further parameter only (shader census), and draws it generically; its microcode is unread.
**Omega: checked, applies, not wired.** Omega's HD Chenghou declares `constantAmbientColour` and a
lightmap on its pixel program (shader census), whose GCN body is unread.

## The offset light blocks (2026-12-22, `lights-2048`)

`2uv_offset_lights`, Vineta K (86 submeshes a model, 344 over the base and DLC1 copies of `track`
and `track_reversed`; no other circuit). Fragment programs #1 (unlit), #3 (sun) and #5
(vertex light) of `scripts/vita-usse.py disasm ... :2uv_offset_lights`, and the lightmapped #14:

```text
E = emissivetx at the second pair; D = DiffuseTexture at the first
rgb = fog(light * D^2 + D.a * GlowTint * E^2)
```

`light` is each permutation's own (ambient, plus sun, vertex light or lightmap). `GlowTint` sits
outside the square: `(1, 0.815, 0.027)`, yellow. Every vertex program that writes a clock at all
(134 of 142; `scripts/vita-material-clock-census.py`) adds `loops_per_sec1 * time1` to the second
pair's `v`.

**`time1` is not the engine's clock, so the offset does not move.** The material table authors it
per file (`0`, `0.2525` on the base package's `track_reversed`, `1.0` on both DLC1 copies), and
neither `time1` nor `loops_per_sec1` is a string in the Vita executable, which does name `time`,
`viewProj`, `constantAmbientColour` and the other engine-written parameters (v1.04 `eboot.elf`).
HD's `EBOOT.elf` agrees: `time`'s hash (`0x906b67ba`) occurs in it and `time1`'s
(`0x7afa31cf`) does not. Confidence
**90** on the combine, **75** on the fixed offset (read by the absence of the name, not from a
running game). `loops_per_sec1` is `1.0`, so the DLC1 copies' offset is a whole tile and shows
nothing. Only the base `track_reversed` authors a visible fraction, and which copy a race loads was
not checked, so no frame verifies the offset.

**Against the original** (`2048-vita/dlc-vineta-k-speed-pad` on the compare page): the tunnel
arches carry yellow blocks in the original; ours drew them white under the generic reading and
draws them yellow now. The sky and the lit floor still differ there (unrelated).

**Wired:** `psp2::pair_scroll`'s `Glow(DiffuseAlpha)` with a tint and a fixed offset (shader mode
39). Tests: `psp2_material_clock_ground_truth::vineta_ks_light_blocks_add_their_tinted_glow_at_the_authored_offset`,
`hd_cap_scroll_lit_path::the_entrys_tint_multiplies_the_moving_picture`.

**HD: checked, applies, not wired** for the offset. HD's Vineta K ships the file with `DiffuseTexture`, `GlowTint` and the
emissive sampler, and its accumulate is already drawn
([rcsmaterial.md](rcsmaterial.md), "`Program::accumulates` read a write to `H2.w`"); whether its
vertex program offsets the second set is not read, and HD's glow is still sampled at the first.
**Omega: checked, applies, not wired.** Same sampler and uniform names (shader census); it draws
generically and its GCN programs are unread.

## The waterfall (2026-12-22, `moving-textures-2048`)

`mr_waterfall` moves three pictures, each at its own authored pair of rates (confidence 85):

| Picture | Coordinate | Rates (Ubermall) |
| --- | --- | --- |
| `Diffuse` | `Uv1_Uv3.xy` | `Diffuse_*_offest_per_second`: `0, 0.06826` |
| `Emissive` | `Uv1_Uv3.zw` | `Emissive_*_offest_per_second1`: `0, 0.108` |
| `Alpha_decal` | `Uv4` | `Alpha_*_offest_per_second2`: `0.026, 0` |

The fragment output is `light * Diffuse^2 + Emissive.a`, alpha `Alpha_decal.a`. (Mode 48 took its coverage from
the diffuse's alpha until 2026-12-23; it now takes `Alpha_decal.a`.) The `Diffuse`
rides the vertex clock; the other two are shader mode 48 (`psp2::fragment_clock`), on the existing
lanes. `Uv1_Uv3` is `0x6de8d5b2`, `Uv4` is `0x3218e073`.

**What moves on screen.** Frame pairs with the material isolated
(`OAG_ONLY_MATERIAL=/<stem>.rcsmaterial`), against the build without the clocks, on which every
pair is identical: the laser-rail rings on Sebenco Climb and Sol 2 light and fade, Chenghou's
landing lamp pulses, Metropia's blimp lamps change colour, Vineta K's `HOTEL` letters pulse,
Ubermall's banner and waterfall slide, Amphiseum's pad slots shift, and Chenghou's `build` sign
lights letter by letter. In the full scene Modesto's sign sweeps and Sebenco's turns yellow as its
stripe passes (`--anim-seconds` 14.35 against 12.5). An isolated sign clips to white, so judge a
sign's colour in the full scene. No frame of the original was compared.

**Omega: checked, applies, not wired.** Its HD circuits ship all of these stems with the same
sampler names (shader census of the Omega circuit models); all but `nr_twinblend` (claimed by
`twin_blend`) draw generically there, and its GCN programs, so their rates, are unread.

## The magstrip wave (2026-12-21, `fragment-clocked-2048`)

`mageffect08` (115 submeshes), `mageffect08_floor` (4, Talon's Junction) and `mageffect_modded` (3,
Ubermall and Chenghou) declare HD's magstrip inputs under the same hashes (`Emiss_Mask`
`0x1202d8df`, `Wave` `0x85c9fd48`, `UVScale` `0x220cf0e6`, `time`). Read with
`scripts/vita-usse.py disasm` (Chenghou `mageffect08` #3, Talon's Junction `mageffect08_floor` #3,
Ubermall `mageffect_modded` #1, #3 and #5), confidence **90** for the dodge and **85** for
`_modded` (the constant tint is a literal read through the literal table, "The literal record
resolved" in [gxp.md](gxp.md)). No frame of the original compared.

```text
wave coordinate  uv * UVScale + time            ; both axes
e = Emiss_Mask(uv)^2,  w = Wave(coord)^2        ; both squared in the program, `a` is the raw alpha
mageffect08, _floor    glow = e / (1 - mix(e, w, a) * Colour)
mageffect_modded       glow = e + mix(e, w * (1, 1, 0), a)
colour += glow                                  ; after the light, before the fog
```

This is HD's `mag_wave` with both pictures squared (`mesh::rcs::mag_wave`), so it rides the same
shader branch; `mesh::rcs::psp2::magstrip` sets the glow entry's second lane to the combine. Since
2026-12-26 HD's two taps are sRGB-decoded on fetch too ([rcsmaterial.md](rcsmaterial.md), "The magstrip
taps are decoded on fetch"), so ours' decode stands for both and HD's dodge and `mageffect08`'s here draw
the same. The
denominator floor and the clamp to 1 are HD's (**chosen, not measured**; the Vita output is
8 bits). With `Colour` near 1 and the wave mostly bright, parts of a strip sit saturated and only
the darker parts visibly sweep.

**Omega: checked, differs, wired** (2026-12-23). `gcn_dump` of the circuits' own
`mageffect08` programs: the same coordinate (`uv * UVScale + time`, both axes) and
`mix(e, w, e.a)` with no squaring (the sampler decodes), then
`d = e / max(1 - m * Colour, 0.75 * e, 0.0001)`, so `d <= 4/3`; confidence 85. Two differences
from 2048:

- `mageffect_modded` compiles to **the same dodge** with its own `Colour`, not 2048's additive
  `(1, 1, 0)` law.
- Chenghou Project's `materials_dlc/mageffect08` compile has **no `0.75 * e` floor** (93
  instructions against 97): `max(1 - m * Colour, 0.0001)`. We read the floor off each program
  (`oag_rcs::gcn::magstrip_floor`) and cap the unfloored one at the same 4/3 (chosen, not
  measured).

Census of the Omega circuit models: `mageffect08` on Metropia, Moa Therma and, reversed,
Chenghou, Amphiseum and Modesto Heights; `mageffect_modded` on Chenghou and Ubermall; **no
submesh uses `mageffect08_floor`** (Talon's Junction ships only `Mageffect08_Displacement*` and
`mageffectloop`, both unread and drawn still).

**Omega test.** `omega_material_clock_ground_truth` (the five `*_magstrips_*` tests); dropping
the PS4 arm of the planner turns all five red.

**Omega frames** (10.0 and 10.5 s, `--pvs false --no-hud`): Moa Therma,
`--camera-pose=-330,5,500,0.98,-0.2,-0.02,0.2,0.98,0 --camera-fov=60`, lanes and rails light and
move (72,438 pixels differ, 7,768 before); Ubermall, `230,165,-221.9,1,0,0,0,1,0`, the lattice
bands pulse. No shadPS4 frame compared.

**Test.** `psp2_material_clock_ground_truth::{moa_thermas_magstrip_dodges_with_the_squared_wave,
talons_junctions_floor_magstrip_dodges_as_the_plain_one_does,
ubermalls_modded_magstrip_adds_the_tinted_wave}`; dropping the role from the vertex build turns
all three red.

**Frames** (`--race --mode single_race --pvs false --camera-fov=60 --no-hud --ticks 0`,
`OAG_ONLY_MATERIAL=<stem>` for the isolated ones): Moa Therma,
`--camera-pose=-60,6,472,-0.827,-0.444,-0.344,0,1,0` at 10.0 and 10.5 s, the wall strip on the left
goes from dark to lit (3,171 pixels differ; 60 without the planner, distant other motion); Talon's
Junction floor, `-306.7,69,189.8,0,-0.832,-0.555,0,1,0` at 10.0 and 10.5 s (up to 96 of 255
levels move); Ubermall, `278,128,-187.5,-0.98,0,0.198,0,1,0` at 10.0 and 10.5 s (up to 207). With
the planner removed, both are pixel-identical at 10.0, 10.1 and 10.6 s, so the motion is the wave,
and it repeats every second (0.0, 1.0 and 10.0 s match to rounding).
Coverage: all 209 magstrip draws of the 40 track and Zone models bind (201 `mageffect08`, 4
`_floor`, 4 `_modded`).

**The green plates of `talons-junction/lap-33` are this strip** (2026-12-25, confidence 90). The stored pair draws them pale
because of the phase, not a missing term: program #16 is the dodge above with `Colour` `0 0.861 0.127`, and the plates are lit
for part of each second (of ten renders 0.1 s apart from `--world-clock-offset 73.625`, four show green, one faintly). At
offset 73.075 (the pair's recorded offset less 0.55 s, about what its race-clock read trails the grab by) ours draws the
original's green and the frame RMSE falls from 0.098 to 0.084. Shifting the world clock by that lag in `scripts/tour_rerender.py` was measured over seven places
(talons-junction, moa-therma, chenghou-project) and is mixed (two better, two worse, three unchanged), so the pair's
world clock is good to no better than the period of a 1 s effect.

## The scrolling glow (2026-12-21, `fragment-clocked-2048`)

`scroller_glow_v3` and `_v4` (52 submeshes, Talon's Junction, DLC2). Fragment programs #1 (unlit) and
#3 (sun) of each read with `scripts/vita-usse.py disasm`, confidence **85**: listed arithmetic, no
frame of the original compared. Which sampler each dependent `smp` takes is the table at `+0x84`
([gxp.md](gxp.md), "Container 19 and the dependent-sampler table"); `Multiply` is prefetched at the
static coordinate.

```text
B = BaseColour(Streak * (0.1 * u + time * U_offest_per_second), v + time * V_offest_per_second)^2
M = Multiply(uv)^2
_v4   c = M * B
_v3   H = Hexagon(uv * (UTileValue, VTileValue));  c = M * H.a * (1 - (1 - H^2) * (1 - B))
colour = c * (light + 2), then the fog
```

**It is the colour picture that moves**, not `Multiply` (an earlier reading of this page said the
multiply sampler). The `0.1` and `2` are literals. Wired as `Surface::ScrollerGlow`
(`mesh::rcs::psp2::fragment_clock`, `Program` mode 45 in `shade.wesl`).

**Omega: ported** (2026-12-23). `gcn_dump` of Talon's Junction `scroller_glow_v4` and `_v3`
(`data02`): the same scroll (`Streak * (0.1 u + U * time)`, `v + V * time`) and the same combines
(`_v3` multiplies by `M * Hexagon.a` and screens the hexagons over the streak), unsquared because
the sampler decodes; confidence 80. Shader mode 45 draws it unchanged.
`omega_material_clock_ground_truth::talons_junctions_glows_scroll_their_colour_both_ways_round`
goes red without the planner arm. Omega frames at 10.0 and 10.5 s: `_v3` at
`792.7,129.7,-288,0,-0.707,-0.707,0,1,0`, the mast caps go blue to cyan; `_v4` at
`-557,182,-100,0,-0.707,0.707,0,1,0`, the cap goes blue to white.

**Test.** `psp2_material_clock_ground_truth::talons_junctions_v{3_glow_scrolls_its_colour_under_the_hexagons,4_glow_scrolls_its_colour}`;
removing `scroller` from the planner turns both red.

**Frames** (10.0 s against 10.5 s, `--pvs false --camera-fov=60`, `OAG_ONLY_MATERIAL=<stem>`):
Talon's Junction, `scroller_glow_v3` at `--camera-pose=792.7,129.7,-288,0,-0.707,-0.707,0,1,0` goes
from blue to cyan; `_v4` at `-501.4,54,-700,0,0,-1,0,1,0` dims from bright to dark orange and at
`-557,182,-100,0,-0.707,0.707,0,1,0` goes from blue to white.

## The scanline billboards (2026-12-21, `fragment-clocked-2048`)

`scanlinebillboard` (Talon's Junction, Tech de Ra), `_alphaboost` and `_desaturate` (Tech de Ra).
Fragment program #1 of each, `scripts/vita-usse.py disasm`, confidence **85**. **It is HD's
`scanlinebillboard` shape term for term** (`mesh::rcs::holo_billboard`, "the fourth shape"), with
the taps squared:

```text
A     = smoke(uv * SmokeScale)
base  = D^2 * cell(u, v * ScanlineScale - time * ScanlineRate)^2        ; D the advert
B     = smoke(uv * SmokeScale + time * SmokeRate + (0, A.g^2))^2
colour = fog(overlay(base, B) * EmissiveMult)                           ; unlit
alpha = A.b^2 (+ Alphaboost)
_desaturate: D^2 is mix(D.r^2, D^2, Desaturate)
```

So it takes HD's role, table pair, shader (`holo.wesl`, whose decode squares on 2048) and
coordinate pairs; only the planner is new (`mesh::rcs::psp2::fragment_clock`). The draws blend,
`ONE`/`ONE` for `scanlinebillboard` and `_desaturate` (HD's pair, inherited by name,
`lineage_blend`), alpha-over for `_alphaboost` (chosen). Dim adverts are the law: a `base` under
0.5 is `2 * base * B`.

**Omega: checked, applies, not wired.** `gcn_dump` of Tech de Ra `scanlinebillboard_2` (`data02`)
declares the same uniforms and samplers and ends in the same overlay select; not traced term by
term.

**Test.** `psp2_material_clock_ground_truth::{talons_junctions_billboards_run_hds_scanline_program,
tech_de_ras_boosted_and_desaturated_billboards_bind}`; dropping `billboard` from the planner turns
both red.

**Frames** (`--pvs false --camera-fov=60`): Talon's Junction,
`--camera-pose=429.7,-70.6,530,0.047,0,0.999,0,1,0`, 10.0 against 10.5 s: scanlines and smoke
drift over an orange advert. Without the planner the panel is a washed-out, still sheet.
**Open:** no frame of the `_alphaboost` or `_desaturate` boards on their own; the isolated poses
tried were black. No original frame compared.

## The crowd (2026-12-21, `fragment-clocked-2048`)

`fc08_Effects_Crowd` (98 submeshes). Fragment programs #1 (unlit) and #3 (sun) read with
`scripts/vita-usse.py disasm`, confidence **90**:

```text
n      = throngNoiseMap(uv * lodScale + 0.05 * time).g^2
sheet  = DiffuseMap(uv + n * noiseScale)        ; kill where sheet.a < 0.5
colour = fog((ambient + sun * sat(N.L)) * sheet^2)
alpha  = sheet.a
```

This is HD's `nr_crowd_bustle` shift (`Surface::CrowdBustle`), so it rides that mode with no new
shader; `0.05` is the program's literal. The shift is small (`noiseScale` 0.007, about a pixel a
sprite at 1080p distances). The cutout is the sheet's own alpha: before this the draws tested the
red lane and the figures were holed. The stands also bob on their node tracks, which were already
playing.

**Omega: ported** (2026-12-23; the alpha lane there is already on). `gcn_dump` of the circuits'
`fc08_Effects_Crowd` and `NR_crowd_bustle` pixel programs: `n = noise(uv * lodScale +
0.05 * time).g`, the sheet at `uv + n * noiseScale`, discard at alpha `<= 0.5`, no squaring;
confidence 85. The `_normal` compiles (and Amphiseum's plain file) sample their normal map at the
same shifted coordinate, so their noise is bound fifth. Omega tests:
`omega_material_clock_ground_truth::{the_2048_circuits_crowds_bustle_on_the_clock,
the_hd_circuits_crowds_bustle_on_the_clock,
the_hd_circuits_normal_mapped_crowds_read_their_noise_fifth}`, all red without the planner arm.
Omega frames at 10.0 and 10.5 s: Anulpha Pass,
`316.7,30,-135,0,-0.12,0.99,0,0.99,0.12` (54,685 pixels differ, none before) and Amphiseum,
`169,40,-820,0,0,-1,0,1,0` (9,698, none before). At player size the motion is a subtle jitter
of each figure. Altima's stand sits on a moving platform, so it was checked with a temporary
build that advances only the crowd's clock by 0.5 s at one `--anim-seconds`: 2,890 pixels differ
at the figures' edges.

**Test.** `psp2_material_clock_ground_truth::{altimas_crowd_bustles_on_the_clock,
the_crowd_cuts_out_by_its_own_alpha, the_sampled_weapon_rings_and_glow_tube_cover_by_their_own_alpha}`;
dropping the new arms of `vita_alpha_lane_slots` turns the last two red.

**Frames** (`OAG_ONLY_MATERIAL=fc08_effects_crowd`, Altima, `--camera-fov=45 --pvs false`,
`--camera-pose=-173.09,333.1,606.25,-0.977,0,-0.215,0,1,0`, 10.0 and 10.5 s): whole figures where
the control build (planner and alpha arms off) shows holes; at one instant the shift alone differs
from that build in up to 140 of 255 levels on single pixels. No original frame compared.

## The flags cover by their own alpha (2026-12-21, `flag-blend-2048`)

**The defect.** Park's flags (state word 61, blended) drew as flat translucent yellow and red panels: the surface
read the red lane of the sheet, as the census below recorded for this family ("output alpha not the sampler-0 copy").

**The programs** (confidence 90, `scripts/vita-usse.py disasm` of every fragment program of Park's copy; the reader
proves the shape over all 6 files of the family). The flipbook computes its own coordinates, so no texel of the
sheet is prefetched: each colour permutation `smp`s the sheet (`smp2d.f16.f32 r0.x` or `paN.x`) and ends
`pck.f16.f16 pa0.---w, <that result>.---w`, with no write to the lane in between. The same lane is copied as
in "A blended surface covers by its own output alpha", from a sample instead of a fragment input.
`oag_rcs::gxp::output_alpha::output_alpha_sampler_dependent` reads it, and `vita_alpha_lane_slots` takes it for
the flipbook and the five more families it reads the same way (`fc08_effects_crowd` 6 of 6 files,
`hd_bombfire_bloomring` 2, `hd_leachbeam_bloomring` 2, `hd_missile_explosion_lightrays_glow` 2, `cf_glow_tube` 1;
`psp2_sampler_use_ground_truth` pins the six). The crowd is alpha-tested, not blended, and takes the lane for the
same reason ("The crowd"). The five were not viewed one by one: the lane is the program's own output, and the
solid-picture guard still holds a blended one with no inherited equation.

**What draws.** At `--camera-pose 600,38,-2790,0,0,1,0,1,0 --camera-fov 30`, ticks 190 and 196, the panels are now
flags cut out by their alpha, rippling frame to frame. They are soft at that range because each sheet is 256 by 256,
so a cell is 51 px. No original frame was obtained: Vita3K froze on the intro movie on three boots at a load average
of about 35.

**Omega: ported.** Omega's builder gives every material the alpha lane already ([omega-status.md](omega-status.md),
"The alpha lane"), so nothing in it changed; the test below holds its Park flags (alpha-tested there, on one shared
`flags.gnf`) on that lane, and its Park at the same
pose draws cut-out flags, each showing the whole sheet because its flipbook is unwired ("The flipbook"). Its GCN
programs are not read here.

**Test.** `psp2_twin_blend_ground_truth::parks_flags_cover_by_their_own_alpha` (dropping the flipbook arm of
`vita_alpha_lane_slots` turns it red: 0 of 114 Feisar flag vertices on the alpha lane).

## The pixelated surfaces (2026-12-21, `zone-pixelated-2048`)

`zonefc09_Pixelated` and `zonefc09_PixelatedRacification`
(altima, arena, cathedral, mall, sol, subway; racification on arena and subway) are the Zone
circuits' checkerboard panels. Read off the programs with `scripts/vita-usse.py disasm
<data2.psarc>:zonefc09_pixelated <n>`, `#1` (unlit) and `#3` (sun), confidence 90; the
racification twin's `#1` is word for word the same and reads `Zone_Colour7` for
`Zone_Colour1`:

```text
painted = mix(Zone_Background, tex.rgb^2 * Zone_ColourK, tex.a)
colour  = painted * (ambient + sun * sat(N.L)) + tex.a * Zone_ColourK * Zone_ColourK_Emissive
          then the fog lerp
```

`tex` is `Zone_PixelatedTexture`, the material's own `zone_pixelpattern_01.gxt` (the name is in no
`eboot` string, so the engine does not replace it). The vertex program passes `UV` through and no
program of either material reads a time, `ZoneEQ_*` or visualiser uniform: **nothing scrolls and
the music does not drive it**. What moves it is the stage: the engine fills the parameters
(`Render_RegisterEngineParams` `0x8101d068`, slots `0x45` `Zone_Colour1`, `0x50`
`Zone_Colour1_Emissive`, `0x5a` `Zone_Background`) from `FUN_8101a56e`. `Zone_ColourK` is the
cross-faded stage colour the flat surfaces already read; `Zone_Background` (getter `0x81046166`,
confidence 90) is the showing stage's record `+0x240` with no cross-fade, the offset
`Environment_RegisterStageSchema` registers `Background.Diffuse Colour` at (`0x8104b5f6`,
`0x8104bc3a`; confidence 85). Which of our two stage indices `0x816c6bac` is (`blend.current`,
the reading [zone-equaliser.md](../ghidra/functions/vita-2048-eu-v104/zone-equaliser.md) takes,
or `wavefront.previous`, as the cross-fade weights suggest) is **not verified**; the two differ
only during a fade.

Before this they drew as a flat `Zone_Colour1` slab (`zone_colour_slot` matched), with no
texture and no background: a white panel on Altima. Now `oag_mesh` tags their vertices
`ZONE_PIXEL_ALPHA + k` and `shade.wesl` evaluates the law
(`a_2048_pixelated_surface_lerps_the_background_to_the_squared_texel_by_alpha`,
`arenas_zone_model_tags_both_pixelated_variants_with_their_colour_slot`). No original Zone frame
was compared. In a player's view it shows as the ceiling panels on Subway (chase camera,
ticks 700 and 1100); ten Altima and six Sol ticks showed little or nothing. The lit programs that add `DiffuseVertexLight*` and `NOVAColor` are not evaluated.

**Omega: checked, applies, not wired.** `data/environments2048/*/trackzone.rcsmodel` carries the
same materials, texture and parameters (altima read); Omega's GCN programs were not read, and our
loader tags Vita models only.

## Not read

- **Bytecode of the glow layer.** How a Zone colour, the light and the emissive scalar
  combine is not read (`fc01_dummy`'s output is read, above).
- **The fragment-clocked families** in the table above, `mageffect*` excepted ("The magstrip
  wave"), `scroller_glow` ("The scrolling glow") and `scanlinebillboard` ("The scanline
  billboards").
- **The name of `mt_uvanim_diffuse_emissive3tokey`'s uniform** `0xef18f362`.
  (`0x87d769dc` and `0x2481ef75` are `U_offest_per_second` and `V_offest_per_second`.)

## Why a 2048 floor reads white (2026-10-05, fix-2048-particles-floor)

Two causes, found by dropping materials from the build (a temporary needle on the material name, not kept)
and by drawing unlit.

- **Altima: the white floor is `track_a_glass_etched`.** Dropping materials whose name or texture contains
  `glass_etched` (`fc01_emissive_alpha_emistint` 402 triangles, `fc12_phong_alpha_emistint_spectint_specpow`
  260, technique `tracksurface:*`) removes it and shows the rock below. `psp2::build_planned` leaves
  `blend: None` on every draw, so a glass floor whose material names `Alpha` draws opaque. Drawing the
  blend is the queued transparent-materials lane, not this one; no blend rule was invented here.
- **Tower: the lit sum saturates.** Drawn unlit, tower's floor is a grey panelled texture; lit, it is
  peach, so the term is the light. Altima's authored rig is sun diffuse `2.0 1.8 1.7` over ambient
  `0.15 0.25 0.38`, the file also authors `Lighting.ExposureScale 0.4`, `ExposureMax 12`, `BloomFactor 0.3`,
  `BloomGate 0.3`, none read by this port, and the registrar's field addresses have no readable consumer
  by absolute xref (Vita `movw/movt`). Scaling the sun to 0.2 or 0 still left the floor pale, so the sun
  alone is not the whole of it.
- **Not the merged `mag_wave` dodge:** tower at tick 3640 is byte-identical on main and in the render from
  before that merge (`cmp`), so the white predates it and 2048 is untouched by it.
- **Vita lightmaps are bindable and unbound.** `Material::lightmap` is `None` on every Vita material, but the
  sampler table now carries the `lightmap` hash (`0x37b5db58`, HD's) with an `lmaps/*-lmap.gxt` path: 36
  atlases on Altima, and the atlas is mostly white with dark patches. Binding them changed no pixel of the
  floor (the floor submeshes declare no `lightmapUV`), so it was not shipped. Next step.
- **Nova prelit and `NO_SUN` on lightmapped draws** (Omega's combination) changed nothing either; the
  `no_sun` bit only feeds `emissive` in `mesh.wgsl`.

*2026-11-19:* the `fc16_phong_alphaspec_normal_emissive` and `fc18` lightmapped programs are read
([gxp.md](gxp.md), "`fc16_phong_alphaspec_normal_emissive` adds its emissive map"): `scale * lm +
bias + diffuse * (1 - s.w) * lm.a * sat(N.L) + s.w * sat(R.L) * lm^2`, times `D^2`, plus `E^2` (fc16
only), plus `liveLighting0specular * D.a * lm.a * sat(R.L)^SpecPower` (times `SpecTint` on fc18).
The emissive add is wired; the specular and the `s.w` term are not (which light the engine binds as
`liveLighting0` is not traced).

**Next (superseded in part, above):** read the Vita `fc16_phong_alphaspec_normal_emissive` and `fc18` fragment programs (the GXP
instruction set is unread) for how sun, ambient and the exposure keys combine; the Vita3K reference frames
in `data/reference/2048-hud/` are other circuits, so a same-circuit capture of Altima or Tower is needed to
compare.

## Altima's floor, Tower's floor, and what was not found (2026-10-05, `omega-2048-materials`)

- **Altima: `track_a_glass_etched` is a texture, not a material, and the white floor no longer reproduces.**
  No Vita header names `etched`; the two materials the floor draws with are `fc01_emissive_alpha_emistint`
  (79 blended materials in the base package) and `fc12_phong_alpha_emistint_spectint_specpow` (6), both state
  mode 1 (blended). Before `transparent-floors` routed mode 1 they drew opaque, which is the blown-white sheet the
  previous section describes; at tick 300 and 600 on current main Altima's floor is grey panelling with the
  bright pads as glow decals. The blend those two
  use is alpha-over, **chosen**: neither name is in HD, so nothing is inherited.
- **Tower: not solved.** Its floor is still peach where drawn unlit it is grey. Re-read this pass: the file authors
  `Lighting.ExposureScale 0.4`, `ExposureMax 12` and `ExposureSpeed` (strings `0x81508818`, `0x81508830`,
  `0x81508848`) and no consumer was located, so how the exposure enters the lit sum is unread. Omega's tone map
  ([tonemap.md](../ghidra/functions/ps4-omega-eu/tonemap.md)) is a different, adaptive cubic and was **not**
  assumed to apply. A second Omega shader (`0x01968180`, `ExposureMin`/`Max` clamping `m_cExposure / max(L,
  0.001)`, referenced by no Omega code) has the shape of this triple, a hypothesis below 50 and not applied.
  No term was scaled on a guess, so Tower is unchanged.
- **Fragment-program blend in the executable:** [fragment-programs.md](../ghidra/functions/vita-2048-eu-v104/fragment-programs.md).

## The etched glass floor: `fc01_emissive_Alpha_EmisTint` is an unlit tint of its own picture (2026-12-07, `ec-glass`)

**Claim (from play):** Empire Climb's transparent glass floors draw white where the original draws blue/teal.

- **Which draws.** Tower's `track.rcsmodel` draws its glass floor with `fc01_emissive_Alpha_EmisTint` (texture
  `objectlibrary/textures/track_a_glass_etched.gxt`, state mode 1 blended): 7 material instances, about 900
  triangles, e.g. the ramp at x 274..1021, y 6..134, z 1505..1855 and the spire at y 1300..1380. Pose
  `--pose 330,28,1640,0` looks down it.
- **The authored tint.** Each instance authors `emisiveTint` (`0x7e05dea4`, `~crc32("emisiveTint")`, the name as the
  file spells it): `(0.459, 1, 1)` on the floor instances, `(1, 1, 1)` on one (material 1290). Confidence 95
  (read off the decoded headers by the ground-truth test).
- **The program.** The family's fragment programs (`vita-usse.py disasm`, `data.psarc` entries #1, #3, #5, ...,
  five instructions, parameters `emisiveTint`, `fogColour`, sampler `DiffuseAlphaMap`) read:

  ```text
  mul.f16 pa0.xyz, emisiveTint.xyz, texel.xyz      ; tint * D
  mad.f16 r0, pa0, texel, -fogColour               ; tint * D * D - fog
  mad.f16 pa0, pa0.wwww, r0, fogColour             ; fog + f * (tint * D^2 - fog)
  pck     pa0.w, texel.w                           ; alpha = D.a
  ```

  **`rgb = fog(emisiveTint * D^2)`, `a = D.a`: no ambient, no sun, no lightmap, no vertex light**, and the tint
  multiplies **outside** the square. Confidence 85 (the listing is five instructions, the fog interpolant's
  position is read by analogy with `fc01_emissive_simple`). Before this the family took the generic lit reading
  (the tint ignored, the road's warm light on a white etched picture, which is the white floor the player saw).
- **Implementation.** `psp2::vita_slots::vita_emistint_slots` gives each instance a glow-table row of
  `PROGRAM_VITA_TINTED_EMISSIVE` (42) carrying its tint, and `is_vita_unlit_emissive` takes it off the ambient and
  sun terms; `shade.wesl` multiplies `surface_linear` by the row's tint. The tint stays linear and unsquared, like
  every other 2048 emissive tint here. Program codes above 31 share bit 31 of the circuit's `program_codes` mask, so the shader tests mode 42 with `program_high` (the first wiring tested it with `program_in` and the multiplier never fired in a circuit). Measured on `2048-vita/empire-climb`'s far ramp (x385-470, y143-165, mean R/G/B): original 52.4/60.8/60.0, ours before 87.7/76.0/68.9, after 49.4/58.4/56.8; the blend stays alpha-over (additive 64.4/72.9/70.8 and opaque 55.9/71.9/70.4 are further off). The law comes from one shared `objectlibrary` file, so it applies to every
  circuit that uses the family (Park, Sol, Bridge, Arena, Mall, Tower, Square, Cathedral, Subway, Altima).
- **Omega: checked, applies in name, not wired.** Omega re-ships the file (tower 38 draws) with the same
  `emisiveTint` uniform, but its pixel program also declares `constantAmbientColour`, `liveLighting0diffuse` and
  a lightmap sampler (shader census `450e98e866afa3b8`), so its combine is a lit one and the GCN body is unread.
  `vita_emistint_slots` returns nothing on PS4. Ground truth:
  `crates/mesh/tests/psp2_decal_lerp_ground_truth.rs`.

## `fc07_blend_vertred_lambert_2diff`: the second picture is read (2026-11-18, `w2048-fc07`)

The family binds `DiffuseMap` and `DiffuseMap01` (the "picture is the sampler named `DiffuseMap`"
rule above takes the first; the second was unread) and mixes them by `VertexColour1.r` before the
light: `albedo = mix(D0^2, D1^2, VertexColour1.r)`, then the family's vertex-lit or lightmapped sum,
then the fog. Confidence 90, with the operand listings, the nine copies and the frame of the
original in [gxp.md](gxp.md) ("`fc07_blend_vertred_lambert_2diff` mixes two pictures by the vertex
red"). Wired for Vita circuits; eight circuits carry it (Altima's rock faces and gravel shore, Park's
whole ground). `fc14_blend_vertred_phong` binds the same two samplers; its programs are not read.
**Omega: checked, applies, not wired** (its GCN program reads the same two textures and the same
weight; the circuits mostly use the re-authored `_new` and `2diffnormal` variants, whose programs are unread).

## Vertex-lit and lightmapped combines (2026-10-31, `2048-track-lighting`)

**Method.** Vita3K caches the SPIR-V it translates each program to under the SHA-256 of the GXP
container (`~/.cache/Vita3K/shaders/<title>/eboot.bin/vk13-<sha>.spv`), so hashing every container
`scripts/vita-gxp.py` finds (`patch-v104/eboot.elf`, `data.psarc`, `dlc1.psarc`, `data1.psarc`)
names the translation of a program a race actually ran: 940 of 984 cached programs matched. The
SPIR-V was walked symbolically over its half-register files (the same walker as the exposure read,
with `FMax`'s second argument kept). Vita3K is a behaviour oracle only; the formulas below are
written by hand. Conf. in brackets.

**The lightmapped family** (every program that declares `lightmap`: 123 of 473 cached fragment
programs; all take `novaScaleBiasPower`, `liveLighting0diffuse`, `liveLighting0direction`,
`fogColour`, and **none declares `constantAmbientColour`**) [90]. For `fc06_lambert_simple` +
`DiffuseMap` + `lightmap` (sha `efaebb76...`):

```text
N      = normalize(interpolated normal)
L      = lightmap texel (rgba, raw, no decode)
prelit = L.rgb * scale + bias + sunDiffuse * max(0, N . liveLighting0direction) * L.a
rgb    = mix(fogColour, prelit * D*D, fogVisibility)        D = DiffuseMap texel
```

`(scale, bias)` are the first two lanes of `novaScaleBiasPower`; **the third lane (power) is read by
no instruction**, unlike Omega's, whose GCN applies `pow(lightmap, power)`
([lightmap-prelit.md](../ghidra/functions/ps4-omega-eu/lightmap-prelit.md)). So the combine is
Omega's law with the power fixed at 1: *ported*, with the Omega-only power left out. The lightmap's
alpha is the sun mask, as on HD and Omega.

**The vertex-lit family** (a submesh whose vertex declaration carries `NOVAColor`, no lightmap; the
variants `fc06_lambert_simple` `45dd7539...` and its vertex program `e0625aba...`) [88]. The vertex
program writes `rgb = NOVAColor.rgb * scale + bias` and `a = NOVAColor.a` as varyings (no power, no
log/exp), and the fragment program computes `(sunDiffuse * max(0, N . dir) * a + rgb) * D*D`,
fogged. No constant ambient either. The attribute name is proved: `~crc32("NOVAColor") =
0x1aaf7631`, a four-byte attribute `rcsmodel_decl_ground_truth.rs` had counted as unnamed (type `0x44`,
four unsigned normalised bytes, at stride offset 0x14 on Vineta K's 24-byte layout).

**The ambient family** (`constantAmbientColour`, no lightmap, no `NOVAColor`; `2a9a18e3...`):
`(ambient + sunDiffuse * max(0, N . dir)) * D*D`, fogged. This is what ours drew everywhere.

**Two reader bugs this turned up** (both fixed here):

1. `Material::lightmap` was hard-coded `None` on the Vita, so no atlas was ever bound
   (no `lightmap atlas(es) bound` report line at all on Vineta K, though its floor materials name
   `nova_mesh_combine_track_N-lmap.gxt`). It is now the sampler table's
   `LIGHTMAP_SAMPLER` entry: 20 atlases bound on Vineta K.
2. `SubMesh::lightmap_texcoords` filtered on the PS4's half type (`1`), so no Vita submesh ever
   yielded a lightmap coordinate; the Vita's half type is `8`. Fixed (`half_type`).

**What changed in the picture** (ours only, three 2048 race pairs at 960x544, `--hold-exposure
1.15`; boxes `x0,y0,x1,y1`):

| Region | Original | Before | After |
| --- | --- | --- | --- |
| Vineta K floor `(0,330,960,544)` | 32/38/43 | 29/28/28 | 24/23/22 |
| Vineta K right wall `(600,140,960,330)` | 69/55/50 | 56/43/44 | 46/36/33 |
| Empire Climb road `(150,250,800,544)` | 141/111/88 | 116/99/84 | 111/92/73 |
| Mall, mean grey distance (lower is nearer) | - | 25.92 | 23.51 |
| Vineta K, mean grey distance | - | 23.29 | 20.64 |
| Empire Climb, mean grey distance | - | 32.16 | 25.94 |

The wall's large baked roof shadow now appears (it was absent: the atlas was unbound). The mean
grey distance to the original fell on all three pairs, the colour targets (floor B-R >= +8, road
R >= 130) were **not** met: ours is now darker than the original. Left over, none of it read yet:
the floor's blue panels are an **emissive** layer (`diffuse_normal_specular_emmissive`: `DiffuseMap`,
`EmissiveMap`, `lightmap`) that ours does not draw on this family; `Lighting.Exposure*`/`BloomFactor`
act on the composite only; the floor's own normal map and `shadowMap`/`occlusionMap` terms.

**The marker's tests sit inside its range (`2048-stipple`).** `sun_mask` is interpolated, so the
`>= 2` and `< 0` tests moved to `>= 1.5` and `< -0.5` in `shade.wesl`: a vertex-lit surface
occluded to within a byte of `2.0` flipped between the two readings pixel by pixel and drew the
sun at full strength (Altima's banners, shore and cliffs, Park's signs;
`crates/mesh-render/tests/psp2_nova_sun_mask_smooth.rs`, `docs/rendering/water.md` Open 4a). Omega:
pixel-identical on Altima, since the `2 + mask` marker is set by the Vita reader only.

**Against Omega:** the lightmapped law is *ported* (shared `with_nova_prelit` path, power held at
1 for 2048). The vertex-lit `NOVAColor` family is wired for 2048 only (`slots`: `sun_mask >= 2`
marker in `shade.wesl`); Omega's `NOVAColor` variant stays *checked, applies, not wired* (its
declaration reader differs, type nibble `11` is the PS4 colour, and the 2048 filter excludes it).

## Anulpha Pass's alpha-lit families (2026-11-14, `anulpha-tone`)

`reversed_diffuse_specular_normal`, `cf_chevron_pulse` and `cf_chevron_pulse_time` (Anulpha Pass
only) multiply the light by the albedo's **alpha** and tint the specular with its squared RGB
(`mul.f16 light, pa6.www`; `sa_spec * T.rgb * T.rgb * pow`), HD's `slots::LIT_ALPHA` law, read on
the USSE and wired with Omega (**ported**; listings, Omega's GCN and the before/after regions in
[`hd-track-tone.md`](../rendering/hd-track-tone.md#2048-and-omega-2026-11-14-anulpha-tone)). The
chevron's unlit `max(E^2, Colour * mix(E^2, W^2, E.a))` emissive is drawn with `Colour` held at
zero (chosen, its live value unread), and the centre lane `cf_centre_plasma_pulse` adds
`Normal_EmissMask.a * W^2` after its colour-lit light (#16 words 21 and 30).

## The emissive add of the `*_emmissive_alpha` family (2026-10-31, `2048-floor-emissive`)

**The lane's premise was off by one name.** The floor panels of Vineta K are not the
`diffuse_normal_specular_emmissive` programs with an `EmissiveMap`, and not the lightmapped
`diffuse_normal_specular` floor (`ds_floorplain_*`, which declares no emissive input at all). They are
`diffuse_normal_specular_emmissive_alpha` (`ds_wall_cs`, `ds_wall_n`, `ds_wall_a`: 17 + 11 + 10 submeshes
with a blue `Constant1`), opaque (state 124, mode `Opaque`, no `OpKill` in the program). Method as in the
section above (Vita3K's cached SPIR-V by container SHA-256, walked symbolically; handles mapped to
bindings through their `OpLoad %fragTex_*`). Conf. in brackets.

**Isolation, the picture.** A temporary needle on the material name (not kept) hid one family at a time
on the `dlc-vineta-k` pair frame (960x544, tick 179, exposure held 1.15):

| Hidden | Floor box `(0,330,960,544)` mean | What shows |
| --- | --- | --- |
| nothing (main `aa1a5050e`) | 24/23/22 | black panels in a grey grid |
| `diffuse_normal_specular_emmissive*` | - | a large blue-teal surface underneath, where the original draws its blue panels [90] |
| `fc06_lambert_emmissive*` | unchanged | the floor is not this one |
| `fc17_phong*`, `diffuse_normal_specular` | 24.7/24.6/23.2, 24.3/25.2/24.9 | no panel change |

So ours draws the panel opaque and black over a blue layer; the original's panel is itself blue.

**The law** (program `f7b139cf...`, `diffuse_normal_specular_emmissive_alpha`, binding order `Texture1`,
`Texture2`, `Texture2Alpha`, `lightmap`, `occlusionMap`, `shadowMap`) [80]:

```text
lit  = the lightmapped combine of the section above (L = lightmap, D = Texture1, N from Texture2)
rgb  = mix(fogColour, spec + Texture2Alpha.rgb^2 * Constant1 + lit * D*D, fogVisibility)
```

`Texture2Alpha` is `0x21745d36` (`~crc32("Texture2Alpha")`, verified); `Constant1` is `0x7611a2d8`
(`~crc32("Constant1")`, the same hash the HD pad doc names). The emissive term sits **outside** the
lightmap product: it is neither lit nor shadowed, so a dark baked panel still glows. `Constant1` is
`(0.0, 0.7686, 0.9922)` on the 38 blue submeshes (the panel colour) and `0.9912` grey on the `_lh`
variants. The `lightmap` alpha times `Texture1.a` (gloss) gates the `liveLighting0specular` term,
unchanged from the section above.

**Its sibling, `fc06_lambert_emmissive_alpha`** (program `d8bd89a9...`, `DiffuseMap` + `lightmap`, uniform
`Tint`, `0x71c4bbb5`) [80]:

```text
rgb = mix(fogColour, Tint * D.a + prelit_sun * D*D, fogVisibility)
```

`D.a` is the glow mask here (no second texture), the add again outside the light. Vineta K authors 23 tints
such as `1.0 0.858 0.604` (`and_tunnellights`), `0.008 0.807 0.930` (`j_lampost`).

**Wired (2026-10-31, `2048-emissive-wire`), and the floor was the plain family after all.** Painting
each family's add a solid red on the `dlc-vineta-k` pair frame showed:

- the `*_emmissive_alpha` family (`ds_wall_cs`/`ds_wall_n`/`ds_wall_a`) covers the **side walls** and
  nothing on the floor; its add (mode 8, `Texture2Alpha.rgb^2 * Constant1`) is wired and draws, but the
  floor box does not move (24/23/22 -> 24/24/23);
- the plain `diffuse_normal_specular_emmissive` (13 slots, techs `Track_Surface_New3`...) is exactly the
  panel shape in the original's floor. Its programs (`a17f5c52...` vertex-lit, `419db654...` lightmapped,
  `Constant1`, `Texture1`, `Texture2`, the same symbolic walk) add **`Texture2.a * Constant1`**, the
  normal map's alpha as the mask, **unsquared**, outside the lit terms and under the fog mix [70: the
  lane order of `Constant1`'s packed halves is read, not tested against a capture; the picture decides it].
  Mode 9.

| `dlc-vineta-k` (960x544, held exposure 1.15) | Original | Main `8cdfdcff6` | Wired |
| --- | --- | --- | --- |
| floor `(0,330,960,544)` mean R/G/B | 32/38/43 (B-R +11) | 24/23/22 | 26/31/37 (B-R +11) |
| right wall `(600,140,960,330)` | 69/55/50 | 46/36/33 | 49/39/36 |
| mean-grey distance | - | 20.64 | 18.66 |
| Empire Climb, Queens Mall distance | - | 25.94, 23.51 | 25.94, 23.51 (unchanged) |

Wiring: `mesh::rcs::psp2::emissive_add` (`Texture2`/`Texture2Alpha` in `Model::pad_masks`, the tint
(`Constant1`) in a glow-table entry of `PROGRAM_EMISSIVE_ADD`/`PROGRAM_EMISSIVE_ALPHA_MASK`, the vertex's
material-index bits), added to `shade.wesl`'s `pad_glow`. Vita only. `fc06_lambert_emmissive_alpha`'s
`Tint * D.a` is wired since ("The lit walls' own emissive" below). The add is dimmer than the original's (floor G/B
31/37 against 38/43) with the rest of the frame, the open darkness item.

**Against Omega: checked, applies, wired 2026-11-11 (supersedes "differs, not wired").** The earlier
reading (`0x6bcbd09c`: one diffuse sampler, no `Texture2`) does not match the file's pixel programs as
listed by `gcn_dump ... Diffuse_Normal_Specular_Emmissive.rcsmaterial --summary` (identical on Vineta K
and Chenghou): every lit and ambient permutation names `Texture1Sampler` and `Texture2Sampler`, the
lightmapped ones (`@0xaf44`, `@0xe784`, and `@0x9c64`/`@0xd324` with `shadowMapSampler`) beside
`lightmapSampler`. In `@0xaf44` the `Texture2` fetch is `dmask:0xf` (its rgb is the normal) and its
alpha register is multiplied by `Constant1` (`v_mul_f32 s24/s25/s26, v8`, offsets `0x330` to `0x340`)
and summed into the colour before the fog mix; the ambient program `@0x3244` fetches it with
`dmask:0x8`. The sampler assignment (`Texture2` = the `_ne` map = the alpha one) is read off the
reflection's slot order and agrees with 2048's USSE program and HD's block (confidence 80, not 88).
`mesh::rcs::psp2::emissive_add` admits Omega's plain member (13 circuits ship the file: Vineta K,
Metropia, Moa Therma, Chenghou, Ubermall, Sebenco, Sol 2, Anulpha, Amphiseum, Modesto, Talons,
Tech De Ra). Omega's `_emmissive_alpha` stays unread and not wired.

(`diffuse_normal_specular_emmissive`, `fc06_lambert_emmissive_alpha`: 63 and 33 entries per variant over
its packages), but its GCN programs were not read here, so whether Omega applies the same
outside-the-light add is open. `diffuse_normal_specular_emmissivenew` (Chenghou, 7 slots) is the plain member with `Norm` for
`Texture2` and the colour named `Texture1`: read and wired 2026-11-11 (`gxp.md`,
"`diffuse_normal_specular_emmissivenew` colours by `Texture1`"). Omega's plain member is wired the
same way (its ambient GCN program read; **ported**).

## The files that compile the program-40 law (2026-12-22, `2048-scenery-light`)

Eleven lit material files of the 2048 circuits run one lightmapped fragment program, apart from register allocation and what each
line of the table changes. Read off `scripts/vita-usse.py disasm <archive>:<file> 16` of each (confidence 88: the listing is
complete and three circuits' pictures agree with it; no register was read out live):

```text
N, R as in "Moa Therma's road is `diffuse_normal_specular` #16"
light = L.rgb * scale + bias + sunDiffuse * (1 - s.w) * L.a * max(0, N.Ldir) + s.w * max(0, R.Ldir) * L.rgb^2
rgb   = fog(light * D^2 + E + liveLighting0specular * T * G * L.a * max(0, R.Ldir)^p)
```

| File | Archive | Colour, normal | `p` | `T` | `G` | `E` |
| --- | --- | --- | --- | --- | --- | --- |
| `fc16_phong_alpha_normal_specpow` | base | `DiffuseMap`, `NormalMap` | `SpecPower` | 1 | `D.a` | - |
| `fc16_phong_alphaspec_normal_emissive` | base | `DiffuseMap`, `NormalMap` | `SpecPower` | 1 | `D.a` | `EmissiveMap^2` |
| `fc18_phong_alpha_tintspec_normal_specpow` | base | `DiffuseMap`, `NormalMap` | `SpecPower` | `SpecTint` | `D.a` | - |
| `fc16_phong_alpha_tintspec_normal_alpha_alpha_specpow` | base | `DiffuseMap`, `NormalMap` | `SpecPower` | `SpecTint` | `D.a` | - |
| `fc16_effects_cg_reflection` | base | `DiffuseTexture`, none | 32 | 1 | `D.a` | `D.a E(R)^2` |
| `diffuse_normal_specular` | DLC1 | `Texture1`, `Texture2` | `Constant1` or 32 | 1 | `D.a` | - |
| `track_surface` (Modesto, Tech De Ra) | DLC2 | `DiffuseTexture`, `NormalTexture` | `SpecularPower` | `SpecularColour` | `D.a` | - |
| `track_surface` (Amphiseum) | DLC2 | the same | `SpecularPower` | `SpecularColour` | `D.a` | `EmissiveTexture^2` |
| `track_surface_no_emissive`, `track_wall` | DLC2 | the same | `SpecularPower` | `SpecularColour` | `D.a` | - |
| `track_coloured_specular` (Sebenco) | DLC1 | `Diffuse`, `Normal` | 32 | 1 | `Specular.rgb^2` | - |
| `track_coloured_specular_alpha4glow` (Sebenco) | DLC1 | `Texture1`, `NormalMap` | 32 | 1 | `Specular.rgb^2` | `D^2 * D.a` |

The 32 is the program's literal word 2 (`0x5000` as a half), as on `diffuse_normal_specular`. Amphiseum's own `track_wall` binds
`Texture1`, `Texture2` and `EmissiveTexture`: another file under the same name, with its own row (`D.a`, 32, tint 1 and
`EmissiveTexture^2`), admitted by its sampler names (2026-12-25). Until then ours drew the wall with the emissive picture as its
albedo, black. Confidence 90.

The other permutations of a file (`vita-usse.py`, `fc16_phong_AlphaSpec_Normal_Emissive`) differ in the light alone:

- `DirectionalNovaVertex` (#12): the interpolated `NOVAColor` in place of the scaled lightmap, its alpha in place of `L.a`,
  and `s.w * max(0, R.Ldir)` times that colour, not squared.
- `Directional` (#3), for a draw with neither: `constantAmbientColour + sunDiffuse * max(0, N.Ldir)`, with no `s.w` term and
  no mask on the specular.
- `DirectionalNovaTexture` (#14), for a track-bit draw: `L.a` times the craft shadow, and the `s.w` lobe times `L.rgb` not
  squared.

**Wired:** `oag_mesh::mesh::rcs::psp2::nova_phong`, glow-table program 40. The normal map is the third binding, the
specular or emissive picture the fourth, `T` the entry's and `p` the vertex's specular lane. The colour is the sampler the program names:
`track_coloured_specular_alpha4glow` lists its normal map first, which ours drew as the wall's colour.

Measured on the pairs, ours re-rendered with each pair's recorded flags on a copy of the pair set (mean grey; boxes of the
2048 pairs-under-10 method; bias is ours minus the original, R/G/B):

| Pair | Before | After | Box | Box before -> after | Box bias before -> after |
| --- | ---: | ---: | --- | --- | --- |
| `modesto-heights` | 15.12 | 12.18 | `road` | 3.51 -> 2.57 | -6.9/-5.7/-4.7 -> +1.1/+1.1/+0.6 |
| `mall` | 16.47 | 14.93 | `road` | 2.80 -> 2.00 | +10.1/+6.8/+4.5 -> -0.5/-0.6/-0.5 |
| `sebenco-climb` | 13.23 | 11.19 | `sides` | 3.53 -> 2.06 | +9.6/+8.0/+5.0 -> -0.2/-0.1/-0.2 |
| `amphiseum` | 9.67 | 8.97 | whole | | |

**Left:** ours adds the `s.w` lobe times `L.rgb` unsquared on every draw, the track-bit form. Squaring it everywhere moves
`modesto-heights` by 0.09 and the other two by under 0.01, so the split by the track bit is worth less than that. Files of the
same shape not admitted: Amphiseum's `01_normal_diffuse_specularonalpha`,
Moa Therma's `dc_diffusenormalspecular`, `fc15_phong_alpha_spec_normal_specpow`.

**Chenghou's `diffuse_normal_specularNEW`** (2026-12-25) is the road and right-hand walls (80 of the circuit's submeshes): #16
and its literal table are identical to the plain `diffuse_normal_specular`'s on the same circuit, with `diff_SpcFromAlpha` as
the colour and `norm` as the normal map and the literal exponent 32 (confidence 90). Without the row ours drew no sun sheen:
on `2048` `chenghou-project/lap-67` the left road (box x 0-250, y 230-330 of 960x544) read 81/73/63 against the original's
131/128/105, and reads 135/132/110 with it. **HD and Omega: checked, differs.** Both ship `diffuse_normal_specular`, not the
`NEW` file, on their Chenghou (PSARC name lists); neither is changed. The circuit's `m_diffuse_normal_constantspecularNEW`
(pipes) is a different program (`Constant1`, `Constant2`), not admitted and not read.

**Omega: checked, applies, not wired.** It ships `track_surface`, `track_wall`, `track_coloured_specular` (with `_1`, `_2` and
displacement copies) in `data02.psarc` and the `fc` files in `data00.psarc`; the lightmapped pixel programs of `Track_Surface` (`0x9d64`) and
`Track_Coloured_Specular` (`0x9c24`) name the same samplers and the same `SpecularColour`, `SpecularPower`, `novaScaleBiasPower` and
`shadowLightSpecularDiffuse` (`gcn_dump --summary`). Their instructions were not read, and Omega's lightmap takes a power 2048's does not.

## The run-off strip covers by its normal map (2026-12-27, `2048-obvious`)

Sol's start straight is bordered by a deck that ours did not show: open sky to the right of the road. The geometry loads
(`tracksurface:wohdtrack_drivable204Shape` and its neighbours). Its material, `fc16_phong_alpha_tintspec_normal_alpha_alpha_specpow`
(ten materials on Sol, state word 61, blended), was drawn with the coverage of the picture's red lane and without its light.

The colour permutations (`vita-usse.py disasm data.psarc:<file> 14` and `16`, confidence 92) are the program-40 law with `SpecTint`
and `SpecPower`, as `fc18_phong_alpha_tintspec_normal_specpow` is, and end with

```text
pck.f16.f16 pa0.---w, pa6.---w        pa6 = the texel of sampler 1, NormalMap
```

so the surface covers by its **normal map's alpha**; the picture's own alpha is the gloss. `oag_rcs::gxp::output_alpha` reads sampler 0
alone, which is why the census above lists the file under "output alpha not the sampler-0 copy".

**Wired:** `nova_phong`'s family table and `PhongPicture::NormalAlphaCovers` (second lane 6). **Omega: checked, applies, not wired.**
It ships the file in `data00.psarc`; its GCN programs are unread.

## The balloon mirrors its own picture (2026-12-27, `2048-obvious`)

The pale tower behind Sol's start gantry is a floating platform's balloon (`fc16_effects_cg_reflection`, state 124, no lightmap, no
vertex colour), tan in ours and a glossy white in the original. Its lit permutation without a baked light (#3, confidence 92):

```text
N, V normalised;  R = 2 (N.V) N - V
E   = REFECT_TEXTURE(R.xy * 0.5 + 0.5)            the file's own spelling; level 0
rgb = fog((ambient + sunDiffuse * max(0, N.L)) * D^2 + D.a * E^2 + sunSpecular * D.a * max(0, R.L)^32)
```

32, 0.5 and 2 are the program's literal words 6, 8 and 9. #12 (`NOVAColor`) and #16 (lightmapped) differ in the light alone and have no
`s.w` term. The Zone permutations (#33, #34) declare neither picture, so a Zone frame drops the term. It is the program-40 law without
a normal map plus one picture: `PhongPicture::Mirror` (second lane 7).

It is drawn on seven circuits: Altima, Rockway Stadium (`arena`), `bridge`, `cathedral`, `mall`, `park` and Sol.
**Omega: checked, applies, not wired.** It ships the file in `data00.psarc` (`mall` and `shared`); its GCN programs are unread.

**The balloon's place is its clock.** It drifts on a scenery clip. On `sol/grid` ours stands as the original does at a scenery clock of
about 10 s, not at the pair's fitted 17.58 s: the recorded clock was read after the grab and dated back. The pair's box therefore holds a
displaced balloon whatever its material does.

## The lit walls' own emissive (2026-12-22, `2048-scenery-light`)

Four Lambert files add a term after the light and before the fog, unlit and unshadowed. Each compiles to one program per
permutation over the whole disc (37, 37, 32 and 4 copies hashed over the base, patch and DLC archives), and every permutation that
declares the picture carries the term (confidence 90):

| File | Added to `light * D^2` | Tint |
| --- | --- | --- |
| `fc07_lambert_emmisive` | `EmissiveMap^2 * Tint` | `Tint` (`0x71c4bbb5`) |
| `fc06_lambert_emmissive_alpha` | `D.a * Tint` | `Tint` |
| `fc06_lambert_emissive` | `D^2` | none |
| `fc06_phong_alphaemis_alpha` | `D^2 * D.a` (`DiffuseAlphaMap`) | none |

No Zone permutation of the first three declares the picture or the tint, so a Zone frame drops the term; the fourth's Zone
permutations sample its picture and were not read, and ours adds nothing there.

**The tint rides the vertex.** A base circuit authors up to 166 distinct tints (Bridge 163, Square 145, Arena 166 over the two
tinted files) and the glow table holds 127 rows, the weapon pads taking one each (97 on Mall), so a row per tint pushed Square's seas and Cathedral's scanlines out of it. `rg` rides `texcoord2`
and `b` the specular lane, which these programs do not read; each file is one row.

**Wired:** `oag_mesh::mesh::rcs::psp2::emissive_add` (`AddKind::VertexTinted`, `PictureAlpha`, `OwnPicture`, `PictureByAlpha`). On
top of the law above: `sebenco-climb` 11.19 -> 10.60 (`upper` 3.37 -> 2.81), `empire-climb` 12.33 -> 11.62, `mall` 14.93 -> 14.87.
Over the 22,557 pixels the term moves on `mall` the mean is 76.0/59.0/51.2 against the original's 75.7/58.5/50.9 (53.8/37.9/31.6
before): the colour is right and the score barely moves, because the pair's camera pitch is off.

**What is left on `mall` is the pose.** Against the original its scenery sits 9 to 11 pixels high at the top of the frame and 3 at
the bottom. Over 113 blocks of 48 pixels outside the hull and HUD the mean difference is 17.5, and 6.5 when each block takes its best
shift; `modesto-heights` 11.1 and 6.2, `sebenco-climb` 10.1 and 7.4 (their median shift is 0 to 2). Best shift is a lower bound:
it also hides real detail error.

**Omega: checked, applies, not wired.** The same four files ship in its `data00.psarc` and `data04.psarc`, and the ambient pixel
programs end on the same sums with the square gone (the PS4 texture unit decodes): `s12..14 * D.a + s16..18 * D` (`0x2dc4`,
`Tint` and `constantAmbientColour`), `Tint * E + constantAmbientColour * D` (`0x2dc4`), `D * (constantAmbientColour + D.a)`
(`0x2e44`).

## The reflective window and the awning (2026-11-19, `vita-race-pairs`)

Moa Therma's overhead awnings and its glass tower were the largest error region of the worst non-Zone 2048 race pair
(`2048-vita/moa-therma`, top band bias -32.8 grey, whole frame 32.55). Two families draw them, neither was read.

**Method.** `OAG_SKIP_MATERIAL=<stem>` on the pair's `ours.png` named the owner (`fc10_lambert_2uv_emissive` 179
submeshes, 18,396 pixels above 25 grey, the tower and the window strips; the awning is `dc_diffusetexturealphaemissive`,
one submesh, `dc_awning02.gxt`, the Feisar logo banner), and `scripts/vita-usse.py disasm` read each file's fragment
programs (Vita .gxp, `dlc1.psarc`).

**`fc10_Lambert_2UV_Emissive`: `fog(light * D^2 + D.a * R^2)`** (confidence 85; 9 of 9 fragment programs of the dlc1 copy
that declare `ReflectMap` read, #1, #3, #5, #12, #14, #16, #18, #20, #22: each normalises `N` and `V`, samples `ReflectMap` once
at `0.5 + 0.5 (2 (N.V) N - V).xy`, squares it, and ends `mad D.a, R^2, light` then the fog mix, `D.a` being `pa2.w`, or
`pa6.w` where the lightmap takes `pa2`; the other nine fragment programs of the file are the lightmap's own (#10) and the Zone
permutations, which declare no `ReflectMap`. The base copies, 54 programs, were not walked). #1 and #3 are listed below.
The program samples `DiffuseMap` (the window atlas `dc_window_a_diffuse_light`, dark colour, alpha the reflectivity) and
`ReflectMap` (`sky_moatherma_1.gxt`, 128x128, a teal sky picture) and ends

```text
 8  dot.f16   pa0.x, N, V                     ; N.V
 9  mul.f16   pa0.xy, sa10.xx, pa0.xx          ; 2 (N.V), literal record (2.0, 0.0)
10  mad.f16   pa0.xy, pa0.xy, N.xy, -V.xy      ; 2 (N.V) N - V
11  mad.f16   pa0.xy, pa0.xy, sa12.xx, sa12.xx ; * 0.5 + 0.5, literal record (0.5, 0.5)
12  smp2d     pa4.x, pa0.xy, ReflectMap
14  mul.f16   r0.xyz, pa4.xyz, pa4.xyz         ; R^2
20  mad.f16   pa2.xyzw, pa2.wwww, r0.xyzw, light * D^2   ; D.a * R^2 + light * D^2
21-22                                          ; fog mix
```

`V` is interpolant 0, which the vertex program writes as `eyePositionWorldSpace - world position` (its `o4`, `o6` from the
`world` uniform), `N` interpolant 2, the `world`-rotated normal (`o10`, `o12`): both **world space**. So `R` is the
reflection vector's `xy` mapped to `[0, 1]`, a lookup in the one picture (no second UV set, whatever the name says), and
`light` is the family's ordinary sum. The literal records read as `(word index, value)` with the value two f16, and a
register holds four f16 here (`sa10.xx` = the 2.0 record, `sa12.xx` = the 0.5 record).

Wired as `PROGRAM_REFLECT_MAP` (`mesh::rcs::psp2::emissive_add`, `shade.wesl` "2048's `fc10_Lambert_2UV_Emissive`"): the
`ReflectMap` rides the third binding, the term joins the emissive add (after the light, before the fog), and the slot
word reads alpha lane 3 because the gate is the diffuse alpha, not its red. The mapping `0.5 + 0.5 R.xy` in ours' world axes beats its four variants on every box (re-rendered with `R.xy` negated in x,
in y, in both, and swapped; whole-frame luma 27.60 against 28.08, 28.87, 28.86, 29.36; tower box 20.81 against 30.17, 41.21,
41.16, 51.00; right awning 23.24 against 23.71, 24.94, 24.90, 24.96; left awning 30.33 against 31.14, 32.97, 33.00, 34.13).

**`dc_diffusetexturealphaemissive`: `fog(D^2 * (light + 1))`, alpha the picture's** (confidence 80; the three lit
programs listed, #3, #5 lightmapped, #12): `mad light, D^2, D^2` then the fog mix, and `pck pa0.---w, pa2.---w` writes the
texel's alpha out. Wired as `PROGRAM_PICTURE_ADD`, lane 3 (an awning blended by its own alpha instead of by its red, which
drew it almost transparent).

**Measured** (`scripts/compare-rerender-ours.py`'s `rerender` on a copy of `2048-vita/moa-therma`, 960x544, mean
|ours - theirs| in luma with the HUD boxes masked, bias ours minus theirs; before is main `96d659082`):

| Box | Before | After | Bias before | Bias after |
| --- | ---: | ---: | ---: | ---: |
| tower `(430,0,560,125)` | 56.12 | 20.81 | -49.1 | -6.0 |
| right awning `(560,0,960,175)` | 42.30 | 23.24 | -37.5 | -16.0 |
| left awning `(0,0,420,175)` | 36.37 | 30.33 | -24.6 | -18.6 |
| top band `(0,0,960,175)` | 42.21 | 26.60 | -32.8 | -14.9 |
| hull `(300,255,660,525)` | 38.12 | 38.12 | -27.0 | -27.0 |
| road and walls `(0,175,960,544)` | 28.02 | 28.02 | -17.8 | -17.8 |
| whole frame | 32.28 | 27.60 | -22.3 | -17.0 |

The pair's mean grey 32.55 to 27.56. The other fifteen `2048-vita` pairs re-render pixel-identical (only Moa Therma's
view holds either family; Zone pairs unchanged), and an HD race pair (`hd-race/talons-pack`) re-renders byte-identical.
The base circuit Arena also ships the window file (`psp2_glow_ground_truth` saw its entries); no pair of it is kept, and a
frame at tick 190 draws without artefacts (checked by eye only).

**The hull's reflection was not the loss.** `omega-status.md`'s "The alpha lane" recorded lane 3 on every Vita family moving
`moa-therma` from 32.55 to 34.23 "through the hull's reflection". With these two families wired, lane 3 everywhere gives
27.53 against 27.56: the hull box does not move (38.12 against 38.12) and the loss was the awning, drawn by its red. Lane 3
everywhere still moves `modesto-heights` 28.59 to 28.66 and `empire-climb` 26.14 to 26.23, so the other Vita families stay
on lane 0 (one family at a time was scanned on Moa Therma: none but `dc_diffusetexturealphaemissive` moves it).

**Omega.** **Checked, applies, not wired.** Omega's 2048-mode `Arena` (`#73`, 5 submeshes) and `Cathedral` (`#464`, `#824`,
`#1106`) ship the same `fc10_lambert_2uv_emissive.rcsmaterial` with the same sampler layout (window atlas, a `sky5.gnf`
second sampler whose hash `0xdba51b4c` is `name_hash("ReflectMap")`, pinned by a unit test, the lightmap third); the PS4 programs (GCN) are unread, so `Kind::ps4` is false and neither family is
admitted on PS4. Read them with `gcn_dump` on `data0N.psarc` before wiring (does the term read the diffuse alpha, is the lookup
`0.5 + 0.5 R.xy` too). `dc_diffusetexturealphaemissive` ships on no Omega circuit read here (`Square`'s awning is
`fc06_lambert_simple` with `cloth_awning.gnf`).

## The track wall that writes `1 - v` (2026-11-20, `vita-race-pairs-2`)

`2048-vita/modesto-heights`' right wall (box `(600,136,960,408)`, bias +31.8 grey, ours brighter) drew the wall
picture's chevron band where the original shows its panel and hex rows: the same `track_wall_diffuse_modesto.gxt`
(1024x512), a different window of it.

**Method.** `OAG_SKIP_MATERIAL=track_wall` on the pair named the owner (43,857 pixels moved, box error 46.89 to 27.62);
the vertex program of `track_wall` (`dlc2.psarc`, `scripts/vita-usse.py disasm`, #15 and #32) ends the diffuse coordinate in
`add.f32 pa12.-y, -pa12.-y, sa40.-x` (a `bw` copies it out) or `add.f32 o8.-y, -pa8.-y, sa42.-x`: **`(u, 1 - v)`**, the
literal record reading 1.0 (`mov o10.xy, pa16.xy` beside it is the lightmap coordinate, not the diffuse). Ours drew the
authored `v`.

**Census** (`flip_census` over `data.psarc`, `dlc1.psarc`, `dlc2.psarc`, the two patch packages: every vertex program that
declares `Uv1`, the `add` that negates its `y` into an output or a register a `bw` copies out): **four of 569 material files
flip, and every vertex program of each does** (confidence 90): `amphiseum/track_surface` (71 of 71 programs),
`amphiseum/track_surface_no_emissive` (73 of 73), `modesto_heights/track_wall` (73 of 73), `tech_de_ra/track_surface`
(72 of 72), all in `dlc2.psarc`. No program of the other 565 files does, and the same circuit's other files (Modesto's
`track_surface`: `mov o8.xy, pa12.xy`) keep the authored `v`, so the flip is per file, which is why a blanket flip is wrong.
Wired as `oag_rcs::gxp::texcoord_flip::flips_v` (the one `nmad32` `add` read by its bits, narrowed from
`scripts/vita-usse.py`'s operand layout) and `mesh::rcs::psp2::uv_flip`, read per `.rcsmaterial` file, never by name.
Pinned by `psp2_texcoord_flip_ground_truth` (exactly those four files; fails with the reader dropped).

**Measured** (`scripts/compare-rerender-ours.py`'s `rerender` on copies of `2048-vita`, 960x544, mean |ours - theirs| in
luma with the HUD boxes masked, bias ours minus theirs; before is main `82b9b6de8`):

| Pair, box | Err before | Err after | Grey before | Grey after | Original grey | Bias before | Bias after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Modesto right wall `(600,136,960,408)` | 46.89 | 17.80 | 84.9 | 66.4 | 53.1 | +31.8 | +13.3 |
| Modesto left wall and stands `(0,136,320,272)` | 21.73 | 12.72 | 40.1 | 32.5 | 33.3 | +6.8 | -0.8 |
| Modesto road `(0,272,960,544)` | 25.88 | 21.11 | 71.8 | 69.2 | 68.3 | +3.5 | +1.0 |
| Modesto whole frame (mean grey of the pair) | 28.59 | 21.81 | | | | | |
| Tech De Ra left third `(0,136,320,408)` | 14.65 | 10.15 | 28.5 | 28.8 | 31.2 | -2.7 | -2.3 |
| Tech De Ra whole frame | 20.85 | 17.64 | | | | | |
| Amphiseum left road `(0,272,160,408)` | 47.96 | 30.17 | 41.9 | 56.1 | 63.1 | -21.2 | -6.9 |
| Amphiseum whole frame | 28.15 | 27.94 | | | | | |

The other thirteen `2048-vita` pairs re-render pixel-identical (`moa-therma`, `empire-climb` and both Zone pairs among
them) and `hd-race/talons-pack` is pixel-identical with the reader switched off and on. Amphiseum's whole frame moves
under the 0.3 noise line and its road bias grows (+10.8 to +13.9): the white lines across the road and the pit's blue
panels in the original are not this cause (open).

**HD: ported.** HD's circuits ship the same materials and flip the same way, read off the RSX microcode
(`skin::flips`, `hd_uv_flip_ground_truth`). **Omega: ported, dormant.** Omega's GCN vertex programs of
`Track_Wall` (Modesto Heights, Talons Junction) and Ubermall's `D_S_N_R_uvflip` (9 files with their `_1` and `_2`) write the
same `1 - v` (`v_sub_f32 v0, 1.0, v9` on `Uv1`) and `oag_rcs::gcn::flips_v` reads them, with `uv_flip::plan` acting on a PS4
model. **Checked, differs:** Omega's Amphiseum and Tech De Ra `track_surface` do not flip, and no Omega model names a
flipping file, so no Omega frame moves ([omega-status.md](omega-status.md), "The diffuse coordinate that writes `1 - v`").

### Moa Therma's road is `diffuse_normal_specular` #16, the program-40 law

The `OAG_SKIP_MATERIAL` scan of `2048-vita/moa-therma` (road and walls box `(0,175,960,544)`: error 28.02, bias -17.8, 354k
px): `diffuse_normal_specular` owns it (180,316 pixels move, box error 28.02 to 72.87); no other family moves the box (the
rest of the scan: `fc06_lambert_simple`, `diffuse_specular`, `dc_diffusenormalspecular`, `fc05_Colour_lambert`,
`dc_metallic_NOREF`, `fc01_emissive_simple`, `fc06_lambert_AlphaTest`, `fc12_phong_simple`, `fc07_Blend`, `speedup_material`,
`weapon_pads`, `blimphull`: each under 60k pixels and none on the road). Its lightmapped fragment program (`dlc1.psarc`,
`diffuse_normal_specular`, #16; #22 the same without `shadowMap`) reads (confidence 80, `scripts/vita-usse.py disasm`):

```text
N      = normalize(T * n.x + B * n.y + Nrm * n.z),  n = 2 * Texture2 - 1     the normal map, in the tangent frame
R      = 2 (N.V) N - V
prelit = L.rgb * scale + bias + sunDiffuse * max(0, N.Ldir) * L.a + s.w * max(0, R.Ldir) * L.rgb^2
rgb    = fog(prelit * D^2 + liveLighting0specular * D.a * L.a * max(0, R.Ldir)^Constant1)
```

`L` is the lightmap texel, `D` `Texture1`, `s` `shadowLightSpecularDiffuse`.

**Wired (2026-12-14, `2048-scenery-shading`).** The program is `fc16_phong_Alpha_normal_SpecPow`'s #16 instruction for
instruction (the Empire Climb section below; its uniforms come from `Environment_UploadLightingParams`, live-poked
there, [lighting-schema.md](../ghidra/functions/vita-2048-eu-v104/lighting-schema.md), "Where the sun reaches a shader"),
so ours draws it as glow-table program 40 with `Texture2` bound as its normal map. The same #16 ships in all eight DLC1
circuits' `diffuse_normal_specular.rcsmaterial` (Anulpha Pass, Chenghou Project, Metropia, Moa Therma, Sebenco Climb,
Sol 2, Ubermall, Vineta K, and the patch's copies of four of them): `vita-usse.py disasm <dlc1.psarc>:<circuit>/materials/diffuse_normal_specular.rcsmaterial 16`
listings differ only in register allocation (confidence 85). The exponent is the one difference:

| Circuit | Exponent operand | Value |
| --- | --- | --- |
| Moa Therma | `sa10.x`, the uniform `Constant1` (the record before #16: `Constant1 src 0x3 reg 0xa`) | the instance's: 70 on the road, walls and garage, 1.0 on the pit and start stripe (`psp2_material_dump`, parameter `0x7611a2d8`) |
| the other seven | `sa14.x`, a literal (the program declares no `Constant1`) | 32 (literal word 2, `0x5000` as `f16`) |

The light values differ per circuit: Moa Therma's pack copy authors `s.w` = `ShadowLight diffuse nova scale` 0, so its
`s.w` cut and lobe are zero and the live terms are the normal map and the specular lobe (`3.0 2.72 1.94` times
`D.a * lm.a * max(0, R.L)^Constant1`); Sol 2 and the others author 0.3.

Measured on the pairs, ours re-rendered with each pair's recorded flags on a copy of the pair set (mean grey; region
split of the 2048 pairs-under-10 method, 16-bit grey, box `road` + `sides` of x0-960 y175-544 less the hull):

| Pair | main | + program 40 | + the Nova reader | `road` + `sides` main -> end |
| --- | ---: | ---: | ---: | --- |
| `moa-therma` | 20.68 | 18.29 | 12.88 | 7.50 -> 6.37 -> 4.38 |
| `sol-2` | 16.30 | 10.65 | 10.65 | 6.38 -> 3.01 |
| `sebenco-climb` | 17.83 | 15.75 | 14.59 | 4.94 -> 3.96 |
| `ubermall` | 16.04 | 15.55 | 15.55 | 4.74 -> 4.46 |
| `anulpha-pass` | 13.61 | 13.07 | 13.17 | 5.10 -> 4.86 |
| `dlc-vineta-k` | 13.71 | 13.60 | 13.52 | 3.31 -> 3.25 |

The Nova reader is the four-number `Lighting.Nova prelit scale bias power` line ours dropped on every 2048 circuit
([lighting-schema.md](../ghidra/functions/vita-2048-eu-v104/lighting-schema.md), "`Lighting.Nova prelit scale bias power` is four floats"); Moa's
`+0.2` bias was missing from every lightmapped draw. The normal map alone, reverted on Moa with the rest kept, moves the
pair 12.88 to 14.37 (`road` 2.56 to 3.32): live, and towards the original.

**Left on Moa** (`road` + `sides` 4.38 against the lane's target 3): the right-hand wall's dark panels and the road's
shadowed half are still darker than the original's (bias `sides` -2.4, `road` -0.6). Ours' program 40 adds
`s.w * y * lm.rgb` unsquared where #16 squares it (zero on Moa, `s.w` 0).

**The permutation is not the cause (2026-12-14, `2048-moa-wall-light`; confidence 80).** `TrackPass_FilterSubmesh` picks
`DirectionalNovaTexture{,VLn}` (#14, #20: the craft-shadow test on `lm.a`) for a lightmapped draw whose material carries the
track bit and `DirectionalNovaTextureNoShadow{,VLn}` (#16, #22) otherwise, the `VLn` program whenever the per-draw selection keeps a
light ([lighting-schema.md](../ghidra/functions/vita-2048-eu-v104/lighting-schema.md), "Which lightmapped program a circuit draw
takes"). Ours already draws both axes (the craft shadow maps and the selected engine lights), so the falsifier holds: a road or wall
draw takes a permutation ours draws. Two more measurements say the same:

- **The residual is neutral, where both axes are coloured or one-signed.** The craft-shadow test can only darken; the vertex light is
  red-orange (hue about 1 : 0.25 : 0.1). Ours against the original (RGB levels, box `x0,y0,x1,y1`): right wall `620,175,960,340`
  25.2/26.3/25.1 against 29.3/30.4/28.5; far road `300,175,660,255` 72.0/72.8/64.3 against 81.7/80.8/73.6; near left
  `0,300,300,544` 124.3/125.7/124.6 against 123.8/125.1/124.1; near right `665,340,960,544` 59.0/59.4/59.4 against
  60.6/61.0/60.9. The deficit is grey and grows with distance (the near boxes agree), so it is not a light colour and not exposure.
- **Ours' fog contributes nothing at this frame** (a scratch build with the fog lerp removed: `road` + `sides` 4.38 unchanged, pair
  12.88 to 12.92). That says nothing about how much the original fogs: a grey offset that grows with distance is what a different
  original fog would make, so the original's fog on Moa is a candidate, not ruled out. The upload takes `fogColour` from a region
  table (`DAT_815202e4`, index `DAT_815192b4`; the Empire Climb section below), not from the default. Against it: Moa authors a cyan fog (`Lighting.Fog colour` `0.137 0.659 0.757`, density `0.0004`; every
  `Fog Region Colour Override` is zero), and the far deficit is neutral (+9.7/+8.0/+9.3 theirs over ours), where more of that fog
  would raise green and blue over red. `Lighting.Depth Fog Offset RecipRange` (`0 0.01`) is not read.
- **About a fifth of the box is alignment, not shading.** Shifting ours horizontally (whole box, 12 px borders cropped) lowers
  `road` + `sides` from 3.88 to 3.18 at `+5` px; per region the best shift is `+7` px on the near left road (`0.74` against `2.26`
  of the box), `+4` on the middle left, `+2` near right, `0` to `+1` on the far road and right wall, 0 on the sky. A shift that
  grows towards the camera is parallax: ours' eye sits a little to the side of the original's (or the near geometry differs),
  which is a capture term for the pose (lane 8 of the 2048 pairs thread), not a light law. The brief's box is scored unshifted.

Both of the deficits left open here were measured next; see "Moa's live values" below.

Omega: **checked, differs**. Omega's Moa Therma
is HD's own `03_moa_therma` re-cooked; its lightmapped `Diffuse_Normal_Specular` pixel program (`data01.psarc`,
`gcn_dump --at 0xad04`, 183 instructions) also reads `shadowLightDirection` and `reflectiveBlurCoeffs`, which 2048's #16
does not, and is not read. Ours admits neither change on PS4 (both return early there): `omega/moa-therma` re-renders
at 34.27 against the stored 34.32 (rendered on an older main).

## Moa's live values: fog, Nova and the grid pose (2026-12-14, `2048-moa-live-read`)

**Claim.** One of Moa's live fog entry, `novaScaleBiasPower` or grid pose decides the far road's -10 levels. **False for fog and
Nova, true for the pose share; most of the far road's -10 is the rival craft inside the box, not the road.**

Method: `vita-2048-pair.py --walk` on the substituted pair's argv (`--game-mode hd --node 510 340 --rename-track Vineta_K
Moa_Therma`) with `--read-pose --pose-ours-height --burst 48`, `--ram-read` of the addresses below and `--ram-poke` on one of them
(a probe, so the script refuses the frames as a reference). Vita3K v0.2.1 4285-885f9168, two boots to the grid with identical
reads and pose.

| Value | Read (both boots) | Ours | Confidence |
| --- | --- | --- | ---: |
| fog, the per-view entry the upload copies (`[0x815202e4]+0xa8`, view index `0x815192b4` = -1, so 0) | `0.1373 0.6588 0.7569`, density `0.0004` | the same (`Lighting.Fog colour`) | 95 |
| `novaScaleBiasPower`, `0x815d1400` | `(1.0, 0.2, 1.0)` | `1.0 * lightmap^1.0 + 0.20` | 95 |
| drawn hull's grid position and heading | `x -385.651, z 127.105`, heading `-0.978` | `x -385.552, z 127.081`, heading `-0.973` | 90 |

- **The entry is rebuilt every frame from a source** ([lighting-schema.md](../ghidra/functions/vita-2048-eu-v104/lighting-schema.md),
  "The fog table is `FogController`'s"). On Moa's grid the source is the default `0x815cbba8`; the twelve override regions at
  `0x815cbbc8` are all zero. A poke of the entry itself (`+0xb4`) is overwritten and changes nothing, so poke the source.
- **Fog is not the deficit** (confidence 70: seen on one boot, with its positive control in the same boot). Zeroing the source's density (`0x815cbbb4`) for five grid frames moves no
  region by more than 1 level (far road box `300,175,660,255`: 82/81/74 before, 81 to 83 / 80 to 82 / 73 to 74 during). The
  positive control, `0.01` in the same boot, turns the sky and far circuit cyan (far road 81/100/99), so the value is consumed. The
  deficit is also neutral, where more of this cyan fog would lower red and raise green and blue.
- **The pose is the parallax share** (confidence 85). Ours' grid craft stands 0.099 units to the side of the original's, the same
  on both boots. Two posed renders, which fly no rivals, so only the pose differs between them (ours' own last trace row against
  the pose read from the original): `road` + `sides` 4.89 to 3.98 against one of this run's original frames, 4.53 to 3.47 against
  the pair's stored `theirs.png` (4.38 as drawn, with rivals). Ours' spawn law producing the 0.099 is not read.
- **The far road's -10 is mostly the rivals** (confidence 80). The box holds three or four craft: the original's glow red, ours'
  are dark silhouettes. Ours as drawn reads `72.0 72.8 64.2` there against `81.5 80.5 73.6`; without rivals, same pose,
  `78.1 78.7 69.5`. With every craft of both frames masked out (`300,175,362,206`, `370,175,420,192`, `400,175,425,185`,
  `445,175,520,220` cut from the box, set by eye) the road is -3.6 to -4.1 as drawn and -2.2 to -2.9 posed, over five original
  frames; the 1.2 to 1.3 between the two is not split between rival shadows, their light and mask leakage.
- **The right wall was the lightmap's archive** (2026-12-14, `2048-moa-wall-lightmap`; confidence 95). Ours sampled
  `data.psarc`'s bake and the original draws `dlc1.psarc`'s
  ([archive-mount.md](../ghidra/functions/vita-2048-eu-v104/archive-mount.md), "A DLC pack's circuits shadow the
  base"). With the pack's, the wall reads `29.3 30.4 28.5`, the original's figure, and the pair goes 12.88 to 12.24
  mean grey, `road` + `sides` 4.38 to 4.02 (the pairs-under-10 region split). The authored mip chain of a 2048 `.gxt` moves that wall by
  nothing and the far road by about 1 level; wired 2026-12-23 ([gxt.md](gxt.md), "Mip chains").

Omega (PS4): the fog controller is **checked, applies, not wired** (same law in its executable,
[lighting-schema.md](../ghidra/functions/vita-2048-eu-v104/lighting-schema.md), "The fog table is `FogController`'s"). Moa's
authored values **differ**. Its Moa (`data01.psarc`, `data08.psarc`, `Data/environments/03_moa_therma/track.EnvSettings`)
authors the same ladder with every override zero and density `0.0004`, but colour `0.259 0.486 0.745`; ours reads that key on PS4
already. **Open:** the live entry, Nova and pose on Omega's Moa are not read: the fog and Nova globals' addresses in the native port's
build are not located and no Moa grid walk of it was driven with reads ([compare-page.md](../tools/compare-page.md), "Omega
(PS4)", has the `/proc` route).

## Empire Climb's road, `fc16_phong_Alpha_normal_SpecPow` (2026-12-07, `ec-road`)

The grid road of Empire Climb (`tower/track.rcsmodel` materials 996 and 997: `road_a_pavement_ds`/`road_a_ds` with
`road_a_n`, lightmap `nova_mesh_combine_tracksurface_6-lmap`, `SpecPower` 50) is
`shared/objectlibrary/materials/fc16_phong_Alpha_normal_SpecPow.rcsmaterial` (`patch-v104 data2.psarc`, its programs
byte-identical to base `data.psarc`). Ours draws it as glow-table program 40 (`oag_mesh::mesh::rcs::psp2`).

**The law, confidence 90** (`python3 scripts/vita-usse.py disasm <data2.psarc>:<that path> 16`, 35 primary and 3 secondary
words; `sa0 novaScaleBiasPower`, `sa2 liveLighting0diffuse`, `sa4 liveLighting0specular`, `sa6 shadowLightSpecularDiffuse`,
`sa8 liveLighting0direction`, `sa10 SpecPower`, `pa2` lightmap, `pa6` normal map, `pa10` `DiffuseMap`):

```text
secondary  sa6.xyz = 1 - s.w;  sa2 = diffuse * (1 - s.w)               literals sa16 = (1, 0, 2, 0), sa18 = (0.05, 0.05, 2, 2)
1-8        N = normalize(T n.x + B n.y + Nv n.z),  n = 2 * NormalMap - 1
9-14       E = normalize(0.05 * (eye - pos)),  R = 2 (N.E) N - E      (vertex program #15 writes eye - pos, lines 40-41)
15-17      x = sat(N.L),  y = sat(R.L)
18-23      light = scale * lm.rgb + bias + diffuse (1 - s.w) lm.a x + s.w y lm.rgb^2
24-25      light * D^2
26-31      + liveLighting0specular * D.a * lm.a * y^SpecPower
32-34      fog
```

The permutations with `occlusionMap` and `shadowMap` (#14, #20) are the same with `lm.a` times the shadow test (the
occlusion texel where the depth test fails) and `s.w y lm.rgb` unsquared. `SpecPower` is the instance's own entry (the
record before #16 reads `SpecPower src 0x3 reg 0xa`, entry 3 of materials 996/997 is `~crc32("SpecPower") = 0x05fec07d` =
50); the other uniforms are engine-supplied (`source 0xffff`) and come from the `.EnvSettings` sun through
`Environment_UploadLightingParams`
([lighting-schema.md](../ghidra/functions/vita-2048-eu-v104/lighting-schema.md), "Where the sun reaches a shader").

**The original runs it, and Vita3K translates it faithfully** (confidence 80): the SHA-256 of programs #12 to #22 (#16 is
`5a382cad...`) are file names in Vita3K's shader cache after base-circuit races (a `.dsm`/`.spv` is named by the
container's SHA-256); Vita3K's `.dsm` of #16 matches the listing word for word, and its SPIR-V (`spirv-cross`) loads all
14 uniform words, runs the secondary program, takes `log2` of `pa6.y` (`R.L`) and the exponent from `sa10.x`.

**Ours against it.** Ours computes the same sum; the `s.w` lobe multiplies `lm.rgb` where #16 squares it. `N` is the normal
map's already: `psp2::normal_map::plan` binds `NormalMap` of this material file third on a Vita model, the submesh's decoded
tangent rides `GpuVertex::tangent`, and `shade.wesl`'s generic `hull_frame` branch feeds `n_lit` before program 40's term
reads it (`road_a_n`: median tilt 4.2 degrees, p90 9.9). Measured at the grid (`2048-vita/empire-climb`, 2026-12-07,
`ec-normal`): replacing `n_lit` by the vertex normal moves the pair 14.00 -> 13.87 grey and a road crop's mean by under 0.2
level, and flipping the map's green moves it to 14.07, so the map is live and the road's picture does not turn on it
(confidence 80; the bitangent's sign is not discriminated by this pair). Omega: its PS4 branch of the same `plan` binds
normal maps per tangent-carrying submesh into the same `hull_frame`, so a re-shipped road takes the same path (checked, not
rendered).

**What the pair's error is** (`2048-vita/empire-climb`, ours re-rendered at `22ec4c239` with the pair's recorded flags;
each row is one shader edit made for the measurement and reverted; region boxes `x0,y0,x1,y1` on the 960x544 frame:
`road_right` 620,300,960,440, `road_bottom_r` 640,430,900,500, `road_left` 0,300,330,440; bias ours minus theirs, RGB):

| Variant | Mean grey | `road_right` | `road_bottom_r` | `road_left` |
| --- | ---: | --- | --- | --- |
| as drawn | 19.20 | -41.6, -17.4, -12.3 | -37.5, -16.1, -10.7 | -13.4, -5.5, -3.6 |
| no specular | 20.66 | -42.3, -18.1, -12.7 | -38.5, -16.8, -11.1 | -14.7, -6.5, -4.2 |
| `s.w = 0` (no sun cut, no `s.w` lobe) | 16.68 | -25.1, -5.9, -4.8 | -14.1, +0.1, -0.6 | -10.5, -4.4, -3.8 |
| both | 17.63 | -25.9, -6.5, -5.2 | -15.1, -0.7, -1.1 | -11.8, -5.4, -4.5 |
| `lm.a = 1` in the sun term (probe) | 21.79 | -41.5, -17.4, -12.3 | -37.5, -16.1, -10.7 | +19.3, +19.4, +13.6 |

So the specular pool is not what costs (removing it makes the pair worse), the lightmap's alpha is right (the left road is
shadowed in both, the right sunlit in ours already), and ours' sunlit road is short of a red-heavy light everywhere: the
original's `road_right` mean is 165.6/120.7/100.0, ours 124.1/103.2/87.7, ours with `s.w = 0` 140.6/114.8/95.2. Zeroing
`s.w` is a probe, not a law: the binary reads 0.30 from the file. **Open, unexplained** (law and file inputs agree with
ours, the emulator's translation is faithful): which runtime input differs.

**The live probe (2026-12-07): the original's sun is the file's, `s.w` acts as in ours, the specular is invisible.**
`vita-2048-pair.py --walk --event "2048 - Event 1" --node 190 25 --read-pose` with `--ram-read sw=0x815195f4:f32 --ram-read
spec=0x815d1390:hex12 --ram-read diff=0x815d13f0:hex12 --ram-read dir=0x815d13a0:hex12 --ram-read amb=0x815d13e0:hex12
--ram-read nova=0x815d1400:hex12`, `--ram-poke 0x815d1390=0:f32@26` (and `0x815d1394`, `0x815d1398`) and `--ram-poke
0x815195f4=0:f32@36` (a probe, refused as a reference; the profile must be past the first-visit campaign panel). The grid pose
matched ours within 0.32 units and 0.12 degrees.

- **RAM at the grid holds the file's values** (confidence 90): `s.w` 0.30, sun specular `(2.0, 1.271, 0.322)`, diffuse
  `(3.0, 1.729, 0.976)`, direction `(0, 0.574, 0.819)`, ambient `(0.306, 0.471, 0.698)`, nova `(1, 0, 1)`. Ours feeds the same.
- **The upload reads them every frame** (confidence 85): each poke shows in the next grab's frame and holds.
- **Sun specular 0 changes nothing** (frames 14-25 against 27-35, region means in levels): `road_right` 165.5/120.5/99.7 before,
  165.1/120.1/99.9 after; `road_bottom_r` 157.6/116.8/97.3 before, 157.8/116.8/97.7 after. In the original at this pose the
  specular `liveLighting0specular * D.a * lm.a * sat(R.L)^50` is under one level on the road, so it has no pool. Ours' is about
  one level too (the "no specular" row above), so this is not the error either.
- **`s.w` 0 brightens the sunlit road as much in the original as in ours** (frames 37-39 against 33-36): `road_right` +19.0,
  +15.2, +9.8 in the original, +16.5, +11.6, +7.5 in ours; `road_bottom_r` +18.1, +15.0, +8.1; `road_left` (no sun, `lm.a`
  near 0) +0.6, -0.3, -1.6. So the 30 % cut is live in the original and ours applies it right; zeroing it in ours only hides
  the error. Frames 40-43 drift, for a reason not read, so they are not used.

**Which term, measured (2026-12-07, `ec-road-terms`): none of the three; the original's road carries a red-heavy light that stays with the sun at 0.** Same
walk and recipe as above (`vita-2048-pair.py --walk --event "2048 - Event 1" --node 190 25 --read-pose`, burst of 44 frames 0.18 s apart, a private copy
of the progressed Vita3K profile), one live poke per boot, ours rendered with the pair's recorded flags and the same term zeroed in the shader. A poke shows
one frame after it is written. Region means over frames 13-23 (before) and 26-31 (after), RGB levels, regions as in the table above:

| Poke (original) / edit (ours) | `road_left` before -> after | `road_right` | `road_bottom_r` |
| --- | --- | --- | --- |
| original: sun diffuse `0x815d13f0..f8` to 0 | 70.6,57.3,50.1 -> 52.4,43.2,39.5 | 168.4,122.9,102.0 -> 96.0,64.7,57.0 | 163.7,122.8,103.1 -> 86.3,61.0,54.8 |
| ours: `scene.light.sun` to 0 | 57.7,52.1,46.6 -> 38.6,37.5,35.5 | 124.1,103.2,87.7 -> 41.1,39.0,38.3 | 120.3,101.0,87.1 -> 43.5,41.8,41.4 |
| original: `novaScaleBiasPower.x` `0x815d1400` to 0 | 71.6,58.0,50.6 -> 46.5,34.1,27.7 | 173.9,129.1,108.5 -> 131.6,85.9,62.4 | 161.9,120.9,101.5 -> 125.1,85.4,63.1 |
| ours: `scale` to 0 in program 40 | 57.7,52.1,46.6 -> 34.6,29.9,25.4 | 124.1,103.2,87.7 -> 99.1,79.1,63.0 | 120.3,101.0,87.1 -> 84.3,65.6,50.7 |

- **The sun term is not the error** (confidence 60: one boot, the poke on and off within it, ours a second render). Zeroing the sun drops the original by -18/-14/-11 (left), -72/-58/-45 (right), -77/-62/-48 (bottom),
  ours by -19/-15/-11, -83/-64/-49, -77/-59/-46: the same size. Inverting the composite per pixel (`sqrt(E c L / (1 + L))`, `L = dot(E c, (0.3, 0.59, 0.11))`,
  `E = 1.15`, no bloom or vignette, so absolute values carry about a 20 % bias that ours' own dump shows and cancels in a ratio) over the 109,423 road
  pixels of the pair (program-40 pixels, found from ours' constant-colour renders), the sun's contribution in the original is 1.13 times ours' in every
  channel (0.448, 0.270, 0.166 against 0.395, 0.242, 0.145 on the right half): a scalar well inside the pose and tone-curve error, and not the +50 % that
  red alone would need.
- **`scale * lm` is not the error** (confidence 60: one boot). Zeroing the scale drops left and bottom by the same amount in the original and in ours
  (-25/-24/-23 against -23/-22/-21; -37/-36/-38 against -36/-35/-36), grey in both, so the lightmap's colour is neutral in the original too and its weight is
  ours'. The right box drops -42 in the original against -25 in ours, which the tone curve's lift on the brighter box does not explain; read as open, not as a
  finding. The bias is 0 in RAM (`nova (1, 0, 1)`), so `+ bias` adds nothing.
- **The shortfall is a term that survives the sun at 0.** With the sun at 0 the original's road is 96/65/57 where ours is 41/39/38 (right), 52/43/40 against
  39/38/36 (left); in the composite's linear scene units (right half) 0.409/0.201/0.162 against 0.160/0.148/0.144, an excess of (0.249, 0.053, 0.018), and
  (0.127, 0.029, 0.011) on the left half: the same hue (1 : 0.2 : 0.07, redder than the sun's 1 : 0.58 : 0.33), so no combination of ours' grey `scale * lm` and
  the sun's colour makes it. Its map follows the lane markings and the asphalt grain, but two frames 0.32 units out of pose produce those edges on their own, so
  that is not evidence of what carries it. It is not `D`: the sun's drop and the `scale * lm` drop are both multiplied by `D^2` and both match ours (the sun's
  ratio is a flat 1.13), where a red `D^2` 2.6 times ours' (0.409 over 0.160 / 0.25 gives a red `D^2` near 0.64) would have made the sun's red drop 2.6 times ours'.
  It is not the `s.w` lobe either: removing the lobe by `s.w = 0` raised the original's road more than ours' (+19.0 against +16.5 in red), where a lobe carrying 0.25
  of red would have lowered it, and ours' lobe is about 0.012 in scene units. With the sun, `scale * lm`, the bias, the specular and the lobe each probed live
  and agreeing within error, **the excess is not in #16's arithmetic**: it is a sibling permutation's term, found below.
- **Not the fog** (confidence 60: one boot's reads and one poke of the unused default). The upload reads `fogColour` from a region table (`DAT_815202e4`, index `DAT_815192b4` read `-1`, so entry 0 at `+0xa8`),
  not from the default `DAT_815cbba8`; on the grid entry 0 is `(0.165, 0.149, 0.137, 0.0006)` and entry 1 `(.., 0.001)`, dark and neutral, and poking the default colour to 0 left the road
  unchanged (`road_right` 166/121.6/100.5 against 167/122/101). A dark fog colour cannot add a red of this size.
- **Not the sun specular** (poke of 2026-12-07 above: 165.5/120.5/99.7 -> 165.1/120.1/99.9).
- **The term: the vertex light of permutation #22 (confidence 75).** #22 of the file (36 primary words, `vita-usse.py disasm`) is #16
  with one more input and two more words: word 20 `add pa0.xyz, pa0.xyz, sa0.yyy` takes an interpolant `pa0` (a colour, the vertex program's output) plus the bias,
  and word 21 `mad pa4 = (s.w sat(R.L)) * lm^2 + pa0`, so the interpolated vertex light joins the light sum **before** `* D^2`, beside `scale * lm` and the sun.
  10 of the file's vertex programs (#4, #6-#8, #17, #19, #21, #23-#25: 48 over
  the package's copies) declare `DiffuseVertexLight0position`, the engine light of
  [engine-light.md](../ghidra/functions/vita-2048-eu-v104/engine-light.md) (`EngineFlare_SubmitVertexLight`: base `(40, 10, 4)` times `1 + gain * blend`,
  a red-orange of hue 1 : 0.25 : 0.1, the hue of the excess above). Ours already computes that light per vertex (`in.spu_light`, mean `(0.387, 0.066, 0.014)` over
  the 109,423 road pixels, hue 1 : 0.17 : 0.04) and adds it on the general path, but the program-40 branch of `shade.wesl` built `authored = prelit_road + sun_road` and
  dropped it. **Wired:** `authored = prelit_road + sun_road + spu` (`crates/mesh-render/shaders/shade.wesl`).
  Not shown: which permutation the engine selects per draw (the road takes #22 when a light is bound is the reading that fits, and the draw's program was not captured:
  RenderDoc is not installed on this machine, `scripts/vita3k-rdc-passes.py` could not run).

  | `2048-vita/empire-climb` (ours re-rendered at the pair's flags) | mean grey | `road_left` | `road_bottom_l` | `road_bottom_r` | `road_right` |
  | --- | ---: | --- | --- | --- | --- |
  | before | 19.20 | -13.4, -5.5, -3.6 | -27.6, -11.3, -7.0 | -37.5, -16.1, -10.7 | -41.6, -17.4, -12.3 |
  | `+ spu` | **16.36** | -1.6, -0.3, +0.0 | +2.1, +2.4, +2.3 | -11.7, -4.7, -2.9 | -31.6, -13.0, -9.2 |

  `2048-vita/mall`, a second circuit on the same material family: 21.25 -> 20.34. The left half of the road and the near-left road are within the +-8 band;
  `road_bottom_r` is -11.7 in red and `road_right` stays -31.6/-13/-9: the right half of the road still lacks about half of the light. Ours' light is a pool round the
  player's craft; the original's reaches farther right, where an opponent flies. Open: whether the engine lights of the opponents reach the road in the original
  (`EngineFlare_SubmitVertexLight` is gated to the player's ship, but the gate's removal of the opponents' lights worsened this pair, 23.01 -> 23.38), and the light's
  `Distance`/`Radius` for 2048's `Ships\` roster.
- **The right-hand residual and the other road materials (2026-12-07, round 3).** The pavement and marking pixels outside program 40 (7,930 pixels, grey 0.4-0.6) keep their
  bias (theirs minus ours +33/+12/+11 after the program-40 fix, +34/+12/+11 before) while program 40's own is now +13.6/+5.9/+4.0, and ours' general path already adds the vertex
  light to them (removing it moves them by -4/-2/-1 only), so they lack nothing a permutation supplies: they are short of the same light, far from the craft. What reaches
  them is the selection of lights per draw, read in [engine-light.md](../ghidra/functions/vita-2048-eu-v104/engine-light.md) ("The per-draw selection"):
  the original takes the first six lights of its insertion order that overlap the draw's bound, and the gate that was read as "player only" is not one. Switching
  `player_only` off gives `empire-climb` 14.70 (`road_right` +11.6/+7.9/+4.9) and `mall` 21.12 (from 20.34), so it is not wired; the order of the original's candidates is the open term.
- **Not done:** the composite pokes (`BloomFactor` at `0x815cb93c` of `EnvInfo` at `0x815cb528`, `ExposureScale` at `+0x41c`) never ran: three boots in a row stalled on the way
  to the Game Mode grid, after four good ones the session before; the recipe (`--ram-poke 0x815cb93c=0:f32@22 --ram-poke 0x815cb93c=0.3:f32@30`) is the one the other pokes
  used.

Every term of #16 that can be probed (the sun through `N.L` and `lm.a`, `scale * lm`, `bias`, the specular, `s.w`) agrees with the original within the pose
error; the missing light was the vertex light of #22.

**Omega: checked, applies, not wired.** The sun, `scale * lm` and fog results above are 2048 live probes; no Omega road frame is trusted (shadPS4 race shots are not used), so the excess is **not checkable** on Omega until its GCN program for this file is read. Omega ships the same file (`data00.psarc`,
`Data/environments2048/shared/objectlibrary/materials/fc16_phong_Alpha_normal_SpecPow.rcsmaterial`) naming the same engine
uniforms; ours gives it no program-40 slot on PS4 (`vita_phong_spec_pow_slots` returns none), and its GCN programs are not read.

## The track surface's decal pair, `uv1_uv2` (2026-12-07, `ec-markings`)

**Claim.** Empire Climb's road markings render across the road in the original (thin white bars at right angles to the lane), and as wide blocks
along it in ours. **True**, and the cause is not a rotation: ours read the wrong half of one vertex attribute.

**Where it lives.** `OAG_SKIP_MATERIAL=road_a_decals` removes the road under the bars on `2048-vita/empire-climb`; `OAG_ONLY_MATERIAL=decal_lerp.rcs` draws
the strips across the right lane (14.8 units along x, 4.2 along z) that sit exactly where the original's bars are. The family is four shared material files
(`fc17_Blend_TrackSurface_Decal_Lerp`, `..._Lerp_Alpha`, `fc18_Blend_TrackSurface_Decal_Lerp`, `fc20_Blend_TrackSurface_Decal`; `objectlibrary/materials`,
identical in `data.psarc` and both `patch-v104` packages, none in the DLC packages), used by six circuits' `track.rcsmodel`: Arena, Bridge,
Cathedral, Mall, Square and Tower (Empire Climb: 33 submeshes, 208 triangles).

**The law (confidence 90).** `scripts/vita-gxp.py dump` on the four files' programs: every vertex program takes `position` and one four-component
attribute `uv1_uv2`; every fragment program has `DiffuseAlphaMap` (sampler 0, interpolant 0) and `DecalMap` (sampler 1, interpolant 1). The unlit vertex
program (`scripts/vita-usse.py disasm ... 0`) is `mov o4.xy, pa4.xy` and `mov o6.xy, pa6.xy`, so interpolant 0 is `uv1_uv2.xy` and interpolant 1
`uv1_uv2.zw`; the fragment program is, in all four files,

```text
c = lerp(A^2, B^2, B.a)         A = DiffuseAlphaMap(uv1_uv2.xy), B = DecalMap(uv1_uv2.zw);  then the fog mix on interpolant 2
```

(`fc17_..._Alpha` writes `B.a` as the output alpha, the others multiply by `c15.y`, unread). The sampler hashes are `~crc32` of the names (`DiffuseAlphaMap`
`0x7bdc2a45`, `DecalMap` `0xe1e7d138`); the material's `DecalMap` is `road_a_decals_d_a` (the 1024 by 1024 atlas: arrows, KEEP CLEAR, a stop line and a
zebra crossing), its `DiffuseAlphaMap` `road_a_simple_ds` or `road_a_ds`.

**The cause.** The declaration lists `uv1_uv2` (`0xed1f9a58`, `~crc32("uv1_uv2")`, four halves at byte 24) and two entries named `uv1` and `uv2`, both at byte 28
(the second half's offset; the same shape as `2048_shipshield_old`'s `Uv1_Uv2`, "nothing explains them"). The generic diffuse pick takes `uv1`, so ours sampled the
**road picture** with the **atlas's** pair: the non-alpha members carry two different pairs (`.xy` the road's tiling, e.g. u -3.7 to -0.2, `.zw` the atlas
cell, e.g. u 0.18 to 0.24), so a few texels of `road_a_ds`'s white markings were stretched over a whole strip: the wide slanted blocks, which read as the markings
rotated a quarter turn. Ours also never laid the atlas over the road picture (the lerp by `B.a` was unread), so the stop lines and zebra bars did not
appear. The alpha member carries the same pair twice (`xy == zw`), so the pair choice alone does not change it.

**Wired.** `mesh::rcs::psp2::decal_lerp` admits a material by its `DecalMap` sampler, reads the packed pair as `oag_rcs::rcsmodel::psp2::SubMesh::packed_texcoords`
(`vertex_decl::LOWERCASE_UV1_UV2_HASH` joins `UV1_UV2_HASH` in `packed_uv_pair`), puts `.xy` on the diffuse coordinate and `.zw` on `texcoord2`, and rides the
tarmac roads' mode 14 with its dirt weight 0 (`c = lerp(c, atlas.rgb, atlas.a)`, the same combine; the taps are linear on both sides). Pinned by
`psp2_decal_lerp_ground_truth::empire_climbs_decals_read_both_halves_of_the_packed_pair` (every decal vertex carries the file's `(xy, zw)`, some with two
different pairs, the fifth binding is the atlas): dropping the plan call or the packed pick turns it red.

**Measured** (`scripts/compare-rerender-ours.py`'s `rerender` on copies of `2048-vita`, 960x544, mean grey of the pair; before is main `3978a6bcb`):

| Pair | Before | After |
| --- | ---: | ---: |
| `empire-climb` | 16.36 | **15.77** |
| `mall` (ships decals, none in the grid frame) | 20.34 | 20.34 |
| `moa-therma` (none in the model) | 25.39 | 25.39 |

The other thirteen `2048-vita` pairs re-render at the same score to two decimals. The right-lane box `(600,190)-(960,340)` shows the original's two long thin bars and
the wide pale bar at the lane's edge in the same places and orientation after, where before it drew one wide slanted block; the remaining colour gap there is the
light (`ec-road-terms`).

**Omega: checked, applies, not wired.** Omega re-ships all four files (`data00.psarc`, `data05.psarc` of the patch) and draws them on `cathedral` (17 submeshes,
`fc18`) and `bridge` (6, `fc17_..._Lerp`) `track.final.rcsmodel`, with the same `uv1_uv2` attribute read on every one of the 23 submeshes. Its GCN
vertex and pixel programs for the four files were not read, so `decal_lerp::plan` returns on a PS4 model and Omega keeps the generic reading.

## The video screens' cell overlay (2026-12-14, `2048-video-billboards`)

`videoscreen_fc02_patternoverlay`'s unlit fragment programs (`scripts/vita-usse.py disasm`,
`patch-v104/PSP2/data2.psarc`, programs #1, #3, #5; six primary instructions) sample
`VideoScreenTexture` (interpolant 2) and `ScreenCellTexture` (interpolant 1) and end:

```text
pa2 = screen * screen        pa0 = cell * cell
pa2 = pa2 * pa0 - fogColour
out = vis * pa2 + fogColour, alpha 0 (mul by c15.y = 1 over `xyz0`)
```

So `fog(screen^2 * cell^2)` with no ambient or sun (confidence 90: read from the bytes; checked
by drawing a flat 0.5 screen, which reads 67 against the predicted 65). `fc05_..._vdrift`,
`fc06_..._static` and `fc08_..._rgbwave` multiply `cell^2` the same way around their own distorted
screen taps. The vertex input is `CellUVs_VideoScreenUVs` (`0x0385e70c`, four halves): `.xy` the
cell's coordinate (`v` runs -1 to 2, so the 64x64 `videocell_scanlines` tiles three times),
`.zw` the screen's.

**Wired** (`mesh::rcs::psp2::emissive_add`, `Emissive::program` mode 43) on the 426 screen
submeshes of the five archives that carry the pair: every `fc02`, `fc05`, `fc06` and `fc08` one.

## The scrolling variant (2026-12-14, `2048-video-screens-residue`)

`videoscreen_fc02_patternoverlay_scrolling` (71 submeshes) ships the same fragment program as the
still one (binary guid `0xdc50ecf3`), with the samplers renamed: `DiffuseMap` the screen,
`EmissiveMap` the `videocell_*` cell. Its vertex input is `Uv2_uv1` (`0xfc0b88ae`, four halves,
`.xy` the cell, `.zw` the screen, the same split as `CellUVs_VideoScreenUVs`), and its secondary
program computes `-time * TimeScaler` and the primary adds it to the cell's `v`
(`scripts/vita-usse.py disasm <data2.psarc>:environments/tower/materials/videoscreen_fc02_patternoverlay_scrolling.rcsmaterial 0`):

```text
secondary:  mov i0.-y, sa34.-y ; mad sa2.-y, i0.-y, -sa34.-x, i0.-0   ; sa34 = time, sa35 = TimeScaler
primary 19: add pa4.-y, pa4.-y, sa2.-y                                 ; the cell's v
```

So `v_cell = v - time * TimeScaler` (confidence 85: the operands are read; `time`'s unit is taken
as the scenery clock's seconds, **chosen**, as for the other 2048 scrolls). `TimeScaler` is authored
per instance (0.534 on Tower's). The only other materials that declare `Uv2_uv1` are
`fc02_effects_uscroll_scanlines_emissive` (85 submeshes), which the reader now fills too and nothing
draws from.

**Wired**: `emissive_add` admits the variant by its `EmissiveMap` sampler and `TimeScaler`, writes the
rate into the screen entry's `scale`, and mode 43 reads the cell at `v - time * scale`
(`psp2_decal_lerp_ground_truth` for the files, `psp2_video_screen_lit_path` for the shader).

**Omega: checked, applies, not wired.** Omega ships `videoScreen_fc02_patternOverlay_scrolling*`
(Mall and the shared object library, including `Bloom` and `RT` forms); their programs are unread
and `emissive_add` admits the screen family on Vita only.

## The video screens' brightness (2026-12-14, `2048-video-screens-residue`)

The screens sample an atlas the executable draws each movie frame into, not the movie itself.
Static reading of `eboot.elf` v1.04, confidence 85 (no live read):

- **The atlas.** `FUN_810159aa` (`0x810159aa`) creates a 256x1536 colour surface at `0x815c3c3c` and
  cuts 12 256x128 textures out of it (`SceGxm` NID `0xE6F0DB27`), one per cell, at slot `+0x95c` of
  12 slots of `0x970` bytes (`0x815c3d88` on). It sets `sceGxmColorSurfaceSetGammaMode` (NID
  `0xF5C89643`) to `0x1000` (BGR) on that surface: **the surface encodes sRGB on write**. The 12
  per-cell textures get two more calls (NIDs `0x8699ECF4` and `0xFA22F6CC`), neither of them
  `sceGxmTextureSetGammaMode` (NID `0xA6D9F4DA`). A whole-surface view at `0x815c3c5c` gets the
  decode; the screens do not use it (below).
- **The draw.** When the player has a new frame, `FUN_81015bd6` (`0x81015bd6`) fills a 1x1 2D batch
  with 12 quads, cell `i` at the movie's column `i >> 2`, row `i & 3`, at strip row `i/12`, each with
  vertex colour `(b, b, b, 255)` where `b = trunc(v * 255)` clamped to a byte and `v` is the float
  `+0x464` of the lighting object, `"Lighting.Billboard brightness"` (string `0x81508ab4`, default
  0.8 from the registrar). `FUN_8103f11e` section 3 binds the atlas (`FUN_81015f90`) and draws the
  batch (`FUN_812f243a`).
- **The sampling.** `FUN_81015006` rebinds every material texture whose name contains
  `billboard<N>` to slot `N`'s per-cell texture, not the decoding view
  ([2048-status.md](2048-status.md), "Video screens"). So a screen samples `srgb(movie * b)` in
  whatever program its material runs (`videoscreen_*`, `fc01_video_emissive`,
  `fc01_emissive_simple`, `sign_emissive_glow`), which then squares it as it does any picture. The
  bind and the draw share the same condition in a Zone race on a native circuit; here a Zone race
  reads the circuit's own `track.envsettings` (Tower, 0.4).

Textures that name no number (`billboard_slimecreatures`, `billboard_spacewalk`, on
`videoscreen_*`) are not rebound, so they are sampled as authored, with neither the brightness nor
the encode. No pair frames one.

**Here** the law is in the cell texels: the movie worker's RGBA conversion maps every colour byte
through `srgb(byte / 255 * b)` (`oag_raceplay::video_screens`), so no shader knows about it.

Authored values: `Lighting.Billboard brightness` is 0.4 on Tower and Altima, 0.6 on Park and Subway,
0.8 on the other native circuits but Cathedral (1.4, which the byte clamps to 1).

**Measured** on copies of the 27 `2048-vita` pairs (`scripts/compare-rerender-ours.py`), 2026-12-14:

- Empire Climb's `billboard2` screen (`fc01_video_emissive`), white wall at `750,60` 12x8: original
  87,87,89, ours 88,89,90; without the law 164,165,170. The movie's colour range and matrix and
  the encode are confirmed to within 1 level.
- The `videoscreen_*` screen at `640,90` 22x30: original 56,54,47, ours 67,65,55 at the pair's
  tick (movie 3.05 s), 62,59,50 at tick 348 (5.8 s). Cell 1's yellow panel is blank at 3 s and
  carries typed text rows at 5.8 s, and the original's frame has dark rows there; its bright rows
  read what ours does. 5.8 s is picked by eye: the pair does not record the movie's position.
  That closes about half the excess (11 levels of red to 6).

**The movie frame does not explain the box** (2026-12-15, `2048-movie-position`, confidence 80, one Vita3K boot):
a burst of 90 Empire Climb grid frames 0.162 s apart (HUD first frame at 2.78 s), the box `640,90` 22x30 read on
each, against ours rendered at every 20 ticks from 0 to 960 (`--ticks`, the pair's flags):

- Over the whole burst the original's box reads 50 to 56 red (grid frame 56,55,48); over the whole movie ours
  reads 62 to 68 (62,60,51 at 6 s, 68,66,57 at 4.1 s). **No movie frame brings ours within 2 levels**: the least
  difference is 6 levels of red, the best-matched frame 12.
- Fitting the original's series on ours' with a time shift and one gain per channel gives a shift of +1.1 s
  (ours tick / 60 = seconds after the HUD's first frame + 1.1; the clock is host wall time under a load of 22
  to 40, so the shift is +-0.3 s at best) and gains 0.835, 0.830, 0.836 with a residual of 0.02: the same
  law at every frame, a gain of about 0.83 on the screen. The movie's last frame (ours from tick 700, 65,64,62)
  is held in both.
- It is not the box: the box covers the same panel (an overlay of both frames) and the yellow panel alone reads
  65,64,48 against 81,79,58. It is not the cell's mip level: forcing the cell to the base level moves ours from
  67,65,56 to 67,65,55.
- What differs in the picture: the original's yellow cell carries broad dark bands, ours is smooth. Ours' cell
  alone (the shader returning `cell`) reads a flat 183 with thin light rows; the decoded
  `videoCell_scanlines.gxt` (`PVRTII4BPP`, 64x64, 5 levels) is a period-4 row pattern 198, 228, 247, 228. A
  sinusoid that narrow squares to about 0.78 on average, so a gain of 0.83 more needs a deeper pattern than the
  decode gives or a different tap. **Unread: the texels Vita3K samples** (a RenderDoc capture of the draw, or a
  hand decode of the first level's blocks, `00aaffaa 1663defb` repeated); `pvrtc.md`'s checks cover photographs
  and no shipped texel uses the punch-through mode, so a two-colour pattern this narrow is the case least
  tested.

**The cell's file decodes correctly by the published rule** (2026-12-15, `2048-movie-position`, confidence 90): all 256
level-0 words of `videoCell_scanlines.gxt` are the one word `0xfbde6316aaffaa00` (`Op` 1, `H` 0, `M` 0, colour A
198,198,187, colour B 247,247,247, modulation rows 0, 2, 3, 2). Read by hand from the Khronos rules (standard
bilinear, weights 0, 3, 5, 8), the rows are 198, 228, 247, 228, which is what `oag_texture` returns (to 2 levels in blue,
the 4-bit expansion); with every word equal there is no neighbour to blend, so no mode or word-order choice can
move it. So the file's texture is not wrong in ours. What stays unread is Vita3K's own decode of the same word (it
decodes PVRTC-II on the CPU) and the draw's real binding: a RenderDoc capture was tried on one boot and stalled
on the campaign map at 1 fps (host load 46), the known failure of `vita3k-capture.md`, "RenderDoc: the passes of
one frame". The 0.83 gain is **not** explained yet: the cell's mean through the square is 0.78, and what Vita3K
would have to return for 0.83 on top is not known.

**The bands are static and fixed to the screen** (2026-12-15, `2048-movie-position`, confidence 75): a column down the
yellow panel (`641..648`, rows 88..121) on burst frames 20, 24, 28, 32 and 36 repeats to within 2 levels, so nothing
scrolls and the movie does not move them. The profile runs 50 to 76 (grey) with a period of about 6.5 px and four
to five bands over the panel; ours at tick 180 runs 76 to 83, flat. The panel's `v` wraps 3 or 4 times in ours
(a debug render of the fractional cell coordinate), so one band per tile is the shape to look for. The authored
levels of `videoCell_scanlines.gxt` are each one repeated word and cannot make a per-tile band: level 1
`0xf7bd6738ff00ff00`, levels 2 to 4 `0xef7b6f7affffffff`. Unread: the scanline coordinate's scale and offset and
the sampler's address mode and LOD in the draw (the RenderDoc read above).

**Open:**

- About 1.2x is left on that box and it is **not the movie's frame** (2026-12-15, `2048-movie-position`, below).
  The original's dark rows are bolder than ours; the one value that decides it is the decoded
  `videoCell_scanlines` texel rows as Vita3K samples them.
- The faulty screens' own distortion (vertical drift, static, RGB wave) is not drawn.
- The atlas also receives the advert-card models (`FUN_810152ce`); whether their colours round-trip
  the same way is not checked.
- Omega, brightness: **checked, differs** (no movie ships).


## The Zone screens (2026-12-21)

A native circuit's `trackZone` model draws its video screens with
`environments/shared/objectlibrary/materials/ZoneMaterials/zonefc01_video_emissive.rcsmaterial`,
not the race model's `Fc01_video_emissive`. Read from the two files' technique tables in the v1.04
patch `data2.psarc` (confidence 90, static; no Zone frame of the original). A technique record is
`(vertex back end, lighting permutation, variant, ?, vertex record, fragment record, ...)`
(`python3 scripts/vita-gxp.py techniques <source>` lists them), and each program record names its
`GXP` at `+0x0c`:

| Technique | Race screen's fragment | Zone screen's fragment |
| --- | --- | --- |
| `Directional` | #3: `t^2` under fog, reads `Texture1` and `fogColour` | #3, the same |
| `ZoneMode2048` (scenery) | #33 / #59: the growing Scene paint, lit | **#35 / #62: word for word the race screen's #3** |
| `ZoneTrack2048` (road) | #35 / #61: the growing Track paint, lit | #37 / #64: the growing Track paint, lit |

`ZoneMode2048` is the slot every instance that is not `wohdtrack` draws with: `fc01_dummy`'s
`ZoneMode2048` points at its #33, the growing Scene paint ([2048-zone-growing.md](../rendering/2048-zone-growing.md)).
So a Zone screen is unlit, like the race one. `scripts/vita-usse.py disasm` of the Zone #35 is four
words (`mad` pairs for the fog, one `mul`), identical to #3.

Of the eighteen `zonematerials/` names on the Vita packages only this one is the counterpart of a
material the unlit matcher names; the others are Zone families of their own (`Zone_Colour`, window
gradients, pixel cubes), which this match does not touch.

**Ours** (`is_vita_unlit_emissive`, `crates/mesh/src/mesh/rcs/psp2/vita_slots.rs`) matches the file
name. Seen headless (960x544, `--mode zone --autopilot`): Mall tick 900, the window wall's changed
pixels' mean RGB goes from 175,56,163 to 97,47,95; Tower tick 1500, a screen at `531,101` to
`608,153` from 138,106,113 to 99,83,89. No original Zone frame: a native Zone event does not load in
Vita3K ([2048-zone-composite.md](../rendering/2048-zone-composite.md), "Reaching a native Zone event
in Vita3K").

**Omega: checked, applies, not wired.** Its `zonefc01_video_emissive` (`data08.psarc`, `gcn_dump
--summary`) has the same shape: the screen's pixel programs read `Texture1` and `fogColour` only,
beside one growing Track program and no Scene one, where its race screen has both. Ours gates this
match off on PS4 and passes Omega's `trackZone` over; whether another PS4 path draws its race screens
unlit was not checked.

## The start beam is unlit (2026-12-16, `2048-start-beam`)

**Claim (from play):** Queens Mall's start beam draws a one-pixel saturated red line with a white-pink core where the
original draws a dim red band.

**Owner (confidence 90, read off the file and the frame).** `mall/track.rcsmodel` material #1408
`fc01_effects_vscroll_emissive_alpha_glow` (picture `start_grid_laser_da`, state `0x39`), one submesh, shape
`trackpart02:beamShape`, 36 triangles: a four-sided tube 0.5 unit across along x 645.6 to 695.2 at (y 261.1, z 1245.2).
`OAG_SKIP_SLOT=1408` removes the red line and its white core and nothing else; the teal ticks beside it are material #1409
(`Track_A_Glass_Etched_custom`, the glass floor), not the beam.

**Cause (confidence 70).** The submesh binds a lightmap, so it took the lightmapped lit path: lightmap and sun added to
the picture, which saturates. The material's own fragment programs say otherwise. Hashing each program of the file and
reading the ones Vita3K cached for a race (`~/.cache/Vita3K/shaders/PCSF00007`, SPIR-V through `spirv-cross`): the
two-lane programs (indices 3, 5, 12, 16, 18, each 0x12b bytes, declaring `EmissiveAlphaMap` and `fogColour` and no
light uniform) compute `rgb = mix(fogColour, tex.rgb^2, visibility)`, `a = tex.a`. That is `fc01_emissive_simple`'s law,
so `vita_slots::is_vita_unlit_emissive` lists the name and the draw takes `NO_AMBIENT | NO_SUN` like its family. The
lightmap variant (vertex 9 / fragment 10) outputs the lightmap's alpha and samples no picture; which variant the
original binds for this submesh is inferred (a lightmap sampler is listed beside the picture), not captured.

**What moved.** Row 175 of the `mall` pair at x 470 / 500 / 530, ours: `(255,174,181) (255,91,79) (255,192,201)` before,
`(164,130,136) (146,54,47) (164,143,150)` after; the original has no sampled pixel above `(103,57,43)` in its band (columns 450, 470, 500, 510, 530; rows 163
to 168). Whole-picture grey of the 16 pairs: only `mall` (16.90 to 16.88) and `empire-climb` (12.48 to 12.50) move,
both under 0.05; the other fourteen are identical to two places.

**Empire Climb (looked at 2026-12-16).** The original's grid frame has the same beam, faint (about 10 levels of red over
the road at column 480, rows 173 to 174); ours drew none visible before this change and draws one about 80 levels over
the road after it, so the beam is now there and too strong. The purple panels and the trees the original shows at Queens
Mall's line are in that frame as well and missing from ours, so neither is particular to one circuit.

**The draw, captured** (2026-12-23, `start-line-capture`, the same frame as "The start line's purple panels are a
Vita3K decoding artefact"; Queens Mall, one boot, **seen once**).

- **Blend** (confidence 90): `SRC_ALPHA`, `ONE_MINUS_SRC_ALPHA`, add, **on colour and on alpha**. So the alpha left in
  the target is `a^2 + dst_a * (1 - a)`. Not HD's `SRC_COLOUR`/`ONE`, which ours takes "by equivalence"
  ([rcsmaterial.md](rcsmaterial.md), "The start-grid laser is inherited by equivalence"). Wired on the Vita for this material
  name (`psp2::transparency`), see "Wired" below.
- **State** (confidence 90): depth test less or equal, depth write **off**, back faces culled.
- **Order**: the frame's blended draws are far to near by their mesh object's distance from the eye, and the beam is the
  nearest of them. It has no place of its own
  ([draw-order.md](../ghidra/functions/vita-2048-eu-v104/draw-order.md), confidence 92).
- **Program** (confidence 90): fragment program #22 of the material, `rgb = mix(fogColour, tex.rgb^2, visibility)`,
  `a = tex.a`, no lightmap and no light: the inference above, confirmed. At x 500 the sample `(0.937, 0.078, 0.023, 0.31)`
  outputs `(0.876, 0.007, 0.001, 0.31)`. Vertex program #48 writes exactly `viewProj * position` (checked on every index):
  **no extrusion**.
- **Size on screen** (confidence 85): x 435.4 to 575.4, y 238.0 to 239.4 of 960 by 544 at this camera, about 140 by
  1.4 px. The scene target holds it on one row (y 238): `(0.321, 0.051, 0.126)` over `(0.04 to 0.09)` neighbours.
  The composite holds `(0.19, 0.09, 0.12)` there.
- **Texture**: `start_grid_laser_da`, 64 x 64, magnified at this pose, so level 0; the Vita3K tail-level fault above does
  not touch it.
- **The dim five-row band was not reproduced.** The composite's red-minus-green at x 500 peaks on one row (27 against 9 to
  12), and the pair's `theirs.png` peaks on two rows (y 184 and 185, about 30 against 8). Whether the bloom widens it
  was not measured: the alpha the beam leaves in the target is what feeds the glow.
**Wired** (2026-12-23). The Vita path gives this material `SRC_ALPHA`/`ONE_MINUS_SRC_ALPHA` on colour and alpha, and
puts it after the blended draws whose state word writes depth and before the ones that do not. Culling and depth write
come from the state word (`0x39` culls and writes no depth; Subway's two models author `0x3d`, which writes depth, and
ours honours that, **chosen**: the capture is of Queens Mall alone). Ours tests `Less` where the capture reads less or
equal; the tube is coplanar with nothing, so no pixel depends on it (inferred, not measured).

**Measured on the `mall` pair** (the beam sits at row 175 of ours and row 184 of the original's frame there, the
original's camera sitting lower; each beam is sampled on its own row). At x 500: original `(58,21,22)`, ours before
`(139,50,44)`, ours after `(64,31,27)`, within 10 levels on every channel. The median of columns 440 to 575 is
`(68,28,35)` in the original and `(81,44,34)` in ours, and columns 470 to 530 read teal-grey, up to 80 levels of
green over the original: the track's far speed pads (slot 0) lie under the beam in ours and show through the see-through
beam (they showed as a white core under the additive one). The original frame has no teal there; **open**. Only the
beam's row and its bloom halo move on `mall` and `empire-climb`, `sol-2` has no changed pixel, and HD's Talon's Junction
and Tech De Ra stills are identical (AE 0).

**Empire Climb after wiring**, column 480: the original reads `(118,80,66)` on row 173, ours `(199,107,91)` before and
`(118,82,68)` after. The other rows within 36 of the beam move by at most 11 levels, taken to be its bloom halo
(inferred: the change falls off evenly on both sides, and was not isolated from the reorder).

**The reorder reaches more than the beam**: on a circuit with the `_glow` beam every blended draw that writes no depth
(waterfall sheets on Queens Mall) now draws after those that do. That is the captured order; only the rendered poses
were looked at.

**Arena and bridge draw the beam with another material, wired by inference** (2026-12-23, confidence 70 for the
blend). Unity Square's `arena` and `bridge` draw `start_grid_laser_da` with `fc01_effects_vscroll_emissive_alpha` (no
`_glow`, state `0x39`, 36 triangles as on Queens Mall). Its fragment program #22 is instruction for instruction the
`_glow` one (`vita-usse.py disasm`, both files), so the colour law is the same; the blend and order were not captured
for that draw and are taken from the `_glow` capture. The name alone is not matched: the plain material paints other
surfaces, so it counts only where it binds `start_grid_laser_da`. On the grid at 960 by 544 both beams read brighter
than before (arena column 500: `(73,43,43)` to `(109,50,49)`; bridge column 300: `(62,40,39)` to `(162,67,67)`); no
original frame of either exists.

**The DLC's Vineta K is not wired**: its start line (32 triangles, state `0x39`) uses the same plain material on HD's
picture `cf_startline`, which its DLC1 siblings draw with `cf_startbeam_glow` under HD's pair. Ours draws it lit and
alpha-over.

**Queens Mall is the weaker reference for this beam**: the original's road around it carries the emulator's purple
fault ("The short-level fault over the compare pairs"). Empire Climb's is clean.

**Omega: checked, applies, not wired.** Its race models (`track.final.rcsmodel`, Altima and Mall read) draw the beam
with `fc01_effects_vscroll_emissive_alpha` from the shared library (state word `0x39`, 208 triangles), which takes
neither Vita pair nor HD's equivalence. Its `trackZone` model of Altima authors the beam with state word `0x39`, and the
material's pixel programs (GCN, `gcn_dump` on `data05.psarc` of the patch, the program at `0x2e64`, confidence 80)
sample `EmissiveAlphaMap` under `fogColour` and no light or lightmap: `rgb = mix(fogColour, tex.rgb, visibility)`,
`a = tex.a`, the Vita's law without the square in the shader (which variant the PS4 binds is not captured). Ours still
draws Omega's beam through the lit path (`is_vita_unlit_emissive` is `!ps4`-gated) with HD's `SRC_COLOUR`/`ONE`.
**The blend: not checkable.** Its `.rcsmaterial` header carries zero factors and there is no GPU readout of the PS4
draw.

**Test.** `psp2_glow_ground_truth::malls_start_laser_is_unlit` (reverting the one line turns it red).

## The alpha test reads the diffuse alpha (2026-12-16, `2048-grid-scenery`)

**Claim (from the grid frames):** the original draws green trees on Queens Mall's terrace behind the start line and on
Empire Climb's right; ours drew none.

**Cause (confidence 90).** The tree canopies are `mall/track.rcsmodel` materials #1384 to #1387
(`fc06_lambert_scalar_emissive_alpha`, state 62, mode alpha test; pictures `ol_conifer_istanbul_2_256x512_co`,
`ol_treec_newgot3d_co`, `ol_treef_newgot3d_1024_co`, `ol_treec_newgot3d_top_co`). Five of their draws reach the cutout pass
at the start (`OAG_DRAW_DUMP`: four `ol_treef` canopies at x 670 to 754, y 281, z 897 to 955 and one conifer at 698, 281, 954,
about 300 units beyond the line, 20 above the beam), so the draw list, the PVS and the state decode keep them. They paint
nothing because the slot word of a Vita material is 0 outside the alpha-lit families, and 0 reads the **red** lane of the
picture as the surface alpha (`shade.wesl`, `(in.slots >> 3) & 3`); the alpha test discards every texel of a green canopy.
`OAG_ONLY_SLOT=1383,1384,1385,1386,1387,1388` drew nothing at all before, which is how the lane showed.

**What the programs say.** Program #1, #3 and #5 of the material file (the lit, lightmap-less permutations) begin
`tst.sub.f16 p1, pa<n>.---w, sa<m>.---x` then `p1 kill`, where `pa<n>` is the texel of sampler 0 (`DiffuseMap`) the fragment
input records fetch, and end `pck pa<out>.---w, pa<n>.---w`: the alpha that is tested is the picture's own and so is the
alpha that is written. The reference is a literal word of the program (`sa10` or `sa14`, a half `0.5` in the uniform image;
the Vita reference stays HD's `0.5` here, **chosen**, until that word is decoded). `oag_rcs::gxp::alpha_kill` reads exactly
that shape from the instruction words (a vector `tst.sub` of the fourth lane of a primary register that a sampler-0 texel
occupies, a `kill` within two words), and `vita_slots::vita_alpha_kill_slots` gives a material the alpha lane when the file's
programs do and its state word is an alpha test.

**Census of every material the 22 circuit models author in mode alpha test** (`psp2_material_dump` on each
`track.rcsmodel`, then the reader over the file of each; 2026-12-16):

| family | submeshes | triangles | circuits | kill on the sampler-0 texel's `.w` |
| --- | ---: | ---: | ---: | --- |
| `fc06_lambert_alpha` | 2,015 | 77,099 | 18 | **per file**: the shared `objectlibrary` copy (the crowd avatars of Queens Mall and most circuits) and the DLC circuits' copies yes (13 to 17 of 14 to 18 programs), the copies in Queens Mall's, Metro Park's, Square's and Subway's own `materials` folders (Mall's `2fences_h`) have no `kill` in any program |
| `fc06_lambert_scalar_emissive_alpha` | 724 | 51,167 | 10 | yes, every file |
| `fc06_lambert_alphatest` | 589 | 12,048 | 4 | yes |
| `fc08_effects_crowd` | 98 | 2,296 | 5 | yes, on its own `smp` result ("The crowd"; the census read prefetched texels only) |
| `emissive_alpha_heathaze_test` | 35 | 280 | 1 | **no**, likewise |
| `jd_alphalambert_test`, `lambert_alpha(test)`, `fence_alpha`, `fc06_lambert_alpha_2sided`, `cf_alpha4glow` | 30 | 3,114 | 5 | yes |
| `jd_alphalambert`, `lambert_alpha` | 13 | 186 | 2 | no `kill` |

The `no` rows stay on the red lane (nothing changes for the heat haze or the
four circuits' local `fc06_lambert_alpha`, whose coverage the program takes from elsewhere or whose alpha is not tested).
The shared copy does `kill`, so Queens Mall's crowd avatars (47 cutout draws in the frame) now read the picture's alpha
too; `queens_malls_tree_canopies_read_the_alpha_lane` pins both that and the fence staying on the red lane. `psp2_sampler_use_ground_truth` pins the reader over every `.rcsmaterial` of `data.psarc`
(`fc06_lambert_alpha` 6 of 14 files by archive path,
`fc06_lambert_scalar_emissive_alpha` 10 of 10, `fc06_lambert_alphatest` 2 of 2, three
singletons and `detonator_mine_normal_alpha` 2 of 2, `fc06_lamber_alphaemis_alpha_cutout` 1 of 1).

**What moved.** The 16 2048 pairs, mean grey before to after (lower is closer): `ubermall` 14.15 to 13.95, `mall-speed-pad`
22.01 to 21.87, `metropia` 8.66 to 8.52, `dlc-vineta-k` 12.04 to 11.92, `tech-de-ra` 12.65 to 12.57, `moa-therma` 10.72 to
10.66 (every one down), `mall` 16.88 to 16.90 and `empire-climb` 12.50 to 12.47 (under 0.05); `chenghou-project`,
`dlc-vineta-k-speed-pad`, `modesto-heights` and `talons-junction` have no changed pixel. Canopies now stand where the
original's trees are (Queens Mall, x 465 to 575, y 148 to 162), dark until the next section's add.

**Test.** `psp2_twin_blend_ground_truth::queens_malls_tree_canopies_read_the_alpha_lane` (every vertex of a tree draw reads the
alpha lane, the crowd avatars' too, Mall's local `2fences_h` does not; reverting `vita_alpha_kill_slots`'s result to 0 turns it
red on the crowd, watched; the canopies keep the lane through `alpha_gated` once the next section's add is in), and `check_alpha_lane` now holds that a Vita
vertex reads the alpha lane only if it is alpha-lit or belongs to an alpha-tested draw.

**Omega: ported.** Omega's builder gives every material the alpha lane already ([omega-status.md](omega-status.md), "The
alpha lane"); this change touches only the `!ps4` path. The GCN programs of the same families are not read here.

## A blended surface covers by its own output alpha (2026-12-16, `2048-graffiti-gantry`)

**The defect.** Rockway Stadium's graffiti (`fc06_lambert_alpha`, state word 61, blended) drew with a solid pink ground
and no black paint: a Vita surface took its coverage from the picture's red lane, and only an alpha test moved it to the
alpha lane (above). `graffiti01..04_d.gxt` hold the cut-out in alpha and pink (red 255) where alpha is 0.

**The programs** (confidence 90, instruction words of the arena file and a census of every blended material). Every
colour permutation ends `pck.f16.f16 pa<o>.---w, pa<s>.---w`, `pa<s>` the texel the fragment input records fetch from
sampler resource 0, with no earlier write to that lane. Each file also holds one two-instruction permutation
(`mov.f16 pa0.xyzw, pa0.wwww`) that shows the lightmap's alpha; it draws no surface and is not counted.
`oag_rcs::gxp::output_alpha` reads this; it agrees with a `scripts/vita-usse.py` listing of every blended material.

**The rule** (`vita_slots::vita_alpha_lane_slots`). A blended draw reads the alpha lane where all of its file's colour
permutations copy the sampler-0 texel's alpha, that sampler is the picture the draw binds, and, **chosen, not
measured**: not (the material has no HD blend pair and its picture is 255 on every texel). The blend equation is not
in the file (`mesh::rcs::psp2::transparency` draws
alpha-over for names HD does not author), and under alpha-over a solid picture turns solid, black background and
all. The original's equation for those is **open**; the state words of blended materials take the values
41, 45, 57, 61, 105, 109, 121, 125, 173 and 189.

**Census** over every `.rcsmodel` of `data`, `dlc1`, `dlc2`, `data1` and `data2` (circuits, craft, weapons, HUD),
counted as distinct material files and state blocks in mode blended: 128 read the alpha lane, 18 keep red for a solid
picture, 1 keeps red because sampler 0 is not the bound picture, 189 keep red because their programs do not copy that
alpha (a constant, a vertex alpha, a product, a second picture, or an instruction this reader does not decode).
`psp2_sampler_use_ground_truth` pins the reader's count per family over `data.psarc`.

Alpha lane: `cf_startbeam_glow` 14, `fc06_lambert_alpha` 11, `fc01_effects_vscroll_emissive_alpha_glow` 9, `cf_tree` 6, `fc01_emissive_simple_alpha` 6, `jd_alphalambert` 6, `fc06_lambert_alphablend` 5, `lambert_alpha` 5, `fc01_emissive_alpha_emistint` 4, `fc06_effects_vscroll_emissive_alpha` 4, `fc12_phong_alpha_emistint_spectint_specpow` 4, `fc01_effects_vscroll_emissive_alpha` 3, `mr_uvanim_em_alpha` 3, `cf_uvanim_emssive_alpha` 2, `emissive` 2, `fc06_lambert_scalar_emissive_alpha` 2, `glass_reflect_opacity` 2, `glass_texture` 2, `loopmaterial` 2, `uvanim_diffuse_emissivealpha` 2, `aa_glass_reflect_opacity_normal` 1, `aimi_text` 1, `alpha_emissive` 1, `animating_traffic_cheaper` 1, `animlights` 1, `base_diffusealphaemissive` 1, `cf_fx350_noalpha` 1, `cf_uvanim_emssive_glowtint_alpha` 1, `dc_diffusetexturealphaemissive` 1, `dc_hologramsigns` 1, `dc_hologramstars` 1, `diffuse_plus_alpha` 1, `diffuse_with_specular_oppos_alpha` 1, `emissivealphalights` 1, `fc02_effects_uscroll_vscroll_colour_emissive_alpha` 1, `fc02_effects_vscroll_colour_emissive_alpha` 1, `fc06_lamber_alphaemis_alpha_cutout` 1, `fc06_lambert_alphablend_colouremissive` 1, `fc06_lambert_emissive_scaler` 1, `glass_reflect_opacity_glow` 1, `glass_reflect_opacity_normal` 1, `grass_overlay` 1, `jd_lambertalpha` 1, `jd_uvanim_emissivealphamultiply` 1, `lambert_alpha_02` 1, `lambert_alpha_v02` 1, `mesh_colour_constant` 1, `pb_window_o` 1, `scanlinetext` 1, `simpletextureandtexturealpha` 1, `simpletextureandtexturealphauvoffsetscale` 1, `vertexcolourandtexturealpha` 1, `windowlight` 1, `wo2048_muzzleflash` 1.

Red, output alpha not the sampler-0 copy (`fc07_lambert_alpha_uvanim_5x5colume` 6 has since moved to the alpha lane, "The flags cover by their own alpha"): `constantmaterial_vertalpha` 4, `emissive_bloom` 3, `emissive_lights` 3, `hd_absorbinternal` 3, `holographic_test` 3, `lightbarrierframeglow` 3, `nr_billboardholographicscanlines` 3, `2048_magnetic_shield` 2, `basicalpha` 2, `biodome_reflect` 2, `cf_plasma_glow` 2, `debris` 2, `detonator_bomb_equaliser` 2, `detonator_bomb_explosion_range` 2, `detonator_bomb_explosion_shockwave` 2, `detonator_bomb_lightrays` 2, `detonator_bomb_rays_plain` 2, `detonator_deathshell` 2, `detonator_emissive_bloom` 2, `detonator_shield_plasma` 2, `detonator_shield_plasma1` 2, `dg_zonelights1` 2, `electricity` 2, `explosion_kaleidoscopic` 2, `glass_texture` 2, `glassalpha` 2, `hd_bomb_halo` 2, `hd_bombfire_bloomring` 2, `hd_bombfire_residue_glow` 2, `hd_bombfire_shockwaves_glow` 2, `hd_detonator_cannonbolt_halo` 2, `hd_leachbeam_ball_glow` 2, `hd_leachbeam_bloomring` 2, `hd_mine_halo` 2, `hd_missile_explosion_lightrays_glow` 2, `hd_missile_explosion_shockwaves_glow` 2, `hd_muzzleflash` 2, `hd_plasmahalo_glow` 2, `hd_plasmaring_glow` 2, `hologram` 2, `lightbarrierpanel` 2, `lightbarrierpanel_new` 2, `lightbarrierpanel_new_additive` 2, `lightbarrierpanel_new_additive_rays` 2, `lightbarriershockwave` 2, `plasmasphere_glow` 2, `plasmasphere_subtractive_glow` 2, `rainbowribbon` 2, `reticule1` 2, `scanlinebillboard` 2, `2048_absorb_effect` 1, `2048_engine_additive` 1, `2048_glass` 1, `2048_leech_effect` 1, `2048_ship_glass_dg` 1, `2048_ship_lights` 1, `2048_ship_lights_non_flashy` 1, `2048_shipshield_old` 1, `2048_wire_pulse` 1, `and_arrowmaterial` 1, `and_waterfall` 1, `cf_add_point` 1, `cf_constantcolourglow_ramp_03` 1, `cf_glow_tube` 1, `cf_laserrail` 1, `cf_plasma_glow2` 1, `cf_plasma_glow3` 1, `cf_waterfall` 1, `detonator_hd_absorbinternal` 1, `emissive_constant` 1, `empgauge` 1, `empgauge_rays` 1, `etched_glass` 1, `fc02_effects_vscroll_emissive_alpha_vertexcol` 1, `fc16_phong_alpha_tintspec_normal_alpha_alpha_specpow` 1, `fc17_blend_tracksurface_decal_lerp_alpha` 1, `fc17_effects_vscroll_wateredge_vertexcol` 1, `flame_test` 1, `glass_colour_spec_trans` 1, `glass_texture_clamped` 1, `glass_texture_customr` 1, `glass_texture_n` 1, `glass_texture_wrecked` 1, `glasstest` 1, `hd_electricity` 1, `hd_enginetrail` 1, `hd_enginetrail_bluered` 1, `hd_enginetrail_red` 1, `hd_leachbeam` 1, `hd_mine_beacon_rays` 1, `hd_missile_explosion_core_glow` 1, `hd_rockettrail` 1, `hd_rockettrail_shadow` 1, `hd_shipshield_old` 1, `hd_waketrail` 1, `hexagonalshield` 1, `hexagonalshield_alpha` 1, `hexagonalshield_rich` 1, `hologram_strip` 1, `hologram_strip_spec` 1, `holographic_projector2` 1, `j_alphascalar` 1, `leacheffectmat` 1, `mr_diffuse_emissive_alpha_glow_specular` 1, `mr_uvanim_em_glow` 1, `mr_uvanimdiffusealphaemissive` 1, `mr_waterfall` 1, `mt_additive_glow_outline` 1, `mt_diffuse_alpha_invert` 1, `mt_windows_a` 1, `nitro_perspex_debris` 1, `nitro_perspex_debris_edit` 1, `nitro_perspex_new` 1, `nitrogauge` 1, `nitrogauge_new` 1, `nr_alphatransparentholo` 1, `reflectplane_dc_seawateredging` 1, `scanlinebillboard_alphaboost` 1, `scanlinebillboard_desaturate` 1, `screen_test` 1, `tech_de_ra_cloud_effect` 1, `temp_glass` 1, `tunnel_fx_glass` 1, `uv_distortion` 1, `wes_billboardholographicscanlines` 1, `zonebattle_shield` 1.

Red, solid picture on the chosen equation:

| family | under | picture |
| --- | --- | --- |
| `cf_tree` | `dlc1/environments/moa_therma` | `ol_tree_birch_bark_c.gxt` |
| `cf_tree` | `dlc1/environments/moa_therma` | `ol_tree_canada_bark_1_c.gxt` |
| `cf_tree` | `dlc1/environments/moa_therma` | `ol_treemonzabrownshowbark_c.gxt` |
| `fc01_emissive_simple_alpha` | `dlc1/environments/amphiseum` | `ag_landscape02.gxt` |
| `fc01_emissive_simple_alpha` | `environments/subway` | `stationinteriorlight_e.gxt` |
| `fc01_emissive_simple_alpha_singlesided` | `dlc1/environments/amphiseum` | `ap_ad_temp_03.gxt` |
| `fc01_emissive_simple_alpha_singlesided` | `dlc1/environments/amphiseum` | `ap_ad_temp_07.gxt` |
| `fc02_effects_uscroll_vscroll_colour_emissive_alpha` | `dlc1/environments/amphiseum` | `dc_gradient.gxt` |
| `fc02_effects_uscroll_vscroll_colour_emissive_alpha` | `dlc1/environments/amphiseum` | `dc_gradient_c.gxt` |
| `fc02_effects_uscroll_vscroll_colour_emissive_alpha` | `environments/shared/objectlibrary` | `racification_white_red_squares_noalpha.gxt` |
| `fc06_effects_vscroll_emissive_alpha` | `environments/park` | `tsquare_led001.gxt` |
| `fc06_lambert_alpha` | `dlc1/environments/modesto_heights` | `dc_edgingstrips_b.gxt` |
| `fc06_lambert_alpha` | `dlc1/environments/modesto_heights` | `mr_battleship.gxt` |
| `fc06_lambert_alpha` | `dlc1/environments/modesto_heights` | `mr_greystripedconcrete.gxt` |
| `fc06_lambert_alphablend` | `dlc1/environments/moa_therma` | `aerial.gxt` |
| `lambert_alpha` | `data/hud` | `gunsight_add.gxt` |
| `lambertemissive` | `environments/square` | `overpass_lightgrid001.gxt` |
| `lambertemissive` | `environments/subway` | `overpass_lightgrid001.gxt` |

**What moved** (2048 pairs, mean grey difference from the original, before to after; lower is closer): `tech-de-ra`
12.63 to 11.54, `talons-junction` 9.07 to 8.67, `sol-2` 8.50 to 8.33, `ubermall` 14.12 to 14.02, `anulpha-pass` 12.87
to 12.81, `dlc-vineta-k` 12.09 to 12.03, `amphiseum`, `sebenco-climb` and `zone-vineta-k-z3` 0.01 better. Worse, all by
under 0.07: `moa-therma` 10.86 to 10.92, `modesto-heights` 15.39 to 15.42, `empire-climb` 12.71 to 12.73 and
`zone-vineta-k-z12` 50.44 to 50.50. On the two larger changed areas the after frame is the nearer one to the eye: the
crowd of Modesto Heights' stands, nearly absent on the red lane, stands as the original's does, and Moa Therma's start
board turns from red to the original's teal. The mean rises because the figures and the board sit a little off the
original's (crowd poses and the countdown digit's phase are not measured). Modesto Heights' tower glass
(`glass_texture_customr`) now covers by its own alpha and hides lit interior floors; the original's glass is grey there,
which its program's `paraboloidReflectionTex` term, not drawn here, would supply.

**Test.** `psp2_twin_blend_ground_truth::rockways_graffiti_covers_by_its_own_alpha` (removing the blended arm turns it
red) and `a_solid_picture_on_the_chosen_equation_keeps_the_red_lane` (removing that condition turns it red).

**Omega: checked, applies, already wired.** Omega's builder gives every material the alpha lane
([omega-status.md](omega-status.md), "The alpha lane"), so the graffiti cannot turn pink there: its
Rockway (`Data\environments2048\arena\track.vex`, the two floor cameras) draws the lettering with no ground, the same
paint 2048 now draws. Its GCN programs are not read here.

## The canopy's colour (2026-12-16, `2048-grid-scenery`)

`fc06_lambert_scalar_emissive_alpha` (confidence 85, the instruction words of three permutations read) is a lambert
that adds its own picture's square again, scaled by the scalar uniform `Constant1`, outside the light. The unlit
permutation (#1 of the file) is `rgb = D^2 * (ambient + Constant1)`; the lit ones (#3, #5 and the lightmapped #14, #16)
are `D^2 * (ambient + sun * max(N.L, 0)) + D^2 * Constant1` (`mad pa0, r0, sa0.x, pa0` after the lit product), all under
the fog. It is `dc_diffusetexturealphaemissive`'s add with a scalar tint, so it takes [`PROGRAM_PICTURE_ADD`] and its
glow-table entry carries `Constant1` (first lane) on every channel; the file authors it 1.0 on Queens Mall's `ol_treef`,
`ol_treec_top` and conifer canopies, 0.0 on `ol_treec`, and 0.285 to 0.51 on the lightmapped stone ballustrades and hedges.
**What the add does on screen.** It is live but small: a dark leaf's `D^2` is small, so the canopies are already green from
the alpha-lane fix alone and the add changes 25 pixels by more than 1 % on the `mall` pair (12 on `empire-climb`). Scaling the
scalar by ten in a scratch build turns the canopies bright green on both circuits, so the path reaches them.

**What moved.** Pairs, mean grey, after the alpha lane and then after this: `mall` 16.90 to 16.89, `empire-climb` 12.47 to
12.47; the other fourteen are identical to two places.

**The permutation the grid draws with** (2026-12-23, one GPU frame, confidence 85). The terrace trees are three opaque
draws of `mall`'s file, fragment program **#12**, one sampler and no lightmap:
`rgb = mix(fogColour, D^2 * (V.rgb + sun * max(N.L, 0) * V.a + Constant1), visibility)`, where `V` is the vertex's
`NOVAColor`, passed through unchanged (checked against the vertex bytes on two of the draws). `Constant1` reads 1.0 on
those two.

**Our path computes those terms** (2026-12-23, `vita-mip-fault`, read, confidence 85). The `ol_tree*` draws reach
`shade.wesl` marked vertex-lit: `colour` is `NOVAColor.rgb`, `sun_mask` is `2 + NOVAColor.a`, the constant ambient is off,
and the add carries `Constant1`. Ours lays `scale * rgb + bias` on the colour as other vertex programs do, which is the
identity on Queens Mall (`novaScaleBiasPower` `(1, 0, 1)`).

**The terrace box is not darker in ours: the two frames are not aligned there.** On the `mall` pair the original's view
sits about 10 px lower at the terrace (measured: best correlation at `dy = -10`, `dx = +1`; 5 px on the left wall, 11 px
on the banners). The cause is **inferred** to be the camera tripod shake, which stays on in the original
([compare-page.md](../tools/compare-page.md)). Read at the same pixels, the boxes compare different things. Box means,
the original's at `y` against ours at `y + dy` (the aligned columns also use `dx = +1`):

| Box | Original | Ours, same pixels | Ours, `dy = -10` | Ours, `dy = -11` |
| --- | --- | --- | --- | --- |
| terrace `465,148 110x14` | `(72.0, 59.3, 43.2)` | `(61.8, 50.4, 37.6)` | `(70.9, 58.0, 41.1)` | `(74.2, 60.2, 43.2)` |
| one canopy `486,152 6x8` | `(41.9, 44.0, 30.2)` | `(81.3, 67.2, 46.6)` | `(36.5, 37.5, 22.2)` | `(44.3, 43.8, 26.3)` |

The small canopy box moves several levels per pixel: at `dy = -10` it is still 6 to 8 levels darker in ours and it
matches only near `-11`. The stronger reading is by surface over the whole terrace, masked in both aligned frames
(`465,148` to `575,162`): leaf pixels read `(49.4, 52.8, 30.4)` in the original against `(47.2, 51.4, 25.8)` in ours, and
every other pixel within 1.0 level.

No term is missing and nothing was changed. **Do not compare small boxes on a 2048 race pair without first aligning the
region.**

**Omega: checked, applies, not wired.** Omega's archives hold 90 `fc06_lambert_scalar_emissive_alpha.rcsmaterial` files (and 153
`fence_alpha`, 33 `fc06_lambert_alpha`), the same names; its pixel programs are GCN and unread here, so the add is
`!ps4`-gated in `emissive_add::kind_of` (`ps4: false`). Next: `gcn_dump` one of them for the `D^2 * Constant1` term.

**Test.** `psp2_twin_blend_ground_truth::queens_malls_canopies_add_their_own_square_by_constant1` (every `ol_treef` canopy
draw carries a `PROGRAM_PICTURE_ADD` entry whose tint is the one scalar 1.0 on all three channels; removing the family from
`kind_of` turns it red).

## The start line's purple panels are a Vita3K decoding artefact (2026-12-23, `start-line-capture`)

**Claim:** one GPU frame of the original on the Queens Mall grid names the draw behind the blue-purple panels at the ends
of the start line. **Shown, and the answer is that the disc authors nothing purple there: nothing is drawn for them.**
This replaces the 2026-12-16 reading ("not found"), whose "no other submesh overlaps that volume" was wrong.

**Method.** RenderDoc 1.47 around Vita3K (v0.2.1, `4285-885f9168`, Vulkan), one frame of the grid countdown (clock
`0.00.00`, 8 of 8), one boot, so the GPU state below is **seen once** ([vita3k-capture.md](../reverse-engineering/vita3k-capture.md)).

**The draw** (confidence 95). An ordinary opaque scene draw, 211 triangles: `mall/track.rcsmodel` submesh 7021, material
#1366 `shared/objectlibrary/materials/fc16_phong_alphaspec_normal_emissive`, the wall at x 646 to 697, y 257 to 265,
z 1217 to 1435. Blend off, depth test (less or equal) and depth write on, back faces culled. Vertex program #82, fragment
program #20 of that file. Textures `track_a_wall_ds` (4096 x 256), `_n` (2048 x 128), `_e` (1024 x 64), the chunk's
lightmap, the occlusion map and the shadow map.

**All of the blue is the emissive sample.** At a panel pixel (RenderDoc's pixel debugger) the emissive map returns
`(0.507, 0.483, 1.000)`; the program's `light * D^2 + E^2` gives the pixel's output `(0.363, 0.308, 1.042)` exactly, of
which `light * D^2` is `(0.106, 0.075, 0.042)`.

**The disc's emissive map is not blue** (confidence 95). Its mip 4 (64 x 4, 128 bytes, the last in the file) decodes
black (mean 2.9, largest blue 24). The level Vita3K uploaded has mean `(65.5, 63.8, 127.9)`. Our decoder and Vita3K
agree on every byte of every level of the three wall textures that is at least 8 rows high, and differ only on the 4-row
levels. Decoding the 128 bytes of the emissive mip 4 **followed by the first 128 data bytes of `Track_A_Wall_N.gxt`** as
a 64 x 8 PVRTC-II picture, and cropping to 4 rows, reproduces Vita3K's level **bit for bit**. The cause is
`PVRTDecompressPVRTC` (`vita3k/renderer/src/texture/pvrt-dec.cpp`, read at upstream `7546104ee237`): it raises the height
to 8 and decodes from the same pointer, so a shorter level reads past its own data. That minimum is first-generation
PVRTC's.

**Real hardware is not measured** (no Vita capture here). Confidence 70 that a Vita shows no panels: the file allocates
128 bytes to the level, and nothing authors the colour. A photograph or screenshot of the Queens Mall grid on a console
would settle it.

**What follows.**

- Ours (a dark wall) is what the disc says. Do not draw the panels.
- The compare pair's `theirs.png` for `2048-vita/mall` carries the artefact.
- The blue light on the floor under the panels is the same fault, shown below. Empire Climb's fainter panels are
  **inferred** to be.
- **Omega: checked, differs.** Omega ships it as `Track_A_Wall_E.gnf` (`data00.psarc`); the PS4 path has no PVRTC decode,
  so this artefact cannot arise there. **HD:** no 2048 wall is involved.

## The short-level fault over the compare pairs (2026-12-23, `vita-mip-fault`)

**Claim:** the violet and blue marks that 2048's originals show and ours does not come from Vita3K's decode of short
PVRTC-II levels. **True for Queens Mall's panels and floor light and for Altima's violet band and dotted line; inferred
for Empire Climb; Altima's orange marks are weapon pads, not the fault; its patch near `500,95` is
not decided.**

**The fault, from the source** (confidence 95; `renderer/src/texture/pvrt-dec.cpp`, `PVRTDecompressPVRTC`): a 4 bpp
level narrower **or** shorter than 8 texels is raised to 8 on that side, decoded from the same pointer and cropped.

**Each of the textures with a short level has exactly one, its last.** Across the 27 race and Zone pairs and the Altima
pond pose, 3,608 distinct textures with a short level were loaded, and in every one the authored chain stops when the
shorter side reaches 4. So the extra words always come from **past the end of the file**, whatever the game put there in memory. The faulty colour cannot be
predicted from the texture alone, and it may differ between circuits and boots.

**What has followed in memory** (confidence 90, one boot): behind `Track_A_Wall_E` the first 128 data bytes of
`Track_A_Wall_N` (above), and behind `track_a_floor_runoff_ds` the first 64 data bytes of `track_a_floor_runoff_n`,
bit for bit. A normal map read as colour is why the marks are violet: the wall's emissive level goes from `(3,3,3)` to
`(65,64,128)`, half of a flat normal's `(128,128,255)`. The order is not a rule to build on; it is read on two files.

**Method.** A scratch build (not committed) uploaded each `.gxt`'s authored levels, with the last one replaced by (a)
the bytes Vita3K uploaded for that texture in the Queens Mall capture, (b) a decode with zeros past the end, or (c) with
noise past the end; the control uploads the authored levels decoded correctly. Against the capture, all 218 level uploads
that differ from our decode are short ones. 460 textures with a short level load on Queens Mall; 178 of their captured
levels differ, 82 by more than 30 levels in a channel mean.

| Mark | Verdict | Evidence |
| --- | --- | --- |
| Queens Mall, panels at the start line | true, 98 | substitution (a) draws them, same place, shape and colour |
| Queens Mall, blue light on the floor under them | true, 98 | the same frame; `track_a_floor_runoff_ds`'s last level goes `(99,99,101)` to `(115,96,170)` |
| Altima, violet band at `533,172,541,196` | true, 92 | box means: original `(35.4, 34.7, 60.4)`, ours correct `(17.6, 17.8, 19.8)`, with (a) `(37.6, 36.9, 58.1)` |
| Altima, violet dotted line and the violet patches on road and wall | true, 85 | drawn by (a) where the description puts them |
| Empire Climb, violet shapes on the left wall near `390,170` | same fault, inferred, 80 | (c) recolours exactly those shapes; its own trailing bytes were not captured |
| Altima, orange marks | not this fault: the disc's own elimination weapon pads, 85 | [water.md](../rendering/water.md), "The orange marks are pads" |
| Altima, the patch near `500,95` | not decided | a 2026-12-23 frame of the pose shows banners and rock there and no violet |

Altima's bytes are Queens Mall's: the two share the run-off pictures and Altima was not captured. The original's Altima
numbers are [water.md](../rendering/water.md)'s ("The 'rim' is not the edge"). The band is therefore **not** a second
light or a specular lobe.

**Where a 2048 original cannot be trusted.** Pixels, on the 960 x 544 frame, that sample a short level (those that move
by more than 16 levels under (b) or (c)); colour there is the emulator's memory, not the disc. Boxes are `x,y w x h`,
largest first, at least 150 pixels moved. They use **our** level selection, so they are approximate and not exhaustive,
and a box does not say the fault is visible there.

| Pair (`2048-vita/`) | Boxes |
| --- | --- |
| `mall` | `417,134 150x61`, `430,13 41x106`, `509,42 50x73`, `311,102 48x45`, `572,166 42x28`, `617,27 16x93` |
| `mall-speed-pad` | `136,77 170x96`, `290,122 152x80`, `498,150 107x50`, `634,81 68x23`, `395,82 72x22` |
| `2048-pickup-missile` | `417,139 168x64`, `430,15 45x107`, `509,34 52x85`, `310,106 49x46`, `561,170 39x28`, `617,29 17x93` |
| `empire-climb` | `481,113 139x66`, `636,83 34x44`, `375,150 75x45`, `511,171 89x27` |
| `moa-therma` | `347,153 172x50`, `468,18 166x89`, `173,6 211x93`, `344,123 102x40` |
| `sebenco-climb` | `284,64 308x107`, `356,145 175x60`, `291,62 64x34`, `528,137 59x33` |
| `chenghou-project` | `234,35 113x118`, `151,136 209x36`, `407,62 38x69`, `328,21 48x43`, `578,63 33x36`, `298,23 56x52` |
| `tech-de-ra` | `435,47 50x76`, `323,0 246x103`, `611,20 112x52`, `415,151 80x42`, `146,31 101x51`, `481,59 79x38` |
| `modesto-heights` | `581,0 87x69`, `346,183 137x26`, `591,35 72x106` |
| `metropia` | `260,79 91x73`, `551,85 82x57`, `382,136 104x54`, `541,135 44x36` |
| `anulpha-pass` | `379,146 154x57` |
| `dlc-vineta-k` | `340,163 178x43` |
| `dlc-vineta-k-speed-pad` | `318,129 54x26` |
| `sol-2` | `349,145 133x50` |
| `ubermall` | `363,146 117x50`, `455,128 73x68` |
| `talons-junction` | `433,162 87x31` |
| `amphiseum`, the ten `zone-*` pairs | under 250 moved pixels each, under 500 on `amphiseum` |

**The boxes are on our frame.** The original's camera shake moves its view by a few pixels, differently by depth (about
5 to 11 px lower on `mall`), so look around a box on `theirs.png`, not only inside it. The stored originals are unchanged. Real hardware is still not measured. **Omega: not applicable**, its path has no
PVRTC decode. **HD:** no PVRTC either.

## A blended surface with state bit 2 writes depth (2026-12-19)

**The defect.** On Capital Reach (`bridge`) the street trees beyond the grid ring drew over the ring: from a craft
on the ring at `(3466, -9, 622)`, looking along -x, the crowns of `trackpart_trees:ATGI_3_tree_0Shape12`, `_0Shape41`,
`_034Shape` and `_042Shape` sat on the grid. A line of sight from the camera to each crown crosses one surface only, the
ring's grid shell (`tracksurface:wohdtrack_ballsack6Shape`/`7Shape`, `fc01_emissive_alpha_emistint`, state word 45).
The trees are `bridge/materials/fc06_lambert_alpha`, state 61. Both are blended; ours drew both without a depth write,
and the trees, later in the blended list, painted over the shell.

**The law** (confidence 70). 2048's packet player (`0x812f32de`) reads bit `0x4` of the state word as the depth write
([exhaust.md](../ghidra/functions/vita-2048-eu-v104/exhaust.md), "There is no depth test"); 45 (`0x2d`) and 61
(`0x3d`) both carry it. 70 and not more: the exhaust's word reaches that reader through the mask `0xffe3`, which clears
the bit, and the path a scenery material's word takes to it is not read, so that it arrives unmasked is inferred from
HD, whose header word this is and whose live frame shows the bit writing depth
([material-state.md](../ghidra/functions/ps3-hdfury-eu/material-state.md)). `Model::honour_depth_write` gives every blended draw whose material carries the bit a depth
write, on Vita models only; the order of the blended list is unchanged. Of the blended states the census above lists,
45, 61, 109, 125, 173 and 189 carry the bit; 41, 57, 105 and 121 do not.

**No kill goes with it.** Neither `bridge/materials/fc06_lambert_alpha` nor the ring's material holds a fragment
program that kills on the picture's alpha (`oag_rcs::gxp::alpha_kill::kills_on_diffuse_alpha`, every archive), and
the Vita has no fixed-function alpha test, so the original writes depth for a tree's transparent texels too: a
branch drawn after its own canopy is hidden where the canopy's quad lies over it. Ours does the same; a top-down
frame over the courtyard planters (`--camera-pose 3340,250,560,0,-1,0,-1,0,0`) loses part of a branch under the
canopy. A kill at 0.5 was tried and dropped: it thinned every canopy's soft edge, which the programs do not do.

**What moved.** `oag-game --from-png` of the reported photo before and after: the four crowns are gone and the grid
covers the street behind it. The capture of the original at that place is not taken. The 27 `2048-vita` pairs,
re-rendered before and after on the same tree: 16 unchanged, the rest at most 238 pixels (Modesto Heights' crowd
stands), RMSE against the original moving by at most 0.00008 either way.

**Test.** `render_state::tests::depth_write_alone_keeps_the_lists_and_reads_bit_2`.

**Omega: checked, applies, not wired.** Omega's `data/environments2048/bridge/track.final.rcsmodel` gives the ring's
`fc01_emissive_alpha_emistint` the same state 45 (8 blocks); its trees' `fc06_lambert_alpha` are 57, without the bit
(`psp2_material_dump`, 7 blocks). The loader keeps Omega on the cull bit alone until the reader that applies the word in
Omega's executable is read; the open work is the handover thread on Omega's blended depth-write bit.

## The HD-lineage boards, walls and arcs that stayed dark (2026-12-25)

Programs read off `scripts/vita-usse.py disasm` of the DLC materials (confidence 88 unless a row says otherwise: the listings are
complete and the pairs agree; no register was read out live). Each file was drawn by no reader before, so ambient lit it or it
kept the wrong picture.

| File, circuits | Program | Ours now |
| --- | --- | --- |
| `fc01_emissive_simple_alpha`, `..._singlesided` (Amphiseum's PIRANHA boards and about 700 other submeshes) | `fog(D^2)`, alpha `D.a`, no ambient or sun, no `time` in any block | unlit |
| `fc06_lambert_alphaemis_multiply`, `cf_alpha4emissive` (Anulpha's GOTEKI boards, Metropia, Ubermall, Moa, Chenghou) | `D^2 * (light + D.a)` | the picture-by-alpha add |
| `cf_plasma_glow2`, `cf_plasma_glow3` (Anulpha's arcs) | `D^2` added unlit, plus a rim term and a `time` scroll | not wired |

The arcs stay unwired: the law (scrolled taps and a view-dependent rim, `docs/formats/rcsmaterial.md`, "The Anulpha tower's
ribbons") needs a shader mode of its own. The still part alone (unlit, no scroll, no rim) was scored over
the six Anulpha Pass pairs: lap-17 0.06701 to 0.06688, lap-67 0.06264 to 0.06293, lap-83 +0.00003, the others unchanged, a net
loss of 0.00018, so it is left out.

Two of these names are generic enough for another program to take, so they are admitted by program key
(`oag_rcs::program_key::gxp_fragments`): `fc01_emissive_simple_alpha(_singlesided)` on `269c623980c13d5e`,
`dec12ea5171b8c2c` and `04b8f0455b93a0af` (no copy declares `time`; Altima's and Anulpha Pass's race permutations are the same
instructions), and Amphiseum's `track_wall` on `4643cef5dd6e0cdc`.

**Omega: same files, programs not read, not wired.** Its census draws all of these files `generic`
(`fc01_emissive_simple_alpha` 541 submeshes), so whether the laws hold there is not established.
**HD, per file, from its census:** `track_wall` and `cf_plasma_glow2` are claimed by HD readers;
`cf_plasma_glow3` (8 submeshes, Anulpha) and `cf_alpha4emissive` (6, Chenghou) draw `generic`, not wired;
`fc01_emissive_simple_alpha` and `fc06_lambert_alphaemis_multiply` are not in HD's census.

## The holographic billboard runs HD's program (2026-12-25)

`nr_billboardholographicscanlines` and `wes_billboardholographicscanlines` compile HD's combine
(`oag_mesh::mesh::rcs::holo_billboard`, `docs/formats/rcsmaterial.md`), with each tap squared by the Vita's gamma 2 decode:
`base = D^2 * cell^2`, `B = smoke(P + drift * t, plus smoke.g^2 on v)^2`, `out = 2 base B` below `0.5`, else
`1 - 2 (1 - base)(1 - B)`, then fog, additive. The samplers are `BillboardDiffuseImage`, `cellTileTexture` and
`smokeTexture` (HD's three hashes); the vertex programs write `cellTileUVs` and `diffuseUVs` from one four-half attribute and
`smokeUVs` from another, which the reader now decodes. Confidence 85: instruction listing and literal tables, one pair agreeing.

Two shapes, as on HD:

- **literal** (Amphiseum): the unlit fragment programs carry `0.5` (threshold, word 6), `(2, 2)` (word 7) and the drift `0.25`
  (word 8); the vertex programs carry `5.625` (word 2), subtracted from `cellTile`'s `v`;
- **parameters** (Modesto Heights): `TimeConstant1` (drift), `scanlineSpeed` (added to `v`) and `scanlineuvscale`, the three
  parameter hashes HD reads.

Read by `oag_rcs::gxp::holo_billboard`, drawn by HD's surface (`oag_mesh::mesh::rcs::psp2::holo_billboard`). Test:
`psp2_holo_billboard_ground_truth`. The Vita's alpha is `A.z^2` where HD's is `A.z`; the blend is additive, so it reaches
nothing. **Omega: checked, applies, not wired** (same files, GCN programs unread). **HD: the source of the law.**

## The reflective windows (2026-12-27, `vita-worst`)

2048's Metropia draws `glass_2nduv_reflect_glow`, `glass_2uv_rgb_reflect_glow` and
`pb_glass_2nduv_reflect_specular1_glow` (towers beside the start line). Without a reading of their
own the loader bound each material's first texture, the lit-pane **mask**, as the facade, so the
towers came out white (lap-17 RMSE 0.166 against the original).

The lightmapped fragment program of each file (`DirectionalNovaTexture`, program #14 of
`dlc1.psarc:data/art/published/dlc1/environments/metropia/materials/<name>`, listed with
`scripts/vita-usse.py disasm <entry> 14`) reads, confidence 85:

```text
light = lightmap * novaScaleBiasPower.x + .y + max(0, N.L) * liveLighting0diffuse * sunVisibility
rgb   = fog(T^2 * light + Glow_colour_strength2 * (1 - G.a) + W * sky(R))        (* c15.y)
```

| file | `W` | extra |
| --- | --- | --- |
| `glass_2nduv_reflect_glow` | `1 - T.a` | |
| `glass_2uv_rgb_reflect_glow` | `1 - G.r^2` | |
| `pb_glass_...specular1_glow` | `1 - T.a` | `+ liveSpecular * max(0, R.L)^32 * S.rgb^2 * visibility` |

`T` is `texture1_alpha_for_reflect` at the first coordinate pair, `G` is
`Texture2_alpha_for_glow` at the second (`Uv1_Uv2.zw`, the same split HD's law takes,
[hd-track-tone.md](../rendering/hd-track-tone.md), "Chenghou's background windows"), and `R` is the
view reflected about the normal. `sky` is `paraboloidReflectionTex`, sampled raw (the programs square
their pictures and add this one as stored). No `iblScalePower` tint: HD has one, these programs do
not.

**Where the map is sampled** (read off the same program, instructions 11 to 14, literals `0.75`,
`0.25`, `-0.25`): `u = R.z * (R.x > 0 ? 0.25 : -0.25) + (R.x > 0 ? 0.75 : 0.25)`, and `v = R.y`
itself, with no `0.5` in the literal table. Our shader samples `0.5 - 0.5 * y` (HD's hull law), so
the loader re-orders the map's rows to put `v = y`, repeating, where the shader looks
(confidence 75: the address mode is not read; clamp renders the same on the compared places). The
repeat is judged on Metropia and Vineta K: the `0.5 - 0.5 * y` reading put Vineta K's liner slats at
a mean 108 where the original has 68.

**Each circuit compiles its own file.** Sol 2's `glass_2nduv_reflect_glow` declares no
`paraboloidReflectionTex` in any of its programs and its fragment is 15 instructions shorter:
`fog(T^2 * light + glow)`. The loader reflects only where the file's own programs declare the
sampler. Vineta K and Metropia share one program; Chenghou Project's differs only in the alpha it
writes. `glass_2nduvfor_glow` compiles to a Sol 2 window's program under other parameter names
(`texture1`, `Texture2_alpha`, `Glow_colour_strength1`; Sebenco Climb) and is drawn the same way.

**Only the windows read the reordered map** (measured 2026-12-27): with every window's reflection
weight forced to zero, the 30 tour places of Metropia, Vineta K, Chenghou Project, Sebenco Climb and
Sol 2 render pixel-identical with and without the map bound (control, weights left on: 105797 px
differ on Metropia lap 17 %). 2048's seas take no sky-reading branch. The reorder keeps 128 rows per
unit of `y` where the disc map has 256.

**The pairs come off `Uv1_Uv2`, not off the file's `Uv1`** (2026-12-27, confidence 90). The programs
declare one four-half input, `Uv1_Uv2`, and the fragment stage reads the picture at the interpolant
before the mask's (Chenghou Project's and Metropia's `glass_2nduv_reflect_glow`, program #14:
`texture1_alpha_for_reflect` at 3, `Texture2_alpha_for_glow` at 4). The declaration also lists a
`Uv1` entry, and on 633 of the 856 window draws of the five circuits it points at the second pair.
Reading the picture there drew Chenghou Project's towers as vertical streaks (lap 17 %) and smeared
Metropia's office blocks; at the packed pair the floors stand where the original has them. Mean
error over the pixels that change at Chenghou lap 17 %: 22.0 before, 15.1 after. Metropia's lap 17 %
changes 34860 pixels and gets no nearer in the mean (29.7 against 32.0 on those pixels): the
floors are right, and the panes are lighter than the original's, which the smear hid.

The same `Uv1` entry points at the second pair in 27 more material families of the circuits
(`videoscreen_fc02_patternoverlay` 232 draws, `cf_laserrail_cap` 208, `2uv_offset_lights` 86,
`fc02_effects_uscroll_scanlines_emissive` 85 and others with fewer). Which picture each of them
reads at which pair is per program and is not swept here; the decal roads and Tech De Ra's clouds
already take theirs from the packed input.

**The weight is the picture's own alpha** (2026-12-27, `2048-obvious`). `1 - T.a` was drawn as `1 - T.r`: an opaque Vita draw hands the
shader the picture's red lane as its coverage unless the slot word names the alpha, so the walls between the panes reflected the sky
as well. The loader now sets the alpha lane on every window. Mean grey on Metropia lap 17 %, original / before / after: the right-hand
office tower 97 / 130 / 98, its left neighbour 75 / 94 / 75, the white tower 128 / 144 / 126.

Not explained: Vineta K's liner slats come out darker than the original's.

**The map ships on the disc**: `<circuit>/skyParaboloid.gxt`, a 512x256 dual paraboloid with the
city's skyline, the exact shape HD builds from `sky.gtf` at load. That the engine binds this file to
the sampler is inferred from the name, size and picture (confidence 75), not read in the loader. A
circuit without a window material does not load it, so no other surface samples it.

**Not drawn**: the `pb_` family's mapped specular (the shader's `specular_bound` route binds the
map second, which on 2048 is the lightmap), and the tangent-space normal map on `N` (as on HD). The
`c15.y` output factor is read as 1.

**Omega: names checked, not wired.** It ships the three names on Metropia; its programs are GCN
and were not read, so whether this law applies there is unknown, and the `psp2` route skips PS4 here. **HD: checked, differs** only in the tint and
the `/2`; HD already draws all three (`mesh::rcs::window_glass`).

## The grandstands' glass (2026-12-27, `2048-obvious`)

The start grid's orange boards on Tech De Ra are the grandstands' glass showing the sky. `glasstest` (two instances, 16 submeshes;
its lit programs #3 and #5 agree, confidence 92) reads

```text
rgb   = fog(M^2 * (G^2 * light + G.a * liveSpecular * sat(N.H)^Constant1 + G.a * ReflectMult * sky(R)))
alpha = G.a * ramp(N.V)^2                                   (state 57, SrcAlpha/OneMinusSrcAlpha)
```

`G` is `Glass_Alpha` (`darkglass` or `orangeglass`) at `Uv1_Uv2.xy`, `M` is `Mult` (`bwgradient`) at `.zw`, `ramp` is `fratio`, a
one-dimensional picture, and `sky(R)` is the map and address of "The reflective windows". `ReflectMult` (`0xd5814b74`) is
`(1.5, 0.70, 0.16)` on the orange instance and `(0.75, 1.13, 1.5)` on the dark one. Block #1 (ambient only) has no reflection.

Ours drew the generic picture times the light, so the panes were near black. They now bind the three pictures
(`mesh::rcs::psp2::window_glass`, `Mode::Stand`), and `shade.wesl` runs the law under program 37 with `tint.z` 4, a code only
Omega's Fresnel glass used, so no other circuit's pipeline carries it. The specular is weighted as above where the surface has a
lobe; the exponent `Constant1` is not read.

Tour place `tech-de-ra/grid`: 0.0823 to 0.0806, and the boards' bands sit where the original's do.

**HD: checked, applies, not wired.** The same law by the same names ([rcsmaterial.md](rcsmaterial.md), "Scenery that is a constant, and
the booth glass", `glasstest`), whose reflection and ramp are listed there as not drawn. **Omega: names checked, not wired.** It ships
`GlassTest` with `_1` and `_2` re-cooks on Tech De Ra and Talon's Junction; its GCN programs were not read, and the loader skips PS4.

## The trackside lamps (2026-12-27, `2048-obvious`)

`diffuse_texture_emissivealphascalar_colourtint` dresses the rail and gantry lamps (`mr_tracklamp`) of Modesto Heights (3,146
triangles), Amphiseum (376), Tech De Ra (212) and Talon's Junction (168). Its lit programs add, after the light and before the fog,

```text
rgb = fog(D^2 * light + D.a * Constant2 * ColourTint1 [+ D.a * spec])
```

`Constant2` (`0xef18f362`) is 1 on all 14 instances, so the add is `fc06_lambert_emmissive_alpha`'s law with `ColourTint1`
(`0x63617681`) for `Tint`, and it is drawn as that (`psp2::emissive_add`, `AddKind::PictureAlpha`). Confidence 92. The specular is
not drawn. Ours drew the lamps by the light alone, near black: Amphiseum's start grid goes from 0.0903 to 0.0849 rmse, its lap 67 %
from 0.0688 to 0.0655, Tech De Ra's grid from 0.0806 to 0.0793.

**`uvanim_diffuse_emissive_coltint` and `_bloom`** (Tech De Ra, Modesto Heights) are the scrolling glow layer
(`D.a * GlowTint * E^2`) with the lit picture times `Diffusecolourtint` (`0xa9335f0c`), so they join "A picture times its colour".
Tech De Ra's instances are white; Modesto's are not, and stand outside its six tour places. `_bloom` writes `E.a` as its alpha,
which is not read here.

**`nr_tvarray_02`** (Tech De Ra only, 312 triangles) is read and **not wired** (confidence 90):

```text
cell = TvCellTexture(uv * CellUV)          k = (cell.x^2 - parallaxOffset) * parallaxScale
D    = DiffuseTexture((uv + V_tangent.xy * k) * (DiffuseUstretch, 1))
G    = glintTexture(u + 2.5 * sat(2 - 2 N.V) - 1.5)
rgb  = fog(cell.a * (D^2 + G^2))                                                       unlit
```

It covers 77 pixels of the lap 50 % place and none of the grid's or lap 17 %'s.

**Omega: names checked, not wired.** It ships all four files, re-cooked, on Tech De Ra; their GCN programs were not read and the
loader skips PS4. **HD: checked, differs:** its lamps are `diffusetextureemissivealphascalar` through `mesh::rcs::alpha_emissive`,
and its scrolling layer is drawn already.

## The decal road's sun highlight (2026-12-27, `vita-worst`)

Capital Reach's paving draws a warm, grainy glare in the original at lap 83 %; ours drew none.
The road there is `shared/objectlibrary/materials/fc17_blend_tracksurface_decal_lerp` (bridge
`track.rcsmodel` material 1177), drawn through the tarmac bindings, which carried no specular and
no normal map. Its program #14 (`data.psarc`, confidence 85) adds, after the light:

```text
liveLighting0specular * (D.a + Decal.a) * sunVis * sat(R.L)^SpecPower
```

`R` is the view reflected about the `NormalMap` normal, `D.a` and `Decal.a` the two albedo taps'
alphas, `SpecPower` the instance's own (50 here). The loader gives the tarmac row the exponent and
binds the normal map third; `shade.wesl` adds the term. Capital Reach lap 83 % RMSE 0.133 to
0.128, and the glare sits where the original's does.

**Not wired**: `_alpha` of this file (one gloss alpha), `fc18_blend_tracksurface_decal_lerp` and
`fc20_blend_tracksurface_decal` (both take a `SpecTint` and mix the alphas differently).
**Omega: names checked, not wired.** It ships the four files re-cooked; its GCN programs were
not read, so whether this law applies there is unknown, and `psp2::decal_lerp` skips PS4. **HD: not checkable here**: the law is read off the
Vita programs and HD draws these roads through its own materials.

## A picture times its colour (2026-12-27, `tdr-2048`)

`fc06_lambert_simple_coltint` (Tech De Ra, Metropia, Ubermall, Altima), `lambert_coltint` (`square` and
`subway`) and Amphiseum's `diffuse_colourtint` are one law under three names (two more join them in "The trackside lamps"). The five lit fragment programs (#3, #5, #12,
#14, #16) of all seven files disassemble to the same instructions (`scripts/vita-usse.py disasm`):

```text
rgb = fog(D^2 * ColourTint * light)
```

`light` is the sum every program of that permutation shares: ambient plus sun (#5), the baked vertex colour plus the masked
sun (#12) or the lightmap (#14, #16). `ColourTint` (`0x671a582c`) is a multiplier of the squared texel in every one, never of
the light. Confidence 92: complete listings, and the pairs agree.

Ours drew the picture without the tint, so Tech De Ra's dark blue panels (`(0.085, 0.117, 0.280)`) were lilac. The tint is baked
into the picture, as the one-pair sign's `GlowTint` is (`oag_mesh::mesh::rcs::psp2`, `bind`). Mean grey difference to the original,
the panels being the largest error of the tour's Tech De Ra places:

| Place | before | after |
| --- | --- | --- |
| grid | 9.01 | 8.09 |
| lap-17 | 11.99 | 10.11 |
| lap-50 | 9.82 | 6.46 |
| lap-83 | 11.13 | 9.21 |

Test: `vita_tech_de_ra::tints`, over every circuit the start-laser walk builds. **HD:** its `lambert_spec_mult` tint is baked the
same way (`mesh::rcs::picture_tint`). **Omega: not checkable by file name:** its Tech De Ra ships no
`fc06_lambert_simple_coltint`; whether another circuit's copy tints is not read.

## Tech De Ra's own programs (2026-12-27, `tdr-2048`)

Six files only this circuit carries (`dlc2.psarc`, both directions), read off `scripts/vita-usse.py disasm` and the literal tables. `T` is
the texel, `lit` the permutation's light, `mask` the baked sun mask, `R` the view reflected about the vertex normal.

| File | Law | Confidence |
| --- | --- | --- |
| `tech_de_ra_cloud_effect` #3, vertex #42 | `over(Constant2, over(B^2, A^2)) * lit`, alpha `M.r^2` at `Uv1_Uv2`'s second pair | 93 |
| `emissive_alpha_heathaze_test` #1 | `P = Colour_Alpha(uv + 0.01 DistortionAmplitude n)`, `n = Noise(uv (4, 1) Frequency + time DistortionSpeed).r^2`; `EmissiveMult P^2`, unlit, killed under alpha 0.5 | 85 |
| `tech_de_ra_rock_floor` #12, vertex #45 | `T^2 * Colour_Mult * VertexColour1.rgb * lit` | 88 |
| `lambert_spec_mult` #12 | `T^2 ColourMult lit + T.a SpecMult sunSpecular mask sat(R.L)^Constant1` | 88 |
| `lambert_spec_mult_scroll` #12, #14 | the same with `SpecPower`, plus `EmissiveMult E^2`, `E` at `(Ustretch u + time Time_Mult, v)` | 91 |
| `tech_de_ra_emissive` #12, #14 | `T^2 (lit + 1) + T^2 sunSpecular mask sat(R.L)^32` | 91 |

- **The clouds.** `A` is `Texture2` moved along `u` by `Constant1` (0.05 a second), `B` is `Texture1` moved by `U_offest_per_second`
  (0.02), both along `v` by `V_offest_per_second` (0.06). The names are crossed: the secondary program multiplies `time` by each and
  the dependent-sampler table says which tap takes which. `over(a, b)` is `2ab` where `a < 0.5` and `1 - 2(1 - a)(1 - b)` elsewhere.
  This is HD's law with HD's constants (`docs/formats/rcsmaterial.md`), so it runs HD's shader mode, as the haze does.
- **The floor.** `NOVAColor.a` rides beside `VertexColour1.rgb` in one interpolant and is the sun's mask, not a colour.
- **The specular** is `R.L` with no `sat(8 N.L)` gate, unlike HD's `N.H` form of the same file. None of the three families has the
  `s.w` cut and lobe of the program-40 law, so their row on that mode says so.
- `lambert_spec_mult`'s `ColourMult` is 1 on every instance shipped.

**Against the original.** The clouds' scroll phase differs between the two captures, and it moves the sheet's brightness a lot, so the
check is a sweep of our clock over 0 to 43 s at lap-67. Boxes are mean RGB:

| Box (960x544) | original | ours, eight phases | ours, 23 s on |
| --- | --- | --- | --- |
| 625,250..880,540 | 94, 91, 76 | 76..105, 77..100, 67..82 | 99, 94, 78 |
| 700,300..860,470 | 89, 85, 70 | 61..98, 64..93, 56..74 | 89, 86, 70 |
| 757,102..819,145 | 54, 48, 44 | 49..67, 44..58, 43..51 | 57, 50, 46 |

The entrance panel (`lambert_spec_mult_scroll`, lap-83, 647,0..859,171) reads `(32, 34, 40)` in the original, `(17, 20, 24)` before and
`(30, 32, 37)` after; the lamp strips (`tech_de_ra_emissive`) glow at lap-17 and lap-83 as the original's do.
The haze sheet (`emissive_alpha_heathaze_test`, lap-33, 593,0..729,71) reads `(20, 17, 16)` in the original, `(28, 21, 18)` before
and `(20, 16, 14)` after.
Two more places were captured for it (23 % and 75 % of the lap, Vita3K). Over the pixels the sheet covers, mean RGB:

| Place | Pixels | original | before | after | error before, after |
| --- | --- | --- | --- | --- | --- |
| lap 75 % | 9800 | 32, 33, 29 | 70, 71, 62 | 41, 38, 32 | 37.1, 16.9 |
| lap 23 % | 7983 | 52, 58, 53 | 73, 70, 58 | 41, 46, 41 | 21.6, 14.8 |

**Not judged against the original:** `lambert_spec_mult`'s lobe adds under one grey level where it shows (lap 23 %, 1283 pixels: error 6.9
before, 7.0 after), and `tech_de_ra_rock_floor` is on no pixel at 47 even shares of the lap, so both rest on the program alone.

Tests: `vita_tech_de_ra` (rows, pictures, coordinates and roles on the circuit's own file) and `vita_nova_phong_lit_path` (the shader).

**Omega: checked, applies by name, not wired.** Its Tech De Ra ships all six files with the same parameter and sampler names (the
strings of each `.rcsmaterial`), compiled for the PS4; those programs are not read, so the laws are not assumed.

**Not wired:** `lambert_spec_mult_emissive_scroll` (10 submeshes, the rail towers): the scroll law plus a reflection of the sky times
`ReflectMult` and a second emissive factor.
