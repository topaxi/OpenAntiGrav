# 2048's sprite flare: its own fade law, its own tuning file

Read 2026-12-14 (lane `2048-rival-engine-glow`), statically, from `/2048/eboot-vita-2048-eu-v104.elf` (EU v1.04) and the
base package's `data.psarc`. The flame geometry and the engine light are on [engine-light.md](engine-light.md) and
[hull-colour.md](hull-colour.md). This page is the camera-facing sprite, the red glow the original draws on the
opponents ahead on the grid. HD's sprite is a different law
([engine-trail.md](../ps3-hdfury-eu/engine-trail.md), "Ninth session"); 2048 had been given HD's by lineage, which drew
nothing past 30 units.

## Functions

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x812700d4` | `EngineFlare_Construct` | 85 | Stores vtable `0x81514e48`, the source tag `System/Render/EngineFlare_Importer.cpp`, zeroes `+0x100`/`+0x104`, and registers a `g_VisQuery` slot (`+0x1a8`, size 1.0). |
| `0x81270228` | `EngineFlare_Init` | 80 | Loads `data/Tex/EngineFlare/Engine_Flare_Rich.gxt` into the batch at `+0x1a4`; initialises the four vertices' UVs. |
| `0x8127143c` | `EngineFlare_Update` | 80 | Vtable slot. Advances the time `+0x100`, the thrust blend, the alpha walk `+0x198` toward `+0x19c` once per 60 Hz substep at the chase speed `+0x4ac`, and moves the visibility-query centre to `flare - 0.75 * node Z`. |
| `0x81271e94` | `EngineFlare_DrawSprite` | 90 | Vtable slot (`0x81271e95` at `0x81514e48`). Reads every `Enable Flare Sprite` setting, builds four vertices `pos +- 4*half*right +- half*up`, submits through the batcher with the colour `0xffffff | alpha << 24`. Disassembled in full. |
| `0x81299d98` | `ShipEffectsTweaks_Construct` | 90 | Registers 41 `Ship Effects.Engine Trails.*` settings into an object of `0x4c4` bytes and names the file `app/psp2/data/Ships/ShipEffectsTweaks.txt`. |
| `0x815249a0` | `g_ShipEffectsTweaks` (data) | 88 | Written once, by `FUN_8102becc`, with the object above; every reader of the flare settings goes through it. |

The registered offsets (names from the registration strings): `+0x47c` Flare Radius, `+0x480` Flare Radius Min, `+0x484`
Start Dist, `+0x488` Fade In Dist, `+0x48c` Range, `+0x490` Fade Out Dist, `+0x494` Max Radius Jitter, `+0x498` Max
Chromatic Dispersion, `+0x49c` Enable Flare Sprite, `+0x4a0` Slow Alpha Noise Timer, `+0x4a4`/`+0x4a8` Min/Max,
`+0x4ac` Chase Speed, `+0x4b0` Opacity Max, `+0x4b4` Occluder Radius, `+0x4b8` Size Clamp, `+0x4bc` Depth Bias.

## The draw (`0x81271e94`)

```text
return unless ship+0x5638 not in {4, 5, 6} and Enable Flare Sprite
occlusion = VisQuery_GetRatio(flare+0x1a8); return if <= 0.1            (skipped when FUN_81021ef6 or FUN_81022d48
                                                                         is non-zero; what they test is not read)
show = ship+0x5578                                                      ; the AI flag, 0 on the player
if a camera is active on this ship:   show = mode not in {2, 6, 7, 9, 12}   ; camera+0x3c
full_walk = camera mode 3 or 4
return unless show
facing = dot(normalize(camera row 2), -normalize(flare node row 2)); return unless facing > 0
d = |node position - camera position| * view_scale[view] - Start
window = d / FadeIn                                clamped 0..1         if d < FadeIn
         1                                                              if FadeIn <= d <= FadeIn + Range
         1 - (d - FadeIn - Range) / FadeOut        clamped 0..1         past that
walk   = alpha walk (+0x198), or 1.0 when full_walk
ramp   = clamp((time - +0x104) * 5, 0, 1)                               ; +0x104 is zeroed at construction, no other writer found
alpha  = min(walk * occlusion * window * facing * ramp, Opacity Max)    ; return unless > 0
half   = Radius Min + jitter * Max Radius Jitter + Radius * clamp(alpha, 0, 1)     ; jitter = flare+0x248.w
corners = position +- 4 * half * camera right +- half * camera up
if the quad's screen width in NDC > Size Clamp: scale it to Size Clamp
colour = 0xffffff with alpha byte 255 * alpha
submit(dispersion = (1 - facing) * Max Chromatic Dispersion, the Engine_Flare_Rich texture, 4 vertices)
```

**What raises it: distance and view angle, not thrust or speed.** There is no throttle, speed or boost term, so an idle
craft on the grid shows it as much as a moving one. `Flare Highlight Power` (`+0x470`) is registered and authored 32 but
**never loaded by this draw** (the disassembly reads `+0x47c` to `+0x4b8` only), so the view term is linear, not HD's
`cos^32`.

`view_scale` is `0x818af200[view]`, written each frame by the view update (`FUN_8121076a`) as `tan(fov / 2) / tan(32.5
degrees)` of the camera that frame (`FUN_812116d8` stores `tanf(0.5672)` at `0x818af298`), confidence 70 for the fov
argument. At a 65-degree field of view it is 1.

## The tuning file: which copy, and what it says

`data.psarc` ships two: `data/art/published/Ships/ShipEffectsTweaks.txt` and `.../hdships/ShipEffectsTweaks.txt`. The
executable holds one path, `app/psp2/data/Ships/ShipEffectsTweaks.txt` (and the psarc spelling beside it), and one
global, so **the `Ships` copy drives every craft**, HD-derived ones included (confidence 82; that the `hdships` copy is
never read rests on there being no second path string). This matters: the `hdships` copy says `Enable Flare Sprite` = 0.
The HD-lineage grid frames below show the glow on HD craft, which the `hdships` copy could not have drawn.

| Setting | `Ships` (used) | `hdships` |
| --- | ---: | ---: |
| Radius / Radius Min | 3 / 2 | same |
| Start Dist / Fade In / Range / Fade Out | 12 / 20 / 100 / 120 | 8 / 35 / 300 / 150 |
| Max Radius Jitter / Chromatic Dispersion | 0.5 / 0.3 | 0.5 / 0.25 |
| Enable Flare Sprite | 1 | 0 |
| Slow Alpha Noise Timer / Min / Max / Chase | 10 / 0.7 / 1.0 / 0.1 | same |
| Opacity Max / Occluder Radius / Size Clamp / Depth Bias | 0.75 / 1.2 / 0.55 / -0.46 | 0.55 / - / 0.4 / - |

So the sprite is at full window from 32 to 132 units and gone at 252, against HD's 15 to 30.

## Sprite, not light

`Engine_Flare_Rich.gxt` (512 x 128, base package) is a white core in a red-orange ring with a long blue horizontal
streak. That is the shape and colour on the opponents in the original grid frames of `2048-vita/moa-therma` and
`sol-2` (HD-lineage craft) and `empire-climb` (native 2048 craft): a red-orange core with a faint horizontal blue
streak. The engine light ([engine-light.md](engine-light.md)) lights the road and hull from `(3, 0.5, 0.1)` and draws no
quad, so it cannot produce a streak.

## The visibility query read live (Vita3K, Mall, 2026-12-14)

Two boots of the Mall grid (campaign event 2), the query object behind `g_VisQuery` (`*0x815249a8`, twelve `0x38`-byte
slots, ratio at `+0x30`) read after every burst grab (`vita-2048-pair.py --ram-read 'vq=[0x815249a8]+0x0:hex672'`).
Slots 1 to 8 are the eight flares: their centres match ours' engine-flare locators moved `0.75` units along the node
(within 0.05 units across), and their size is the authored `Flare Occluder Radius` 1.2. The **ratios are not 1**: at the
grid frame of the two boots, by rival from 126 units to the player's own at 6: 0.59, 0.20, 0.61 and 1.00, 0.26, 0.60,
0.59 and 1.00, 0.97, 1.00. So the alpha of a rival partly hidden behind its own hull or a neighbour is multiplied down to
a fifth in the original; ours multiplies by 1 (chosen: no query on this path).

**One gap stays open.** The centre rival straight ahead (46 units) shows the glow in some grabs and none in others of the
same boot, while its ratio reads 1.00 in one boot (grabs 5 to 30 off, on from 31) and 0.6 in the other (on from grab 12).
The stored `2048-vita/mall` frame is an off grab, so ours draws a glow there that it does not. Neither the ratio nor any
term of the law above accounts for it. The flare objects themselves were not found by a scan for their vtable word, so
their alpha at `+0x190` is unread.

## Not read

- The `Ships`-copy claim has no live memory read; a Vita3K read of `g_ShipEffectsTweaks+0x47c..+0x4bc` would settle it.
- Whether a RAM patch over the submit at `0x8127260c` removes the glow: the A/B that would take this past static reading.
- The batch's fragment program (class 6 of the quad batcher): whether it squares the texel the way `LensFlare_fp` does
  ([lens-flare.md](lens-flare.md)).
- Which camera modes are which. The draw hides the followed craft only in modes {2, 6, 7, 9, 12} and shows it in every
  other; the AI flag only hides non-followed human craft. Ours always skips the followed craft (chosen). In a chase view
  its window is 0 below 12 units either way; finish, replay and photo cameras could differ.
- Whether the camera rows (`FUN_81018768`) are unit: ours keeps HD's 0.75 craft scale on the half-height (chosen).
- `flare+0x248.w`'s range (the radius jitter); ours draws 0..1 as HD's.

## What ours does, and the pairs (2026-12-14)

`Title::flare`'s `sprite_law` is `Window` on 2048 (`crates/raceplay/src/load/flare_sprite.rs`) and `Falloff`
on HD and Omega; `oag_fx::exhaust::hd::SpriteTuning` reads the constants off the disc. Pinned by
`vita_2048_sprite_flare_ground_truth` and the window-law unit tests; reverting 2048 to `Falloff` turns the first red.
Not implemented: the chromatic dispersion and the depth bias. The occlusion ratio and the 0.2 s ramp are below.
`Flare Size Clamp` is drawn (the bottom edge's NDC length, `0x812724c6`..`0x8127265e`).

Sixteen race pairs re-rendered on a copy of the set, main against this change, mean grey: fourteen fall (by up to
0.21, `tech-de-ra` 12.72 to 12.57), `empire-climb` rises 0.03 and `mall` 0.10 (the open centre glow). The `flares`
column of the ranked thread (the original brighter by 50 or more at x0-720 y140-245, the other boxes excluded) is below
0.2 on 9 of the 13 HD-lineage pairs and `mall`'s set (`talons-junction` 0.11 to 0.02, `moa-therma` 0.23 to 0.11):
`amphiseum` 0.21 and `ubermall` 0.20 sit on the line, `dlc-vineta-k` 0.98, its speed pad 0.75 and `mall` 1.02 are
dominated by other bright differences in the same box. Before the size clamp the far-left rival box ran 9 to 11 grey
bright; with it the rival boxes are at or below main.

## The visibility ratio and the ramp (2026-12-16, lane `2048-flare-occlusion`)

**Why the glow looked static.** `alpha = min(walk * window * facing, 0.75)`: the walk is 0.7 to 1.0 and a rival inside
the window and roughly facing the camera multiplies by about 1, so the product sat on `Opacity Max` for most of the walk
and the noise never showed. On the Mall grid (tick 178 to 298, rival 3 at 106 units, rival 4 at 84, rival 6 at 43) the
old alpha was 0.75 on 37 of 39 readings (the other two 0.72 and 0.73). The walk itself advanced every tick (it never
reset); the clamp hid it. With the query's ratio in the product the value drops below the ceiling and moves.

| Mall grid, rival 4 (84 units) | tick 178 | 198 | 218 | 238 | 258 | 278 | 288 | 298 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| old alpha, `min(base, 0.75)` | 0.75 | 0.75 | 0.75 | 0.75 | 0.75 | 0.75 | 0.75 | 0.75 |
| ratio read | 0.61 | 0.66 | 0.63 | 0.64 | 0.63 | 0.64 | 0.52 | 0.41 |
| new alpha, `min(base * ratio, 0.75)` | 0.53 | 0.51 | 0.54 | 0.56 | 0.55 | 0.57 | 0.48 | 0.39 |

**How the ratio is found.** The sun flare's occlusion pass (`oag_fx::sun_flare`, shader `sun_occlusion.wesl`) writes one
texel per craft slot next to the sun's, in the same pass, on the frame it is drawn: the share of a 32 x 32 grid over a
disc whose depth passes `probe depth <= scene depth` (samples off the frame fail). The disc is the authored
`Flare Occluder Radius` 1.2 (radius 0.6, as the sun's disc takes `size / 2`) at the flare moved 0.75 world units back
along the node, projected like the sun's probe. Nothing is read back to the CPU and nothing waits for the GPU. 2048's
sprite quads leave the shared mesh pass for the sun flare's pass over the resolved scene, depth-tested there against the
same depth (less, no write): `sun_flare.wesl` takes `alpha = min(base * ratio, Opacity Max)`, draws nothing at a ratio
of 0.1 or less, then sizes the quad by `Radius Min + jitter * Max Radius Jitter + Radius * alpha` and the `Flare Size
Clamp`. The CPU hands over `base = walk * window * facing * ramp` (`Sprite::base_alpha`), the jitter and the constants;
every other title keeps its law and its path (the HD grid shots are 0 changed pixels, `anulpha-pass` and
`chenghou-project`). A circuit that clears `Use Lens Flare` still gets the pipeline, with no sun quads.
The ramp is `clamp(age * 5, 0, 1)` with the age in seconds since the race loaded (`+0x104` is never written).

**Ratios on the Mall grid, ours beside the original's live reads** (tick 178; ours read back from the occlusion target
with a throwaway debug copy, not kept):

| rival, distance | ours | original boot 1 | original boot 2 |
| --- | ---: | ---: | ---: |
| 146 | 1.00 | - | - |
| 125 | 0.51 | 0.59 (at 126) | 0.26 |
| 106 | 0.87 | 0.20 | 0.60 |
| 84 | 0.61 | 0.61 | 0.59 |
| 67 | 0.90 | - | - |
| 43 | 1.00 | - | 0.97 |
| 31 | 1.00 | - | 1.00 |

The original's two boots disagree with each other by as much as with ours (0.20 against 0.60 for the same slot), the
grid poses differ, and the original reads a hardware occlusion query that counts raster samples, ours a 32 x 32 grid of
depth probes. The pattern holds: the far rivals are partly hidden, the near ones whole. No constant was fitted.

**What did not move.** The sixteen pairs re-rendered on a copy, main against this change: 0 to 0.2 grey lower in mean
(`mall` 17.20 to 17.19, `empire-climb` 13.42 to 13.41), a few hundred pixels changed on each. The `flares` column
(theirs brighter by 50 or more, x0-720 y140-245, as a share of the box) moves by 0.00 to +0.08 points on every pair: our
glows are slightly dimmer where the original's are brighter, so the column does not close. The remaining gap at the
grid is the long streak across the road: on `mall` the original's line is a dim red (mean red 114 on the line row, 34
over the row six pixels above) and ours a saturated red-orange (160 and 104), about three times the excess with the same
sprite positions and widths. The ratio does not account for it: ours multiplies the same alpha to the same ceiling in
both. Open and unmeasured on this page: whether the batcher's fragment program squares the texel as `LensFlare_fp` does
(see "Not read"), the chromatic dispersion, and the depth bias.

## Cross-title


- **Omega: checked, applies, not wired.** The pipeline is shared (`oag_fx::sun_flare`), so a title that gets the `Window` law
  and a tweaks file with `Flare Occluder Radius` gets the ratio with no new code. Its executable registers the same `Flare Start Dist` and `Fade In Dist`
  settings and names two tuning files (`app/data/ShipEffectsTweaks/ShipEffectsTweaks_HDFURY.txt` and `..._2048.txt`);
  which craft reads which, and Omega's own draw function, are unread, so ours keeps HD's law there.
- **HD: different law** (fade out 15 to 30, `cos^32`), measured.
