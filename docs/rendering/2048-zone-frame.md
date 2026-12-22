# Wipeout 2048's Zone race as the original draws it (2026-12-11, `2048-zone-visuals`)

Vita3K v0.2.1 (4285-885f9168), EU v1.04, 960x544, hull shake patched out. The HD Campaign's Uplift Zone
cell on Vineta K (authored), and the same cell with its circuit name overwritten to `altima` (a native
circuit, a substituted event: [compare-page.md](../tools/compare-page.md), "Zone pairs: Wipeout 2048").
Driver: `scripts/vita-2048-zone-run.py` (its docstring has the command). The craft flies itself; its
shield health (`craft+0x5634`) is written to 100 every 0.2 s so the run goes past the crash near zone 7,
and a frame is taken every ~0.7 s, each in one `SIGSTOP` with the stage words read.

Boots: **Vineta K one** (to zone 13); **Altima two** (to zones 11 and 8) and a third that Retried to read
the race start. So every Vineta K reading below is from one boot; the stage ladder and the medal badge
were also seen on Altima. Frames and sample logs: `data/reference/2048-zone/`.

**2026-12-16:** a native circuit's road paint, outlines, hull light and Zone composite are read and drawn:
[2048-zone-growing.md](2048-zone-growing.md), [2048-zone-composite.md](2048-zone-composite.md). What this
page calls unread or open about them is settled there.

## Guest words

| Address | Read |
| --- | --- |
| `[0x8151f0ec]+0x634` | the shown stage |
| `[0x8151f0ec]+0x640`, `+0x644` | stayed `0` and `9999` in both runs |
| `0x816c6bac`, `0x8151c6f4`, `0x8151c6f8` | `Zone_UpdateStage`'s current, next, previous stage |

- **The stage follows HD's fourteen-record ladder** (confidence 85, two runs): `+0x634` read 2, 3, 4, 5, 6
  from zones 2, 3, 5, 7 and 12. That is `oag_2048::race::FALLBACK_ZONE_STAGES`. Ours pinned with
  `--zone-stage` to those values is pixel-identical (0 of 522,240) to ours unpinned on all five Vineta K
  pairs.
- **On Vineta K `Zone_UpdateStage`'s guarded block never ran** (confidence 80, one run): `0x816c6bac`
  held 0, next 1, previous -1 for the whole run while `+0x634` climbed. On Altima the three words
  followed `+0x634`.
- **Race start** (one boot, Altima, after a Retry): the words read stage 0 only while the loading card
  covers the race; the grid at zone 0 is already stage 1, and the HUD writes `SUB-VENOM` and `0`
  (`altima-race-start.png`). The `Start` stage's own look is therefore never on screen there.
- `+0x640`/`+0x644` never moved, so in an HD-campaign race the seventeen-record widget
  (`Hud_UpdateZoneSpeedClassWidget`, `0x81197d6c`) is not what writes `+0x634`
  ([zone-environment-fallback.md](../ghidra/functions/vita-2048-eu-v104/zone-environment-fallback.md));
  the values match `Hud_UpdateZoneSpeedClassText`'s `14 - i`
  ([zone-speed-class-text.md](../ghidra/functions/vita-2048-eu-v104/zone-speed-class-text.md)).
- **A native 2048 Zone event's ladder is not measured.** Every HD and Fury Zone cell races an
  HD-lineage circuit (`data/plugins/grids/grid_*.xml`), and the base campaign's Zone events are rank
  gated and were not reached.

## A stage change sweeps the world (confidence 75, Vineta K, two changes)

At the changes into zone 7 and zone 12 (`vineta-0115..0118`, `vineta-0240..0244`) the frames show a bright white front with the new palette behind it
and the old one ahead, gone within about two seconds. On Altima the two frames either side of a change
(0.7 s apart) showed no front: not observed there, not ruled out. This engine sets
`zone_transition: None` for 2048. `Zone_UpdateStage` fires the cue `ZONE_Wave` on a change
(`FUN_81263db8`).

## What ours draws (2026-12-11, `2048-zone-wire`)

Measured on the pairs above against Vita3K, whole-frame mean absolute difference (0-255) before and after
all of the rows below: Vineta K z3 56.5 to 47.7, z6 75.5 to 63.3, z8 74.1 to 48.8, z12 56.0 to 53.0, z2 50.7 to
52.1 (worse), dlc z5 58.3 to 59.4 (worse); Altima z0 38.2 to 37.4, z2 64.9 to 59.5, z5 51.3 to 48.8, z7 41.4 to 35.6.

- **The frame and the sweep are inherited from HD** (`oag_2048::race::ZONE_FRAME`,
  `oag_hd::race::ZONE_TRANSITION`; no 2048 writer read). Only the frame's `lit_by_stage_alone` moves 2048's
  picture (switching it off alone gives the "before" numbers on all six Vineta K pairs); the bloom values
  never reach it, since 2048 ends in its own `wo_*` chain. That one term is what helps z3, z6, z8 and what
  washes out the scenery on z2 and dlc z5, where 2048's own light is unread. Detonator takes neither
  (unmeasured; `ZoneFrame::detonator_arm` off).
- **2026-12-22: that one term now carries 2048's own light** on an HD circuit's Zone surfaces: half the
  stage ambient and no sun ([zone-surface-light.md](../ghidra/functions/vita-2048-eu-v104/zone-surface-light.md)).
  The z2 and dlc z5 washout above is gone.
- **The sweep live** (ours, `--ticks`, Vineta K into zone 2): a white front with the new palette behind it,
  gone within about 70 ticks. The original's is gone within about two seconds.
- **A native circuit's sky** is HD's gradient dome in the stage's `Sky.Horizon/Zenith Colour`, in place of
  `skycube.rcsmodel` and the sun flare (Zone race only).
- **The road and the scenery take two fogs** (confidence 60: two stages by pixel). `fc01_dummy` is drawn
  as `fogColour * (1 - visibility)`, black under the fog. Altima's hills read red at stage 5, that stage's
  `Environment Fog` `(87, 0, 0)`, while the road reads its `Track Fog` yellow. On a `trackZone` model the
  road is the shapes named `wohdtrack`, as in the original.
- **The badge** is `RaceMedalImage` with `callout/HD_{medal}_{difficulty}`, from the campaign cell's targets
  (`--campaign-cell` for a capture). **Zone 0** reads `SUB-VENOM` and `0`
  (`ZoneSpeedClasses::names_zone_zero`).

## The HD circuits' visualiser glow is 2048's own (2026-12-11, `2048-zone-re`)

On DLC1's Vineta K the road's Zone program scales the glow by `max(N.y, 0)`, not HD's
`saturate(N.y - 0.5)` (confidence 72), and reads a baked 256x256 target that no stage of the path
gamma-decodes (confidence 80): [zone-glow-bake.md](../ghidra/functions/vita-2048-eu-v104/zone-glow-bake.md).
Not wired: 2048 keeps HD's glow ([zone-glow-bake.md](../ghidra/functions/vita-2048-eu-v104/zone-glow-bake.md),
"In this engine").

## The original's own levels do not settle the law (2026-12-11, `zone-band-capture`)

`scripts/vita-2048-zone-run.py` now reads, in the same stop as each frame, the sixteen held levels
(`0x8151c0a8`), the raw ones (`0x8151c0e8`), the gain (`0x8151c064`, 1.0 throughout), the palette textures
and the art stage (`0x8151c04c`); `vita-2048-pair.py --zone-from` hands the sample's levels to ours as
`--zone-bands`/`--zone-bands-raw`. Vita3K, HD Campaign Vineta K Zone, four boots that reached the race.
Metric: mean of the three channels in box `(250,420,170,124)`, alpha off. "main" is HD's law
(`saturate(N.y - 0.5)`, sRGB strip), "read" is `max(N.y, 0)` on a linear strip (commit `8cc0b25a1`).
Ours is posed on the original's hull matrix with its own chase camera at tick 0.

The stored compare pairs carry no levels, so they draw no glow and do not move with the law.

**Settled since (2026-12-22): the frames' strip is not the levels'.** The emulator draws the road from
three old palettes, so a frame cannot be scored with its own levels, and the "missing" 23 grey at zero level is that
old strip. Scored by ratio instead, the frames back the read law, which is wired:
[zone-glow-bake.md](../ghidra/functions/vita-2048-eu-v104/zone-glow-bake.md), "The law on the frames" and
"The emulator holds old palettes". What follows is the measurement as taken.

**The stored z8 pair pose (original 68.6)** with the 16 stage-5 level sets captured, two boots:

| Law | min | median | mean | max | within 10 of 68.6 |
| --- | --- | --- | --- | --- | --- |
| main | 11.6 | 14.6 | 16.1 | 26.8 | 0 of 16 |
| read | 12.7 | 52.3 | 59.9 | 139.5 | 0 of 16 |

**Each frame with its own levels** (stages 4 and 5, 20 frames, two boots):

| Law | mean signed error | mean absolute error | within 10 grey |
| --- | --- | --- | --- |
| main | -26.2 | 27.3 | 4 of 20 |
| read | +9.7 | 31.4 | 5 of 20 |

**The control says why neither can be chosen.** In one boot the held levels fell to zero and stayed
there. On seven such frames (stages 4 and 5, palettes all zero, so no glow in either engine) the
original's box averages 33 and ours 10: signed error -22.9, none within 10. The median and a road-only box
(`x 250..360`, clear of the hull and the speed streaks) give the same gap. The read law's smaller signed
error is that missing term being made up by the glow, not support for it.

**The glow lands in the wrong place.** At stage 5 ours lights yellow-green bar cells on the near road
under both laws; the original's road shows none (yellow-green pixels in rows 272 down, 16 stage-5 frames, two
boots: original 0 to 618, ours up to 30,000), only grey and white cells (confidence 85). The original does
draw yellow-green bars, on scenery overhead (one frame, zone 9).

- The strip's RGB is ours' ([zone-glow-bake.md](../ghidra/functions/vita-2048-eu-v104/zone-glow-bake.md),
  "Read live").
- The original's art stage word `0x8151c04c` follows the shown stage (3, 4, 5, the previous one below;
  confidence 90, one boot), and ours binds `zoneModeTrack<stage>`. `zoneModeTrack5`'s alpha is 73 % smooth
  slots (bands 3 and 8) and 23 % bar addresses spread over all sixteen bands, so a road that samples it
  does reach the bar tint.
- Both fifteen-entry arrays hold the Track art: the bake's `0x815d2d48` is a point-filtered copy of the
  binder's `0x815d2d0c`.

**Level size.** The original's held levels over all non-zero stops: mean 0.36, median 0.36, p90 0.61,
max 1.0. Ours' analyser over 3,000 ticks of `--dump-audio` (a different song): mean 0.26, median 0.18,
p90 0.70, pinned at 1.0 on 2.5 % of the band values after the music starts. The sizes are alike; the shape differs.

**Open:** the held levels went to exactly zero and stayed there in two of the four boots (from about 131 s
and 35 s into the sampling; observed, confidence 85). The cause is not read.

## The Zone hull is white in the original and dark in ours: cause unread (2026-12-11, `2048-zone-re`)

On `zone-vineta-k-z8` the hull box `(380,270,200,200)` is mean grey 123 in the original and 39 in ours. What is
known:

- **The art is white.** The Feisar Zone livery (`hdships/Zone/Zoneship_Faisar/`, which ours' livery rewrite
  binds: `zoneship_faisar replaces zoneship_zone on 5 texture request(s)`) has `Zone_TP_1024.gxt` mean RGB
  `(87, 87, 82)` over the whole sheet, its body panels near white, and `Team.gxt` `(217, 217, 218)`.
- **The body program is the ordinary ship law.** `ZoneShip01.rcsmaterial` (patch `data2.psarc`) program #12,
  disassembled with `scripts/vita-usse.py`, is the diffuse times the six-axis `ibl` ambient scaled by
  `probeOffsetAndDiffuse`, plus the sun `N.L`, plus a paraboloid reflection by `Refbrightness`: no Zone
  parameter. So the white comes from what the frame binds to `ibl`, `probeOffsetAndDiffuse` (param id `0x6b`)
  and `liveLighting0*` in a Zone race, not from the material.
- **HD's hull probe tint is not it.** Rendering z8 with `hull_probe_tint_scale: None` on 2048 moves no pixel
  (mean grey 48.54 either way).

**This event loads the circuit's ordinary probes (2026-12-11, `zone-band-capture`, four boots).** On the
HD Campaign's Vineta K Zone, `g_light_probes` (`0x8151c580`) exists, `+0x1c` is 750, the node count of
DLC1's `Vineta_K/track.probes` (834,016 bytes, `16 + 750 * 1112`), slot 0 alone is in use, and its cube
holds light (confidence 92; RGB mean 0.31 over every stop; one stop at `(606, -119, 467)`: `+X .122,.249,.290`,
`-X .076,.157,.197`, `ibl2 .055,.097,.114`, `-Y .132,.278,.331`, `+Z .098,.195,.227`, `-Z .092,.205,.237`).
That fits `FUN_8100188e`'s gate: the loader's stray-`k` `trackZonek%s.probes` path is for other
races, and what a native Zone race loads is neither confirmed nor refuted. Which `ibl` the hull draw binds was not read.

Next step: find the writer of the `ibl` block and of `0x6b` for the craft's draw (the binder `FUN_813b53f8` is
where ids `0x34`..`0x39` are bound; scan it and its twin `FUN_813b289c` for `0x6b`), then whether Zone mode
replaces the circuit's probe. A live read of the six `ibl` vectors on the hull draw in Vita3K settles it
without the static trace.

## A native circuit's colours are the stage table's (`altima/ZoneMode2048.effectSettings`)

| Seen | Stage, zone | Original | Authored key |
| --- | --- | --- | --- |
| far road | 2, zone 2 | `(35..47, 240, 206..217)` | `Fog.Track Fog Colour` = `(1, 240, 255)`, density 0.010 |
| far road | 5, zone 7 | `(255, 224, 121)` | `Fog.Track Fog Colour` = `(254, 255, 137)`, density 0.010 |
| mid road | 2, zone 2 | `(180, 255, 64)` | `Track Paint.Primary Colour` = `(212, 255, 41)` |
| outline on hull and scenery edges | 2, zone 2 | red | `Edge Colour` = `(0.816, 0, 0)` |
| outline on hull and scenery edges | 5, zone 7 | amber | `Edge Colour` = `(0.659, 0.494, 0)` |
| sky | 2, zone 2 | `(188, 189, 187)`, flat | `Sky.Horizon Colour` = `(174, 192, 194)` |

- **The far road is the stage's Track fog** (confidence 70: two stages by pixel, stage 2's cyan again
  on the second boot; no shader or binding read). Ours draws it so (above).
- **The near and mid road is `Track Paint`**: [2048-zone-growing.md](2048-zone-growing.md).
- **Edges are outlined in the stage's `Edge Colour`**, panel lines and decals on the hull included
  (confidence 80 for the key, two stages on two boots), by
  [the composite](2048-zone-composite.md). HD's
  tables author none and Vineta K shows no outline.
- The sky is a flat stage colour with no cloud, sun or flare (confidence 65: stage 5's reading,
  `(21..23, 36..42, 38)`, does not match its keys and may be fogged scenery).

## The Zone medal badge is the cell's zone targets (confidence 85, two runs)

The HD cell authors `EasyBronze`, `EasySilver`, `EasyGold` targets 8, 9, 10. The badge top right appears
bronze at zone 8, turns silver at 9 and gold at 10, on both circuits. The widget is `RaceMedalImage`,
96x96 centred on `(900, 55)` (`data/xml/2048_hud/HUD_medals_HD.xml`, included by `Zone_HUD_HD.xml`).

## Omega

- The live levels, palette and probe reads above: **not checkable**, shadPS4 gives no memory readout.

- `ZoneMode2048.effectSettings` and `trackZone.rcsmodel` under `Data/environments2048/` (the stage sky, the
  Track fog, the road namespaces): **checked, applies, not wired** (`zone_palette: None`, and the `trackZone`
  model is passed over).
- The frame and the sweep: **checked, applies, not wired**. Omega's HD-lineage circuits take HD's table,
  so the same `Title` data would reach them. On the one original frame held (Vineta K zone 5, the
  `wipeout_pc` port, stage pinned) setting both moves ours away, whole-frame RMSE 0.360 to 0.388; that frame
  cannot settle it, since ours' palette is already wrong there (purple road against green).
- The badge: **checked, applies, not wired** (`zone_hud.xml` authors one widget per medal,
  `ZoneGoldMedal`/`Silver`/`Bronze`, which `ZoneMedalBadge`'s one `<Image>` does not describe).
- Zone 0's class and counter: **checked, applies, not wired**: same class table, the walker's zone gate
  (`FUN_0126b030`) unread.
- `hdships/zone` with `DG_zonelights1.rcsmaterial`: **checked, applies, not wired**.
- The edge outline: **checked, applies, not wired** (confidence 55: one stored original frame of Capital
  Reach in Zone shows pink edges round the windows); its program is recompiled and unread.
