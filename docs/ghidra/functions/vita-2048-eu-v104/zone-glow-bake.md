# 2048 bakes the Zone visualiser into a 256x256 target, and its glow is linear and unclamped

Functions in `eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image base `0x81000000`.
Read 2026-12-11 for the HD circuits 2048's DLC ports (DLC1 `Vineta_K`), whose Zone road the HD
visualiser glow lights. Static reading, headless Ghidra; the palette writer's input and output are
also read live (below), the road program is not.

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

`sa12.x` is the literal `1.0` (literal record 6, f16 `(1.0, 0.0)`); `d` is interpolant 13 word 2,
written by a vertex program not yet read. The program samples no `zoneBase*` and no `zoneTexVis`.
Vita3K's own disassembly of a sibling program (`0x29c` bytes, guid `0x7ef45e7`) carries the same
glow lines: `VF16MUL pa0.x r0.y abs(pa0).x`, `r0` the normalised normal.

**The up factor is `N.y` itself, clamped at 0, confidence 72.** Two independent disassemblies agree
(ours of #38, Vita3K's of its sibling); no frame has been measured against it. HD's microcode
subtracts `0.5` first (`docs/ghidra/functions/ps3-hdfury-eu/zone-shader.md`, `saturate(N.y -
0.5)`), so on a flat road 2048's glow is twice HD's. The depth factor `|1 - d|` is not scored: its
vertex source is unread, and 2048 keeps HD's near plane for it (`oag_hd::race::ZONE_FRAME`).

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
  `0x815d2d8c + DAT_815d2d84 * 0x14`;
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

**Read, not wired.** 2048 keeps HD's glow. The original's levels are now read
([2048-zone-frame.md](../../../rendering/2048-zone-frame.md), "The original's own levels do not settle the
law"): neither HD's law nor this reading reproduces the near road frame by frame, because the road differs
with no glow at all.

An earlier `--dump-audio` run gave 204.9 (this reading) and 35.2 (HD's) against 68.6 in box
`(250,420,170,124)`. That frame sat on a loud tick of ours' music (band mean 0.81 against the original's
mean 0.36), so it says nothing about either law.

## Omega

**Checked, applies, not wired.** Omega's executable (`omega-eu-patch` `eboot.bin`) carries the same
parameter names (`zoneTexInnerNearest`, `zoneTexVis`) and loads the same art as `.gnf`
(`data/Tex/zoneModeTrack0.gnf` .. `7`), so it bakes the same strip by name. Its GCN Zone programs
are not disassembled, so the up factor and the gamma are unread there, and `oag_omega::race` carries
no Zone frame: nothing is wired for Omega. Next address to read: the function that references the
`zoneModeTrack%d.gnf` string, then its draw's pixel shader.
