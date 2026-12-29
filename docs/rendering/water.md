# Water, title by title

How each original draws water, which circuits carry it, and what this engine
draws of it today. Measured 2026-11-17 (lane `water-re`) off the disc data and
the shipped shader programs; the HD planar reflection's target, camera and constants
were read off live RPCS3 frames the same day (lane `water-hdcap`, "The planar
reflection, read off live frames"), and are the only runtime-band numbers on
this page. Earlier readings this page builds
on: [rcsmaterial.md](../formats/rcsmaterial.md) ("Water family", "Vineta K
against a draw capture"), [hd-track-tone.md](hd-track-tone.md) ("The reflection
map is the sky"), [the 2048 pass page](../ghidra/functions/vita-2048-eu-v104/refraction-pass.md),
[gxp.md](../formats/gxp.md).

## Summary

| Title | What water is | Animation | Reflection | Confidence |
| --- | --- | --- | --- | ---: |
| Pulse PSP (disc) | textured meshes (`NewSeaTest`, `sea`, `water`, `NWaterfall*`) | authored texture-offset tracks where a material has one: surveyed per `enhanced` surface in "Enhanced: the water flows" | none | 85 |
| Pulse, Vostok Reef (PSP download; PS2 disc data, never drawn) | the above plus a **caustic pass**: flagged batches redrawn with a ripple texture projected from above | 16 frames at 30 fps | none | 75 (PSP code), 90 (which data) |
| Pure | textured meshes, and on Vineta K the **caustic pass** (Pulse's, from the 16 frames embedded in the `.vex`: 352 of 1,335 batches flagged) | 16 frames at 30 fps | none | 85 (code is Pulse's), 90 (which data), 90 (picture, GE list) |
| Pure open sea (Vineta K, Blue Ridge) | a `sea` class node, drawn in four passes from three `blob` textures, **drawn here** ("Pure: the `sea` node") | texture-matrix scroll, `0.3` and `0.438` per second of the world clock | none; the fourth pass is a glint about the eye | 90 (which node), 80 (passes, from GE lists on both circuits) |
| HD/Fury sea (`reflectplane_dc_seawater`) | flat colour, two wave-normal taps, sun diffuse and specular, **planar reflection** | taps scroll `u + 0.05 t` and `-u + 0.05 t` | `screenSpaceReflectionTex` through `reflectProject`, fed by chunks with render flag bit 3: a 960 x 540 R5G6B5 target drawn under the main camera mirrored about y = -25 (Moa Therma, read live) | 85 (program), 88 (which chunks), 90 (target, camera, constants), 85 (the reflect job and its doubled lights, read in the executable) |
| HD Vineta K (`water_test_2`, `water_noref`) | vertex colour times light, three wave taps | three scales and rates per material | `paraboloidReflectionTex` (the sky) | 90 |
| HD Amphiseum (`water`) | flat colour, two wave taps | as the sea, in the fragment program | `paraboloidReflectionTex` | 85 |
| 2048 own circuits (`fc15`/`fc17_effects_vscroll_water`) | flat colour, **one** wave normal map (RGB, through the tangent frame), sun diffuse and Phong specular weighted by the map's alpha | `u + 0.05 t` (`fc15`); `v + Speed t` (`fc17`) | none | 85 (`fc15`), 85 (`fc17` colour, specular, scroll, alpha chain), 75 (which lanes feed it, below) |
| 2048's downloadable circuits (`dc_seawater`, `reflectplane_dc_seawater`, `dc_seawater_cheap`, `ref_dc_seawater_noref-nospec`) | HD's sea compiled for the Vita with another highlight: flat colour, two `.ag` wave-normal taps, sun diffuse, Phong in the sun's specular colour ("2048's Vineta K") | `u + 0.05 t` and `s (0.05 t - u)`, `s` 1.15 or 1 | Moa Therma, Ubermall and Chenghou: planar, **not drawn**; Vineta K: none | 95 (taps, colour, highlight), 80 (planar term as read) |
| Omega 2048 circuits (`reflectplane_mid`, `_edge`, `_pond`, `_dc_seawater_new`, `_dc_seawater_tow`) | `Watercolour` times light, two `.ag` taps of the wave normal map, Phong sun highlight, Fresnel-weighted **planar reflection** | `u + 0.05 Speed t` and `-u + 0.05 Speed t` (`Speed` 0.5 or 0.6) | `screenSpaceReflectionTex` at weight `Strength (Min + Scale (1 - N.V)^Power)`, fed by `wohdmeshreflect` meshes | 90 (taps, scroll), 85 (decode, light, highlight, weight), 80 (projection as read) |
| Omega HD circuits | HD's materials | as HD | as HD; Amphiseum reads a cube instead | 75 |

The from-play description (HD has a simple wavy effect) is the
two scrolled normal taps; the mirrored scenery in Moa Therma's sea is the
planar reflection.

## Census

Method: every circuit model of each title dumped by material
(`cargo run -p oag-rcs --example hd_material_dump -- <entry> <DATA0n.PSARC>...`
for HD, `--example psp2_material_dump -- <entry> 0,0,0 <archives>...` for 2048
and Omega), filtered for `water|waves2|ocean|ripple|lake|river|pond|sebenco_ice|
caustic|watersea|reflectplane` in the material path or its texture names. A
sea whose material and textures carry none of those words is not in it.
PSP and PS2: `water_caustic_sweep` (`crates/vex/tests`), by embedded texture
name and by the caustic bit. Confidence 90 for what is listed, 70 for
completeness.

### HD/Fury (28 circuit models, forward and reverse)

| Circuit | Material | Chunks / triangles | Textures |
| --- | --- | --- | --- |
| Vineta K | `water_test_2` | 2 / 533 | `waves2` |
| | `water_noref` | 3 / 516 | `waves2` twice, `skyreflect` (unread by the program) |
| | `reflectplane_dc_seawateredging` | 34 / 1,768 | `and_waterfoam_blend`, `dc_watergrad_blend`, `dc_waterdiffuse` |
| | `cf_waterfall`, `and_waterfall` | 3 / 220, 4 / 132 | `martin_waterfallspray_alphablend`, `and_bubbles` |
| Moa Therma (`03_track`) | `reflectplane_dc_seawater` | 31 / 474 | `dc_waternormalmap` twice |
| | `reflectplane_dc_seawateredging` | 228 / 5,855 | `dc_waterdiffuse`, `dc_watergrad_alphablend`, `dc_waternormalmap` |
| | `mar_diffuse_specular` | 1 / 216 | `and_water1` (a picture) |
| Chenghou Project | `reflectplane_dc_seawater` | 3 / 78 | `dc_waternormalmap` twice |
| Ubermall | `reflectplane_dc_seawater` | 13 / 2,421 (reverse 7 / 1,899) | `dc_waternormalmap` twice |
| | `mr_waterfall` | 13 / 999 | `martin_*waterfall*`, `and_waterhighlights_add` |
| Sebenco Climb | `sebenco_ice` | 4 / 4,912 | six, see rcsmaterial.md |
| Amphiseum | `water` | 2 / 229 | `dc_waternormalmap` twice, `dc_waterreflection` (unread by the program) |
| Modesto Heights | `reflectplane_dc_seawater` | 5 / 483 | `dc_waternormalmap` twice |

None on Metropia (`02_track`), Sol 2, Anulpha Pass, Talon's Junction, Tech De
Ra or the four Zone circuits.

### 2048 (Vita, 48 circuit models over base, patch and both DLC archives)

| Circuit | Material | Submeshes / triangles | Textures |
| --- | --- | --- | --- |
| Altima | `fc15_effects_vscroll_water` | 5 / 224 | `water_lapping_waves2_n` |
| | `fc17_effects_vscroll_wateredge_vertexcol` | 5 / 815 | `water_lapping_waves2_n` |
| | `fc06_effects_vscroll_emissive_alpha` (waterfalls) | 44 / 1,636 | `waterfalltemp`, `waterfalltemp02` |
| Park (Unity Square's park) | `fc17_effects_vscroll_water` | 4 / 390 | `water_lapping_waves2_n` |
| Mall | `fc15_effects_vscroll_water` 3 / 51; `fc06_lambert_alpha` 22 / 391; `fc06_lambert_simple` 5 / 132 | | `waternormalmap`; `water_surf`; `waternospec` |
| Tower | `fc15_effects_vscroll_water` 4 / 51; `fc06_lambert_alpha` 23 / 397; `fc12_phong_simple` 3 / 32 | | `waternormalmap`; `water_surf`; `water_pool` |
| Square | `fc15_effects_vscroll_water` 4 / 122 | | `dc_waternormalmap` |
| Bridge | `fc01_effects_vscroll_emissive` 13 / 219 | | `watersea` (a scrolled picture) |
| Arena, Cathedral, Subway | plain lambert or emissive on `watersea`, `wateremissive`, `dc_waterdiffuse` | 16 to 540 triangles | pictures |
| Vineta K (DLC) | `dc_seawater` 5 / 716; `reflectplane_dc_seawateredging` 1 / 50; waterfalls | | `waves2` |
| Moa Therma (DLC) | `reflectplane_dc_seawater` 19 / 438; `dc_seawater_cheap` 15 / 36 | | `dc_waternormalmap` |
| Ubermall (DLC) | `reflectplane_dc_seawater` 16 / 655; `ref_dc_seawater_noref-nospec` 1 / 200; `mr_waterfall` | | `dc_waternormalmap` |
| Chenghou Project (DLC) | `reflectplane_dc_seawater` 3 / 43 | | `dc_waternormalmap` |
| Modesto Heights (DLC) | `fc06_lambert_simple` 6 / 485 | | `dc_waternormalmap` |

No hit on Sol, the Vita's Amphiseum, Metropia, Sebenco Climb, Sol 2, Anulpha
Pass, Talon's Junction, Tech De Ra or the Zone models other than those listed.

### Omega (PS4, 48 circuit models)

HD mode ships HD's materials: Vineta K `water_test_2_castnoshipshadows` 2 / 533,
`temp_water_castnoshipshadows` 3 / 684 (`waternormalmap1`, where HD has
`water_noref`), `water_edge_temp` 34 / 1,768; Moa Therma
`reflectplane_dc_seawater` 31 / 474 and `...edging` 213 / 5,241; Chenghou
`reflectplane_dc_seawater` and `_new`; Ubermall 13 / 2,421; Modesto 4 / 434;
Amphiseum `water` 2 / 229; Sebenco `rt_snow_ref` (the pond, where HD has
`sebenco_ice`; Omega ships `Sebenco_ice` files and no submesh of the model uses them).

2048 mode **replaces 2048's water materials** on the same meshes:

| Circuit | Omega material (2048's on the Vita) | Submeshes / triangles |
| --- | --- | --- |
| Altima | `reflectplane_mid` (`fc15_effects_vscroll_water`) | 5 / 224 |
| | `reflectplane_edge` (`fc17_..._wateredge_vertexcol`) | 5 / 815 |
| | `reflectplane_rt_seawateredging` (new) | 1 / 240 |
| | `waterfall_new`, `waterfall_new_start` (with `_nrm` normal maps) | 32 / 3,181 |
| Park | `reflectplane_dc_seawater` (`fc17_effects_vscroll_water`) | 4 / 390 |
| Mall | `reflectplane_dc_seawater_new` 8 / 183; `reflectplane_rt_seawateredging` 22 / 999 (`fc06_lambert_alpha` on `water_surf`) | |
| Tower | `reflectplane_dc_seawater_tow` 5 / 130; `reflectplane_rt_seawateredging` 23 / 2,325 | |
| Square | `reflectplane_pond` 7 / 205 | |
| Bridge | `reflectplane_dc_seawater_new` 13 / 219 (the Vita's scrolled `watersea` picture) | |

Omega's `trackZone` models keep the Vita's materials
(`fc17_effects_vscroll_wateredge_vertexcol`, `fc06_lambert_alpha`).

**The patch re-ships the sea materials** (2026-11-18, `water-omega`): `reflectplane_mid`,
`_edge` and the others are in the base `data04.psarc` (212,120 bytes for Altima's
`reflectplane_mid`), again in the patch's `data05.psarc` (212,600) and again in its
`data08.psarc` (231,480), each a different compile, plus a `_1` file beside each (the PS4 Pro
compile, [gcn.md](../formats/gcn.md)). A patched game loads the newest; a census or a reading
of the base archive alone reads a file the game does not draw with.

### Pulse (PSP EU disc, PS2 EU disc)

By embedded texture name, PSP `Data.wad`: `03_Track` (Moa Therma) `NewSeaTest`,
`WaterFoam`, and in its later variants `GenericTrackTextures\NWaterfall1`/`2`;
`06_Track` `sea`, `AAdc_waterFoam`; `16_Track` `water`; `14_Track` Zone
`rich_sea_GLOW`. PS2 `.vex` files embed no texture names, so the PS2 disc is
read by the caustic bit alone: Vostok Reef (`08_Track`), three files, 205 to
257 batches each. No PSP disc batch carries the bit.

The engine's class table has `sea` (`0x3d6`), `seareflect` (`0x3d7`) and
`seaweed` (`0x3d5`) ([vex-classes](../ghidra/functions/ps3-hdfury-eu/vex-classes.md)).
**No Pulse track file holds a `sea` or `seareflect` node** (2026-11-30, lane
`pure-water-cull`: every `NN_Track\{track,track_reversed,zone_track,zone_track_reversed}.vex`
on PSP EU and PSP USA, 40 files each, and PS2 EU, 54 files, the set
`pvs_placement_ground_truth` walks). Pure's discs do
("Pure: the `sea` node"). HD's `.vex` files were not checked.

### Pure (PSP EU disc)

By embedded texture name: Vineta K `AAdc_Water`, `AAdc_WaterDark`,
`AAdc_waterFoam`, `AAdc_Seabed*`, plus **16 caustic frames**
(`Z:\data\Tex\caustics\save.NN.tga`, the odd numbers 01 to 31); Blue Ridge
`Water`, `Waterfall_Ani`, `Waterfall_Ani_Noalpha`, `Waterfall_static`,
`WaterTunnelLightA_BLEND_GLOW`. Read with Pure's own mesh class (`0x11e`; the sweep once walked
version 6's `0x125` and saw no batch), the caustic bit is set on **352 of Vineta K's 1,335 batches and
on no other Pure `.vex`**. A GE list already
showed Vineta's layered water plane at `y = -50` drawn with material ambient
`(107, 216, 255)` and `(128, 128, 128)`
([hull-shine.md](../ghidra/functions/psp-pure-usa/hull-shine.md)).

## How it is drawn

### Pulse: textures, and a caustic pass on Vostok Reef

Water surfaces are ordinary textured batches. The one effect is the caustic
pass: a batch with header byte 3 bit `0x04` is redrawn with frame
`(int)(track_time * 30) & 0xf` of `Data\Tex\caustics\save.NN.mip`, texture
coordinates generated by a texture matrix `scale(0.014) * quarter turn * node
world` (one tile per 71.4 units, projected from above), ambient tint
`(0.2, 1.0, 0.8)` times a per-mesh byte, depth equal. Functions, constants and
confidence: [caustic-pass.md](../ghidra/functions/psp-pulse-usa/caustic-pass.md).

**Drawn** on the PSP download's Vostok Reef under `original` (`mesh::caustic_pass`; test
`caustic_pass_ground_truth` in `oag-vex` and `oag-game`): the floor and walls of the halls show
the moving ripple web, `off` draws the plain surface. The PSP disc has no flagged batch; the PSP
download's Vostok Reef has them (six of its twelve tour places come closer to the original with the
vertex colour). **The PS2 draws none** although its disc carries the bit and the frames
(`save.NN.pct`): its switch for the pass is off ([caustic-pass.md](../ghidra/functions/psp-pulse-usa/caustic-pass.md),
"The PS2 never draws it", confidence 90), and so does this engine. Lineage: Pulse-only, not
applicable to 2048/Omega; HD's `data/tex/caustics/` consumer is not looked for.

### Pure: Vineta K's caustic pass

**Drawn** under `original` (the same `mesh::caustic_pass`; test
`vineta_ks_seabed_caustics_and_open_sea_draw_and_follow_the_clock`): Pure's executable
carries Pulse's four pass functions with the same constants (tint `0.2, 1.0, 0.8`, scale `0.014`,
quarter turn, state `0x202`) and the batch sort on byte 3 `& 4`
([caustic-pass.md](../ghidra/functions/psp-pure-usa/caustic-pass.md), confidence 85). The hypothesis
that Vineta K swaps a texture on its tunnel floor was wrong: the 16 `save.NN.tga` frames are
embedded in the `.vex` and the pass binds them, the frames are in no archive entry. 279 of the 352
flagged batches draw, 73 sit under animated nodes. `off` draws the plain seabed. Lineage: Pure and Pulse only.

#### Against the original's frames

2026-12-26, PPSSPP software renderer, EU `UCES-00001`, the 33 % and 67 % places, three moments
about 1.2 s apart and GE lists with the pass's prims removed or edited.

- The original **draws** the web on road, walls and glass at every moment. It binds the same
  flagged batches as ours, with the same tint, texture matrix (`32.11`, `0.014` times the world
  scale), black fog (linear 60 to 370) and depth tests (EQUAL on opaque, GREATER without depth
  write on blended batches). Confidence 90.

**The law** (GE list at 33 %, 2026-12-26, [caustic-pass.md](../ghidra/functions/psp-pure-usa/caustic-pass.md)):
the pass is lit with no lights and the vertex colour as material, so it adds
`texel * tint * vertex colour * alpha` to the 8-bit target; it samples four levels in slope mode with
bias `0x2a` (2.625) and slope `1/256`; and it redraws the blended batches after the glass.
Ours drew the tint alone, with the flat bias 1.0, and skipped the 70 blended batches. The race
target is not sRGB, so ours already added in display space.

Grey difference from the original over whole frames, mean of 255 (same pose, camera and clocks):

| Place | Before | Vertex colour | and blended batches | and level bias |
| --- | ---: | ---: | ---: | ---: |
| 33 % | 7.76 | 2.52 | 2.42 | 2.05 |
| 67 % | 13.97 | 7.95 | 6.02 | 4.86 |

By region, difference before and after: dome at 33 % 3.99 to 0.53, right wall at 33 % 11.41 to 1.56,
upper left wall 4.88 to 1.15, right wall at 67 % 12.70 to 2.41. Of the circuit's other four places,
grid, 50 % and 83 % are identical and 17 % changes by a few pixels. **Unread:** both glass panes at
67 % still differ (left 15.65 to 10.22, right 11.33 to 6.12), and ours is dimmer than the original on
both (mean 47.6 against 57.8, and 60.5 against 66.7).

### Pure: the `sea` node

2026-11-30, lane `pure-water-cull`. The open sea of Vineta K and Blue Ridge is a class `0x388`
(`sea`, [vex.md](../formats/vex.md), "The water node classes") node. **Drawn** under every value of
the WATER setting (`oag_vex::sea`, `mesh::vex_sea`); the original's passes (`pure_sea.wesl`) under
every value but `off` and `enhanced`, and our own water under `enhanced` ("Enhanced"). Until this date no loader
built the class, so a race showed the sky or the seabed where the original has water.

**Nodes** (EU and USA discs read alike):

| Circuit | `sea` node | Section | Batches | Bounding box `min y` | Material the node names (bound by no pass) |
| --- | --- | ---: | ---: | ---: | --- |
| Vineta K | `sea_Shape` under `WaterA_` | 58 | 14 | `-47.575` | `AAdc_WaterDark.tga` |
| Vineta K | `sea_1Shape` | 59 | 10 | `-49.574` | `AAdc_WaterDark.tga` |
| Blue Ridge | `sea_Shape` | 2 | 1 | `3.533` | `Water.tga` |

The payload is a mesh payload and the mesh reader decodes it. Section 58 is named by the rows of
sections 4 to 7 and 14 to 16, section 59 by 0, 15, 16 and 22 to 25.

**The visibility sets are right and were not the cause** (confidence 90). A PPSSPP GE list
recorded just before the tunnel mouth (craft about `x -735`, section 6) was matched, by vertex count
and world box, against every static draw this engine builds: 266 draws of section 6's row are in
it and **0 draws outside the row**. The control: of the rows of sections 0 to 25, only row 6 leaves
out no submitted draw (row 7 leaves out 20, the others 59 to 266). Our row 6 holds section 58. The
14 batches of `sea_Shape` are in the list (vertex counts 277, 248, 289, 258, 292, 356, 259, 318,
340, 336, 242, 283, 266, 216), each four times.

#### The four passes

From GE lists of the original (confidence 80: one boot, PPSSPP software renderer; six frames agree,
four of Vineta K near the tunnel mouth and two of Blue Ridge's lake; registers read, no executable
code). Textures are the file's three `blob` nodes in node order: **base-level texels and palettes
byte-equal to the GE's** (compared on Blue Ridge's frames; the payloads are identical on both
circuits). **No pass binds the node's own material texture.**

| | Pass 1 | Pass 2 | Pass 3 | Pass 4 |
| --- | --- | --- | --- | --- |
| Texture | first `blob`, 128x64 CLUT4 | first `blob` | second, 64x64 CLUT4 | third, 64x64 CLUT8 |
| Texture function (`TFUNC`) | modulate, texture alpha used | same | same | same |
| Wrap (`TWRAP`) | repeat | repeat | repeat | **clamp both axes** |
| Lighting | off (the material colour is the colour) | off | off | off |
| Material ambient, alpha | `(107, 216, 255)`, 255 | `(107, 216, 255)`, 178 | white, 255 | `(128, 128, 128)`, 255 |
| Blend (`ALPHA`) | off | `0x32` (source alpha, one minus) | `0x32` | `0xa4` (`src * dst_alpha + dst`) |
| Depth test, depth write | greater, **off** | greater or equal, on | on | on |
| Colour mask | RGB only (alpha masked) | all | alpha only (RGB masked) | all |
| Alpha test | off | off | greater than `0x80` | off |
| Stencil (the framebuffer's alpha) | off | replace with `0x80` | replace with `0xff` | replace with `0x04` |
| Fog `(255, 252, 237)`, 500 to 1270 | on | on | on | **off** |
| Tiles per world unit along `(c, s)`, `(s, -c)` | `0.011`, `0.02` at `0.75` rad | pass 1 times `1.5` | pass 1 times `2` | `0.005`, `0.000315` at `0.941` rad |

The framebuffer format at these PRIMs is 8888 (`FBPIXFMT` 3), so pass 3's `0xff` over pass 2's
`0x80` is a mask the fourth pass reads as its destination alpha.

**Coordinates.** All four use texture-matrix mapping from the vertex position:
`u = U (cos a x + sin a z) + u0`, `v = V (sin a x - cos a z) + v0`, world `x` and `z`. `t` is the
world-state clock (`*(0x08a8c5f4) + 0x44`,
[world-clock.md](../ghidra/functions/psp-pure-usa/world-clock.md)).

- Passes 1 to 3: `u0` is `0`, `1/3`, `2/3`; `v0` is `-0.3 t`, `-0.438 t`, `-0.3 t`.
- Pass 4 is the same matrix taken **about the eye** (confidence 80):
  `u = U4 (cos b dx + sin b dz) + 0.5`,
  `v = V4 (sin b dx - cos b dz + 10 (eye_y - floor)) + 0.5`, with `dx`, `dz` the vertex minus the
  eye. Fitted from six frames on two circuits: the `v` constant term comes out `0.49998` on both
  when `floor` is the lowest `sea` box `min y` of the circuit (`-49.574` on Vineta K, `3.533` on
  Blue Ridge) and the factor is `10.0007`. Vineta K's `sea_Shape` is drawn with `sea_1Shape`'s
  height, so the height is one per circuit; "lowest" and "the last `sea` node loaded" are the same
  node on every shipped file and are not told apart (confidence 70 for "lowest").

**The combined sum**, which is what we draw (opaque, depth written):
`rgb = fog(mix(T1(uv1) M, T1(uv2) M, T1(uv2).a 178/255)) + T4(uv4) (128/255) (T3(uv3).a > 128/255 ? 1 : 128/255)`,
`M = (107, 216, 255)/255`, in the gamma domain. The fog ramp is over view depth. The last pass's
`0x04` stamp is carried as the vertex `glow`.

**The constants are code, not data** (confidence 80). The two Vineta K and one Blue Ridge sea
nodes (mesh head, every batch header, the tail), their parent transforms and the `blob` headers
hold none of the colours, scales, angles, rates or fog distances (f32 within 1 %, colours
byte-exact). The two circuits draw with the same values. They are shader constants citing this
section. The two material colours and the fog are the "layered water plane"
[hull-shine.md](../ghidra/functions/psp-pure-usa/hull-shine.md) recorded with no source.

#### What this engine draws, and the check against the original

- **Placement.** The `sea` batches are appended to the track model with their node indices, so
  the visibility sets place them as the original's rows do. They are appended after the model's
  bounds, which set the camera's far plane.
- **Settings.** `original` and the borrowed laws draw the original's passes. `enhanced` draws our
  own water instead ("Enhanced", "Pure's open sea"). `off` draws pass 1's layer with
  no scroll, no second layer, no mask and no glint, still in the sea's fog (**chosen, not
  measured**: the original has no setting).
- **Pair** (USA disc, Vector Feisar, Vineta K, craft stopped on the straight before the tunnel
  mouth, scenery clock read; our camera is our own close chase rig, about 15 pixels to one side at
  480x272). Sea patches aligned by that offset, mean RGB original against ours: `29 69 79` against
  `31 71 81`, `40 77 76` against `39 77 80`, `35 74 84` against `34 74 83`. The glint speckle, the
  sun patch and the horizon fog agree by eye. **Ours has less ripple grain** (standard deviation
  of those patches 1.0, 7.9, 10.0 % of the range against 0.7, 4.9, 5.6 %; mip selection not
  compared).
- **Not exported.** A track file has no field for the passes, so `export_track` leaves the sea
  out and says so.
- **Elsewhere on the lap.** An autopilot Time Trial of Vineta K, 36 frames between ticks 600 and
  3000 against a build without the sea (480x272, 3 % tolerance): pixels differ at five, the tunnel
  approach (800, 850), a strip at the far horizon (1650, 1700) and tick 3000. **Every frame
  sampled inside the tunnel is unchanged.** A Pulse PSP frame (`03_Track`) is identical. Two
  distant free-camera views with the visibility sets off show no depth speckle between the sea
  and the sheet just under it.
- **From below: culled on Vineta K** (2026-12-01, "Pure: from below").

**Photo mode** draws with the visibility sets off, which also draws the `AAdc_Water` sheets of
section 33 (`UnderwaterB_`) and the `AAdc_WaterDark` sheets of section 55 (`WaterBackA_`) that the
original submits only from the tunnel's own rows (7 to 24). From above, the sea now covers them in
the frame checked; elsewhere they can still show.

**Reading it again.** Load `data/saves/pure-psp/time-trial-vineta-vector-feisar-restart.ppst`
(`scripts/psp-state.py`, USA disc), hold Cross and steer the racing line to craft `x` about `-577`
to `-727`, then `scripts/psp-ge-dump.py dump` and `census`. The sea PRIMs have vertex type `0x123`
and fog colour `0xedfcff`; Vineta K's world scale is `2293.69`, Blue Ridge's `3587.56`; the texture
matrix is GE ops `0x40`/`0x41`. Unread: the code that builds the passes (the `sea` class's importer
and submit in `BOOT.BIN`), `seareflect` (Blue Ridge, 5 nodes) and `seaweed` (Vineta K, 18 nodes),
neither of which this engine draws.

### Pure: from below

2026-12-01, lane `water-from-below` (confidence 85). PPSSPP v1.20.4 software renderer, USA disc,
the save `time-trial-vineta-vector-feisar-sea-straight.ppst`, the Autopilot flying the lap to get
there, the camera tripod rewritten at `Camera_CopyTripodToView` (`0x08849970`) to look up.

- **The original draws Vineta K's `sea` with back-face culling on, so its underside is culled**
  (confidence 65). The GE list of section 15, camera above the water, has cull enable on at all 96
  `sea` PRIMs, all four passes (heights -49.56 and -47.53). **The state is inherited**: the sea's
  block writes neither `CULLFACEENABLE` (`0x1D`) nor the face register (`0x9B`); the enable was
  written for the non-`sea` PRIM drawn just before it. The earlier lane's register read had it on
  in its Vineta K frames and **off at Blue Ridge**, which fits inheritance. The face register is
  not written before the `sea` in the list; the sea being seen from above with culling on makes
  the culled side the downward one. The batch flag does not predict the state: Blue Ridge's four
  sea draws carry it too. No frame of the original with the eye under the `sea` and nothing between
  has been taken, and what a draw before the `sea` would leave in such a view is not read.
- No GE list of sections 7, 9, 12, 14, 16, 18 or 22 holds a `sea` PRIM at all, and in the open
  city below sea level (section 14, craft at `y` -66) the frame shows the sky.
- **Ours drew it two-sided until this lane**: Pure's batch cull rule is unread
  ([batch-cull.md](batch-cull.md)), so no `.vex` bit was honoured. An eye under the sea with
  nothing between saw the four passes from below, sun streak included. Sheets and walls hid it
  from the cameras first tried. **Now culled** on the circuits `Title::water.culled_seas` lists
  (Vineta K), under every WATER value but `enhanced`, which has its own look from below; Blue
  Ridge stays two-sided. The other solid draws of the circuit stay two-sided. Tests:
  `vineta_ks_open_sea_is_seen_from_below_only_under_enhanced`
  (`crates/game/tests/caustic_pass_ground_truth.rs`) and the culled-draw counts in
  `crates/raceplay/tests/enhanced_water_ground_truth.rs`. At the test's camera the band above the
  horizon reads green 133 with the sea drawn, 212 (the sky) culled, 39 under `enhanced`.
  Reversed Vineta K takes the same rule; the original's state there is not read.
- **What is overhead in the tunnel is two authored sheets**, `AAdc_WaterDark` (`y` about -48,
  sections 7 to 14) and `AAdc_Water` (about -50, sections 18 to 22), each with its caustic pass.
  Ours drew both already.
- **They, and the whole underwater world, take a second fog ours did not have** (next section).

### Pure: the underwater fog

Batches whose header byte 3 has bit `0x08` are fogged with colour `(0, 0, 0.125)` (`(0, 0, 31)`
in 8 bits) over a linear
ramp from 60 to 370 units, not with the circuit's `fogCube`; their caustic pass takes the same
ramp towards black. The bit, the constants, the functions and the census:
[underwater-fog.md](../ghidra/functions/psp-pure-usa/underwater-fog.md) (confidence 88). Only
Vineta K carries it, on 383 of 1,335 batches: tunnel, seabed, struts and the two sheets.

**Drawn** under every WATER value (it is the circuit's picture, not water's):
`Title::water.underwater_fog`, the vertex bit `slots::SECOND_FOG`, `Scene::track_fog` as a linear
ramp, and the shine block towards black. Test:
`vineta_ks_tunnel_takes_the_underwater_fog_and_its_own_underside`
(`crates/game/tests/caustic_pass_ground_truth.rs`). Our linear ramp measures distance to the eye
where the GE measures view depth, as all our fog does (`fog.wesl`).

**Check against the original** (480x272, ours at the original's camera, grey mean difference over
rows 60 to 160, before and after): looking along the tunnel at sections 9, 12 and 18, 44.7 to
32.0, 40.4 to 26.4 and 38.5 to 29.9; section 22, which looks out of the mouth, 52.6 to 52.0; the
four looking-up frames move by 1.7 or less (the fog starts past them). Not matched: ours has no
seaweed (`seaweed` is not drawn). The caustic web was also sharper then; see "Against the original's
frames" for the pass since.

**Not read:** the batch bit `0x01`, which the same function takes as fog off (93 batches on Vineta
K); ours fogs those with the circuit's fog.

**Cross-title:** Pulse PSP and PS2 `.vex` carry the bit on no batch, so Vostok Reef has no such
fog (checked, differs). 2048 and Omega read `.rcsmodel`, which has no such field (checked,
differs).

### HD/Fury: `reflectplane_dc_seawater`

Read off `scripts/ps3-microcode.py vp-file` / `fp-file` of
`03_track/materials/reflectplane_dc_seawater.rcsmaterial` (vertex block 3,
fragment blocks 2 and 3; confidence 85, the constant slots follow
`c[n] = c(n + 256)`, which `time` at `c464` against `c[208]` confirms).

```text
vertex:   A = (u + 0.05 t, v)          B = (-u + 0.05 t, v)        t = engine `time`
fragment: n1 = 2 tex(DiffuseTexture,  A).ag - 1
          n2 = 2 tex(DiffuseTexture1, 1.15 B).ag - 1
          N  = normalize((n1.x + n2.x) T + (n1.y + n2.y) B + (z1 + z2) Nv)
          P' = (P.x + distortion.z N.x,  P.y,  P.z + distortion.z N.z)
          q  = reflectProject * (P', 1)
          R  = tex(screenSpaceReflectionTex, (0.5 + q.x / 2 q.w, 0.5 - q.y / 2 q.w))
          out = fog( (constantAmbientColour + sun sat(N.L)) * ColourConstant
                     + sun * SpecularColour * sat(N.H)^SpecularPower * sat(8 N.L)
                     + Reflectivity * R ) / 2
```

`DiffuseTexture` (`0x11cb4f74`) and `DiffuseTexture1` (`0x06a77e50`) both bind
`dc_waternormalmap` (a two-channel normal, x in alpha, y in green).
`ColourConstant` `0x4d60d566`, `Reflectivity` `0x5e5b1937`, `SpecularColour`
`0x370a63cb`, `SpecularPower` `0x81e0e773`, `distortion` `0x9fc59444`,
`reflectProject` `0xac608eb9`, `screenSpaceReflectionTex` `0xec2b3fc2` are
exact `~crc32` preimages (the last three are in the engine's own parameter
table, [renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md)).

**The frame and the light, read 2026-11-17 (`water-hd`, confidence 85).** The tangent is
the chunk's own attribute `0xdbe5f417` (four unsigned bytes, decoded `2x - 1`), and the
vertex block builds `B = cross(N, T) * w` with `w` raw (`MUL o[TC0].xyz, N x T, v[2].w`),
the frame `oag_mesh` calls `TangentFrame::Raw`. Each tap's `z` is rebuilt as
`sqrt(1 - x^2 - y^2)` (`RSQ`/`RCP`, `@0x0c`..`@0x1b`). The lightmapped variant (Moa
Therma's slots, block `@0x3560`) lights by the bake (`pow(lightmap, 0x002c73e8) *
0x8670f0be`) plus `sun * sat(N.L)` in place of `constantAmbientColour`, and its specular
carries the bake's alpha as the sun mask, the generic HD lightmapped light.

Authored values:

| Circuit | `ColourConstant` | `Reflectivity` | `SpecularColour` | `SpecularPower` |
| --- | --- | ---: | --- | ---: |
| Moa Therma | `(0.0799, 0.1257, 0.128)` | 0.3 | `(0.521, 0.507, 0.300)` | 75 |
| Ubermall | `(0.0206, 0.166, 0.1505)`, one slot `(0, 0.153, 0.198)` | 0.36 | `(0.753, 0.910, 1.0)`, `(0.835, 0.659, 0.536)` | 52.8, 52 |
| Chenghou, Modesto | `(0.0206, 0.166, 0.1505)` | 0.36 | `(0.753, 0.910, 1.0)` | 52.8 |

`distortion` and `reflectProject` are engine-supplied and not authored.

**What feeds the reflection target (confidence 88).** Chunk render flag bit 3
(`0x08`) is set on 257 chunks of Moa Therma and 73 of Ubermall and on no other
HD circuit; they are scenery (blimps, buildings, glass, `lambertzeroalpha`).
`Scene_SortAndLightVisibleChunks` appends such a chunk to draw bucket B2 as
well as its ordinary one
([zone-effectsettings-loader.md](../ghidra/functions/ps3-hdfury-eu/zone-effectsettings-loader.md)),
and B2's consumer `FUN_00403a30` has the same body as B3's, which is the
measured behind-the-glass target pass
([visibility.md](../ghidra/functions/ps3-hdfury-eu/visibility.md)). Omega's
copies of the same two circuits tag **268 and 73** mesh objects
`wohdmeshreflect`, the name 2048 and Omega turn into instance flag `0x10`, the
flag their pass kind 1 draws. Ubermall agrees to the mesh; that is the second
binary. Render flag bit 1 (`0x02`) is set on exactly the 30 Moa Therma chunks
of `reflectplane_dc_seawater` and nowhere else on the disc; the sorter does not
consult it. It probably marks the mirror surface (confidence 50, not named).

**Read off live frames, 2026-11-17 (`water-hdcap`; the section below).** The reflection
camera, the target's size and clear, `distortion` and `reflectProject` are measured on
Moa Therma; Chenghou's and Modesto's seas are not reached ("What is still unread").

### The planar reflection, read off live frames (2026-11-17, `water-hdcap`)

**Claim, and what would have falsified it.** The sea's `screenSpaceReflectionTex` is a
second render target the frame draws before the main view, with the bit-3 scenery and the
sky, under a camera that is the main one mirrored about a horizontal plane (a Householder
reflection, determinant -1; the identity would have meant a screen-space grab); the sea
program's `reflectProject` is the matrix that maps a world point to the main view's
screen, so it samples the picture where the point itself appears; and no other material
samples the target. Each was falsifiable on one frame, and none failed.

**Method.** RPCS3 0.0.43, `Write Color Buffers` on, Resolution Scale 100, audio renderer
`"Null"`, Time Trial, Moa Therma (`03_Track`), standard Harimau, one cold boot walked
to the grid (`scripts/emu-hd-timetrial-state.sh <lane> 2 9 0 <name>`) and saved, then
restored twice. In each restore the craft was placed over the sea with
`scripts/hd-sea-place-dump.py` (`x y z` = `210 38 -380` in two frames and `150 38 -400` in
one, facing `-z`; the camera then sits about 64 above the water) and one frame's draws dumped with
`HOOK_LIGHT=1 HOOK_NO_HEADS=1 HOOK_FP_LEN=0x900`
([rpcs3-capture.md](../reverse-engineering/rpcs3-capture.md), "Capturing one frame's
draws"); `scripts/hd-sea-reflect-read.py` prints every number below. A draw is named by
`rsx_fp_match.py` against the circuit's `.rcsmaterial` files, so the sea is
`reflectplane_dc_seawater#5`/`#8`. Two traps: the sea program is 79 to 86 instructions
and the hook's default 0x600-byte cut hides it (`HOOK_FP_LEN=0x900`), and a restored
state's command stream runs past the hook's default seed (`RING_DUMP=0x40000000:0x120000`,
else "0 draws"). Three Moa frames, two restores of one cold boot (two poses, two memory
layouts, not three cold boots); the Chenghou frames below are a second cold boot of a
second circuit.

| Quantity | Value, every frame | Confidence |
| --- | --- | ---: |
| The target | one surface the frame draws into before the main view: colour at VRAM offset `0x02a20000` (the offset moved by no frame here), depth `0x02b40000` | 90 |
| Size and format | **960 x 540**, `SET_SURFACE_FORMAT` `0x123` = R5G6B5 colour, Z16 depth, pitch `0x800`; clip, scissor and viewport are all `0x3c0 x 0x21c`, viewport offset `(480, 270)` and scale `(480, -270)` (the same sign pattern as the main view's `(650, -540)`) | 90 |
| Clear | `CLEAR_SURFACE` mask `0xf3` (colour, depth, stencil): colour `0xff000000` (opaque black), depth/stencil `0x0000ffff` | 90 |
| Draw state | depth test on, `LEQUAL`, write on, blend off on the scenery; **cull face `0x404` (front) against the main view's `0x405` (back)**: the mirror reverses the winding. The six sky faces (the plain sky program) draw first, unculled | 90 |
| What it holds | 6 sky faces and 17 to 58 scenery draws (`dc_diffuse`, `blimphull*`, `glass_reflect`, `dc_windows_b_opaque`, `diffuse_specular`, ...), the bit-3 set as far as the frame shows it; the sea, the track and the craft are not in it | 85 |
| The camera | its view-projection, `c[260..263]` of the target's draws, is the main view's `c[256..259]` with **row y negated and row 3 plus `K` times main row y**, `K = -50.0000` (least-squares fit, residual 0.00004 over all four columns), on all three frames. That is `y' = K - y`: a mirror about **y = K / 2 = -25.0**. Rows x and z, so the projection, the field of view and the aspect, are the main view's (not widened, unlike the behind-glass target) | 90 |
| `K` and the envsettings | Moa Therma's `track.envsettings` authors `Water plane height` = -50.0 (and `Water distortion` 40, `Refract distortion` 2); K equals it. Every circuit that ships a planar reflect authors -50, so this cannot tell "K is the setting" from "K is a constant"; Vineta K authors 100 and has no planar reflect | 70 for the link |
| The sea sheet | the five chunks decoded from the dump (`s16` position times `c[466]` plus `c[467]`; their x and z ranges tile edge to edge, which is the check on the decode) are flat at **y = -26.0547**, 1.05 below the mirror plane | 90 |
| `reflectProject` | the four rows of the **main** view-projection (the sea program's constants for `P.y`, `P.x`, `P.z` and the translation row equal `c[256..259]` of the same draw to 5 digits); the sea is sampled at the point's own screen position `(0.5 + q.x / 2w, 0.5 - q.y / 2w)` (a point on the mirror plane projects to the same pixel through the mirrored scene as through the real one). Each sea draw also carries the mirror matrix in `c[260..263]` | 90 |
| `distortion` | the sea program scales the normal's `x` and `z` by the constant `{0, 0, 40, 0}.zzzz`: **`distortion.z` = 40** on all 18 sea draws read, equal to the circuit's `Water distortion` (40 on all 11 envsettings read). The glass reads `(0, 0, -1, 1)` on Vineta K (`Refract distortion` -1), so `distortion.z` is the authored amount for the surface's kind (the sea program's slot reads `{0, 0, 40, 0}` and uses only `.z`) | 90 (value), 80 (the setting it comes from) |
| Only users | in the three frames **6, 5 and 7 draws sample the target and all are `reflectplane_dc_seawater`**; they are exactly the draws that bind the sea's normal map on units 0 and 2 (checked by texture, so not an artefact of reused program bytes). 55, 61 and 40 other main-view draws leave the target bound on unit 3; of those, 37, 46 and 31 have a program address no later draw reuses and their disassembly never reads unit 3, and the rest (18, 15, 9) share an address with a later draw, so for them the bytes read are not theirs and "never reads it" is not established. A census of the draws in one frame, by material, not of the circuit's chunks and not of render flags: the disc census (30 bit-1 chunks of this material, 257 bit-3 chunks) is the static side | 80 |
| Main view in the same frames | 1300 x 1080 (`clip 0x0514 x 0x0438`), the scene-width throttle (`--pin-scene-width`, [emulator-recipes.md](../reverse-engineering/emulator-recipes.md)); the reflection target was 960 x 540 beside it. Only one output size (1920 x 1080) was seen, so whether the target scales with the output or the throttle is unread (in 3D, at 1280x720 per eye, it is 640x360: [stereo](stereo.md#which-passes-run-per-eye-0251-2026-12-22)) | 85 (the values), unread (the dependence) |

What the engine should build from this (the thread's lane 4): a second pass before the
main view that draws the bit-3 chunks and the sky into a 960 x 540 R5G6B5 + Z16 target
cleared to opaque black / depth 1, with the main view-projection mirrored by `y' = K - y`
(`K` = the authored `Water plane height`, -50, so the plane is at -25), front-face culling; the sea samples it at its own screen position through the
main matrix, with its normal offsetting the sample point by `40 * N.x` and `40 * N.z` world
units (zero on a flat normal, so the ripples move the reflection by up to tens of units).
The original ran the target at 960 x 540 against a 1300 x 1080 main view at a 1920 x 1080
output; how it scales at other sizes is unread.

**Chenghou (a second cold boot, `04_Chenghou_Project`; confidence 90 for the target,
nothing for the sea).** Two frames, the start grid (615 draws) and a craft placed at
`0 20 0` (704 draws), neither holding a sea draw. **The reflection pass runs anyway**: in
both frames the same surface (`0x02a20000`, format `0x123`, pitch `0x800`, clip `0x3c0 x
0x21c`, clear mask `0xf3`, colour `0xff000000`, depth/stencil `0x0000ffff`, depth surface
`0x02b40000`) takes exactly **six draws, the sky's six faces** (the plain sky program), and
no scenery, which fits the disc census (Chenghou has no bit-3 chunk). The sky draws'
rotation matrix is the main sky's with row y negated, as the mirror requires (a sky
matrix has no translation, so `K` cannot be fitted there). So a Chenghou sea, were it to
sample this target, would see the mirrored sky over opaque black, and the target is the
same size and format as Moa Therma's. What the sea itself binds there is **unread**: no
sea draw was in either frame, and in the off-track frame 44 main-view draws left the target
bound on unit 2 (not Moa's unit 3), none sampling it. Modesto Heights was not booted.
Ours' half of why no sea draw appeared: from the Chenghou start section the three sea
chunks are culled with the visibility set on and submitted with it off (the same camera
at 1200 above the origin, `OAG_ONLY_MATERIAL=reflectplane_dc_seawater`, `--pvs true`
against `--pvs false`); that the original's set is picked by the craft's track section is a
hypothesis, not read.

**What is still unread, and the recipe.**

- **Chenghou's and Modesto's sea draw** (the claim's last part: which texture unit and
  surface the sea samples when no bit-3 chunk exists). Recipe: find a track section whose
  visibility set holds the sea (ours: the log line `N draw(s) submitted` with
  `OAG_ONLY_MATERIAL=reflectplane_dc_seawater --pvs true` at a pose on that section),
  place the craft there with `scripts/hd-sea-place-dump.py`, then
  `scripts/hd-sea-reflect-read.py <dump> <stem> <circuit materials dir>` prints which surface
  the sea's sampled unit points at, or `no sea draw in the frame`. States:
  `data/saves/hd-fury/hd-timetrial-chenghou-harimau-std-start.SAVESTAT.zst` (saved; Modesto:
  `emu-hd-timetrial-state.sh <lane> 10 9 0 <name>`).
- Whether bit 1 (`0x02`) marks the mirror: the frame census names draws by material, not by
  chunk flag. Read the chunk's flag word from the dump's vertex stage with the draw's
  chunk offset (not done).
- Ubermall (13/7 chunks, a pool): not framed.

`reflectplane_dc_seawateredging` (the shore strip) is a blended picture
(`dc_waterdiffuse` or `and_waterfoam_blend`), an alpha gradient
(`dc_watergrad_*blend`) and a normal map, with `SpecularColour` and
`SpecularPower` 65. Its program was disassembled and not taken apart.

### HD/Fury: Vineta K and Amphiseum

`water_test_2` and `water_noref` are on rcsmaterial.md. New here, the vertex
scroll (vertex block 3, confidence 85): with `s = 0.05 t`, three taps at
`uv * scale_i + s * rate_i`:

| Material | scales (`0xf4bc8b2f`, `0x6db5da95`, `0x1ab2ea03`) | rates (`0x02567724`, `0x9b5f269e`, `0xec581608`) |
| --- | --- | --- |
| `water_test_2` | 1, 2, 4 | 1, 2, 1.2914 |
| `water_noref` | 1.4, 2.14, 7.164 | 0.3, 0.2, 0.1 |

Re-read 2026-11-17 (`water-hd`, `water_noref` vertex block 3 and fragment blocks
`@0x3870`, `@0x24b0`; `water_test_2` block `@0x1d60`, confidence 85): the scroll adds
`0.05 t * rate_i` to **both** axes of `uv * scale_i`; the three taps of `waves2` are decoded
`2x - 1` on all three channels and summed as `t3 + (t1 + t2) / 2` (two `MAD /2`), then
put through the same `T`, `B = cross(N, T) * w`, `N` frame as the sea. `water_noref` reads
its second map (`0x65f5d93c`) at `uv` plus the third tap; its alpha `a` weights the sky
reflection, `probeTint(sky) * a` in the lightmapped block `@0x3870` (`@0x5c`) and
`probeTint(sky) * (0.2 a + 0.4)` in the plain block `@0x24b0` (`@0x3e`, `@0x56`), and
`sat(a * 0x697f57e3)` tints its sun glint.

Amphiseum's `water` (fragment block 2, confidence 85) builds the same two taps
as the sea, in the fragment program (`u + 0.05 t` and `1.15 (-u + 0.05 t)`),
and reflects the sky instead of a planar target:

```text
out = (light + constantAmbientColour) * ColourConstant
      + Reflectivity * probeTint(tex(paraboloidReflectionTex, paraboloid(reflect(-E, N))))
```

`ColourConstant` `(0.0178, 0.0459, 0.055)`, `Reflectivity` 0.7. `probeTint` is
the `iblScalePower` law the window glass already uses (hd-track-tone.md).

### 2048 (Vita)

`fc15_effects_vscroll_water`, programs `#2` (vertex) and `#3` (fragment) of
the Altima material (`scripts/vita-gxp.py dump`, `scripts/vita-usse.py disasm`;
the lightmapped permutations `#4`/`#5` differ only in how the baked light is
summed, which the generic lit path already does). **Read instruction by
instruction, 2026-11-17 (`water-2048`), confidence 85:**

- **Scroll.** The vertex program's secondary instruction 2 is `mul sa36.x, sa38.x,
  sa40.y` (`time` times the literal block's second word, `0.05`, read off the
  program's literals) and primary 31 is `add pa12.x, pa12.x, sa36.x`, `pa12` the
  `uv1` attribute that primary 32 and 33 pass on: the coordinate is `(u + 0.05 t, v)`.
- **Normal.** Fragment `@1` is `r0 = tex * 2 - 1` on **all of `.xyzw`**, `@2` to `@4`
  apply it as `r0.x T + r0.y B + r0.z N0` through the interpolated frame (the vertex
  program builds `B = cross(N0, T) * w`, `@24` to `@27`), `@5` to `@11` normalise
  that and the view vector. It is an **RGB** decode, not HD's `.ag` plus a rebuilt `z`.
- **Light.** `@15` is `N.L` (`liveLighting0direction`), `@22` (`@21` on the
  vertex-lit permutation) `(ambient + diffuse * sat(N.L)) * ColourConstant`.
- **Specular is Phong.** `@12` to `@14` build `R = 2 (N.V) N - V`, `@16` to `@20`
  `pow(sat(R.L), SpecularPower)`, and `@23` multiplies it by `liveLighting0specular`
  and by **the normal map's alpha** (`pa2.w`, never overwritten after the fetch).
  There is no `sat(8 N.L)` gate and no material specular colour, unlike HD's sea.
- **No reflection sampler**, and the fog lerp ends it.

Altima authors `ColourConstant` `(0.133, 0.173, 0.219)` and `SpecularPower` 250,
`water_lapping_waves2_n.gxt` as `NormalMap`. `liveLighting0specular` is the circuit's authored
`Lighting.Sun specular colour` and the lightmapped permutations carry the `s.w` terms: both are
drawn ("The Altima light", below). `time` is in seconds ("The scroll against the original", below). The literal of `@1` (`sa18.x`, `2.0039` in
`f16`) and `c15.y` (1) are not traced to a register by name; the shape is unambiguous.

**fc17, read whole (2026-11-17, `water-fc17`).**
`fc17_effects_vscroll_wateredge_vertexcol` (Altima's lavender sheets, state 61, blended)
and `fc17_effects_vscroll_water` (Park's sea, state 124, opaque) share fc15's decode,
frame, `N.L` and Phong exactly (`@1` to `@21`), then: `colour = (ambient + diffuse N.L)
* Watercolour`, `+ pow(sat(R.L), SpecularPower) * liveLighting0specular * SpecularColour`
(`@22` to `@24`, **no alpha gloss** and a material specular colour, unlike fc15), the fog
lerp (`@25`, `@26`). Confidence 85 on those.

- **Scroll.** Secondary 2 and 3 compute `Speed * time`, primary 34 adds it to `uv1`'s
  **second** lane (`add pa12.-y`): the coordinate is `(u, v + Speed t)`, `Speed` the
  material's own parameter (Altima's edge 0.05062, Park 0.05). fc15 scrolls `u` by a
  literal `0.05`.
- **Alpha, edge only.** `@27` to `@29` read `x = a * pa0.w`, `alpha = pa4.w * (Opacity - x)
  + x`, that is **`alpha = vc.y * Opacity + (1 - vc.y) * a * vc.x`**, `a` the map's alpha,
  `Opacity` the material's parameter (1.0 on Altima). Park's program ends `mul pa0.xyzw,
  pa0.xyz0, c15.y`: it has no `Opacity` or vertex colour, its alpha is never read (opaque).
- **Which lanes feed `pa0.w` and `pa4.w` (confidence 75).** The vertex program's outputs,
  by their `o` registers (`scripts/vita-usse.py disasm` on program #2, the plain
  permutation, and #4, the vertex-lit one): `o4..o7` = (`B.xyz`, **`VertexColour1.x`**,
  primary 33 `mov o6.-y, pa16.-x`, read before primary 40 overwrites `pa16`), `o8..o11` =
  (`V.xyz`, **`VertexColour1.y`**, primary 41 `or.u32 o11, pa17`), `o12..o15` = (`N.xyz`,
  fog, primaries 19 to 24), `o16/o17` the scrolled coordinate, `o18..o20` `T`. In the
  fragment the groups appear as `pa0` (`B`, so `pa0.w` = vc.x), `pa4` (`V`, so `pa4.w` =
  vc.y), `pa6` (`N` and the fog lerp's `pa6.w`), `pa8` (`T`), the same roles `@2` to `@11`
  and `@26` use them in. **Both permutations agree** (#4's groups are `B`+vc.x at `o4`,
  `N`+vc.y at `o8`, `V`+fog at `o12` and the fragment #5's `pa0.w`/`pa4.w` land on the
  same two lanes), which is what pins the pairing: they could be swapped only by a
  compiler that reorders the same source differently in two permutations. No iterator
  table in the container confirms the pairing, so this stayed 75. **Raised to 88 on
  2026-11-18:** Omega's compile of the same material names its vertex inputs and exports the
  two lanes with the same partners ("Omega (PS4)", "The Zone models' `fc17` edge").
- **The vertex colour is `VertexColour1`, type 4, on the Vita** (four unsigned normalised
  bytes at offset 24 of Altima's 32-byte edge vertex). `oag_rcs::rcsmodel::psp2::SubMesh::
  colours` never carried it (`vertex_colour1` filters the PS4's type 11), so the loader gains
  `vita_vertex_colour1`, read for these two lanes only.
- **`Watercolour` is authored on Altima's edge: `(0.13318, 0.17261, 0.21765)`**, three halves,
  Omega's value on the same material to the fourth digit and Park's own. *Corrected 2026-11-18
  (`w2048-fc17`):* this bullet said the edge authors four parameters and no `Watercolour`, and
  the build took the pond's `ColourConstant` as a stand-in. The instance's entry table holds
  eight entries (`NormalMap`, `lightmap`, `Opacity`, `SpecularColour`, `SpecularPower`,
  `Speed`, `Watercolour`, `time`; `cargo run -p oag-rcs --example psp2_material_dump --
  data/art/published/environments/altima/track.rcsmodel -250,1385,60 <data.psarc>` prints
  `param fe51d093 [0.13317871, 0.17260742, 0.21765137, 0.0]` under material 519), the loader
  always read it, and the stand-in never ran; it is removed. The material file says which
  entry a program takes: see "Which instance entry a program's uniform takes" in
  [gxp.md](../formats/gxp.md).

Drawn as kinds 7 and 8 of the water entry (`mesh::rcs::psp2::water`, `VITA_WATER_KIND`,
`VITA_EDGE_KIND`, `shade.wesl`'s `vita_fc17` and `vita_edge`), classified by interface
(`Law::of`): a time-scrolled material with one `NormalMap` and a `Watercolour`, or whose
ambient-only program also samples the map and declares exactly `Opacity` and `Watercolour`.
`Opacity` rides the header's `offset`, `SpecularColour` the specular lanes, the vertex
colour's `x` and `y` the second coordinate pair (`vita_edge` reads them as the chain's
`vc.x`, `vc.y`). The alpha chain is pinned by `vita_fc17_edge_lit_path` (a triangle drawn
through the pipeline, five readings; drop the map's alpha, `vc.x`, `vc.y` or `Opacity` and
one fails) and the batches by `omega_transparency_ground_truth`'s walk: Altima 5 `fc15` +
5 edge, Park 4 `fc17`, Mall 3, Tower 4, Square 4, 25 in all, 9 of them `fc17`, 5 blended.

**The constant is not squared (2026-11-18, `w2048-fc17`).** Every `fc15` and `fc17` fragment
permutation read multiplies the light by the material's colour uniform **as it is**, where a
picture program squares its texel first (`fc07`'s `mul r0.xyz, pa0.xyz, pa0.xyz`,
[gxp.md](../formats/gxp.md)). `scripts/vita-usse.py disasm` on the base `data.psarc`:

| File, program | Line | Reads |
| --- | --- | --- |
| Altima `fc15`, #1 ambient-only | secondary 0 `mad sa0, sa0, sa2, -sa4` | `ambient * ColourConstant - fog`, once per draw |
| Altima `fc15`, #3 lit | `@22 mul pa2.xyz, pa4.xyz, sa10.xyz` | `light * ColourConstant` |
| Altima `fc15`, #5 vertex-lit | `@23 mul pa2.xyz, pa4.xyz, sa10.xyz` | the same |
| Altima `fc15`, #16 lightmapped | `@24 mul pa4.xyz, pa4.xyz, sa12.xyz` | the same |
| Altima edge, #1 ambient-only | secondary 0 `mad sa2, sa2, sa4, -sa6` | `ambient * Watercolour - fog` |
| Altima edge, #3 lit | `@23 mul pa0.xyz, pa8.xyz, sa12.xyz` | `light * Watercolour` |
| Altima edge, #16 lightmapped | `@24 mul pa4.xyz, pa10.xyz, sa14.xyz` | the same (its five batches bind a lightmap; which of the four lightmapped permutations draws them is not read) |
| Park `fc17`, #16 lightmapped | `@24 mul pa4.xyz, pa2.xyz, sa12.xyz` | the same |

Confidence 90 (eight listings in three files, one shape, and the frame below). No live
register was read, and whether the executable changes the value before it uploads it is not
read; the frame says it does not, because a squared constant is what this engine drew and it
was five times too dark.

**What was wrong here.** The build handed the constant to the lit path as a picture (the
entry's tint on kinds 7 and 8, a one-texel texture on kind 6), and on 2048's scene every
picture is squared (`SceneStore::Squared`): `Watercolour` `(0.133, 0.173, 0.218)` reached the
light as `(0.018, 0.030, 0.047)`. `shade.wesl` now passes the entry's constant through
`encode`, the inverse of the picture decode, on kinds 6, 7 and 8, so the light is multiplied
by the uniform itself on every target. Pinned by
`vita_fc17_edge_lit_path::the_water_colour_multiplies_the_light_undecoded` (two constants
through the pipeline on each of the three kinds: a raw multiply moves the picture by
`2^(1/2.2)`, a decoded constant by 2, a constant the entry does not feed by 1) and by the
authored values in `altimas_sea_draws_its_law_under_original_and_nothing_under_off`.

**Against the original** (Vita3K, Altima, craft placed at `-250,25,1385` yaw -15, 960x544,
exposure held at 1.15; the frame of [gxp.md](../formats/gxp.md)'s `fc07` section, with ours at
its pose; boxes `x0,y0,x1,y1` fixed on the original's frame before the change was drawn; the
edge boxes take only the pixels the edge covers, which are the pixels that move by more than 8
levels when its material is hidden with `OAG_SKIP_MATERIAL=wateredge`; mean RGB):

| Box | Pixels | Original | Ours before | Ours after | Worst channel, before to after |
| --- | ---: | --- | --- | --- | --- |
| Edge sheet over the road, near `150,390,330,500` | 17,132 | 18.8 / 19.8 / 26.2 | 3.4 / 3.5 / 5.4 | **16.9 / 17.9 / 23.7** | 20.7 to 2.5 |
| Edge sheet over the road, far `200,320,400,380` | 11,117 | 19.0 / 20.2 / 26.8 | 3.4 / 3.4 / 5.4 | **17.2 / 18.8 / 24.5** | 21.3 to 2.2 |
| Edge sheet on the left shore `20,300,200,360` | 1,951 | 19.2 / 19.0 / 23.9 | 9.3 / 8.7 / 10.1 | **18.6 / 18.4 / 22.7** | 13.8 to 1.2 |
| Edge sheet between the wall and the gravel `600,330,700,470` | 6,266 | 42.1 / 44.8 / 52.1 | 13.1 / 14.5 / 17.4 | 51.4 / 54.8 / 62.9 | 34.7 to 10.8 (now over) |
| Pond basin, `fc15`, `600,230,700,280` | 5,000 | 28.3 / 28.2 / 31.6 | 17.0 / 16.2 / 17.4 | **26.0 / 26.0 / 29.7** | 14.1 to 2.4 |
| The "rim" `533,172,541,196` (Open 4a's box) | 192 | 35.4 / 34.7 / 60.4 | 16.4 / 16.3 / 18.0 | 16.4 / 16.3 / 18.0 | 42.4, unmoved: not the edge, below |

The picture: the original's edge is a smooth navy sheet lying over the road where the track
fords the pond and over the shore, opaque in its middle and fading out at its border; ours
drew the same shape near black and now draws it navy, and the basin went from black to the
original's dark blue. The alpha chain was already right (the sheet's outline and its fade
agree with the original's, which is what the frame adds to the 88 above). The box between the
wall and the gravel overshoots by 9 to 11: the sheet is partly clear there and the gravel
under it is the `fc07` shore whose light is still off
([gxp.md](../formats/gxp.md), "Not closed by this").

**The "rim" is not the edge.** Open 4a read a lavender band on the pond's left rim (box
`533,172,541,196`) as the edge's colour. With the edge's material hidden, none of that box's
192 pixels changes in ours; hiding `fc18_phong_alpha_tintspec_normal_specpow` (the road's
run-off strip, `track_a_floor_runoff_ds`) changes 122 of them, `fc16_phong_alphaspec_normal_
emissive` (road and wall) 66, `fc06_lambert_emmissive_alpha` (the wall's edge lights, `Tint`
`(0.175, 1.0, 0.958)`) 4. So the band sits on the wall and run-off beside the pond, and what
lights it violet in the original is **not read**; the same violet shows as a dotted line along
the far track edge and a patch near `500,95`, with teal and orange marks on the road, none of
which ours draws at this pose.

*2026-12-23 (`vita-mip-fault`):* **the violet is an emulator artefact, not a light.** Vita3K reads past the last level of
`track_a_floor_runoff_ds` and decodes the next texture's bytes as colour; with the bytes it uploaded, ours reads
`(37.6, 36.9, 58.1)` in the band box against the original's `(35.4, 34.7, 60.4)`. The dotted line and violet patches
follow; the orange marks and the patch near `500,95` are not decided
([2048-material-params.md](../formats/2048-material-params.md), "The short-level fault over the compare pairs").

*2026-12-23 (`altima-vineta-originals`):* **the orange marks are weapon pads in the disc's data**,
the elimination set (below, "The orange marks are pads").

**The orange marks are pads** (confidence 92, one original boot). A frame of the pose
(`vita-2048-pair.py --place=-250,25,1385,-15`, the HD Campaign's Vineta K Race cell with its circuit
renamed to `altima`) shows a yellow, an orange and a green X-shaped plate. Our render of the same
pose behind the far chase camera ([vita3k-capture.md](../reverse-engineering/vita3k-capture.md),
"The chase camera is the profile's") in `--mode eliminator` (mask `12`, the elimination sets alone)
draws all three where the original has them; `--mode single_race` (mask `3`, which hides them) draws
none. That no short texture level is needed to explain the marks is an inference from this toggle;
the emulator's draw and sampled level were not read. **Why:** a Campaign race of the HD or Fury pack binds no
event, so the pad mask is never applied and every pad stays armed
([weapon-pad-sets.md](../ghidra/functions/vita-2048-eu-v104/weapon-pad-sets.md), "A downloadable
campaign's race binds no event"); ours does the same since 2026-12-23. The patch near `500,95` shows only
banners and rock in this boot; not decided. **2048 and Omega:** the arming law is ported to Omega
([weapon-pad-sets.md](../ghidra/functions/vita-2048-eu-v104/weapon-pad-sets.md)); which mask Omega's
own cells carry is not checkable here (no memory readout).

*2026-11-19 (`2048-leftovers`):* the teal marks are partly the track surface's `EmissiveMap`
squared, now drawn ([gxp.md](../formats/gxp.md), "`fc16_phong_alphaspec_normal_emissive` adds its
emissive map"; the moved pixels went from 56/58/59 to 112/116/117 against the original's
123/125/126). The band box is unmoved by it (16.3 / 16.3 / 18.0). The violet is fc18's
specular lobe on the run-off picture's alpha patch, lit by a light that is not the circuit's sun
(the sun's lobe is zero over the frame at this pose): same section, "What the violet is not, and
where it is", confidence 45, with the parameter-table slot to trace next. The orange marks are
not read.

**The lightmapped edge's light, as listed (drawn, "The Altima light" below).** Program #16,
secondary 0 to 2 and `@17` to `@29`, `lm` the lightmap texel, `s` =
`shadowLightSpecularDiffuse`, `scale` and `bias` = `novaScaleBiasPower.xy`:

```text
light = bias + scale * lm.rgb + (1 - s.w) * liveLighting0diffuse * lm.a * sat(N.L)
        + s.w * max(0, R.L) * lm.rgb^2
rgb   = light * Watercolour
        + liveLighting0specular * SpecularColour * lm.a * max(0, R.L)^SpecularPower
```

`1` in `1 - s.w` is the literal `sa22.x`, taken as 1 and not read off the literal table.

**The Altima light (2026-12-24, `altima-water`; confidence 92).** A dump of the guest's memory in a running
race on Altima (Vita3K, EU v1.04, PSN base plus patch) holds the fragment uniform blocks of `fc15`
and `fc17` as the driver was handed them, found by `ColourConstant` (`0.1332, 0.1735, 0.2195`,
344 blocks) and by `Watercolour` beside `SpecularColour` (`0.669, 0.654, 0.468`, 401 blocks),
all in half floats. Every block reads the same:

| Uniform | Value in the block | Key of `altima/track.envsettings` |
| --- | --- | --- |
| `novaScaleBiasPower` | `1, 0, 1` | `Nova prelit scale bias power` |
| `liveLighting0diffuse` | `2, 1.804, 1.702` | `Sun diffuse colour` |
| `liveLighting0specular` | `1.969, 1.482, 1.042` | `Sun specular colour` |
| `shadowLightSpecularDiffuse` | `0.98, 0.910, 0.780, 0.3` | `ShadowLight specular colour`, `.w` `ShadowLight diffuse nova scale` |
| `liveLighting0direction` | `-0.163, 0.557, 0.815` | `Sun direction` |
| `SpecularPower` | `250` | the material's |

So the water's highlight is the authored specular colour, not the diffuse one, and `s.w` is 0.3: the
sun's diffuse is cut to 0.7 and `0.3 * max(0, R.L)` of the baked light is added, which is what gives
the shaded water its ripples. This is the light the road's program 40 already draws
([2048-material-params.md](../formats/2048-material-params.md)); `shade.wesl` now takes it for kinds 6
to 8 too. Two readings of the listing decide the square on `lm.rgb`: the permutation a race draws,
`#14` (`DirectionalNovaTexture`, with the ship's shadow), multiplies by `lm.rgb` once (`@23`, `@24`);
`#16`, without the shadow, by its square (`@19`, `@20`). `#14` is drawn.

**The waterfalls and their foam (2026-12-24; confidence 92).** `fc06_effects_vscroll_emissive_alpha`
(Altima's falls and the flat foam rings where they land, `waterfalltemp.gxt` and `waterfalltemp02.gxt`; 44
submeshes, blended) ends the same way on all nine race permutations read (fragment `#1`, `#3`, `#5`,
`#12`, `#14`, `#16`, `#18`, `#20`, `#22`):

```text
D     = EmissiveMap at (u, v + speed_multipliaer * time)
rgb   = fog(light * D.rgb^2 + D.a * Constant1)
alpha = D.a
```

`Constant1` is authored per material (`0.819, 0.864, 0.881`; `0.655, 0.683, 0.694`; `0.462, 0.487,
0.497`). The Zone permutations `#33` and `#35` have no such term, and a Zone frame draws none here. The
engine drew `light * D^2` alone, so the falls stood in baked shadow nearly black and the foam ring
round the first corner's pond could not be seen. It is `AddKind::PictureAlpha`, the law
`fc06_lambert_emmissive_alpha` already had. Every 2048 circuit that names the file draws it so (Altima,
Park, Mall, Tower, Bridge and the add-on circuits; `vita_lit_laws.rs` reads each material back).

**Against the original (2026-12-24, `altima-water`).** Vita3K, a Race on Altima, the craft held at a pose;
ours at the original's far chase camera and shader clock, 960x544, `scripts/compare_env.py`'s flags.
Mean RGB of each box:

| Pose (craft, forward) | Box | Original | Before | Now |
| --- | --- | --- | --- | --- |
| `20,2,1290`, `-0.16,-0.45,0.81` (to the sun) | glint `350,165,650,295` | 57.6 / 54.4 / 65.5 | 66.5 / 66.0 / 76.6 | 62.2 / 59.2 / 70.2 |
| | sunlit lake `690,290,930,430` | 56.5 / 54.6 / 66.5 | 63.6 / 64.0 / 75.4 | 58.0 / 56.6 / 68.7 |
| | shaded lake `250,108,560,138` | 23.2 / 19.3 / 27.1 | 20.5 / 17.6 / 24.1 | 25.9 / 22.2 / 30.5 |
| `20,2,1290`, `0.1,-0.4,0.81` | glint `540,200,780,360` | 58.3 / 55.0 / 66.0 | 67.4 / 66.8 / 77.5 | 62.9 / 59.8 / 70.9 |
| | sunlit lake `240,190,440,240` | 52.6 / 51.8 / 63.0 | 61.2 / 62.3 / 73.2 | 54.9 / 54.3 / 65.9 |
| `-20,14,1320`, `-0.5,-0.7,0.2` | shaded lake `330,70,650,240` | 24.9 / 19.6 / 27.2 | 22.5 / 18.2 / 24.9 | 26.6 / 21.5 / 29.4 |
| | sunlit lake `640,415,760,485` | 55.0 / 53.9 / 65.2 | 64.7 / 65.1 / 76.9 | 55.8 / 54.8 / 66.3 |
| `290,8,-100`, `-0.95,-0.12,-0.1` | waterfall `381,60,425,235` | 20.2 / 20.2 / 20.2 | 10.5 / 10.2 / 10.0 | 20.4 / 20.4 / 20.2 |
| | foam `230,248,420,264` | 14.6 / 15.4 / 17.4 | 8.2 / 8.7 / 10.4 | 14.6 / 15.4 / 17.3 |
| | pond `70,285,240,320` | 13.1 / 14.5 / 18.0 | 10.1 / 11.4 / 14.4 | 13.0 / 14.5 / 18.0 |
| `161,-6,1445`, `-0.97,0,-0.1` | lake from the road `700,330,920,385` | 17.8 / 17.6 / 23.4 | 17.7 / 17.5 / 23.4 | 17.8 / 17.5 / 23.5 |
| | its sheet over the road, near edge `700,400,940,470` | 16.8 / 16.3 / 21.4 | 16.8 / 16.3 / 21.4 | 16.8 / 16.3 / 21.4 |
| | lake at the far shore `660,285,770,330` | 20.0 / 19.5 / 26.1 | 21.4 / 20.8 / 27.4 | 20.9 / 20.2 / 26.8 |
| the second ford, from the road | sheet over the road `150,270,360,297` | 17.3 / 18.8 / 23.9 | 16.0 / 16.3 / 20.0 | 17.4 / 17.7 / 21.9 |

**From the road the lake is a plain matt sheet in the original too**: at both fords it shows no ripple, glint or
reflection, and its edge ends on the road where ours does. The glint shows only from over the shore, towards the sun.

The shaded lake was 3 under and is 3 over at the first pose. What is left is in the glint: ours is up to
5 levels bright and its sparkles are sharper (the spread of grey in the box is 20 against the original's 14,
25 before). Why is unread; anisotropic filtering is off on both. Neither side shows a reflection: the
programs have no sampler for one.

**A craft over the water.** The original tows a spray, `WO_WATER_TAIL`, behind every craft faster than
20 units a second over the two stretches where Altima's road runs through the lake. The water itself does not
react: its programs take no craft position. The law, its addresses and what is drawn here:
[surface-trails.md](../ghidra/functions/vita-2048-eu-v104/surface-trails.md).

**The scroll against the original.** The `time` uniform is not the scenery clock of
[world-clock.md](../ghidra/functions/vita-2048-eu-v104/world-clock.md): the ring of uniform blocks steps it by
1/30 s, and in two dumps of one boot it stood 14.4 s and 194.5 s behind that clock. The gap grew by 180 s, so it wraps
at 180 s or a divisor of it (which one is not read; the three rates `0.05`, `0.1` and `0.3` are whole tiles over 60 s
or 180 s, so no jump shows). With ours 194.6 s behind the scenery clock, correlating the high-passed boxes of single frames gives:

| Material, box | Frames, seconds apart | Ours at the clock | 1 s early | 1 s late |
| --- | --- | --- | --- | --- |
| `fc15`, `720,150,940,360` | first | 0.93 | 0.19 | 0.23 |
| | 4.5 s later | 0.93 | 0.23 | 0.22 |
| waterfall, `370,40,430,230` | first | 0.82 | 0.36 | 0.36 |
| | 4.3 s later | 0.60 | 0.36 | 0.33 |

One offset fits both frames of a held pose, so the rate, the direction and the seconds are the original's
(`fc15` confidence 95, the waterfall 88). The shore's own `v + Speed t` has no box where its ripples stand out from the
gravel under it: its rate stays read from the program and not checked on a frame.

**Other circuits, before against after** (1280x720, tick 100, exposure held at 1.15; no
original exists for any of these): Park's sea (`fc17`, kind 7) from straight above
(`--camera-pose=1150,300,-3900,0,-1,0,0,0,-1 --pvs false`) was a black void and is dark
rippled water under the bake's shadows, mean 8.6 / 9.1 / 10.1 to 37.3 / 36.6 / 38.9 over the
208,611 pixels that move; Queens Mall's harbour (`fc15`, `--camera-pose=800,120,1800,0,-0.3,
0.954,0,1,0 --pvs false`) goes from black water with glints to a grey-brown rippled sea,
29.7 / 28.8 / 26.5 to 55.3 / 51.7 / 45.5 over 290,790 pixels. The grids of Altima, Park and
Mall, which show no water, are pixel-identical.

**After the 2026-12-24 light** the same two views move again, by little: Park 37.0 / 36.2 / 38.3 to 34.9 / 34.3 / 37.7
over 132,980 pixels at 960x544 (its shaded sea gains ripples), Mall 66.7 / 77.1 / 72.1 to 62.7 / 75.2 / 71.7 over 218,818
(the sunlit sea is less brown, the glint paler). Mall's glint turns from orange to pale because `mall/track.EnvSettings`
authors `Sun diffuse colour` 2.87 / 1.40 / 0.59, which the glint took before, and `Sun specular colour` 3.0 / 2.66 / 1.46.
That is Altima's measured rule on Mall's own file; neither circuit has an original frame. The grids
of Tower, Square, Bridge, Mall, Park and Sol and a Zone frame of Altima's falls are pixel-identical.

**Omega: checked, applies, not wired.** Omega's GCN programs multiply the constant the same
way (`Watercolour * light` in the listing of "Omega (PS4)" below, and the Zone models' `fc17`
edge), and `shade.wesl` passes Omega's constant (kinds 9 and 10) through the picture decode,
there the sRGB curve: Altima's `(0.0546, 0.0546, 0.0546)` reaches the light as `0.0044`. It is
left as it was: no frame of Omega's own sea exists to set it against (none was taken, and the
compare page's Queens Mall pair, the grid, shows no water). Dropping the `omega_sea` arm of the
`select` beside `encode` is the change. Omega's
frames are pixel-identical before and after this one (0 of 921,600 at Altima's grid, at
Altima's pond pose `-250,25,1385,-15` and at Queens Mall's harbour).

Of the HD circuits' materials on the Vita, `reflectplane_dc_seawater` declares
`screenSpaceReflectionTex` and `time` (34 programs each), `dc_seawater`
(Vineta K) `time` only, `dc_seawater_cheap` neither. Moa Therma's Vita model
tags 353 mesh objects `wohdmeshreflect`, Ubermall's 52, Altima's none. The
target those feed is the half-size one `Render_GetRefractionTexture` returns,
bound to both `screenSpaceReflectionTex` and `screenSpaceRefractionTex`
(the 2048 pass page). **Checked against Omega: differs** on 2048's own
circuits (below), **applies** on the HD circuits (same material names and the
same reflect tag).

**What the build matches.** A `.rcsmaterial` whose lit fragment permutations declare
`NormalMap` and nothing else beyond the engine's samplers, whose ambient-only permutation
declares no material sampler and `ColourConstant`, and one of whose vertex programs declares
`time` (`oag_rcs::gxp::sampler_use`, `SamplerUse::time_scrolled`; by interface, not by
name). That is `fc15_effects_vscroll_water` and nothing else on the disc: Altima 5
submeshes (two materials, lightmapped and vertex-lit), Mall 3, Tower 4, Square 4, 16 in
all, pinned by `omega_transparency_ground_truth` (`the_2048_seas_are_the_fc15_batches`).
The downloadable circuits' seas (`reflectplane_dc_seawater`, `dc_seawater`) declare two
samplers and are another law ("2048's Vineta K"). A PS4 model is never matched: its programs are not GXP.

### 2048's Vineta K

Read and measured 2026-12-25. Four of 2048's downloadable circuits carry Studio Liverpool's
`dc_seawater` family, HD's sea compiled for the Vita. It drew here as a flat dark blue sheet: both
of its samplers are the **wave normal map** (`waves2.gxt` on Vineta K, bound to `DiffuseTexture` and
`DiffuseTexture1`), and no reader took them for one.

**The sea, `dc_seawater.rcsmaterial`, fragment #3 (`Directional`) and #14 (the lightmapped one)**
(`python3 scripts/vita-usse.py disasm
data/extracted/vita/PCSF00007/dlc1/PSP2/dlc1.psarc:Vineta_K/materials/dc_seawater.rcsmaterial 14`),
confidence 95 (two permutations, one shape, and the frames below):

| Step | #3 | #14 |
| --- | --- | --- |
| first tap at `(u + 0.05 t, v)`, `Uv1` | `@5`..`@7` | `@5`..`@7` |
| second tap at `1.15 (0.05 t - u, v)` | `@11`..`@13` | `@11`..`@13` |
| each tap `x = 2a - 1`, `y = 2g - 1`, `z = sqrt(1 - x^2 - y^2)` | `@9`, `@15` | `@9`, `@15`..`@32` |
| `N = normalize((x1 + x2) T + (y1 + y2) B + (z1 + z2) N0)` | `@33`..`@39` | `@33`..`@39` |
| `R = 2 (N.V) N - V` | `@40`..`@46` | `@40`..`@46` |
| light: `ambient + sun sat(N.L)`; #14 is Altima's ("The Altima light") | `@50` | `@50`..`@54` |
| `light * ColourConstant`, the uniform as it is | `@51` | `@55` |
| `+ liveLighting0specular * SpecularColour * sat(R.L)^SpecularPower`, in #14 times the lightmap's alpha and the shadow | `@52` | `@56`..`@60` |

Then the fog lerp. The output is opaque. Vineta K authors `ColourConstant` (0.0415, 0.2969, 0.5200),
`SpecularColour` (0.3064, 0.5591, 0.6885) and `SpecularPower` 6.887, a lobe so wide that it lights
most of the sea on the sun's side.

**Against HD's `reflectplane_dc_seawater`.** The same: the two taps, their `.ag` decode, 0.05, 1.15,
the tangent frame, `ColourConstant`. Different: no planar reflection on Vineta K, a Phong lobe
(`R.L`) where HD has `N.H`, no `sat(8 N.L)` gate, and the highlight in the circuit's authored
`Sun specular colour` where HD uses the sun's diffuse.

**The shore, `reflectplane_dc_seawateredging.rcsmaterial`, #3 and #14**, confidence 88 (two
permutations; its part of the frame is a few pixels): the picture (`DiffuseTexture`,
`and_waterfoam_blend`) and the normal map (`NormalMapTexture`, `dc_waterdiffuse`, one tap, `.ag`) are
both read at `(u, v + 0.2 t)`; the colour is the picture squared times the light, plus the sea's
highlight with this material's own colour and power (0.693, 0.699, 0.514; 65); the alpha is
`GradientTexture.a` (`dc_watergrad_blend`) at the coordinate that does not move (#3 `@42`, #14 `@50`).
No constant colour and no reflection.

**No player sees the shore from above the water, on the original either.** Its 50 triangles and
two of the sea's five batches (2517 and 2518) face down, and their mesh objects are named
`...wohdsecondaryfog__wohdmeshrefractShape`: they are the surface seen from the tunnel, drawn into the refraction target alone
("Refraction target" below). Under the water outside the tunnel both games show the sky there.

**The other circuits** (`oag_rcs::gxp::dc_sea`; `cargo run -p oag-rcs --example gxp_sea_census --
<archives>` prints this off the files):

| Circuit | Material | Submeshes / triangles | Law |
| --- | --- | --- | --- |
| Vineta K | `dc_seawater` | 5 / 716 | 0.05, 1.15, highlight |
| | `reflectplane_dc_seawateredging` | 1 / 50 | the shore |
| Moa Therma | `reflectplane_dc_seawater` | 19 / 438 (28 submeshes reversed) | 0.05, 1.15, highlight, planar |
| | `dc_seawater_cheap` | 15 / 36 (6 submeshes reversed) | one still tap, no highlight |
| Ubermall | `reflectplane_dc_seawater` | 16 / 655 | 0.05, second tap unscaled, highlight, planar |
| | `ref_dc_seawater_noref-nospec` | 1 / 200 | 0.05, second tap unscaled, no highlight |
| Chenghou Project | `reflectplane_dc_seawater` | 3 / 43 | as Ubermall's |

The planar term is `Reflectivity * tex(screenSpaceReflectionTex, 0.5 + projected)^2`, the coordinate
bent by `distortion` (Ubermall #3 `@42`..`@66`, confidence 80). The target behind it is not drawn on
this title, so those seas are drawn without it and the loader report counts them; none of the
three has been held against an original frame. Water-like programs that are not this law:
Modesto Heights' `fc06_lambert_simple` on `dc_waternormalmap`, Bridge's
`fc01_effects_vscroll_emissive`, and the plain pictures of Arena, Cathedral, Subway, Mall and
Tower (the census above). Ubermall's `vanim_diffusealpha_emissive` has no reader and is unread.

**Drawn** as kinds 12 and 13 of the water entry (`mesh::rcs::psp2::water`, `VITA_DC_SEA_KIND`,
`VITA_SHORE_KIND`), the taps, highlight and planar flag off each file's own programs, the shore's
gradient as the fourth binding. Under `off` they stay as they were. Pinned by
`vita_fc17_edge_lit_path` (the summed normals at the program's coordinates over five times, the
shore's scroll and its still alpha), by `omega_transparency_ground_truth`'s downloadable walk (the
batches) and by `psp2_sampler_use_ground_truth` (the literals, off the disc).

**Against the original** (Vita3K, two boots, 960x544, exposure held at 1.15, craft placed at the
pose, mean RGB over the settled frames of a pose). The emulator ran at twice the Vita's resolution,
so its normal map is one mip level sharper than a Vita's; ours is drawn at 1920x1088 and halved to
match it, and the last column is ours at 960x544:

| Pose, box `x0,y0,x1,y1` | Original | Before | Now | Worst channel | At 960x544 |
| --- | --- | --- | --- | ---: | ---: |
| `-659,37,-238` racing line, sea left of the ship `5,192,90,235` | 43.8 / 75.7 / 83.7 | 23.4 / 37.0 / 49.4 | 43.5 / 75.8 / 83.7 | 0.3 | 0.8 |
| `-659,60,-100` to the bay, open sea `170,117,255,190` | 49.3 / 82.3 / 88.8 | 21.1 / 35.1 / 47.4 | 49.3 / 82.7 / 89.0 | 0.3 | 0.7 |
| the same, towards the sun `745,149,894,202` | 92.8 / 132.3 / 128.0 | 15.3 / 29.9 / 41.5 | 95.5 / 136.4 / 131.1 | 4.1 | 6.3 |
| the same, near `276,351,350,468` | 34.4 / 71.0 / 79.1 | 6.0 / 25.9 / 38.5 | 34.6 / 71.3 / 79.4 | 0.4 | 0.4 |
| the same, the ship's shadow `319,250,500,282` | 14.0 / 32.0 / 40.6 | 5.7 / 12.0 / 19.6 | 13.5 / 31.8 / 40.5 | 0.4 | 0.5 |
| `-659,60,-100` out to sea `21,148,266,265` | 30.6 / 65.0 / 73.4 | 13.7 / 29.6 / 41.5 | 30.5 / 65.2 / 73.6 | 0.3 | 0.4 |
| the same, near, in the sun `745,409,870,467` | 65.1 / 105.2 / 106.6 | 5.8 / 25.5 / 37.3 | 64.6 / 104.8 / 106.3 | 0.4 | 0.9 |
| `-697,40,-140`, towards the sun `681,167,851,220` | 121.2 / 167.4 / 157.0 | 14.7 / 30.0 / 41.9 | 124.0 / 171.4 / 160.2 | 4.0 | 7.2 |
| the same, near `176,327,276,390` | 29.0 / 65.7 / 74.8 | 6.1 / 25.7 / 38.4 | 29.7 / 67.0 / 76.0 | 1.3 | 0.8 |
| the shore side, from above `650,55,935,280` | 35.3 / 71.3 / 77.8 | 5.3 / 24.0 / 35.1 | 35.8 / 71.9 / 78.0 | 0.5 | 0.3 |
| the same, second pose `405,120,900,290` | 26.1 / 63.3 / 71.7 | 4.7 / 24.5 / 36.0 | 24.3 / 62.0 / 70.3 | 1.8 | 2.2 |
| the sun's glitter `570,35,880,275` | 58.4 / 96.4 / 98.1 | 4.9 / 23.8 / 35.1 | 59.1 / 97.3 / 99.1 | 1.0 | 0.6 |
| the tunnel's window, the surface through the glass `700,170,760,260` | 8.8 / 22.3 / 31.5 | 8.0 / 17.4 / 22.7 | 8.3 / 20.7 / 29.2 | 2.3 | 2.7 |

The far water towards the sun is the one place where the resolution shows. A 14 x 20 pixel sliver of
the bay behind the ship on the racing line (`-575,51,-245`) reads 6.2 over in its single settled
frame, 1.9 at 960x544. Fog is not the cause: the Vita computes it per vertex and this engine
per pixel, and over those triangles the two differ by less than one percent.

**Frame time** (1920x1080, Radeon RX 7800 XT, median of 350 frames, three interleaved runs each): the
pose out to sea 0.131 to 0.206 ms of GPU time, the shore side from above 0.115 to 0.140 ms.

**Its movement.** The high-passed picture of our sea at a run of clocks, correlated with single frames
of the original: at the pose to the bay the first and the fourth frame, 3.8 s apart, both peak at a
clock offset of -10.7 s (0.75 and 0.73), and at another pose 43 s later both peak at -10.8 s (0.64
and 0.60). The offset is that boot's shader clock against its scenery clock. The rate is therefore
the original's to about 0.3 percent.

### Omega (PS4)

**Read instruction by instruction, 2026-11-18 (`water-omega`).** `cargo run -p oag-rcs
--example gcn_dump -- <archive.psarc> <material> [--at 0xOFFSET]` prints a material's GCN
programs with each constant load named. The reference listing is Altima's `reflectplane_mid`
in the base `data04.psarc`, the plain lit pixel program at `Shdr @0x3bc4` (232 instructions)
with its vertex program `@0x35c4`; offsets below are in that program's code.

```text
s  = time * Speed                                        @0x44 v_mov v6, Speed; @0x50 v_mul_f32 v6, time, v6
A  = (u + 0.05 s, v)   -> NormalMap                      @0x7c v_madmk_f32 v5, v6, 0x3d4ccccd, v7; sample @0x98, dmask 0xa
B  = (0.05 s - u, v)   -> NormalMap1                     @0x20 s_mov_b32 s15, 0x3d4ccccd; @0x84 v_mad_f32 v7, s15, v6, -v7; sample @0xa0
n_i = (2 a_i - 1, 2 g_i - 1, sqrt(1 - x_i^2 - y_i^2))    @0x1b4..@0x1fc (v_mad 2.0, x, -1.0; v_sub 1.0; v_sqrt)
N  = (x1 + x2) T + (y1 + y2) Bv + (z1 + z2) Nv           @0x204..@0x278, normalised @0x298..@0x2c0
Nf = N + (y1 + y2) cross(Nv, T)                          @0xf8..@0x128 (the cross), @0x21c..@0x240
F  = sat(1 - Nf.V / (|Nf| |V|)) ^ ReflectivityPower      @0x244..@0x28c (v_mad -v19, v17, 1.0 clamp), @0x2a0 log, @0x2b0 mul, @0x2b8 exp
w  = ReflectivityStrength * (ReflectivityMin + ReflectivityScale * F)   @0x308, @0x30c, @0x380
q  = reflectProject * (V.x + distortion.z N.x, V.y, V.z + distortion.z N.z, 1)   @0x2c8..@0x300
R  = tex(screenSpaceReflectionTex, 0.5 + q.xy / max(0.1, q.w))          @0x394..@0x3a8, sample @0x3cc
Rv = 2 (N.V) N - V                                       @0x314..@0x340 (v_mac ... mul:2)
spec = liveLighting0specular * SpecularColour
       * sat(Rv.L) ^ (SpecularPower (1 - 0.75 b)) * 0.0698 / max(0.0698, 0.1745 b)   @0x15c..@0x198, @0x348..@0x3c4
light = constantAmbientColour + liveLighting0diffuse * sat(N.L)          @0x364, @0x3b4, @0x3dc..@0x3ec
rgb = lerp(fogColour, spec + w * R + Watercolour * light, fog)           @0x414..@0x454
```

`T`, `Bv`, `Nv` are the interpolated tangent, bitangent and normal (the vertex program builds
`Bv = cross(Nv, T) * tangent.w * worldScaleInv`, `@0x120`..`@0x188`), `V` is
`eyePositionWorldSpace - P` unnormalised (vertex `@0x174`..`@0x17c`), `L` is
`liveLighting0direction`, `b` is `reflectiveBlurCoeffs.z`, and `fog` the vertex program's fog
factor. `x` is read from the map's alpha and `y` from its green, as HD's sea reads
`dc_waternormalmap`; the output is linear half floats (`v_cvt_pkrtz_f16_f32`), alpha 0.

| Reading | Confidence | Why |
| --- | ---: | --- |
| Two taps, `+u` and `-u`, both scrolled `0.05 * Speed * time`, no `1.15` on the second | 90 | found by data flow (`oag_rcs::gcn::sea`: the register that addresses each map's sample back to its writer, the product back to the constants `time` and `Speed`) in all 8 screen-space pixel variants of each of the 5 materials, in the base compile and in the patch's (`the_reflective_sea_programs_carry_the_two_opposite_taps_in_every_variant`); HD's `1.15` literal (`0x3f933333`) is in none of them and in 27 places of Park's `reflectplane_dc_seawater` |
| `.ag` decode, rebuilt `z`, summed through the frame | 85 | one program read by hand, the patch's compile (`@0x198`..`@0x23c` of its `@0x3ea4`) the same |
| The weight `Strength * (Min + Scale * F)` | 85 | read by hand in three compiles of two materials (`reflectplane_mid` base and patch, `reflectplane_pond`); the same shape, with `ReflectivityAmount` for `ReflectivityStrength`, as the panel-map road's ([panel-displacement.md](../ghidra/functions/ps4-omega-eu/panel-displacement.md)) |
| `Nf`, the Fresnel's own normal, carries the bitangent term twice where `tangent.w` is +1 | 85 | read; the road's program does the same |
| Phong highlight in `liveLighting0specular * SpecularColour`, no `sat(8 N.L)` gate | 85 | read; `b` = `reflectiveBlurCoeffs.z` reads **0** live ([panel-displacement.md](../ghidra/functions/ps4-omega-eu/panel-displacement.md), "Frame constants read live"), so the lobe is the plain power |
| `reflectProject` is applied to `V + distortion.z (N.x, 0, N.z)`, `V = eye - P`, and the coordinate is `0.5 + q.xy / w` with no halving | 80 | read; HD's program hands it the world point and halves. What Omega's matrix holds is **not checkable here** (a live Omega value) |
| The lightmapped and shadowed variants' light (`novaScaleBiasPower`, `shadowCoeffs`, `shadowLightSpecularDiffuse`) | not taken apart | their taps and weight are the plain variant's (the data-flow reader covers them); their light is Omega's generic lightmapped light, which the engine's lit path already draws |

**The siblings.** `reflectplane_dc_seawater_new` (Mall, Bridge) is `reflectplane_mid`'s program
with `Speed` and `time` in the other order in the buffer (a diff of the two listings shows
three lines). `reflectplane_pond` (Square) and `reflectplane_dc_seawater_tow` (Tower) multiply
the highlight by one more parameter, `SpecularStrength` (`s32 * s35 * s40` at `@0x3b4`..`@0x3bc`
of the pond's `@0x3bc4`), confidence 85. `reflectplane_edge` (Altima's shore, blended) names
its colour `Watercolour1` and writes an alpha: its vertex programs fetch `VertexColour1` and
export `VertexColour1.y * Opacity` (`@0x194 v_mul_f32 v17, s0, v17`, `s0` = `Opacity`), which
the pixel program writes out untouched (`@0x46c`), confidence 85. `reflectplane_rt_seawateredging`
(the shore strip) reads no reflection and is not this law (`GradientTexture`, two pictures,
`backwardsWaveTimeMult`); it was not taken apart. `reflectplane_dc_seawater` (Park, and the HD
circuits) is HD's interface with HD's literals `0.05` and `1.15`: **checked against HD:
applies**, not wired (below).

Authored, in each circuit's `track.final.rcsmodel` (the base archives' models; the patch re-ships the programs, and for Altima no model):

| Circuit, material | `Watercolour` | `SpecularColour`, power | `Speed` | `Min`, `Scale`, `Power`, `Strength` | `SpecularStrength` |
| --- | --- | --- | ---: | --- | ---: |
| Altima `reflectplane_mid`, `_edge` (`Opacity` 1) | `(0.0546, 0.0546, 0.0546)` | `(0.673, 0.659, 0.470)`, 250 | 0.5 | 0, 1, 4, 0.8 | n/a |
| Mall `_dc_seawater_new` | `(0.0368, 0.0553, 0.0793)` | `(0.924, 0.339, 0.122)`, 133.2 | 0.6 | 0.15, 2, 7, 1.0 | n/a |
| Bridge `_dc_seawater_new` | `(0.0156, 0.0235, 0.0337)` | `(0.925, 0.481, 0.276)`, 133.2 | 0.6 | 0.15, 2, 7, 1.0 | n/a |
| Tower `_dc_seawater_tow` | `(0.0370, 0.0546, 0.0781)` | `(1.0, 0.535, 0.291)`, 250 | 0.5 | 0.15, 2, 7, 0.7 | 6.0 |
| Square `reflectplane_pond` | `(0.0203, 0.0299, 0.0437)` | `(0.991, 0.715, 0.302)`, 92.2 | 0.5 | 0.103, 1, 8.19, 3.0 | 17.05 |

Every instance binds one file, `dc_waternormalmap.gnf`, to both `NormalMap` and `NormalMap1`.
Each also authors a `time` (1.0; Tower 0.29): the engine's clock has that name, so the authored
number is taken to be an export leftover the engine overwrites (confidence 70, not read in the
executable). Whether `time` is in seconds is not recorded (ours is).

**Drawn** (`mesh::rcs::psp2::water`, kinds `OMEGA_SEA_KIND` 9 and `OMEGA_EDGE_KIND` 10 of the
water entry, `shade.wesl`'s `omega_sea`): classified by the PS4 programs' declared names and
taps, never by material name; the entry is `sea_block`'s with the weight's two products and
its power in the lanes the tap rows leave free (`mesh::rcs::water::Fresnel::lanes`), the
edge's `Opacity` in the header and `VertexColour1.xy` in the vertex's second coordinate pair.
Three things are not the program's:

- **The reflection is the sky, chosen, not measured.** The planar target is not drawn in this
  engine, so `w * sky(reflect(-V, N))` stands in for `w * R`, as HD's sea does. It is read as
  the panel-map road reads Omega's sky (`skyCube.gnf`'s first level, linear), not encoded as
  HD's is: Omega's targets are linear half floats.
- **The Fresnel takes the lighting normal `N`**, not `Nf` (the road does the same).
- **`distortion` and `reflectProject` are unused** until the planar pass exists.

Pinned by `omega_sea_lit_path` (a triangle through the pipeline: the two taps swap at a quarter
of the map and go flat at a half, `Speed` scales the clock, the second tap is summed and its
`u` negated; six routes to one reflection weight read the same and it is zero where the
program's is; the edge's alpha), `mesh::rcs::water::tests::the_reflective_sea_is_two_opposite_
unscaled_taps_and_a_fresnel_weight`, and the batch counts in `omega_transparency_ground_truth`'s
circuit walk (`omegas_reflective_seas_are_the_two_tap_batches`): **Altima 10 (5 the blended
edge), Mall 8, Tower 5, Square 7, Bridge 13, 43 in all, every one drawn, none on any other
circuit model.**

**The Zone models' `fc17` edge (2026-11-18, `water-omega`).** Omega's
`fc17_effects_vscroll_wateredge_vertexcol` (Altima's `trackZone.rcsmodel`, 5 / 815) is 2048's
law recompiled, read in its lit program `@0x4544` with vertex `@0x3ea4`: the scroll
`v + time * Speed` (`@0x1a0 v_mac_f32 v17, s0, v22`; found by data flow in all 72 vertex
variants, `oag_rcs::gcn::scrolled_edge`), the map decoded `2t - 1` on all of `.xyz` through
`T`, `B`, `N`, `(ambient + diffuse sat(N.L)) * Watercolour`, the `SpecularColour` Phong
highlight, and the alpha `vc.y * Opacity + (1 - vc.y) * a * vc.x` (`@0x158 v_mul_f32 v13, v8,
v22`; `@0x2e4 v_mad_f32 v2, Opacity, v11, v13`; `@0x2f4 v_mac_f32 v2, v13, -v11`), confidence
85. One thing differs from the Vita (the authored `Watercolour`, `(0.1332, 0.1726, 0.2176)`,
is the Vita edge's own to the fourth digit; an earlier line here said the Vita authors none,
corrected in "2048 (Vita)"):

- **The lit program adds `Reflectivity * cubeReflectionTex(Rv)`** (two layers of a cube array
  mixed by the blur lanes, `@0x1c4`..`@0x350`; `Reflectivity` 1.0), a term the Vita program
  does not have. Read, not drawn.

Its fetch table also settles the Vita reading's open pairing: `VertexColour1.x` is exported
with the bitangent (`exp param1 v11, v12, v10, v20`) and `.y` with the view vector (`exp param2
v22, v2, v1, v21`), the lanes the pixel program reads as `attr1.w` and `attr2.w`. That is the
pairing the Vita programs were read to have, now from a second binary with named inputs:
the Vita claim rises from 75 to 88.

**A Zone race draws the edge through its Zone permutation** (`@0x178c4`: the samplers are
`NormalMap`, `zoneGrowingTexture` and the Zone palette; the map is fetched with `dmask:0x8`,
its alpha alone), so what a Zone model shows of this law is the scrolled alpha chain over the
Zone colour, lit by the vertex normal, with no highlight. **That reading is what is wired**
(kind `VITA_EDGE_KIND` with both taps weighing nothing in the normal and no specular colour;
5 of 5 batches on Altima's Zone model, pinned in the same walk). **Not seen on a frame:** this
engine's Zone race on an Omega 2048 circuit loads the circuit's race model, not
`trackZone.rcsmodel`, so no frame shows these batches yet.

**The 2048 side (rule: an Omega finding is checked against 2048).**

- *The reflective sea as the `omega` choice on 2048's own circuits:* **checked, applies, not
  wired.** The Vita meshes Omega re-materials carry what the law reads (a tangent, `uv1`, and
  on the edge `VertexColour1`), and Omega's instance for the same circuit authors every number.
  What is missing is not the law: **nothing in the engine opens a lender's archive during a
  race load** (no borrowed water law is drawn on any title yet), and a 2048 race has no sky
  map for the stand-in (`psp2::sky_reflection` loads `skyCube.gnf` for a PS4 model only) and no
  sun specular colour. `mesh::rcs::water::is_drawn(Water::Omega)` therefore stays false, and
  the `omega` value is offered nowhere. Recipe: open the lender through `oag_source` in
  `oag_raceplay`'s load, read Omega's `Data/environments2048/<circuit>/track.final.rcsmodel`
  material table, hand `psp2::build_circuit` the reflective instance for the circuit's
  `fc15`/`fc17` materials (Altima `reflectplane_mid` and `_edge`, Mall `_dc_seawater_new`,
  Tower `_tow`, Square `_pond`; Park's Omega material is HD's law, not this one) and Omega's
  `dc_waternormalmap.gnf`, cast a sky map from 2048's `skycube.rcsmodel`
  (`sky_paraboloid::from_mesh`), and gate the offer per borrower, not per law.
- *The Zone edge:* **ported** in the sense above (2048's law, Omega's own program read, its
  own batches pinned); 2048's Zone models draw kind 8 with the mapped normal and highlight,
  which is the lit program's reading, and whether the Vita's Zone permutation drops them as
  Omega's does is **not checked** (the Vita material's Zone permutations were not read).

**Still declared-interface only** (`gcn_dump --summary`, confidence 75):

- `reflectplane_dc_seawater` (Moa Therma, Park): HD's interface exactly
  (`DiffuseTexture`, `DiffuseTexture1`, `screenSpaceReflectionTex`,
  `reflectProject`, `distortion`, `ColourConstant`, `Reflectivity`,
  `SpecularColour`, `SpecularPower`, `time`), and HD's two literals are in the code.
  **Checked against HD: applies.**
- `water` (Amphiseum): `NormalTexture`, `NormalTexture2`, `ColourConstant`,
  `Reflectivity`, `time`, and `cubeReflectionTex` where HD reads the
  paraboloid. **Checked against HD: differs** in the probe.
- `wohdmeshreflect` mesh objects: Altima 30, Mall 38, Tower 45, Park 24, Moa
  Therma 268, Ubermall 73. Omega gives 2048's circuits the planar reflection
  the Vita does not have. **Checked against 2048: differs.**

**Not checkable here:** a live Omega value (`distortion`, `reflectProject`, the reflection
camera); the executable is in Ghidra and `TrackPass_FilterSubmesh` kind 1 is
the place to start.

## What this engine draws today

| Surface | Today | Missing |
| --- | --- | --- |
| Pure open sea (`sea` nodes) | under every value but `off` and `enhanced`: the original's four passes as one sum (`pure_sea.wesl`); under `off`, the first layer held still; under `enhanced`, this project's own water ("Enhanced", "Pure's open sea") | `seareflect`, `seaweed`; ripple grain |
| Pulse, Pure water textures | under `off` and `original`: the texture, with any authored texture-offset track; under `enhanced` (this project's own, see below): HD's sea law over a generated normal map on the listed sea textures, the waves carried along the original's own offset track ("Enhanced: the water flows"), with a planar reflection of the circuit ("Enhanced: the planar reflection") | nothing known |
| Pulse Vostok Reef caustics (PSP download) | under `original`: the flagged batches not under an animated node, coloured by the vertex colours, frame by the world clock; under `off`, nothing. The PS2 draws none | the mesh fog |
| HD `water_test_2`, `water_noref` | under `original`: the three scrolled taps through the chunk's frame, `water_test_2` lit vertex colour plus vertex colour times the sky reflection, `water_noref` the sky reflection times `a` (or `0.2 a + 0.4`) plus the generic glint (`mesh::rcs::water`, `PROGRAM_WATER`); under `off`, lit vertex colour or black plus fog | `water_noref`'s own glint (`sat(a * 0x697f57e3)`, power `0x2a2dc10b`) |
| HD `sebenco_ice` | the three-colour lerp (`mesh::rcs::ice`) | bump-perturbed facing, own specular |
| HD `reflectplane_dc_seawater` | under `original`: `light * ColourConstant + sun * SpecularColour * sat(N.H)^SpecularPower * sat(8 N.L) + Reflectivity * R` over the two scrolled taps, through the chunk's frame (`mesh::rcs::water`), `R` the planar reflection target ("The planar reflection, drawn"); under `off`, the generic reading, where the non-lightmapped slots (Ubermall, Chenghou, Modesto's plain slot) add `DiffuseTexture1`, a normal map, as a glow | nothing known on Moa Therma; Ubermall's pool and the shore strip are not compared |
| HD `water` (Amphiseum) | under `original`: the two taps, `light * ColourConstant + Reflectivity * probeTint(sky)`; under `off`, generic | nothing known |
| 2048 `fc15_effects_vscroll_water` | under `original`: the constant colour, unsquared, times light through one RGB normal map scrolled `u + 0.05 t` and the tangent frame, plus the map-alpha-weighted Phong highlight (`mesh::rcs::psp2::water`, kind `VITA_SEA_KIND`, HD's `sea_block` layout with the second tap at weight zero); under `off`, the flat colour | Altima's lake is within 5 levels of the original in every box, its sparkles sharper ("Against the original"); no other circuit's sea is compared |
| 2048 `fc17_*` (Altima's edge sheets, Park) | under `original`: the authored `Watercolour`, unsquared, times light through the normal map scrolled `v + Speed t`, plus `SpecularColour` Phong; the edge blended by `vc.y * Opacity + (1 - vc.y) a vc.x` (`mesh::rcs::psp2::water`, kinds 7 and 8); under `off`, the normal map drawn as a picture (`VITA_FAULTS`) | Altima's edge is within 2.5 levels of the original on three of four boxes, Park's sea is not compared |
| 2048's downloadable seas (Vineta K, Moa Therma, Ubermall, Chenghou) | under `original`: `ColourConstant`, unsquared, times light through the two `.ag` taps, plus the `SpecularColour` Phong highlight; Vineta K's shore as a scrolled picture under its gradient's alpha (`mesh::rcs::psp2::water`, kinds 12 and 13); under `off`, the flat colour | the planar reflection of the three `reflectplane` seas; only Vineta K's is compared ("2048's Vineta K") |
| Omega reflective seas (`reflectplane_mid`, `_edge`, `_pond`, `_dc_seawater_new`, `_tow`) | under `original`: `Watercolour` times light through the two `.ag` taps scrolled `+-u + 0.05 Speed t`, the `SpecularColour` Phong highlight in the sun's specular colour, the sky at the mapped normal times the program's Fresnel weight, the edge blended by `VertexColour1.y * Opacity` (`mesh::rcs::psp2::water`, kinds 9 and 10); under `off`, what was drawn before (a flat sheet in the colour slot's map) | the planar reflection (the sky stands in), the Fresnel's own normal `Nf` |
| Omega Zone models' `fc17` edge | under `original`: the Zone permutation's alpha chain over the scrolled map's alpha (kind 8, no mapped normal, no highlight); built and pinned, not seen on a frame (the Zone race does not load `trackZone.rcsmodel`) | the lit program's `Reflectivity * cubeReflectionTex` |
| Omega `reflectplane_dc_seawater` (Park, HD circuits), `water`, `reflectplane_rt_seawateredging` | the constant colour times light, flat (`psp2::lighting_only`) on the families whose instance is 2048's | HD's law through `psp2` (checked, applies, not wired) |
| Refraction target (Vineta K glass) | drawn on HD, 2048 and Omega | n/a; it is the pattern the reflection target follows |

What already exists and the water can reuse: the sky as a dual paraboloid with
`probeTint` (`mesh::sky_paraboloid`, `window_glass`), the behind-glass target
and its `refractProject` (`mesh_render::uniforms`, `oag_raceplay`'s
`scene::behind_glass`), HD's vertex-side scroll as `AnimTrack::Scroll`
(`mesh::rcs::vertex_scroll`), `Mesh::render_flags`, and the 2048 name-tag split
(`psp2::refraction_only`).

**What a player sees (2026-11-17, `water-hd`, headless `--screenshot`, 1280x720).** Moa
Therma's sea, a grey sheet before (the normal map painted as a picture), is a dark teal
plane whose fine ripples drift, with the sun's highlight only where the half vector
lines up; with no planar reflection it is matte. Two frames 2 s apart (ticks 300 and
420, camera `210,40,-380` looking down the `-z` sea, `--pose-hold`) differ on 389,342
pixels of the sea (mean 2.9 levels); off the sea the differences are the before pair's
own (the HUD clock, the sky traffic) plus a halo of 21,823 pixels outside a
40-level skip mask, 96% of them one level and at most 11, which follows the sea's
moving highlight (the bloom is the likely carrier; no switch isolates it). Vineta K's
open sea from above was a black sheet under `off`; under `original` it is a rippled sea
reflecting the sky with a sun glint. Ubermall's pool panels change by little.

**Against the original, one sea pose (2026-11-17, `water-hdcap`).** One RPCS3 frame
of Moa Therma's sea (craft placed at `210 38 -380`, the window at 1920 x 1080, taken while the
game was paused; the dump's main view-projection decomposed by `ps3_pose.py` into eye
`(209.615, 38.304, -367.677)`, forward `(0.0128, -0.1133, -0.9935)`, up `(0.0013, 0.9936,
-0.1133)`, field of view 60.014 degrees, aspect 1.7778) and ours rendered at that camera with
`oag-game --race --camera-pose=... --camera-fov 60.0144 --size 1920x1080 --ticks 572
--no-hull-shake`, the HD render profile's `water` set to `off` and to `original` (the
setting is per render profile, `[render_profiles."Wipeout HD (PS3)"]`, not under `[graphics]`).
**Not made with `rpcs3-hd-pair.py`** (not attempted: a placed craft is reset to the track
within seconds: one placed at y 150 was back on the track when read about 7 s later; so the
placement, the dump and the window grab are one attach in
`scripts/hd-sea-place-dump.py`). This pair has no `pair.json`, so it cannot be re-rendered by
`compare-rerender-ours` or put on the compare page; the frames stay under `data/`. The camera
registers well (the tower, its shadow ring and the horizon line up); the craft is only in
theirs, because ours places it on the grid.

Crops (the first two fixed before the metric was read; the third replaced a horizon strip that
took in the yacht's deck, theirs luma std 33.5 there against 4.2 now; mean RGB and Rec. 709 luma,
0 to 255):

| Crop | Original luma | `off` luma, MAE | `original` luma, MAE |
| --- | ---: | ---: | ---: |
| band `(620,500)-(1300,640)`, sea between the tower and the yacht | 140.4 | 138.7, 20.9 | 104.9, 36.0 |
| foreground `(0,640)-(780,840)`, shadowed sea | 138.2 | 138.1, 24.6 | 103.5, 35.3 |
| near-horizon strip `(700,500)-(1300,540)` | 145.2 | 153.0, 11.9 | 116.9, 28.4 |

Mean RGB in the band: original `(126.5, 144.5, 140.4)`, `off` `(139.2, 139.1, 133.1)`,
`original` `(88.6, 109.6, 106.4)`. **What a player sees.** The original's sea is a pale
teal, finely rippled, with the tower, its shadow ring and the yacht mirrored in it (soft,
broken by the ripples); the water brightens toward the horizon. `off` is a grey,
noisy sheet (the normal map painted as a picture), which happens to match the original's
brightness and is the wrong colour. `original` (the taps, no planar term) has the right hue
(teal, the authored `ColourConstant`) and fine ripples, and is a flat matte plane 28 to 36 luma
levels **darker** than the original in every crop: it lacks the reflection term
(`Reflectivity` 0.3 of the sky and scenery picture, plus the sun's glint in it), which is what
brightens and lifts the original's sea. By MAE `off` is closer (12 to 25) than `original`
(28 to 36), which says the unwired planar term, not the taps, is the biggest remaining
difference, and that `original` reads worse than `off` until it is wired. One frame, one
pose, one tick: a sea-crop number, not a verdict on the taps' phase (the scroll runs on the
race clock and was matched to the HUD's 5.0 s only by tick count).

**The sea's stand-in for the planar term (2026-11-17, `water-hdsea`; chosen, not measured, until
the planar pass is drawn).** Diagnosis on the pair above: the per-channel gap between `original`
and the original's sea is near constant and neutral in all three crops (band `+37.9 / +34.9 /
+34.0`, foreground `+35.8 / +34.5 / +34.5`, horizon strip `+30.5 / +27.7 / +26.8`, RGB), and
equal in the shadowed foreground as in the lit band, so a term is missing, none is wrong. The
sea's light is right: the lightmapped block's diffuse is `sat(N.L) * sun * lightmap.a` plus
the bake (block `@0x3560`, `@0x2a`..`@0x50`), which is what ours draws, masked by the bake's
alpha as the original does. What was wrong is the *shadow depth*: with no reflection a shadowed
sea was only the bake (foreground 5th percentile luma 37.5 against the original's 107.1),
because the original's reflection term is added unmasked and unshadowed.

The stand-in is `Reflectivity * encode(sky(reflect(-V, N)))`, the sky paraboloid
(`mesh::sky_paraboloid`) at the mapped normal, unmasked, in `shade.wesl`'s tapped-water block;
`Reflectivity` (Moa Therma 0.3, Ubermall 0.36) is now the sea entry's header `offset`
(`mesh::rcs::water::entries`; before it was 0). **It is encoded, not read linear, on the sea
alone:** the sea's `R` is a framebuffer the sky and scenery programs wrote, display-encoded
values, while the pool and the glass read the probe map's own linear texels. Added linear
(first try) it recovered about 20 of the ~35 missing levels; encoded it recovers the rest.
The target itself was not dumped (the frames hold state and command streams, not pixels), so the
weight is the authored one and the sky is the only stand-in for the mirrored scenery (the tower,
the yacht and the ring's reflection are not in it).

| Crop | Original | `off` luma, MAE | `original` before | `original` now |
| --- | ---: | ---: | ---: | ---: |
| band | 140.4 | 138.7, 18.9 | 104.9, 35.9 | 135.4, 9.0 |
| foreground | 138.2 | 138.1, 22.4 | 103.5, 35.1 | 130.6, 11.6 |
| near-horizon strip | 145.2 | 153.0, 8.9 | 116.9, 28.2 | 143.6, 3.6 |

Shadow: the foreground's 5th / 50th percentile luma is 93.4 / 137.5 now against the original's
107.1 / 142.7 (before: 37.5 / 114.1). The ring's shadow is still a little darker than the
original's; the rest of the difference is the planar term's own picture. `off` is
pixel-identical to the build before; Vineta K (`water_noref`, kind 4: a top-down pose with
about half the frame sea) and Amphiseum (the pool, kind 2: a grid frame) are pixel-identical
before and after, since only the sea's kind reads the new lane and the encoding. Pinned by
`mesh::rcs::water::tests::a_tap_entry_is_scale_then_scroll` (the header's lane) and
`hd_water_ground_truth::the_sea_entry_carries_its_materials_reflectivity` (Moa Therma 0.3,
Ubermall 0.36 off the disc). The stand-in is now drawn only where no planar target is bound (the
next section).

### The planar reflection, drawn (2026-11-20, `planar-water`)

**What the original does, read off the executable** ([track-reflect.md](../ghidra/functions/ps3-hdfury-eu/track-reflect.md)):
one screen-space target per frame, cleared opaque black; `Scene_PrepareFrame` (`0x003aa888`) runs the
reflect job when the eye is above `Water plane height` `h` (`env + 0x528`, default -50) and the refract
job otherwise (88). The reflect job (`TrackReflect_RenderJob`, `0x006cf358`, 85) draws the sky, then the
reflect chunk list (`0x00403a30`, fogged by bit 5 as the glass target is) under the main view-projection
composed with the mirror `y' = h - y` (plane `h / 2`, 90 with the live fit), cull face front, the main
eye unchanged, and with **`directionalLight0Colour` and `prelitScaleSpecular` bound at 2.0 times the
sun colour and the prelit scale** (`w` kept; `0x003ab074`..`0x003ab118`, the constant at `0x007b0da0`; 85).
The sea fetches the target on unit 3 with gamma nibble 0, raw (read live on the frame below, 85).

**What ours draws, `graphics.water = original`, HD only.** `oag_raceplay`'s `scene::behind_glass` target
gains a mirror mode (`Mirror`): on an HD circuit whose sea (`reflectplane_dc_seawater`) draws and that has
no behind-the-glass chunk (every such circuit), the load builds the render flag bit 3 chunks
(`oag_rcs::rcsmodel::RENDER_REFLECTED`; Moa Therma 257, Ubermall 73, Chenghou and Modesto none, so their
target holds the sky alone, as read live on Chenghou) as two fog groups (`mesh::rcs::build_reflection`),
reads `Water plane height` and `Water distortion` off the circuit's `track.envsettings`, and draws them
and the sky into a 960 x 540 target ahead of the main view under `flip_x * VP * mirror(h)`. The clip flip
cancels the mirror's winding, so every draw keeps its own material cull; the sky cube is placed at
`mirror(eye)`, which the mirror carries back round the camera. The target's groups read their own scene
blocks with the sun and the prelit scale doubled (`SceneKind::Reflection`, `GlassAlternate`). The sea
(kind 1 in `shade.wesl`) adds `Reflectivity * R`, `R` read at its point pushed `distortion * (N.x, 0,
N.z)` through `scene.refraction` (the main view-projection, flipped as the target is drawn) and taken
**as stored**, `encode(saturate(light))`, as the console's raw fetch of an encoded surface reads it. It is
bound in the behind-the-glass slot, as the original binds one surface for either job. Where no target is
bound (`scene.sea_reflection.y` 0: a front-end capture, the viewer) the sea keeps the sky stand-in above.

Chosen, not measured: the reflect pass keeps the visible set and does not cull against the main view's
frustum (that would drop a tower's top, off screen but seen in the sea; how the original culls its list is
unread); below `h` the target is cleared and nothing drawn (what the refract job puts there on a sea
circuit is unread; no Moa Therma camera goes below -50).

**Against the original.** A new RPCS3 frame (the October state is refused by RPCS3 0.0.43; recipe in
track-reflect.md, "Live corroboration"): Moa Therma, the craft placed at `210 38 -380` facing `-z`,
lap clock 39.66 s, world clock offset 39.994 s, the main view-projection decomposed to eye
`(211.906, 37.665, -367.965)`, forward `(0.0892, -0.0916, -0.9918)`, field of view 60.08. Ours at that
camera, `--size 1920x1080 --ticks 2652 --no-hull-shake --world-clock-offset 39.994178771972656`, the HD
render profile's `water` set (the lap clock reads 0.39.6 on both, and the yacht is out of both frames).
Crops (fixed before the after frame was rendered): `gap` `(560,520)-(940,600)`, the sea between the tower
and the horizon; `foreground` `(0,640)-(780,840)`, the tower's reflection and the ring's shadow; `shadow`
`(1100,700)-(1700,800)`, inside the ring's shadow. Rec. 709 luma, 0 to 255, and MAE against the original:

| Crop | Original | `off` | `original` before (sky stand-in) | `original` now (planar) |
| --- | ---: | ---: | ---: | ---: |
| gap | 144.8 | 153.0, 9.3 | 143.8, 4.7 | **144.9, 1.7** |
| foreground | 138.2 | 141.9, 19.7 | 132.5, 10.4 | **136.4, 6.3** |
| shadow | 96.9 | 63.4, 39.9 | 94.8, 7.5 | **97.6, 3.9** |

Mean RGB in the gap: original `(130.0, 149.1, 144.9)`, now `(130.2, 149.3, 144.9)`. **What a player sees**:
the tower stands in its own reflection, broken by the ripples, the sea brightens to the horizon with the
mirrored sky, and the ring's shadow on the water is lifted by the unshadowed reflection, as in the original.
Two variants measured on the way, both worse: the target read linear and saturated (gap 116.4, foreground
108.7, shadow 46.3: the sea far too dark) and the sky cube left at the eye (the target held the tower alone).
**The doubled lights** change only the reflected scenery: with them off, 26,893 pixels differ by at most 10
levels, all in the tower's reflection, and the foreground crop reads 135.8 instead of 136.4.

**Everything else is unchanged.** Re-rendered with main (`e70ef23f6`) and with this change, the
compare-page race pairs are pixel-identical (0 pixels differ): Pulse PSP `talons-alongside`, 2048
`moa-therma`, Omega `moa-therma`, and all 15 HD race pairs (`hd-race/talons-pack` and the 14 under `hd/`,
Moa Therma, Ubermall, Chenghou and Modesto included: none of their poses frames the sea). The target
is built only on an HD circuit whose sea draws under `original`, and the sea is the only reader.

### The reflection target's resolution (2026-11-25, `glass-target-scale`, `reflection-res-fractions`)

**What it is.** The row REFLECTION RESOLUTION, `[render_profiles.<title>] reflection_resolution`,
`--reflection-resolution` (`oag_display::display::ReflectionResolution`). It sizes the one screen-space
target a circuit's glass or sea reads: HD's behind-the-glass target (Vineta K, 640 x 360) and its planar sea
reflection (Moa Therma and Ubermall draw reflected chunks, Chenghou and Modesto hold the sky alone;
960 x 540), and 2048's and Omega's refraction target (`psp2::refraction_only::target_size`, 480 x 272 and
960 x 540). `auto` is the default since 2026-11-25 (below, "REFLECTION RESOLUTION `auto`"); `original`
keeps those fixed sizes. `half` and `quarter` take that fraction
of each axis, rounded down, at least one texel, whatever the render scale: a function of the original's size
alone, so a race builds the same target on every machine and neither the render scale nor dynamic resolution
moves it. (An earlier `scaled` value sized it from the render scale; it is gone, with no alias: a settings
file that still says `scaled` loads with the default for that one key and a warning, the rest of the file
kept.) Chosen, not measured: the original's target is half its 1280x720 output per axis whatever the player
does, so `half` and `quarter` are departures for speed, with a coarser view through the glass and in the sea.
The row is on every title that can draw a target: its own (`oag_title::Looks::screen_space_target`),
or the planar one of `enhanced` water (`oag_title::water::Water::offers_enhanced`: Pulse and Pure).
On Pulse and Pure it shows only while WATER is `enhanced` (`water_setting::offer_reflection_row`,
a parked row, re-decided when WATER changes), and the stored value is kept while it is hidden.

**Where.** `oag_raceplay::load::view` hands `BehindGlassModels::resolution` the profile's value right after
`geometry::track_model` returns, so all three branches (HD glass, HD sea, psp2) share it, and a circuit with
no target has nothing to resize. `BehindGlassModels::size` stays the original's. The loader report says the
drawn size when it differs, and under `auto` whether anything times the pass to step it by. **The texture is
always the original's size and a step is a rectangle of it** (since 2026-11-25, `auto-reflection`), the way
dynamic resolution varies a viewport and not an allocation (ADR-0037): `Scene::set_reflection_resolution`,
called every frame with the frame's step, sets the rectangle the target's pass draws into from the top-left
corner (viewport and scissor), and nothing is reallocated or rebound. The readers fold the rectangle into the
matrix they already take (`scene.refraction`: `x' = f x + (f - 1) w`, `y' = f y + (1 - f) w`, `f` the
rectangle's share of the texture per axis, `behind_glass::rect_mapping`) and clamp the lookup half a texel
inside it (`scene.sea_reflection.zw`, `uv_limit`), in `refraction.wesl` (HD's tunnel glass, Omega's ice
tunnel) and `shade.wesl` (the sea). A lookup then lands on the same texel centres, and a lookup past the
rectangle on the same edge texels, as a texture of the rectangle's size with the sampler's edge clamp
(`a_quarter_rectangle_reads_what_a_quarter_size_target_holds`, for all three steps of the glass's, the sea's
and the psp2 target's sizes). The pass still clears the whole texture, so a texel outside the rectangle is
black and never read. Before this change a size change made new textures and rebuilt the circuit drawable's
bind group (`RebindResources::set_behind_glass`, now gone).

**Photos.** A photo-mode shot always draws the glass and sea target at the original's size, whatever the race
plays with: `RenderProfile::for_a_photo` sets `reflection_resolution` to `original`, and `photo_differs`
counts a target drawn smaller now (a fixed `half` or `quarter`, or the step `auto` is at) as a reason to
redraw. The frame the shot is drawn in draws the full rectangle and the frame after puts the player's step
back, so play continues unchanged; under `auto` the shot's frame is not fed to the rung (it is drawn at another
step than the rung's, `session::timing::reflection_reading`). The shot's
`[render]` text says `original`, and `--from-png` draws at the original's size
(`photo_mode_ground_truth::reflection_shot`: the drive log's `glass_target` goes 160x90, 640x360, 160x90 on
Vineta K under `quarter` and 240x135, 960x540, 240x135 on Moa Therma, and the shot is the shot taken under
`original`, to one level of one channel on Moa Therma and to the bit on Vineta K).

**Byte identity under the default.** HD Vineta K (the pose of `hd_behind_glass_frame_ground_truth`) and Moa
Therma (the race's start camera), 960x544, `--render-scale 100`, `--screen-filter off --motion-blur off
--msaa off`: the whole PNG of the parent commit (`57eec2a6d`) and of this change has the same SHA-256 in both
frames. `quarter` on the same frames moves the tunnel glass's picture and nothing else (looked at: the
view through the glass is softer, the circuit's own surfaces are as before).

**Sizes** (`reflection_resolution_ground_truth`, one load per test): HD Vineta K 640 x 360 `original`,
320 x 180 `half`, 160 x 90 `quarter`; HD Moa Therma 960 x 540, 480 x 270, 240 x 135; 2048's Vineta K target
480 x 272, 240 x 136, 120 x 68; Omega's 960 x 540, 480 x 270, 240 x 135. Odd sizes round down and an axis
keeps a texel (unit tests in `oag-display`).

**GPU cost on a desktop** (`OAG_RENDER_GPU_BENCH=200`, the `behind the glass` span, 1920x1080, RX 7800 XT
(RADV), tick 240 on Vineta K and 572 on Moa Therma, two runs each, medians; load average 7 to 30 from other
members). Measured under the retired `scaled` at render scale 50 and 100, which gave the same sizes `half`
and `1/1` give:

| Circuit | Size | Target | Span, two runs |
| --- | --- | --- | ---: |
| Vineta K | 640 x 360 | `original` | 115.6 / 115.8 us |
| Vineta K | 320 x 180 | `half` | 66.2 / 66.6 us (73,396 fragments) |
| Moa Therma | 960 x 540 | `original` | 126.1 / 124.7 us |
| Moa Therma | 480 x 270 | `half` | 109.2 / 109.0 us |

A discrete desktop GPU spends a tenth of a millisecond on the target; the whole race pass is about 480 us
there. The setting exists for a phone: the S21 pays 10.6 ms for the Vineta K glass at render scale 25
(`docs/tools/android.md`, "Where an HD frame goes on the S21"). Measured on the S21 at render scale 25, Vineta K,
`quarter` takes the median frame from 41.9 to 24.9 ms (23.5 to 37.9 fps; `docs/tools/android.md`, "What `quarter` buys on Vineta K");
`half` reads 30.3 ms with the glass pass at 4.9 ms by its own timestamps (below); the sea circuits are open.

### REFLECTION RESOLUTION `auto` (2026-11-25, `auto-reflection`)

**What it does.** `auto`, the default, draws the glass and sea target at `original` and steps it to `half`
and then `quarter` while the target's own timed pass (the overlay's `GLASS` row, `oag_gpu::timing::stamp`)
is a large share of a frame that misses its budget, and back when there is room. Decided by measured time
alone, never by platform, so the same rule runs on a desktop and a phone. It is a rung of the resolution
controller, `oag_present::drs::reflection` (`docs/rendering/dynamic-resolution.md`, "A third output: the
reflection step"), and only `auto` moves: a fixed `original`, `half` or `quarter` is drawn as chosen. The step
is a rectangle of the one texture ("Where" above), so a step costs no allocation.

**The policy** (all thresholds **chosen, not measured**, against the runs below):

- **Signals**, once a frame, smoothed over 0.25 s: the glass pass's GPU time on the newest frame drawn at
  the step in force (per-frame `PassReading`s, credited by the step each frame drew, so a frame in flight
  across a step or a photo's full-size frame is never counted), the frame's wall clock, and the frame's timed
  GPU total (the labelled passes plus the controller's `drs::Cost`).
- **The budget** is the resolution target's period when one runs, else the rate the frame limiter or the
  output holds the loop to (`refresh::held_hz`, what the CPU governor reads); with neither the rung is inert.
- **Down** (`original`, then `half`, then `quarter`, never further) after 0.5 s in which the smoothed frame is
  over 1.1 of the budget (a paced loop reads a hair over its period; a miss is well over), the glass is at
  least 10 % of that frame (`SHARE`), and the glass costs at least 1 ms (`FLOOR_SECONDS`). Then 1 s with no
  decision while the times settle at the new size. The share sits under the S21's `half` share (4.9 of 30.3
  ms, 16 %) so a phone that still misses at half goes on to quarter; the floor keeps a desktop where it is
  (the RX 7800 XT's target is 0.12 ms, above).
- **Before the render scale**: while the rung still has a step to give up and wants it, or is settling after
  one, an overrun holds the extent instead of falling. With the share under the threshold it never holds.
- **Up**, one step at a time and only with the extent at its ceiling, when the timed GPU frame less the glass
  now plus the glass one step up (the ratio between the two steps learned at the step down, as the blur rung
  learns its saving) lands at or under 0.8 of the budget and the wall clock is not over, for the blur rung's
  3 s of budget frames running, with its relapse backoff (`drs::patience`, shared).
- **No timestamps** (`Timing::can_time_a_pass` false, no `pass_stamps`): no reading ever comes, so `auto`
  stays at `original`, and the loader report says so ("nothing times its pass here"). A headless capture never
  steps either: the rung lives in the windowed frame loop, so `--screenshot` and the ground truths draw
  `auto` at the original's size.
- **A new race** starts the rung again from `original` with nothing learned (the governor's
  title-track-mode combination); a load keeps the step, as the extent keeps its scale.

**Reported** on the overlay's `GLASS` row (`GLASS QUARTER 1.70 MS`), as `reflection=` at the end of the
`--frame-log` line (`docs/architecture/logging.md`), in the benchmark result's `settings`
(`"reflection_resolution": "auto, at quarter"`), and as one `debug` line per step.

**Tests** (each broken and seen red): `drs::reflection::tests` (a desktop cost never leaves `original`; a
0.6 ms target under the floor is kept at an 11 % share; the S21's costs settle at `quarter` and stay; a cost
that fits one step down stays there over 300 s; headroom restores one step at a time, no sooner than the 3 s
run; a restore waits for the extent's ceiling; nothing pacing is inert; reflections reach `quarter` before the
extent falls under a 60 Hz target; a 2 % share leaves the extent loop identical frame by frame, through falls
and rises), `scene::behind_glass::tests::a_quarter_rectangle_reads_what_a_quarter_size_target_holds`,
`session::timing::tests::the_reflection_reading_is_the_newest_frame_drawn_at_the_rungs_step`,
`perf::cost::tests::the_glass_row_names_the_reflection_step`, and
`photo_profile_tests::a_photo_draws_the_glass_and_sea_target_at_the_originals_size` (a shot redraws for a step
below `original`, `auto`'s included, and draws `original`). The `drs::tests` controller suite is unchanged
and passes.

**Desktop, the picture** (release builds, RX 7800 XT, the `hd_behind_glass_frame_ground_truth` pose and Moa
Therma's start camera, 960x544): the default (`auto`, drawn `original` in a capture) is pixel-identical to
main's `original` on both; `quarter` through the rectangle differs from main's quarter-size texture in 72 of
522,240 pixels by one level, on Vineta K's glass, and looks the same (the view through the glass is as soft,
no bleed at the edges).

**On the S21** (release `dist` APKs, `OAG_APK_DEV_CLI=1 OAG_APK_PROFILEABLE=1 just apk`; HD/Fury, render scale
25, `--race --track /data/environments/01_vineta_k/track.vex --autopilot --seed 1 --no-intro --frame-log
--no-audio`, media volume 0, each arm after AP 32.0 C and skin 31.7 C or less, racing seconds 10 to 100 of the
frame log, as in `docs/tools/android.md`, "What `quarter` buys on Vineta K"; the budget there is the 240 frame
limit, `target_hz=240`). Main (`eeabde245`, the quarter-size allocation) first, then this change, each series
back to back:

| Build | Arm | Frame ms median / p95 | fps (mean) | glass ms (median) | step |
| --- | --- | ---: | ---: | ---: | --- |
| main | `original` | 41.5 / 59.9 | 23.4 | 13.32 | |
| main | `half` | 30.3 / 57.4 | 30.4 | 4.94 | |
| main | `quarter` 1, 2 | 28.7, 35.0 / 48.4, 53.4 | 32.3, 28.8 | 1.79, 2.00 | |
| main | pass skipped (`OAG_SKIP_PASSES=glass`) 1, 2 | 34.4, 26.3 / 43.7, 44.2 | 28.5, 34.3 | 0 | |
| this | `auto` 1, 2 | 27.5, 27.2 / 38.4, 40.9 | 34.8, 34.3 | 1.68, 1.62 | `quarter` |
| this | `quarter` 1, 2 | 27.2, 28.9 / 36.1, 41.9 | 35.6, 32.1 | 1.58, 1.69 | |
| this | pass skipped 1, 2 | 35.2, 27.0 / 38.5, 40.9 | 28.6, 34.0 | 0 | |

`auto` settles at `quarter` (frame log: 6 s at `original`, 4 s at `half`, then `quarter` for the rest of the
144 s run) and matches the fixed `quarter` within the run-to-run spread: 34.6 against 33.9 fps pooled, medians
27.2 to 27.5 against 27.2 to 28.9 ms. The rectangle costs nothing measurable over the old quarter-size
allocation (the full texture's clear and store on a tiler): this change's `quarter` arms read 27.2 and 28.9 ms
against main's 28.7 and 35.0.

**`off` is not added** (the bar: about 4 to 5 fps over `quarter` on the S21). Leaving the pass out
entirely (`OAG_SKIP_PASSES=glass` on top of `quarter`) read 28.5 and 34.3 fps against `quarter`'s 32.3 and
28.8 on main (+0.9 fps pooled), and 28.6 and 34.0 against 35.6 and 32.1 on this change (-2.5 fps pooled): inside
the spread both times, and nowhere near 4 fps. At `quarter` the pass is 1.6 to 2.0 ms of a 27 ms frame. One
oddity, not followed up: the first skipped arm of each series was the slowest of its series (34.4 and 35.2 ms)
and its scene pass read higher (`gpu_ms` 12.2 to 12.4 against 9 to 10), as if the tunnel glass sampling a
texture nothing wrote costs the tiler more.

**Lineage.** HD's glass and sea target and 2048's and Omega's refraction target are one `behind_glass::Target`
with one reader per shader (`refraction.wesl`, `shade.wesl`), so the rectangle and `auto` apply to all three
titles, **ported** by construction (`reflection_resolution_ground_truth` loads all three; the sampling test
covers the three sizes). Measured on the phone on HD Vineta K only; Moa Therma's sea and the psp2 titles'
targets on a phone are open.

**The default is `original` on every platform** (decision). What a setting costs depends on the
hardware, not the platform, so Android gets no cheaper default; a player picks `half` or `quarter` for their
own hardware.

**2048 and Omega.** **Ported**: the same call site, law and photo rule, with their own disc-backed rows
(`reflection_resolution_ground_truth`: Vineta K on the 2048 package and on Omega, all three values). Their
targets are the refraction target only; the planar sea reflection is HD's. The photo rule is the shared
`RenderProfile::for_a_photo`, so it holds on both; the drive-log photo test runs on HD, whose disc is the one
the test spawns.

## Enhanced: this project's own water on Pulse and Pure

2026-11-17, lane `water-enhanced`. **Chosen, not measured, everywhere but the shape of the
law**: the decision (2026-11-17) is an `enhanced` value of the WATER row on a
title whose original draws no water program, with no other disc involved. The shape is HD's
sea (two taps of a wave normal map scrolled in opposite directions, light times a colour, a sun
glint and a reflection), drawn by our shader (`water.wesl`, family 5 of the PROGRAM_WATER entry;
`mesh::vex_water`). The reflection is the circuit mirrored into HD's planar target ("Enhanced:
the planar reflection"); the sky stands in only where there is no target.

| Part | What it is |
| --- | --- |
| Surfaces | Per-circuit lists in `oag_pulse::race::WATER_CIRCUITS` and `oag_pure::race::WATER_CIRCUITS`, carried as `Title::water` (`oag_title::water`) and read by the loader; the generic crates name no title. A batch is water when it binds a listed embedded texture. |
| Normal map | Generated (`mesh::water_normal`): value noise on a wrapping integer lattice, four octaves, 128 square, slopes by wrapped central differences. Tiles exactly; a seed gives the same bytes everywhere (integer hash and IEEE `+ - * /` `sqrt` only), pinned by a test. `x` in alpha, `y` in green, as the sea's taps decode it. Never copied from a disc. |
| Taps | HD's two (`Tap::sea`: `u + 0.05 t` and `1.15 (-u + 0.05 t)`), on the world's `x` and `z`, one tile of the map per 240 world units. The surface's own texture coordinates give no wave size (Moa Therma's `NewSeaTest` repeats 16 times across 3,700 units, Vineta K's `AAdc_Water` once across 1,200), so they are not read. |
| Colour | The mean of the surface's own texture's base level (`oag_title::water::Circuit::textures`), times the vertex colour's baked light (Pulse's are prelit), times `0.5 + 0.5 N.L`. |
| Glint, reflection | `0.5 * sat(N.H)^90 * sat(8 N.L)` in white (a quarter of it on Pure's open sea, "Pure's open sea"), the sun the stand-in key light's direction `(0.4, 0.8, 0.5)`. The reflection is the planar picture, mixed over the colour ("Enhanced: the planar reflection"). Where the target is not bound, the sky at the reflected ray times `Reflectivity 0.22`, weighted `0.4 + 0.6 (1 - N.V)^3`. |
| Sky map | A mesh sky (Pulse's and Pure's `Skycube` dome, 477 to 518 triangles) has no map of its own, so one is cast out of it at load, only where a circuit's water reads it (`sky_paraboloid::from_mesh`): the ray of each texel against the dome, texel times vertex colour, in the engine's dual-paraboloid layout. |

**Which surfaces are water, confirmed on a frame** (top-down and low camera poses, headless
`--screenshot`, the same pose under `off` and `enhanced`):

| Title | Circuit | Texture | Draws / vertices | On a frame |
| --- | --- | --- | --- | --- |
| Pulse | `03_Track` (Moa Therma), forward and reversed | `NewSeaTest` | 25 / 7,210 | the sea: flat near-black under `off`, rippled with a glint under `enhanced` |
| Pulse | `06_Track` | `sea` | 10 / 1,788 | the teal sea |
| Pulse | `14_Track` (Fort Gale) | `NewSeaTest` | 3 / 468 | the sea |
| Pulse | `16_Track` | `water` | 1 / 75 | the river, a narrow strip: it changes, little |
| Pure | `01_Vineta_K` | `AAdc_Water`, `AAdc_WaterDark` | 21 / 5,795 | the section 33 and 55 sheets, the tunnel's ceiling from below ("Enhanced: from below") |
| Pure | `01_Vineta_K` open sea, `07_Blue_Ridge` lake | the `sea` node's own slot, no list | 24 / 6,910 and 1 / 185 | "Pure's open sea" below |

**Not listed, and why.** `SeaRock`, `Seats`, `rich_Seagull`, `WaveBuilding_*` (a substring match
on `sea` and `wave`, not water); `WaterFoam`, `AAdc_waterFoam` (blended foam, drawn as it is);
`NWaterfall*`, `Waterfall_*` (waterfalls); `rich_sea_GLOW` (a Zone sign); `Seabed*`; Blue
Ridge's `Water`: bound by no mesh batch, only by its `sea` node, which is drawn from its own slot,
not by a list ("Pure's open sea"). **Vineta
K's two listed textures are not the open sea**: the 21 draws they tag are the section 33 and 55
sheets, which the original's rows show only from sections 7 to 24. Pulse PS2 embeds no names and resolves them through its texture set: Moa Therma's sea
is found there too (12 / 4,775).

**A blended river (Pulse PS2, `16_Track`, 2026-12-16).** The PS2's `water` is a 128 x 128 texture
with an alpha (0.07 to 1, mean 0.68) on one blended batch of 77 vertices; the PSP's is 32 x 32,
solid, on an opaque batch of 75. `enhanced` took opaque batches only, so on PS2 the original river
stayed. A blended or cutout batch of a listed texture is now drawn opaque as enhanced water
(`mesh::vex_water::make_opaque`), as on the PSP: the bed under the PS2 river no longer shows
through. `original` and `off` keep the blend. Test:
`the_ps2_pressing_draws_the_16_track_river_enhanced`; seen on a frame from above (camera
`-760,300,-750`) and from the bank, beside the PSP's.

**What a player sees.** Moa Therma from above: the near-black plane becomes a dark slate sea
with moving ripples and bright glints (40% of the frame is sea; over it two frames 2 s apart,
ticks 2 and 122, differ by a mean 18.7 levels against 3.1 under `off`, the rest the sky).
Vineta K from above (a free camera, on the section 33 and 55 sheets): a flat dark teal sheet becomes a rippled teal sea, 74% of the frame, 21.0
levels mean difference 2 s apart against 0.0 under `off`. Low over the water the waves and the
sky's reflection show as a real sea. In a race frame from the track the sea is often not in
view and the frame is unchanged. `off` and `original` are pixel-identical to the build before
this change on Pulse PSP, Pulse PS2, Pure and HD (Moa Therma's sea pose).

**A track file's own water.** A track file names its water itself: `oag_water` on an art mesh
([track-file.md](../formats/track-file.md#glb-gltf-20-binary)), no circuit list. It is drawn with
this law under every WATER value but `off`, `original` included, since such a track has no original
water for that to mean; `off` leaves the mesh's texture. The number the key may carry is the wave
size, in place of the 240 units a tile above: a pool the size of a room wants about 60. The mirrored
picture draws only the scenery within 400 units of the water
(`oag_raceplay::load::water::OWN_REACH`), because a circuit of rooms hides the rest behind its walls
and the mirror pays for all of it. A mesh with `oag_scroll` slides its texture under `off` alone: the
water has its own flow.

**The row.** WATER is shown on a title only when something in it changes the picture: its own
`original` differs from `off` (`Title::water.original_differs`: HD) or a value past those two
is offered (`enhanced` on a title that lists a sea, or a borrowed law that is drawn and whose
disc is present). Today it is shown on every title: Pulse and Pure offer `enhanced`, and HD,
2048 and Omega each draw their own law under `original`.
`oag_game::water_setting::row_changes_picture`.

Open: whether the glint and the sky are right beside an original frame (nothing to compare
against: the original draws a flat texture); one look or one per circuit; the sun is fixed in
the world, so a glint shows only on the sun's side.

**What a player sees on Altima (2026-11-17, `water-2048`, headless `--screenshot`, 1280x720, debug build).**
The pose is `--pose=-250,-8,1372 --pose-hold` with the camera pinned
(`--camera-pose=200,14,1330,-0.16,-0.56,0.81,0,1,0`, looking down along the reflection of the
sun `-0.16 0.56 0.81`), ticks 300 and 420. The big pond beyond the road, flat near-black under
`off`, shows a sun glint of fine rippled sparkle in a patch and a faint ripple shading across
the rest; the sparkle moves between the two frames. Over the 2 s pair, on against off differs on
3,706 pixels over 24 levels (3,428 at tick 420), all inside the box x 553 to 1177, y 318 to 468
(the pond); elsewhere on and off agree to the bloom's single levels. The 300-to-420 difference is
5,812 pixels over 24 levels larger with the law than without, in the same box (the road, the
HUD clock and the lavender `fc17` sheets scroll in both). `off` is **pixel-identical to main**
(0 differing pixels at both ticks against a build of main). The lavender sheets
(`fc17`) were the next thing: see the next paragraph. The highlight (its brightness a chosen stand-in, above) only shows near the
sun's mirror angle (power 250), so a typical chase view shows the ripple shading and an
occasional glint, not a constantly sparkling sea.

**What a player sees at Altima's pond edge and Park's sea (2026-11-17, `water-fc17`, headless
`--screenshot`, 1280x720, debug-profile `quick` build, ticks 300 / 120).** Altima, the pond
under the road beside the shore (`--pose=-250,-8,1372 --pose-hold`, cameras
`100,40,1150,0.05,-0.25,0.97` and `100,200,1100,0.1,-0.7,0.7`): under main's `original` the
shore carries lavender wedges, one fanned round the ferry and one along the far bank, the
water normal map painted as a picture. Under this change the wedges are gone: the pond is
the dark water it is elsewhere, and the sheets only shade it, with the shoreline's gravel
visible through them and the ferry sitting in dark water instead of a lavender fan. The
sheets are translucent (the alpha chain, with `vc.x` and `vc.y` as the loader reads them),
not a hard-edged foam strip; whether the original's edge shows a lighter foam colour was open
(settled 2026-11-18: the edge authors its own `Watercolour` and the original draws it a smooth
navy, "The constant is not squared" above). Park's sea changes by at most 4
levels and over 1,391 pixels above one level (the sun is far from the mirror angle from that
view and the colour was already `Watercolour`): the effect there is the moving ripple shading
and the glint only. `off` is **pixel-identical** to a build of the parent commit (0 differing
pixels at Altima's `100,200,1100` pose, 300 ticks, and Park's `1000,200,-3500` pose, 120
ticks).

**What a player sees on Omega (2026-11-18, `water-omega`, headless `--screenshot`, 1280x720,
debug build, the patched extraction).** *Queens Mall's harbour* (`mall`, camera
`800,120,1800` looking `0,-0.3,0.954`, `--pvs false`, ticks 300 and 420): under `off` the sea
is a flat salmon sheet, the colour of sand, with the buildings standing in it as if on a beach.
Under `original` it is a dark harbour with fine ripples and the low sun's orange glitter path
running across it toward the camera, and the glitter shows through the glass floor in the
foreground; between the two ticks the ripples and the glitter move (112,499 pixels differ by
more than 8 levels). *Altima's pond shore* (`--pose=-250,-8,1372 --pose-hold`, camera
`200,14,1330` looking `-0.16,-0.56,0.81`): under `off` grey translucent sheets lie over the
pebbles and a white blot covers the right of the frame; under `original` the pond is dark
rippled water that fades out over the pebbles at the shore (the edge's alpha), carrying
blotches of reflected sky that drift between the ticks (275,758 pixels over 8 levels against
20,915 under `off`, whose difference is the HUD clock and the exposure settling). The
blotches are hard edged: the stand-in mirrors a sky cube whose canyon walls and bright sky
alternate as the normal tilts, where the original would show the mirrored scenery. `off` is
**pixel-identical to main** on both circuits (0 differing pixels: Altima at ticks 300 and 420,
Mall at 300, against a build of the parent commit). Not compared against the original: no
frame of Omega's own sea was taken (shadPS4 was not run in this lane).

### Pure's open sea

2026-11-30, lane `pure-sea-enhanced`. `enhanced` draws the `sea` node ("Pure: the `sea` node")
with the law above instead of the original's four passes, on both circuits that have one. The node
is found by its own texture slot (`mesh::vex_water::enhanced_sea`), not by a texture name, so no
title list changes. `original` and `off` are unchanged, and so are the `AAdc_Water` and
`AAdc_WaterDark` sheets under every value. **Chosen, not measured**, apart from the two measured
values it borrows:

| Part | What it is |
| --- | --- |
| Colour | The mean of the sea's first `blob` (`0.280, 0.322, 0.311`, the same picture on both circuits) times the passes' material colour `(107, 216, 255)`: `0.118, 0.273, 0.311`. The mean alone is a grey, and the frames drew grey mud. The product is close to the original's sea patch (`29 69 79`). |
| Fog | The sea's own ramp and colour (500 to 1270, `(255, 252, 237)`), not the circuit's. With the circuit's fog the sea ended in a hard blue edge on the horizon. |
| Vertex colour | White. The node authors none, so the loader's stand-in for a lit batch without one (`0.75, 0.78, 0.82`) is not light. |
| Glint | A quarter of the law's glint colour, on this sea alone; the lobe's power, the sky term, the sheets and Pulse's seas are unchanged ("The pale patches" below). |
| Shadow | Receives the circuit's, as the sheets do. The original's sea receives none. |
| Not drawn | The original's glint about the eye (pass 4): the law's own sun glint and sky reflection stand in. |

**Frames** (EU disc, headless `--screenshot`, 960x544, race ticks 300 and 420, camera
`-760,25,-100,-0.55,-0.3,0.78` on Vineta K and `-630,70,130,0,-0.3,0.954` on Blue Ridge, both
`--pvs false`; and an autopilot Time Trial of Vineta K at tick 850, where the sea fills the view
past the tunnel mouth). `off` and `original` are byte-identical to the build before the change at
all of them. Under `enhanced` the sea is a teal rippled surface that fades into the horizon, and it
moves: over the 2 s pair the mean grey difference of the water crop is 9.1 on Vineta K (6.1 under
`original`, 2.5 under `off`) and 7.1 on Blue Ridge (4.8, 3.0). The tunnel (ticks 1100 and 1250,
where the sheets show and the sea does not) and a Pulse Moa Therma frame are byte-identical to the
build before the change. **What a player sees:** water with larger, softer swells than the
original's grain and no sun streak toward the horizon.

#### The pale patches

2026-12-01, lane `pure-sea-sky-patches`. At full strength the sea showed broad pale patches low
over the water near the track (race ticks 830, 850, 870 of the Vineta K Time Trial above, left of
the tunnel mouth). They read as reflected sky and are the **sun glint**. Knockouts at tick 850,
one shader term at a time: without the sky reflection the patches stay; without the glint they are
gone; with the fresnel taken from the flat sea's normal they stay; the reflected rays that go
below the horizon are all farther out and miss them. The lobe (`sat(N.H)^90`) is broad against the
generated map's swells (240 units a tile), which fill much of the view this close, so whole faces
light up at once.

The open sea therefore keeps 0.25 of the glint colour (**chosen, not measured**). Tried on the same
frames: power 700 at 0.7 and power 400 at 0.35 left thin hard-edged bright streaks.

Mean grey level of the box x 0 to 200, y 180 to 280 of the 960x544 frame, and the share of its
pixels at 150 or brighter:

| Race tick | `original` | `enhanced` at full glint | `enhanced` now |
| --- | --- | --- | --- |
| 830 | 82.6, 5.0% | 115.0, 18.7% | 91.8, 5.0% |
| 850 | 64.3, 0.1% | 121.0, 30.0% | 78.0, 0.1% |
| 870 | 99.9, 8.1% | 112.0, 11.8% | 95.6, 8.0% |

`off`, `original`, the tunnel (ticks 1100 and 1250, where the sheets show) and Pulse's Moa Therma
and Fort Gale under `enhanced` are pixel-identical to the build before the change. The sea still
moves: the mean grey difference between ticks 300 and 420 of the two free cameras is 9.4 at full
glint and 8.0 now on Vineta K (box x 0 to 960, y 330 to 544; 6.5 under `original`), and 8.0 and 7.6
on Blue Ridge (box x 360 to 660, y 260 to 380; 4.8). Pinned by
`oag-raceplay`'s `enhanced_water_ground_truth` (the glint colour of the sea's entry and of the
sheets').

**Cross-title:** Pulse PSP and PS2 track files hold no `sea` node (Census, "Pulse (PSP EU disc, PS2 EU
disc)"), so no Pulse path changes. HD's `.vex` files were not checked; 2048 and Omega ship no `.vex` sea of this
class (their seas are `.rcsmodel` materials).

### Enhanced: the water flows

2026-12-15, lane `enhanced-water-flow`. A river that flows in the original (its texture scrolls by an
authored offset track on the material) showed `enhanced` waves with no flow: the two taps drift
against each other and cancel, so the picture looked like a still pond. **The waves now travel the
way the original's texture does, at the same speed.** Nothing else of the look moves (colour,
strength, reflection, glint and caustics are as approved); the waves are not blurred or stretched.

**The law.** The original samples `uv + offset(t)`, so a texel that sat at `uv = c` sits where
`uv = c - offset(t)` a moment later: the picture moves by `-J * d(offset)/dt`, `J` being the
triangle's world-per-texture-unit matrix (`mesh::vex_water::flow_of`, which reads each triangle's
own vertices, so a mirrored texture coordinate turns the flow with it). The velocity `w` (world
units a second, on `x` and `z`) is area-weighted over every triangle of the surface's texture,
**one velocity per texture and circuit**, because two neighbouring batches with different
velocities would slide apart without end and tear the waves. Each tap then fetches `(p - w t)`
instead of `p`: its scroll takes `-scale * w`, both taps alike, on top of the sea's own drift
(`vex_water::taps`). It is a change of two numbers in the glow-table entry the shader already
reads, so there is no shader change, no further texture read and no new uniform; the clock is the
one the original's texture scroll runs on (`Race::world_clock_seconds`, the tick), so a pause
freezes the waves and a replay matches.

**Steady rate.** Every authored track on a listed surface is a two-key ramp that stops a few frames
short of a whole tile before the loop wraps (03: 253/256 by frame 892 of 900; 06: 255/256 by
1997 of 2000; 16: 255/256 by 299 of 300). The original's picture steps back by the missing sliver
at each wrap, once every 15, 33 and 5 seconds. The waves are carried at the ramp's own rate and
do not play the step. A track that steps, scales its coordinate or changes its pace
(`vex_water::steady_rate`) gives no flow; none of the listed surfaces has one.

**Census** (`enhanced_water_ground_truth::the_waves_of_every_listed_surface_flow_as_its_authored_offset_does`;
every circuit with a listed surface, forward and reversed; the forward and the reversed file give
the same world velocity). `spread` is the widest angle between one triangle's own velocity and the
mean:

| Title | Circuit | Surface (draws) | Authored offset track | World velocity (units/s, `x`, `z`) | Speed | Spread |
| --- | --- | --- | --- | --- | ---: | ---: |
| Pulse PSP | `03_Track` Moa Therma | `NewSeaTest` (25) | `u` 0 to 253/256 tile over 892 frames, loop 15 s | (15.94, 0.00) | 15.9 | 41 deg |
| Pulse PSP | `06_Track` | `sea` (10) | `u` and `v` each 0 to 255/256 over 1,997 frames, loop 33.3 s | (-5.05, 5.05) | 7.1 | 89 deg |
| Pulse PSP | `14_Track` Fort Gale | `NewSeaTest` (3) | none | none | 0 | |
| Pulse PSP | `16_Track` Talon's Junction | `water` (1) | `v` 0 to 255/256 over 299 frames, loop 5 s | (-11.79, -23.14) | 26.0 | 48 deg |
| Pulse PS2 | `03_Track` | `NewSeaTest` (12) | the same track | (-15.21, 0.00) | 15.2 | 0 deg |
| Pulse PS2 | `06_Track` | `sea` (10) | the same track | (-5.05, 5.05) | 7.1 | 90 deg |
| Pulse PS2 | `14_Track` | `NewSeaTest` (2) | none | none | 0 | |
| Pure | `01_Vineta_K` | `AAdc_Water` (9), `AAdc_WaterDark` (12), the open sea (24) | none | none | 0 | |
| Pure | `07_Blue_Ridge` | the lake's `sea` node (1) | none | none | 0 | |

Every other Pulse and Pure circuit lists no `enhanced` surface. Pulse PS2's `16_Track`
river flows as the PSP's does, (-11.79, -23.14) (its blended batch is taken since 2026-12-16, "Enhanced"), and
Pure's reversed files did not load under this loader, so they have no row. **The mean hides a spread**: `06_Track` is a ring of batches whose texture
coordinates point every way (89 degrees between the widest triangle and the mean), and `16_Track`'s
river bends (48 degrees), so each surface is carried one way where the original's texture runs in
many; the river's picture below agrees with the original's at its bend (the correlation of its
texture's motion against the original's, below). The PS2 `03_Track` runs the other way round
against the PSP's because that pressing's texture coordinates are laid the other way (the same
track, mirrored UVs); the flow follows whichever the pressing's own coordinates say.

**Against the original, on a frame** (Talon's Junction, `16_Track`, camera `-760,300,-750` looking
straight down, `--camera-fov 60`, 960 x 544, `--anim-seconds` 1.0 to 1.75, a quarter second a
frame, high-pass filtered cross-correlation over the river's visible stretch). The original's
texture moves up the frame (towards smaller `z`) by 7, 13 and 19 pixels after 0.25, 0.5 and 0.75
s. Before this change `enhanced` moved the other way, to the right, 8 to 11 pixels over the last
two intervals (the sea's drift alone); after it, 5, 15 and 23 pixels up, the same direction and
roughly the pace of the original (the river bends, so a single velocity is not the original's
everywhere). Pictures: a sheet of the original, the old `enhanced` and the new at the four
moments, in the lane's report.

**Cost.** None by construction: two floats of an existing glow-table entry, no shader change. Measured
with `just bench-render pulse --repeat` on `16_Track`, `enhanced`, release builds of the tree with
and without the change, one whole single race (6,923 frames) at 1280x720 on an RX 7800 XT; both
runs end on the same state hash (`b9acf881d9f5c753`). GPU p50 224 us before, 227 us after (the
two runs of the one binary: 224 and 225 us, the unrelated spread). Frame p50 2,587 us (load 44),
1,600 us (load 16) before and 1,265 us (load 18) after: the machine's load moved the CPU side by
more than the change, so no CPU difference is readable; the GPU figure is the claim.

### Enhanced: from below

2026-12-01, lane `water-from-below`. The original has no water law from
below beyond the authored sheets ("Pure: from below"). Until this date `enhanced` drew its law from
above on the two underwater sheets too, so the tunnel's ceiling was a pale mirror of the sky.

Where the eye is under an `enhanced` surface (`refraction.wesl`'s `underside`), the open sea
included, which `enhanced` alone leaves two-sided:

| Part | What it is |
| --- | --- |
| Base | The surface's own texture at its own coordinates times its vertex colour, as `original` draws it; the open sea its flat colour. No sky mirror, no sun glint. |
| Snell's window | Within the critical angle of water to air (cosine 0.661 off the vertical, softened by 0.17), the base plus the sky's brightness along the refracted ray in a water tint. |
| Outside it | The base times `(0.34, 0.56, 0.66)`: total internal reflection of the deep. |
| Edge | A thin bright ring at the critical angle; the wave normal, tilted 1.4 times, makes the edge wobble. |

The caustic pass and the underwater fog draw over it as over the original's sheet. From above,
frames are unchanged (Vineta K's open sea under all three values, Pulse Moa Therma under
`enhanced`: 0 differing pixels). **Pulse:** no listed water surface lies above any sample of any
racing line on `03_Track`, `06_Track`, `14_Track` or `16_Track` (near-horizontal triangles only;
the same test finds Vineta K's sheets in sections 7 to 13 and 18 to 22), so nothing there is seen
from below in a race.

**Pulse, Vostok Reef:** on the PS2 disc, checked, does not apply: `enhanced` tags no draw on
`08_Track` (the same run tags 12 draws on `03_Track`), so the underside cannot fire. The PSP
download is not held: not checkable.

### Enhanced: the planar reflection

2026-12-14, lane `enhanced-water-wire`. **This project's own**, on HD's mechanism ("The planar
reflection, drawn"). A `.vex` circuit authors no reflect set, so the pass draws the whole circuit
except water and except draws that lie wholly under it (`mesh::vex_water::reflected`), culled by
the mirrored camera's frustum, into HD's 960 x 540 target (`graphics.reflection_resolution`).

| Part | What it is |
| --- | --- |
| Plane | `y' = 2h - y`, `h` the area-weighted median height of the tagged water (`mesh::vex_water::height`). One plane per circuit. An oblique near plane keeps what is under it off the target (`scene::behind_glass::clip_below`). |
| Eye below `h` | The target is only cleared. |
| Lookup | HD's, `scene.refraction` of the point pushed 14 units along the wave normal's `x` and `z`. |
| Weight | The picture takes the body colour's place: `mix(body, picture, w) + glint`, `w = 0.12 + 0.43 (1 - N.V)^3`, so 0.12 face on and 0.55 at the horizon. The softer of two strengths compared on 2026-12-14 (the other 0.3 and 0.8). Stored (gamma) values, as the rest of the law sums. |
| Craft | Not mirrored. |
| Zone | No pass: a Zone race loads the circuit's `zone_track.vex`, which binds none of the listed textures, and Pure's Zone circuits carry no enhanced surface. |

**What a player sees** (headless `--screenshot`, 960 x 544). From a free camera over Moa Therma,
`06_Track`, `14_Track`, Vineta K and Blue Ridge the city, island, fortress and shore show upside
down in the water, broken by the waves. In a race the sea is often out of view: Moa Therma's is
beside the track at tick 2300 and Vineta K's at the tunnel approach at tick 700, and no
autopilot frame of nine per circuit showed `06_Track`'s or `14_Track`'s (ticks 260 to 1850).
Pulse PS2 draws it too (Moa Therma). Not captured: the `16_Track` river and a reversed circuit
(both load tests assert the pass).

**Unchanged:** `off` and `original` build no pass (`enhanced_water_ground_truth`); 12 frames under
`original` (Pulse, Pure, Pulse PS2, HD Moa Therma and Vineta K, two race frames) differ in 0 pixels
from the build without the pass.

**Cost.** See "Enhanced: the planar reflection's frame cost" below.

#### Enhanced: the planar reflection's frame cost

2026-12-14, `just bench-render pulse pure --repeat`, each arm run twice over (four runs a title),
release build (the bench has no water or circuit option, so the command takes a wrapper, below), one whole single race at 1280x720 on an RX 7800 XT, `--reflection-resolution
original`, `enhanced` against `original` water. The circuit is Moa Therma (Pulse) and Vineta K
(Pure). p50 per frame, the spread of the four runs:

| | frame | GPU | CPU | draws / triangles (Pulse, p50) |
| --- | --- | --- | --- | --- |
| Pulse, `original` | 0.83 to 0.85 ms | 0.17 ms | 0.71 to 0.73 ms | 348 / 41,667 |
| Pulse, `enhanced` | 1.00 to 1.01 ms | 0.19 ms | 0.88 to 0.89 ms | 787 / 95,700 |
| Pure, `original` | 0.49 to 0.50 ms | 0.15 ms | 0.41 ms | |
| Pure, `enhanced` | 0.55 to 0.57 ms | 0.16 ms | 0.46 to 0.47 ms | |

About +0.17 ms a frame on Pulse and +0.07 ms on Pure, most of it CPU: the pass records the
circuit a second time. These figures were taken before the pass was limited to views that show
water ("The mirror is drawn only where water shows"), so they are what a frame with water in view
costs. The difference includes the `enhanced` water shader, not the pass alone. The load average
was 4 to 12 over one minute during the runs (15 to 32 over fifteen: other builds ran beforehand),
so the absolute figures are not an idle machine's; the two arms are within one run of each other.
Not measured: split screen, the Steam Deck, a phone, 4K.

The wrapper, given as `--binary`, sets the water profile and appends the circuit; one per arm
(`water = "original"` for the other):

```sh
#!/bin/sh
# $CFG/oag/settings.toml holds, for "Wipeout Pulse (PSP)" and "Wipeout Pure (PSP)":
#   [render_profiles."<name>"]
#   water = "enhanced"
export XDG_CONFIG_HOME=$CFG
case "$*" in
  *pure-psp*) track='Data\Environments\01_Vineta_K\track.vex' ;;
  *) track='Data\Environments\03_Track\track.vex' ;;
esac
exec "$PWD/target/release/oag-game" "$@" --track "$track" --reflection-resolution original
```

### The mirror is drawn only where water shows

2026-12-29, lane `water-mirror`. **This project's own optimisation** of the mirror above (and of
a track file's own water); the picture does not change. A view draws the pass only if a pixel of
water can show in it (`mesh::vex_water::in_view`):

1. A water draw passes the main view's own test: visibility sections, chunks and the draw's
   sphere against the frustum (`oag_mesh::pvs::visible`).
2. One of the draw's boxes also reaches the view. The boxes hold the water triangles, grouped on a
   128 unit grid at load, and are tested against a frustum 1 % wider than the view's, so a jittered
   frame's edge samples are covered. A draw that moves after load (animated node, the Quake's lift)
   has no box, so only step 1 judges it.

There is no distance or occlusion test. Each view decides for itself: split screen seats, both
eyes of a 3D race (each eye records its own mirror before its own scene), a mod's portal view and
a track file's big screen. A skipped view neither draws nor clears the target: it keeps its last picture,
which nothing in that view samples.

**HD's two targets are unchanged**: the sea's mirror and Vineta K's glass are drawn every view
(`Mirror::surface` is `None` for the first, and the second has no mirror). Lineage: HD, 2048 and
Omega, **checked, differs**: the test is on `enhanced` water's `ENHANCED_KIND` entries, which
their `.rcsmodel` circuits do not carry.

**How often it skips** (autopilot single race, seed 1, 1280x720, the whole race, share of
frames). Below the water plane the pass only ever cleared the target, so the two columns differ
where a camera goes under it: the first is the frames in which the circuit is no longer drawn a
second time, the second the frames with no pass at all.

| Circuit | Circuit no longer drawn | No pass at all |
| --- | ---: | ---: |
| Pulse `16_Track` | 81 % | 83 % |
| Reservoir (track file; share of view renders, 11562 in 10087 frames) | 69 % | 69 % |
| Pure Blue Ridge | 58 % | 84 % |
| Pulse Fort Gale (`14_Track`) | 52 % | 52 % |
| Pure Vineta K | 19 % | 19 % |
| Pulse `06_Track` | 15 % | 15 % |
| Pulse Moa Therma | 0 % | 0 % |

**GPU time** (mean of the `glass` pass in microseconds, whole race, release, RX 7800 XT, load
average 23 to 33, so read the pass counts before the times). "One pass" is the mean over the
frames that drew it after the change; "per frame" spreads it over every frame.

| Circuit | One pass | Per frame before | Per frame after | Passes before to after |
| --- | ---: | ---: | ---: | --- |
| `16_Track` | 386 | 349 | 66 | 6922 to 1187 |
| Blue Ridge | 146 | 120 | 23 | 7195 to 1168 |
| Reservoir | 188 | 164 | 68 | 10027 to 3645 |
| Fort Gale | 140 | 148 | 67 | 7601 to 3634 |
| `06_Track` | 235 | 229 | 200 | 5994 to 5100 |
| Vineta K | 44 | 57 | 36 | 6139 to 5000 |
| Moa Therma | 157 | 156 | 157 | 7189 to 7189 |

Vineta K's passes include the clear-only ones of a camera under the water. The scene pass's GPU
time is unchanged. The CPU time of recording the second circuit was not measured apart from load.

**Pixels** (2026-12-29): 94 captures (106 images, the 3D race writing each eye too) across Fort
Gale, Moa Therma, Blue Ridge, Reservoir, `16_Track`, a split and a 3D race, before and after,
0 differing pixels in each. As a control, a build that always skips the mirror changes 2 of 16
Fort Gale captures, 9 of 16 Moa Therma, 3 of 16 Reservoir and 6 of 10 Blue Ridge captures taken
with water in view, so the mirror is visible in the set.

**Two views that disagree** (2026-12-29). A whole race was logged per view to find frames where
one view draws the mirror and the other does not, and those were captured before and after:

- **Split screen** (Fort Gale): the seats disagree in 633 of 7518 frames. 17 captures, 0
  differing pixels; an always-skip build changes 5 of them, so the drawing seat really shows water.
- **3D** (`16_Track`, Blue Ridge, `06_Track`, Vineta K, Reservoir): the eyes disagree in 21, 6, 2
  and 261 frames of the first four; Reservoir has 6 such two-view frames (its frames with a third
  view are not counted, since which view is which was not logged). Fort Gale never does. 0
  differing pixels in either eye. The 3D captures can see a missing mirror: 11 Moa Therma and Fort
  Gale poses that differ against an always-skip build in mono differ in 3D too. That build changes
  none of the poses where the eyes disagree, so there the difference in the decision is at the
  margin, with no water pixel in the drawing eye. No pose was found where the eyes decide
  differently and one of them visibly shows water.

### Enhanced: the waterfalls

2026-12-28, lane `enhanced-falls`. **This project's own look, chosen, not measured**: under
WATER `enhanced` the waterfalls of Pulse's Fort Gale (`14_Track`) and Pure's Blue Ridge
(`07_Blue_Ridge`) are drawn by their own pass (`mesh::vex_falls`, `fx_render::falls`,
`falls.wesl`). `original` and `off` are unchanged. The geometry, texture coordinates, vertex
colour, alpha and scroll rate are the disc's; the listed textures are
`oag_title::water::Circuit::falls`, so the generic crates name no title.

| Circuit | Textures | What is drawn |
| --- | --- | --- |
| Fort Gale | `NWaterfall1`, `NWaterfall2` | the authored columns, shaded as falling water, with foam and mist on the sea |
| Blue Ridge wall | `Waterfall_Ani`, `Waterfall_Ani_Noalpha` | a fine mesh over the authored sheet that moves, breaks round the rocks, throws drops and mist |
| Blue Ridge pipes | the same | each ribbon replaced by a round jet along the same line, with drops and a splash |

- **Under SCENERY SORT `depth` the circuit's draws the pass lies over lay no depth.** The sort's
  depth pass would otherwise write the authored sheet's solid texels and cover the live sheet
  wherever that sheet moves behind it. Pinned by
  `depth_leaves_the_live_waterfall_over_its_authored_sheet`
  (`crates/game/tests/scenery_sort_ground_truth.rs`); at the wall and pipes of Blue Ridge and at
  Fort Gale's columns the two sorts give matching pictures.
- **A draw the pass cannot rebuild stays the circuit's.** Non-finite positions, an index out of
  range, an empty draw or a ribbon with fewer than two rows are refused.
- **Fort Gale's Zone tracks bind neither texture**, so they are unchanged; its reversed track
  binds both and is drawn. Every other circuit is unchanged, including those with textures of
  the same name (Moa Therma's later variants, Staten Park in Pure's Gamma Pack): no list names
  them, so they are open.
- **The motion is from the race clock alone**, in the vertex and fragment shaders: nothing
  enters the simulation, and two views of one tick agree.
- **Cost** (RX 7800 XT, 1920x1080, race pass median of 300 runs, three alternating runs,
  against main with WATER `enhanced`): Blue Ridge's wall 181 to 426 us, its pipes 175 to 231 us.
  `original` is 175 us on both builds.
- **Where the close view's time goes** (RX 7800 XT under load, so read the differences): of
  about 250 us over `original`, the live falls are all of it; their drops and puffs take about
  75, the sheet's pixels about 110, vertex work and raster about 40. Texture reads are a small
  part (constant reads in the sheet save 15). Reads are skipped where the result is under one
  part in a thousand (about 13 us, mean difference 0 of 255, largest 1). Cheaper than that
  needs a visible change: fewer puffs, half-size falls or no live sheet.
- **The falls' own four pipelines** are compiled at race load, 42 to 49 ms with a cold cache
  on that desktop.
- **On a phone** (Galaxy S21, 2320x1080, camera held on the close view, medians of the race's
  frame log): WATER `enhanced` 71 fps, 14.0 ms a frame, 8.25 ms GPU (three runs); `original`
  98 fps, 10.2 ms, 6.22 ms GPU (two runs; a third read 86 fps and 7.28 ms, cause unknown).
  This compares all of `enhanced` water with `original`, not the falls alone. Over a normal
  lap on the S21 and a Galaxy S24 the falls are barely on screen, and the lap showed no
  measurable difference.
- **Other titles:** checked, differs. 2048, Omega and HD draw their falls from their own
  materials ("Lineage, per finding"), and `Title::water` lists no falls there.

## Lineage, per finding

| Finding | 2048 | Omega | HD |
| --- | --- | --- | --- |
| Sea law (two taps, planar reflection) | **ported** ("2048's Vineta K"): the taps and colour are HD's, the highlight is not, the planar term is not drawn | checked, applies (HD's interface exactly), not wired: same `psp2` path, the literals unread in the GCN program | taps drawn without the planar term (`mesh::rcs::water`) |
| Reflect set (bit 3 / `wohdmeshreflect`) | checked, applies (name tag, 353 and 52), not wired | checked, applies (268 and 73), not wired | measured here |
| 2048's Vineta K sea and shore (`dc_seawater`, `reflectplane_dc_seawateredging`) | measured and drawn here | **checked, differs**: its circuit draws HD's `water_test_2_castnoshipshadows`, `temp_water_castnoshipshadows` and `water_edge_temp`; the `reflectplane_DC_SeaWater` and `_SeaWaterEdging` files ship beside them and no submesh binds one | another highlight and a planar reflection (`reflectplane_dc_seawater`) |
| 2048 own water (`fc15`/`fc17`) | `fc15` and `fc17` measured and drawn here; the colour uniform multiplies the light unsquared (Altima's edge and basin against a Vita3K frame) | the unsquared constant: **checked, applies, not wired** (Omega's programs multiply `Watercolour` raw too and kinds 9 and 10 still decode it; no Omega sea frame). The materials: **checked, differs**: Omega's 2048 mode replaces both with `reflectplane_*` on the same meshes, read and drawn ("Omega (PS4)"); Omega's Zone models keep `fc17`'s edge and no `fc15` ships there: **ported** as its Zone permutation's reading (the GCN programs read, 5 batches pinned, not seen on a frame) | not applicable |
| 2048's waterfall (`fc06_effects_vscroll_emissive_alpha`: `+ D.a * Constant1`) | measured and drawn here | **checked, differs**: Altima's falls are `waterfall_new` and `waterfall_new_start`, whose pixel programs declare two pictures, a normal map, a sun lobe and no `Constant1` (`gcn_dump --summary`, base and patch) | not applicable (`mr_waterfall` and `cf_waterfall` are other programs) |
| 2048's water light (`Sun specular colour`, `s.w` of the baked light) | measured and drawn here | the specular colour: **ported** already (kinds 9 and 10); the `s.w` terms: **checked, differs** (Altima's Omega file authors no `ShadowLight diffuse nova scale`, but a `ShadowLight specular power scale` of `12 4`; that factor on the seas is not drawn and has no frame) | not applicable |
| Omega reflective sea (`reflectplane_mid` and siblings) | **checked, applies, not wired** as the `omega` choice: the meshes carry what the law reads, but no lender's archive is opened in a race load and 2048 has no sky map ("Omega (PS4)", "The 2048 side") | measured and drawn here | not applicable (HD's sea is the older law: `1.15` on the second tap, a constant `Reflectivity`, a `sat(8 N.L)` gate) |
| Amphiseum `water` | not checked (the Vita's Amphiseum shows no water material by name) | checked, differs (cube probe) | drawn (`mesh::rcs::water`) |
| Vineta K scroll table | checked, differs (`dc_seawater`, measured and drawn here) | checked, applies (`water_test_2_castnoshipshadows`), `water_noref` replaced by `temp_water`, not wired | drawn (`mesh::rcs::water`) |
| `enhanced` (own generated map and planar reflection, Pulse and Pure only) | checked, differs: nothing is offered (`Title::water.enhanced` empty); its seas are drawn through `psp2`, no `.vex` batches | checked, differs: same, and Omega's own law is the planned one | not applicable (HD's `original` is the law `enhanced` follows) |
| Target resolution row (`graphics.reflection_resolution`) | **ported**: its refraction target, 480x272 original, 240x136 half and 120x68 quarter (Vineta K, disc-backed) | **ported**: 960x540, 480x270 and 240x135 (Vineta K, disc-backed) | measured and drawn here (glass 640x360, sea 960x540) |
| Pulse caustic pass | not applicable | not applicable | HD ships `data/tex/caustics/` and `wo_underwater_godrays.pob`; consumer not looked for |

## Open

1. Chenghou's and Modesto's seas, Ubermall's pool, and whether bit 1 marks the mirror
   (the planar reflection's other values are read on Moa Therma, "The planar reflection,
   read off live frames", with the recipe for these). The planar reflection is drawn
   ("The planar reflection, drawn"); left from it: who fills the reflect list and how it is
   culled, the refract job's content below `h` on a sea circuit, the 5-6-5 quantisation, and the
   target's frame cost at 800p and 4K (1080p on a desktop: "The reflection target's resolution").
2. Vostok Reef on PCSX2 or PPSSPP (with the download pack): a frame of the
   caustic pass to compare against ours (batch state `0x202`'s blend is read: additive by alpha).
3. The planar reflection of 2048's Moa Therma, Ubermall and Chenghou seas, and an original frame of each.
4. Omega: what `reflectProject` holds (the program hands it `eye - P`), `distortion`, and the
   reflection camera (a live value, or `TrackPass_FilterSubmesh` kind 1 in Ghidra); a frame of
   Omega's own sea to set the stand-in against; HD's law through `psp2` for
   `reflectplane_dc_seawater` (Park and the HD circuits); the shore strip
   `reflectplane_rt_seawateredging`; the `omega` choice on 2048's circuits (recipe in "Omega
   (PS4)"); loading `trackZone.rcsmodel` in a Zone race, which is what would show the Zone edge;
   the sea's constant, which Omega's programs multiply raw and kinds 9 and 10 still pass through
   the sRGB decode ("The constant is not squared", "Omega": the change is one `select` arm, the
   frame to set it against is what is missing).
4a. **Closed for Altima 2026-12-24** ("Against the original" and "The scroll against the original" in "2048 (Vita)"): the
   lake, its glint, its scroll, the falls and the foam are measured. Left: why our sparkles are sharper, the shore's
   scroll on a frame, and Park's, Mall's, Tower's and Square's seas, which have no original frame. The record before that:
   no Vita3K frame of Altima's sea existed: the look of `fc15` and `fc17` is not compared against the
   original (`water-fc17` did not take the 45-minute capture; the edge's stand-in `Watercolour`
   and the lane pairing of `pa0.w`/`pa4.w`, 75, are what a frame would test: walk Empire Climb in
   `scripts/vita3k-drive.py race`, hold position at the pond, `shot` and compare the shore wedges).
   **Attempted 2026-11-18 (`water-2048cmp`): no pair; the original shows no fc15/fc17 water from its racing line
   on either circuit (seen once per circuit, one boot each, sparse samples).** (1) Ours at the grids of Altima and
   Park (`--race --track ...\altima\track.vex`, tick 240, 960x544) shows no water (a stadium floor, a brick road);
   the pond is about 1,270 units from Altima's grid. (2) Zone route: the HD Campaign's Zone event renamed to Altima
   (`vita-2048-pair.py --walk --game-mode hd --node 600 395 --node-recentred 527 297 --rename-track Vineta_K altima
   --zone-capture 70`, 37 samples): **Zone mode posterises every frame into flat colour bands**, so ripple scale,
   glint and edge colour are unreadable there, and ours draws no Zone grade on a native circuit. (3) Race-cell
   route: the same walk with `--node-recentred 440 240` (the wing-icon node of Uplift's first cluster) and
   `--rename-track Vineta_K altima` or `park` loads and races in the Race cell (card "39_Track", Pilot Assist on; the
   first Altima boot stuck at 94 % on the loading screen, the second ran; Park loaded first time), then
   `vita3k-drive.py --display N hold e 1.5` plus `shot` in a loop with Pilot Assist flying the craft: 64 frames of
   Altima (0:13 to 2:33, a full lap and the start of lap 2) and 70 of Park (0:12 to 2:14, lap 1 and the start of
   lap 2), read as contact sheets. **No pond, shore wedge or sea is in view in any frame**: Altima's cyan hexagon
   floor at 0:47 to 0:50 is a glowing track-side deck, not water; Park shows grass, brick and the same deck. The
   samples are 2 to 3 s apart (about 150 to 300 units), so a short glimpse could fall between them, and ours' pond
   and sea poses (`-250,-8,1372` and `1000,200,-3500`) are free cameras no craft flight reproduces. A comparison
   needs the teleport (built 2026-11-18 below, [vita3k-capture.md](../reverse-engineering/vita3k-capture.md), 2048 craft
   teleport) or a denser sample around where the spline passes the water.
   **Pair taken 2026-11-18 (`vita-teleport`, two boots)**: the teleport places the original's craft at ours' Altima pond pose
   `-250,-8,1372` (yaw 0) and the same scenery, the pond and its boat are in view on both sides
   (`vita3k-capture.md`, "The teleport that works"). Read by eye on a 3x crop: (1) **ours draws a grey-white stipple** along the pond's shore and right edge, on the rock face
   at the top right and on a dotted band along the far track edge, none of which the original shows (its shore is a smooth dark
   gradient), so the stipple is on several surfaces at this pose and **its pass is not isolated** (not shown to be the water);
   (2) the original's basin is a dark navy with a faint lighter band under the boat, ours near-black; (3) ripple scroll and glint
   are not judged from a still. Ripple scale, glint colour and `fc17` edge colour are not measured. **Caveat: the scenery clock
   the pair recorded reads 2.0039 s on every boot (HUD 0:12), a value that looks like a fixed node, not the clock, and ours was rendered
   at it (`--world-clock-offset 2.004`): treat `world_clock_offset_s` as unverified, so no ripple or scroll comparison and no
   adoption of the pair until it is re-read.** Park's sea pose is not placed (Park's Time Trial does not load, see
   `vita3k-capture.md`; its Race cell loaded in `water-2048cmp`).
   **Matched pairs, 2026-11-18 (`vita-water-pairs`; three boots of the place path, a fourth for Park).** Two Altima poses, each seen once
   on a clean boot (confidence 55, seen once): the pond at `-250,-8,1372` yaw 0 (`altima1`) and a raised view over the wall at
   `-250,25,1385` yaw -15 (`altima2c`); scenery, boat and rock walls agree in both. (1) **The clock is now a real one**: the earlier
   2.0039 s is a group of pairs that never moves (two reads 0.6 s apart: step 0.000; so are 9.625, 4.0016, 37.159 and 14737.6), the
   live group is the one whose median step is 0.57 to 0.60 s per 0.6 s of wall time (40.0 s, 36.5 s and 38.1 s on three boots;
   `world_clock_s` 43.53 at `altima1`, 37.64 at `altima2c`, read right after each grab, series 41.28, 42.47, 43.53). See
   `ghidra/functions/vita-2048-eu-v104/world-clock.md`, "The place path took a constant". Placement by it is **not tested to better than a
   few seconds**: the boat is the only element in view that ours moves with the clock (offsets 40 to 50 s move it by a few to about ten px,
   read off 4x crops) and the original's boat sits within that range at the read clock, nothing sharper.
   **The stipple is closed (2026-11-18, `2048-stipple`, confidence 90): it was the vertex-lit sun mask's flag tests, not the water and not a
   texture.** Altima at `--pose=-250,25,1385,-15 --pose-hold` (headless, 1280x720): the banner board, the hanging banner strips, the dark
   shore beside the gravel and the cliff face drew a binary grey-white speckle. A temporary shader probe showed the picture (the albedo)
   clean, the vertex colour smooth, and the sun mask local to `lit_texel` speckled on exactly those surfaces. 2048's vertex-lit surfaces
   (`NOVAColor`) carry `2 + a/255` in `sun_mask` and `shade.wesl` told them from a plain mask with `sun_mask >= 2.0` on the **interpolated**
   value; a surface occluded to within a byte of `2.0` landed either side of that test pixel by pixel (perspective-correct interpolation is
   not bit-exact), so the pixels that fell under read as a plain mask of about 2 and drew the sun at full strength. The `< 0.0` test for
   the hull factor marker has the same shape. Both now sit half a unit inside their range (`>= 1.5`, `< -0.5`). The `fc07` gravel, the
   banner and the shore are all `fc06`/`fc07` vertex-lit families, which is why no water, shadow, MSAA or anisotropy setting moved it
   (anisotropy changes the gravel's own texture grain, which is a different thing: see below).
   Test `psp2_nova_sun_mask_smooth` (`crates/mesh/tests/`): a perspective-tilted triangle with vertices `2.0, 2.0, 2 + 1/255` reads 255 in
   places on main and at most 20 with the fix. Frames, the Altima pose and Park: the stipple is gone from the "5" sign, the right-hand
   board and the orange sign on Park too; Mall (no vertex-lit speckle) is unchanged. **Omega: checked, not affected** (the `2 + mask`
   marker is set for the Vita reader only, and Omega's Altima at the grid is pixel-identical before and after, 0 differing pixels).
   The gravel shore's grey (brighter and bluer than the original's, no earth band or green grass edge) was the
   `fc07_blend_vertred_lambert_2diff` second picture and its vertex-red blend, read and wired 2026-11-18
   ([gxp.md](../formats/gxp.md), "`fc07_blend_vertred_lambert_2diff` mixes two pictures by the vertex red"): the shore box
   `760,300,920,420` at the Altima pose went from 17.8 levels off the original's mean to 3.6. The gravel beside the
   pond wall stays 16 to 19 levels darker than the original's (the light there, not the picture). Still open here:
   `OAG_TINT_MATERIALS`,
   `OAG_ALBEDO_ONLY` and `OAG_OPAQUE_ONLY` do not reach the Vita track (`OAG_SKIP_MATERIAL` and `OAG_SKIP_SLOT` do).
   *Superseded reading below, kept for the evidence it recorded:*
   (2) **The stipple is not the water setting, not the shadows, not MSAA** (the falsifier, "survives with the water off", fired
   against the water: `graphics.water = off`, `--shadows off` and `--msaa 4x` leave the same speckle; `--anisotropy 16x` changes its
   grain, so it is a texture sampled at a grazing angle; it **moves with the world clock**, so a scrolled surface). It sits where the
   original draws a **smooth lit gravel shore** and on the dark floor beside it (ours 29,31,34 mean and sd 22 against the original's
   20,22,26 and sd 19 in a 40x20 box on the shore). Candidates (not isolated; the `OAG_ONLY_MATERIAL` and `OAG_TINT_MATERIALS`
   filters act on `.rcsmodel` only and `OAG_ONLY_MATERIAL` panics on a Vita circuit with an empty buffer): the `fc17` edge sheet's alpha
   (the normal map's noisy `a` where the original's alpha is smooth) at confidence 40, or the other normal-map-as-colour families the
   thread on that names (`m_diffuse_normal_constantspecular`, `rocks_01_normal_alpha`). (3) **The `fc17` edge colour**: the original
   draws a lavender-blue band along the pond's left rim, RGB 36,35,61 (`altima2c`, box 8x24 at 533,172) and 42,46,54 (`altima1`);
   ours draws 16,16,17 and 8,10,14 there, so the chosen stand-in (the pond's `ColourConstant`, near black) is **too dark and has no
   blue**: the edge is lit lavender in the original (alpha at the shore is not separable from the rim in a still). (4) **The pond
   basin**: original 15,16,21 (`altima2c`) and 20,22,27 (`altima1`); ours 2,3,4 and 9,9,11, so ours is 11 to 14 levels darker with no
   blue lift; no glint is drawn on either side from these poses (the sun is not reflected at this angle), so the glint colour stays
   unmeasured. (5) **Ripple scale and scroll direction are not readable**: the basin is near black on both sides and a still has no
   scroll; it needs a brighter sea (a pose facing the sun) and two frames of one held pose, not taken here.
   **Items (3) and (4) closed 2026-11-18 (`w2048-fc17`), and (3)'s reading was wrong:** the lavender band of (3) is not the
   `fc17` edge (no pixel of its box is the edge's; it sits on the road's run-off strip and wall, and what lights it is unread),
   the edge **does** author `Watercolour`, and both the edge and the basin were dark because this engine squared the colour
   uniform the programs multiply raw. Wired; the edge's sheet is within 2.5 levels of this frame on three of four boxes and the
   basin within 2.4 ("2048 (Vita)", "The constant is not squared", with the boxes). Still open from this pose: the violet band
   and the violet and orange marks on the road and walls that the original draws and ours does not (the
   teal lane lines are the track surface's emissive map, drawn 2026-11-19; the violet is closed 2026-12-23 as an
   emulator artefact, see "The 'rim' is not the edge"); the edge sheet between
   the wall and the gravel (10 over); ripple scale and scroll, (5).
   (6) **Park's sea pose `1000,200,-3500` was refused by the hold**: the guest pulled the body 725.6 units over the grabs at 200
   units up (120 reads pulled off the pose, the last at 16 s), so the original's camera was not at the pose; its frame does show a
   large flat red-brown plane below the park where ours draws terrain, which would be the sea but is not a matched pose. Ours
   at 50 units up at that place is inside a wall. Park's transform and sea comparison stay open (needs a pose the hold keeps, a
   `--read-pose` of the grid against ours, or a lower pose over the red plane).
5. Pure's `seareflect` (Blue Ridge) and `seaweed` (Vineta K) nodes are not drawn; the code that
   builds the sea's passes is unread, so the constants are register values of one boot.
6. Pure's open sea draws less ripple grain than the original's frame ("Pure: the `sea` node").
