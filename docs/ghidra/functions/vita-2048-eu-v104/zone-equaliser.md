# 2048's equaliser surface: a 256 x 256 lookup rebuilt every frame from the music

Functions in `eboot.elf` (Wipeout 2048, Vita, `PCSF00007` patch v1.04), image base `0x81000000`,
Ghidra program `/2048/eboot-vita-2048-eu-v104.elf`. Read 2026-12-19 (headless-free Ghidra GUI
session, decompile and disassembly), shaders disassembled with `scripts/vita-usse.py`. Static
reading plus one in-engine check against ours; **no live Vita3K run backs any row**.

Question (from play): in a native 2048 Zone race some meshes should react to the music beat, as HD's
do. They are the bar-meter windows on the circuit's buildings, `zonefc09_EQ_Gradient`.

## The surface

`data/art/published/environments/<circuit>/trackZone.rcsmodel` carries the material
`zonefc09_EQ_Gradient.rcsmaterial` on 318 submeshes of Altima, 296 of Capital Reach (`bridge`), 77 of
Unity Square and 7 more circuits (`docs/rendering/shader-census.md`, guid `0x8d161dddbc05328a`).
Its vertex programs take `position`, `normal` and `Uv1_Uv2` (two coordinate pairs); its fragment
programs declare `ZoneEQ_Colour_A`, `B`, `C`, `ZoneEQ_BGColour_A`, `B`, `C` (vec3 each) and the
samplers `ZoneVisPalette_Blocky` and `ZoneVisPalette_Smooth`. Confidence 90 (read).

The vertices' coordinates (`Uv1_Uv2`, every circuit): `u` runs `0.002` to `0.07` (Altima, Capital
Reach `-6` to `8.5`) and `v` `0.002` to `0.998`, both pairs equal over the range and in every printed
vertex: `u` picks one of the first 18 texel columns, `v` a row. Confidence 85; not asserted vertex by
vertex.

## The fragment program (confidence 90)

Program #1 of the material (13 instructions), ambient-only; #3, #5 and #12 add the sun
(`max(N.L, 0) * sa14 + sa12` before the multiply):

```text
p0     = (texel0.w tests against c0.x)            ; the bar is lit here
fg     = ColA * texel0.x + ColB * texel0.y + ColC * texel0.z
bg     = BGA * texel1.x + BGB * texel1.y + BGC * texel1.z
colour = p0 ? fg : bg
colour = fog + f * (colour * ambient - fog)       ; then * c15.y
```

`texel0` is `ZoneVisPalette_Blocky` at the first pair, `texel1` `ZoneVisPalette_Smooth` at the
second. Both bind the one texture below, nearest and bilinear.

## The writer: `Zone_WriteEqualiserLookup` (`0x8104430c`), confidence 90

Called once a frame from the tail of `Zone_BuildGrowingPalettes` (`0x81044a4a`, which `Zone_UpdateStage`
`0x81044cfc` calls). It fills the 256 x 256 `U8U8U8U8` surface `0x816c70a0`
(`g_ZoneEqualiserLookup`, created at the end of `Zone_LoadGrowingTextures` `0x81043b1c` with sizes
`0x100, 0x100`). Memory row `255 - y` holds height `y`, so height 0 is the bottom of memory.

- **Level of column `x`** (0 to 255): `MusicAnalysis_GetHistoryRow(&g_MusicAnalysis, 0)[x]`, the newest
  row of the analyser ring (`canvas-music-wave.md`); `amp = trunc(level * 256)` while `x` is under
  the analyser's band count (`g_MusicAnalysis + 0xc`, 12 for every `.fft`, `0x818c3d64`). **No hold,
  no decay and no remap of bands to columns**: band `b` is column `b`.
- **With no `.fft` loaded** (`g_MusicAnalysis`'s first byte zero) `amp` is a libc call's low byte
  (`SceLibc_C0883865`, read as `rand() & 0xff`, confidence 70): noise, fresh each frame.
- **Lit**: `alpha = 255` where `y < amp`, else 0, for columns 0 to 15 only. Columns 12 to 15 therefore
  stay dark with a `.fft`. `g_ZoneEqDisplayMode` (`0x816c710c`) forces every bar lit (1) or none (2):
  it is the key `Debug.EQ Display Mode (0-Normal; 1-EQ Palette; 2-EQ BG Palette)` registered in
  `Environment_RegisterStageSchema`, which `ZoneMode2048.effectSettings` does not author (0).
- **Weights**, with `s = y / 255` and the stage's `mid` (`g_ZoneEqMidBand` `0x8151c738` for columns 0
  to 15, `g_ZoneEqBgMidBand` `0x8151c73c` for column 17; every other column is all zero):
  `s <= mid`: `C = 255 - trunc(255 s / mid)`, `B = trunc(255 s / mid)`, `A = 0`; `s > mid`:
  `B = 255 - trunc(255 (s - mid) / (1 - mid))`, `A = trunc(255 (s - mid) / (1 - mid))`, `C = 0`
  (each ratio clamped to 0 to 1). A texel's bytes are `B, G, R, A` in memory (the surface's
  swizzle, `zone-glow-bake.md`), so the weights land in `.z`, `.y`, `.x`: **A is the top colour, C the
  bottom**, which the effect table's own labels confirm (`EQ.Colour A (Top)`, `B (Middle)`,
  `C (Bottom)`). Column 17 carries no alpha, so it is never lit.

The two samplers are the surface as `0x816c70e4` (filter 0, nearest) and `0x816c70f8` (filter 1,
bilinear); address mode is the default, so the lookup repeats (Capital Reach's coordinates reach
`-6` and `8.5`). They reach the draw as engine parameter slots `0x3a` and `0x3b` (names at
`0x815090c4`, `0x815090dc`, registered in `Render_RegisterEngineParams` `0x8101d068`).

## Where the colours come from (confidence 85)

Slots `0x3c` to `0x41` are `ZoneEQ_Colour_A`, `B`, `C`, `ZoneEQ_BGColour_A`, `B`, `C`, filled by
`FUN_8101a56e` from getters (`0x81045f22`, `0x81045f44`, ..) that read the stage record at
`0x816c4778 + [0x816c6bac] * 0x2c8` (A at `+0xa8`, B at `+0xb8`). The index is the showing stage and
**there is no cross-fade**: the colours change when the stage does. Each stage authors all of them
(`EQ.Colour A (Top)` .. `EQ.BG Mid-Band Position (from 0-bottom to 1-top)`), unclamped (Colour A is `2`
or `3` on the bright stages). **Both mid-band heights are `0.5` on all thirteen stages**, so how the
current stage's value reaches the two globals was not traced (moot while the table is uniform).

## In this engine

**Wired**, native 2048 Zone races on the Vita lineage:

- `oag_tables::EffectSettings::zone_equaliser` reads the eight keys
  (`crates/tables/tests/effectsettings_ground_truth.rs`, `twok48_every_stage_authors_its_equaliser`);
- `oag_mesh` tags a `zonefc09_EQ_Gradient` vertex `ZONE_EQ_ALPHA` and carries `Uv1_Uv2` as written;
  `zone_equaliser` in `zone.wesl` evaluates the lookup where it is read (nearest for the bar, a
  four-tap bilinear for the background) instead of writing a texture, then takes the Zone surface's
  light (`colour * (ambient + sun * sat(N.L))`);
  `a_2048_equaliser_surface_lights_the_bar_and_leaves_the_background_above_it` pins the bar, the
  background above it, the strip and silence;
- `oag_raceplay`'s `ZoneGrade::equaliser_uniform` fills `mesh_render::Zone::eq` (11 vectors) each
  frame. **The per-frame cost is 176 bytes added to the scene uniform**, against the original's
  262,144-byte lookup write; not timed, below noise.

**Chosen, not measured: the levels.** The original lays the track's own `.fft` row (12 bands) and
noise where there is none. Ours feeds the 16 bands of the live analyser
(`oag_audio::spectrum`), which exists for HD's strip and runs on any music, a custom folder included;
it neither leaves columns 12 to 15 dark nor adds noise. Reading the sidecar in a race
(`oag_music::spectrum`, as the campaign map does) and the analyser's automatic gain
(`MusicAnalysis_Update`, confidence 60) are open.

Checked in the engine (Altima, `--mode zone`, `--dump-audio`, tick 2700 and 3300 against the same ticks
without the change): the bar-meter windows on the buildings change, the rest of the frame is
identical, and with the real analyser the bars' upper segments sit above the level (unlit
background) while a forced level of 1 lights them in the stage's bar colours.

## Other titles

- **HD/Fury**: checked, differs. HD's reaction is `zone_equaliser` and the visualiser strip, a
  different target with its own law (`docs/ghidra/functions/ps3-hdfury-eu/zone-equaliser.md`); not
  routed through this.
- **Omega**: checked, applies, not wired. `zonefc09_eq_gradient` and the `EQ.*` table ship (same
  census row, XML byte-identical). Omega's music is Wwise with no `.fft`, so if its writer is the
  same code it draws noise; the writer in `eboot.bin` was not read (open: Ghidra on Omega's
  executable, `docs/formats/omega-status.md`). The loader tags Vita models only.

## Renames

| Address | Name | Confidence |
| --- | --- | --- |
| `0x8104430c` | `Zone_WriteEqualiserLookup` | 90 |
| `0x816c70a0` | `g_ZoneEqualiserLookup` | 90 |
| `0x816c70e4` | `g_ZoneEqualiserBlockyTexture` | 85 |
| `0x816c70f8` | `g_ZoneEqualiserSmoothTexture` | 85 |
| `0x8151c738` | `g_ZoneEqMidBand` | 90 |
| `0x8151c73c` | `g_ZoneEqBgMidBand` | 90 |
| `0x816c710c` | `g_ZoneEqDisplayMode` | 85 |

Cross-references: `Zone_BuildGrowingPalettes` (`0x81044a4a`) and `Zone_LoadGrowingTextures`
(`0x81043b1c`) are named on [zone-paint.md](zone-paint.md); `MusicAnalysis_GetHistoryRow`
(`0x8125f66c`) and `g_MusicAnalysis` (`0x818c3d58`) on [canvas-music-wave.md](canvas-music-wave.md).
