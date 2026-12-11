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
  on the second boot; no shader or binding read). Ours binds the circuit's own fog colour to `fc01_dummy` once at load
  ([2048-material-params.md](../formats/2048-material-params.md), "The Zone surface"), and parses no
  2048 `Fog.Track Fog Colour` (`TRACK_FOG_COLOUR_2048` is declared and unused).
- **The near and mid road is not that fog**: it is yellow-green at stage 2, where `fc01_dummy` alone
  would give black near. What paints it is unread.
- **Edges are outlined in the stage's `Edge Colour`**, panel lines and decals on the hull included
  (confidence 80 for the key, two stages on two boots; the pass is unread). Ours has no consumer of the key. HD's
  tables author none and Vineta K shows no outline.
- The sky is a flat stage colour with no cloud, sun or flare (confidence 65: stage 5's reading,
  `(21..23, 36..42, 38)`, does not match its keys and may be fogged scenery).

## The Zone medal badge is the cell's zone targets (confidence 85, two runs)

The HD cell authors `EasyBronze`, `EasySilver`, `EasyGold` targets 8, 9, 10. The badge top right appears
bronze at zone 8, turns silver at 9 and gold at 10, on both circuits. The widget is `RaceMedalImage`,
96x96 centred on `(900, 55)` (`data/xml/2048_hud/HUD_medals_HD.xml`, included by `Zone_HUD_HD.xml`).

## Omega

- `ZoneMode2048.effectSettings` and `trackZone.rcsmodel` under `Data/environments2048/`: **checked,
  applies, not wired** (`zone_palette: None`).
- `HUD_medals.xml` (2048 HUD) and `zone_hud.xml`'s `ZoneGoldMedal`/`Silver`/`Bronze`: **checked,
  applies, not wired**.
- `hdships/zone` with `DG_zonelights1.rcsmaterial`: **checked, applies, not wired**.
- The sweep and an HD-style Zone frame: **checked, applies, not wired** (`zone_transition`,
  `zone_frame` are `None`); which program Omega runs is unread.
- The edge outline: **checked, applies, not wired** (confidence 55: one stored original frame of Capital
  Reach in Zone shows pink edges round the windows); the pass is unread.
