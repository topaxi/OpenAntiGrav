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
Not implemented: the occlusion ratio, the chromatic dispersion, the 0.2 s ramp from `+0x104`, and the depth bias.
`Flare Size Clamp` is drawn (the bottom edge's NDC length, `0x812724c6`..`0x8127265e`).

Sixteen race pairs re-rendered on a copy of the set, main against this change, mean grey: fourteen fall (by up to
0.21, `tech-de-ra` 12.72 to 12.57), `empire-climb` rises 0.03 and `mall` 0.10 (the open centre glow). The `flares`
column of the ranked thread (the original brighter by 50 or more at x0-720 y140-245, the other boxes excluded) is below
0.2 on 9 of the 13 HD-lineage pairs and `mall`'s set (`talons-junction` 0.11 to 0.02, `moa-therma` 0.23 to 0.11):
`amphiseum` 0.21 and `ubermall` 0.20 sit on the line, `dlc-vineta-k` 0.98, its speed pad 0.75 and `mall` 1.02 are
dominated by other bright differences in the same box. Before the size clamp the far-left rival box ran 9 to 11 grey
bright; with it the rival boxes are at or below main.

## Cross-title

- **Omega: checked, applies, not wired.** Its executable registers the same `Flare Start Dist` and `Fade In Dist`
  settings and names two tuning files (`app/data/ShipEffectsTweaks/ShipEffectsTweaks_HDFURY.txt` and `..._2048.txt`);
  which craft reads which, and Omega's own draw function, are unread, so ours keeps HD's law there.
- **HD: different law** (fade out 15 to 30, `cos^32`), measured.
