# 2048 bakes the Zone visualiser into a 256x256 target, and its glow is linear and unclamped

Functions in `eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image base `0x81000000`.
Read 2026-12-11 for the HD circuits 2048's DLC ports (DLC1 `Vineta_K`), whose Zone road the HD
visualiser glow lights. Static reading, headless Ghidra; the palette writer's input and output are
also read live (below); the road program is static, checked against six frames ("The law on the frames").

## What the road's Zone program computes

DLC1 `Vineta_K/materials/diffuse_normal_specular_emmissive.rcsmaterial` program #38 (guid
`0x7c036d93`, `0x2b4` bytes) is the road's Zone permutation (`polySurface192964__wohdtrackShape`,
2,244 triangles), byte-identical to #37 of `diffuse_specular` (guid `0x00f35e8d`). Disassembled
with `scripts/vita-usse.py`:

```text
rim    = zoneAnisoLookupTex(|N.V| * c15.y)
pa2    = (zoneTex * zoneEffect + rim) * constantAmbientColour
glow   = max(0, N.y * |sa12.x - d|) * zoneEffect.w * zoneTexInnerNearest.xyzw
colour = ((pa2 + glow) - fog) * vis + fog, then * c15.y
```

`sa12.x` is the literal `1.0` (literal record 6, f16 `(1.0, 0.0)`). `d` is word 2 of fragment input 13,
which is the fragment position, so `d` is the window depth (below). `c15.y` is `1`: the bake multiplies
the band address by the same constant, and `164 / 255` lands on texel 164 only at `1`. The program samples no `zoneBase*` and no `zoneTexVis`.
Vita3K's own disassembly of a sibling program (`0x29c` bytes, guid `0x7ef45e7`) carries the same
glow lines: `VF16MUL pa0.x r0.y abs(pa0).x`, `r0` the normalised normal.

**The up factor is `N.y` itself, clamped at 0, confidence 88.** Two independent disassemblies agree
(ours of #38, Vita3K's of its sibling), and the frames below refuse HD's factor. HD's microcode
subtracts `0.5` first (`docs/ghidra/functions/ps3-hdfury-eu/zone-shader.md`, `saturate(N.y -
0.5)`), so on a flat road 2048's glow is twice HD's, and a leaning wall glows where HD's is dark.

**The depth factor is `near / view depth` with HD's near, `0.5417`, confidence 78.**

- Input id 13 (`0xD000`) is the fragment position in Vita3K's own input table (`v_Position`), and the
  partner vertex program writes no such output.
- The scene's viewport call (`0x81036634`, `sceGxmSetViewport`) passes `0.5, 0.5` for the depth offset and
  scale, so clip depth runs `-1..1` and window depth is `1 - near / w`.
- The captured view-projection of [hull-colour.md](hull-colour.md) ("Depth state") has the depth offset
  `-1.083`. That page reads it as a near of 1.083 for a `0..1` clip range; for the range this viewport
  sets, it is `2 * 0.5417`. HD's is the same number. That capture is an ordinary race, not a Zone one.

## The law on the frames

Six Vineta K frames of the original against ours. Their road shows the art's lattice in neutral grey, for
the reason in "The emulator holds old palettes", so the strip's level is unknown on each frame. The check
is therefore on ratios: a white strip at one level is set at one road pixel, and every other pixel follows
with nothing left to choose. Display values:

| Pair | Set at | Read at | Original | This law | HD's law |
| --- | --- | --- | --- | --- | --- |
| z8 | road (700, 480) | wall (120, 290) | 68 | 67 | 11 |
| z8 | | wall (60, 300) | 66 | 65 | 7 |
| z8 | | wall (250, 260) | 66 | 70 | 34 |
| dlc z5 | road (700, 480) | wall (700, 330) | 51 | 54 | 3 |
| dlc z5 | | wall (900, 420) | 46 | 48 | 0 |
| dlc z5 | | wall (800, 250) | 38 | 43 | 1 |
| z2 | road (700, 480) | road (900, 500) | 98 109 107 | 96 106 104 | 97 107 105 |
| z2 | | road (860, 360) | 80 104 101 | 79 100 97 | 81 103 100 |
| z3 | road (740, 400) | wall (100, 400) | 60 | 82 | 3 |
| z3 | | wall (250, 300) | 57 | 77 | 16 |

The road alone cannot tell the two laws apart (z2): the level takes up the factor of two. The walls can.
z3's wall is 20 too bright, not explained. z12's red fog leaves no clean pixel, and z6 has only the one.
A gap between lit cells takes no glow, and there the non-glow term is within 3 (z2 (760, 480):
`2 27 25` against `2 25 23`).

## `zoneTexInnerNearest` is a baked target, not the art

`FUN_8101d068` registers the Zone shader parameters by id through `FUN_812f3f8c(&DAT_815cd380, id,
name, ...)`: `zoneEffectInner` `0x30`, `zoneEffectOuter` `0x31`, `zoneTexInner` `0x34`,
`zoneTexOuter` `0x35`, `zoneTexInnerNearest` `0x36`, `zoneTexOuterNearest` `0x37`, `zoneTexVis`
`0x38`, `zoneAnisoLookupTex` `0x39`.

The material binder `FUN_813b53f8` (and its twin `FUN_813b289c`) binds them per draw through
`FUN_812f3766(material, id, texture, flag)`:

- `0x36` to `&DAT_815d3024`, `0x37` to `&DAT_815d30b0`, flag 1;
- `0x34` to `*(&DAT_815d2d0c)[DAT_8151c04c]` (the current stage's art), `0x35` to the previous
  stage's (`DAT_8151c050`).

`0x815d3024` and `0x815d30b0` are the texture wrappers `Environment_LoadHDFuryContent` (`0x8102493c`)
builds over two 256x256 render targets: colour surface `0x815d2fe0` with texture `0x815d3000`, and
colour surface `0x815d306c` with texture `0x815d308c`.

## `Zone_BakeVisualiserTargets` (`0x81028226`), confidence 75

Once a frame it draws a full-screen quad into each 256x256 target with the fragment program
`Environment_LoadHDFuryContent` stores at `DAT_81519e60` (samplers `tex` at `DAT_81519e64`,
`palette` at `DAT_81519e68`):

- target A: `tex` = `[0x815d2d48 + DAT_8151c04c * 4]` (the current stage's art), `palette` =
  `0x815d2d8c + DAT_815d2d84 * 0x14`. That array is the Track art: the loader's loop copies the fifteen
  `0x815d2d0c` entries (`data/Tex/zoneModeTrack<n>.gxt`) through `FUN_812f756c`, the originals set to
  linear and the copies to point filtering (confidence 85);
- target B: `tex` = the previous stage's art (`DAT_8151c050`), the same palette.

The program is eboot gxp #30 (file offset `0x529c80`), four instructions: `pa0.xy = (tex.w *
c15.y, 0)`, then `smp2d palette`. So **each target texel is `palette(art.a, 0)`**: the art's alpha
is the band index, its RGB is unused. Confidence 75: the draw, the program and the binding read
consistently; not traced live.

## `Zone_WriteVisualiserPalette` (`0x81026f52`), confidence 90

Writes one of three 256x32 palette textures (`0x815d2dc8`, `0x815d2e0c`, `0x815d2e50`, texture
structs at `0x815d2d8c + i * 0x14`, rotated through `DAT_815d2d84`/`DAT_815d2d88`). The spectrum is
read through `FUN_8125f66c(&DAT_818c3d58, 0)`, 16 bands, times the stage's gain `[0x8151c064]`; held
levels at `0x8151c0a8` decay by `0.1` a frame, raw levels at `0x8151c0e8`. Per band `b`,
`level = min(10, trunc(held * 11))` bar segments are written at texels `1 + 10b ..= 10 + 10b` in the
bar tint, and texel `161 + b` takes the smooth tint times `held * 255`. This is HD's layout texel for
texel (`docs/ghidra/functions/ps3-hdfury-eu/zone-visualiser.md`); this engine's writer is
`oag_mesh_render::mesh_render::zone::write_vis`.

**Read live** (Vita3K, EU v1.04, HD Campaign Vineta K Zone, three boots, `vita-2048-zone-run.py`):

- the texture records at `0x815d2d8c + i * 0x14` are 256x32 `U8U8U8U8` with swizzle ARGB, so a texel is
  `B, G, R, A` in memory;
- in 272 of 272 stops with non-zero levels, the palette at index `[0x815d2d84]` holds exactly
  `min(10, trunc(held * 11))` lit bar segments per band;
- its RGB tints are the ones ours writes: stage 3 bars `(123, 154, 253)`, smooth `(251, 155, 16)`; stage 5 bars
  `(179, 255, 17)`, smooth about `(197, 249, 246)` (ours `(201, 255, 251)`, the byte product of the tint and
  the level); a stage change cross-fades them.

- the smooth slots' alpha follows the level too (HD's writer multiplies all four components,
  [zone-visualiser.md](../ps3-hdfury-eu/zone-visualiser.md)); ours writes 255 there. Ours' shader reads
  `.rgb` only; whether the original's `.w` shows anywhere is not read.

Not exercised: the gain read 1.0 at every stop, and the 0.1 decay was not timed.

So the strip's colour is not what separates ours from the original.

The art agrees: `data/Tex/zoneModeTrack4.gxt`'s alpha is 164 on 46,392 texels (band 3's smooth slot),
169 on 9,106 (band 8's), 81..90 on band 8's bar, 1..10 on band 0's.

## The emulator holds old palettes

The road's strip on every Vita3K frame is not what the guest's memory holds (confidence 85 that it is the
emulator; no real console was measured). One boot of Vineta K, 369 stops over stages 2 to 7, texture
cache off, each frame beside its levels and palettes:

- The lattice stays neutral grey at stages whose smooth tint is orange, violet or purple. Only stage 0
  authors white for both tints.
- Its brightness repeats every three frames with the palette index `[0x815d2d84]`: medians 26 / 40 / 57
  at stage 2, 24 / 42 / 60 at stage 4, 33 / 46 / 63 at stage 5.
- The index accounts for 0.41 (stage 3) and 0.39 (stage 5) of the brightness's log variance, the live
  band-3 level for 0.02 and 0.00.
- Two older frames with every held level at zero show the lattice too.

So the picture samples three palettes left from early in the race, one per index, while the guest writes
live ones. The bars on the billboards, drawn through other targets, do follow the live strip. The cause
inside Vita3K is not read. **The grey of the lattice is therefore not a number to match**; its shape, its
ratios and the gaps between cells are.

## `Zone_BlendStageWipe` (`0x8102865c`), confidence 72

The per-frame stage blend that calls `Zone_WriteVisualiserPalette`. The wipe radius starts at `0.1`,
its speed grows by an acceleration, the weight steps by `0.01` (`0x3c23d70a`), the radius caps at
`20000`. A stage change fires the `light_wipe`, `light_wipe_mult` and `HBEAT_ZCHANGE` cues. Zone mode
reads its stage from `[0x8151f0ec] + 0x634`. Confidence 72: control flow and constants read; the cue
names corroborate.

## Gamma: none on the strip's path

`Environment_LoadHDFuryContent` sets every surface and texture on the path to gamma mode 0:

- the palettes: `sceGxmColorSurfaceSetGammaMode` (NID `0xF5C89643`) with 0 on each, and
  `sceGxmTextureSetGammaMode` (NID `0xA6D9F4DA`) with 0 on its texture;
- target A: surface `0x815d2fe0` mode 0, texture `0x815d3000` mode 0;
- target B: surface `0x815d306c` mode 0, texture `0x815d308c` mode 0.

So the bake neither encodes on write nor decodes on read, and the glow adds the palette's value as
stored. The art's alpha, the band index, is untouched by the loader's `0x08000000` decode in any case:
that mode covers the colour channels only ([gxt-loader.md](gxt-loader.md)). **2048's strip is linear,
confidence 80**, against HD's sRGB-decoded strip
(`docs/ghidra/functions/ps3-hdfury-eu/zone-vis-gamma.md`). The one gamma-encoding colour surface
in the binary is the video-screen atlas [hull-colour.md](hull-colour.md) names, not these.

## In this engine

`oag_title::ZoneFrame::glow_up_bias` (HD `0.5`, 2048 `0.0`) and `glow_vis_srgb` (2048 `false`), on the
Track chunks alone ([zone-surface-light.md](zone-surface-light.md), "Which chunk takes which"). The
strip is ours' live one, in the stage's tints, so the lattice is coloured and moves with the music where
the emulator's is grey. A compare pair carries no levels and draws no glow: at (700, 480) ours stays
`1 1 2` (dlc z5), `2 23 22` (z2) and `30 30 30` (z8).

Tests: `the_visualiser_glow_depth_factor_takes_the_originals_near_plane` (`oag-mesh-render`),
`the_uniform_carries_the_titles_glow_law` (`oag-raceplay`).

## Omega

**Checked, applies, not wired.** Omega's executable (`omega-eu-patch` `eboot.bin`) carries the same
parameter names (`zoneTexInnerNearest`, `zoneTexVis`) and loads the same art as `.gnf`
(`data/Tex/zoneModeTrack0.gnf` .. `7`), so it bakes the same strip by name. Its GCN Zone programs
are not disassembled, so the up factor and the gamma are unread there: nothing is wired for Omega. Next address to read: the function that references the
`zoneModeTrack%d.gnf` string, then its draw's pixel shader.
