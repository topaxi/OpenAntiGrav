# Where Omega puts its craft on the grid (2026-12-26)

Read in the 1.07 patch executable (image base `0x01000000`) and compared with the eight craft of all 22 forward
circuits on the native port of it. Addresses are 1.07's unless a row says "base". What keeps the craft there until
the green light is [grid-hold.md](grid-hold.md).

## Names

| 1.07 | Base | Name | Confidence | Evidence |
| --- | --- | --- | ---: | --- |
| `0x012a9b90` | `0x01296070` | `Race_PlaceGrid` | 95 | looks up `start position 8` and `start position 1`, walks eight slots, drops each by a ray, writes the ship's spawn pose at `ship+0x6e30`; 176 slot poses agree. Pulse's `Race_ComputeGridLayout` and the loop that places its result are one function here. The base twin makes the same calls in the same order |
| `0x013b0a80` | `0x0137fe00` | `AiTrack_LocatePosition` | 88 | called on the node and after every step, before each projection; the twin sits in the same call slots of the base's `Race_PlaceGrid` |
| `0x013b1880` | `0x01380fc0` | `AiTrack_ProjectPosition` | 92 | the four-point window, its junction steps and the record; every branch of the window read; same call slots |

## The walk

It is Pulse's `Race_ComputeGridLayout` ([grid.md](../psp-pulse-usa/grid.md), "The grid walk, read to the end")
constant for constant: the authored node is located on the racing line, each slot is the midpoint of the road's two
edges moved `10.0` to alternating sides, the step to the next slot is `19.8` along the located tangent, and the
heading is the sum of the two edges' chords over the next 20 units. The record's blend is a whole sixth, as on 2048.
All 22 circuits author one node, `start_position_1`, so the branch that reads a node per slot does not run.

### The window crosses a junction

`AiTrack_ProjectPosition` steps a cursor **two points on and then three back** from the control point the locate found,
and moves the four-point window one place back when the point behind is nearer than the point ahead (`0x013b1bfb`):

- On from a path's last point goes to the first point of the junction's **first** way on (`junction+0x8`). The second
  (`+0xc`) is taken only by a caller that names a path to avoid, and the grid passes `-1`.
- Back from a path's first point goes to the last point of the junction's first way in (`junction+0x0`).
- With no path there the cursor stays.

Where a node or a slot stands at a path's end this decides the grid. Anulpha Pass's node lies between two paths: a
window clamped to one path puts all eight craft 3.15 units too far forward.

### The drop

The slot is raised `2.0` along the located record's own up axis (`pos - 2 * down`), and a ray runs **straight down**
`20.0` from there (`FUN_01264940`). On a hit the craft stands `2.2` above it, at the raised slot's x and z; with no
hit it keeps the raised height. On a level road this is the same as a drop along the road's axis. On Sol's 13 degree
bank the two are 0.49 units apart across and 0.18 up.

## Against the original

A Single Race a circuit, the eight ships' spawn poses read from memory during the countdown. Ours is the pose
`Race::start` leaves. Worst of the eight slots, before and after this page:

| Circuit | xz before | after | heading before | after |
| --- | ---: | ---: | ---: | ---: |
| Vineta K | 1.11 | 0.000 | 0.72 | 0.000 |
| Anulpha Pass | 2.99 | 0.000 | 0.38 | 0.000 |
| Moa Therma | 1.25 | 0.000 | 0.97 | 0.000 |
| Chenghou Project | 0.94 | 0.000 | 0.69 | 0.000 |
| Metropia | 2.07 | 0.000 | 0.66 | 0.000 |
| Sebenco Climb | 1.53 | 0.000 | 0.66 | 0.000 |
| Ubermall | 1.93 | 0.000 | 0.56 | 0.000 |
| Sol 2 | 1.82 | 0.000 | 0.69 | 0.000 |
| Modesto Heights | 1.26 | 0.000 | 0.76 | 0.000 |
| The Amphiseum | not taken | 0.000 | not taken | 0.000 |
| Talon's Junction | 0.63 | 0.000 | 0.35 | 0.000 |
| Tech De Ra | 0.79 | 0.000 | 0.04 | 0.000 |
| Altima | 1.49 | 0.000 | 1.26 | 0.000 |
| Arena | 8.16 | 0.002 | 0.27 | 0.000 |
| Capital Reach | 0.67 | 0.001 | 28.78 | 0.002 |
| Downtown | 1.86 | 0.001 | 0.21 | 0.002 |
| Queens Mall | 1.15 | 0.000 | 0.35 | 0.000 |
| Metro Park | 1.96 | 0.001 | 3.51 | 0.001 |
| Sol | 5.45 | 0.000 | 1.05 | 0.005 |
| Square | 0.91 | **0.097** | 0.34 | **0.278** |
| Subway | 1.88 | 0.000 | 0.95 | 0.001 |
| Empire Climb | 4.51 | 0.000 | 2.07 | 0.000 |

Units and degrees. Heights agree to 0.0005 everywhere, where they were 0.05 low. **Square's two front slots are the one
residual**: slot 2 stands right and faces 0.28 degrees off, slot 1 is 0.10 to the side and 0.27 degrees off the other
way. Slots 3 to 8 are exact, the player's among them. The cause was not looked for; the line forks under those two, so the
locate's choice of path is the first place to look.

**In the picture.** The 22 comparison pairs on the grid, same build but for this page, feature-matched at 1920: the scenery round the vanishing
point was 62 px off on Metro Park, 31 on Empire Climb, 15 on Altima and Moa Therma and too far off to match on Capital Reach, and is now
within 1 px on every one. All 22 score better: mean grey, summed, 709 to 497 (Capital Reach 47.3 to 15.8). What is left, a shift of the right wall's pattern alone on four circuits, is not the pose.

## The backwards step

It belongs to a Zone location, not to a reversed circuit (confidence 90, static). `Race_PlaceGrid` reads the current location's
type word, `[0x020128f8] + 0x254` (`0x012aa219`), and leaves the forward step when bit `0x20` is set or
`word & 0x1c == 4`. The branch (`0x012ab6d6`) then goes by the mode word (`0x0201280c`):

| Mode | Step along the road | Offset to the side | Slot order |
| --- | ---: | ---: | --- |
| 6 (Zone) and 13 (Zone Battle) | `0` | `0` | as elsewhere |
| any other | `-19.8` (`0x0185f478`) | `10.0` | flipped |
| any mode, at every other location | `19.8` (`0x0185f474`) | `10.0` (`0x0185f470`) | as elsewhere |

The word is the location's `Type`, parsed at `0x014b1af7` to `0x014b1ba8`: `Race` 1, `Classic` 2, `Zone` 4, `PrimarilyRace` 8,
`PrimarilyClassic` `0x10`, `PrimarilyZone` `0x20`, stored as `v | v >> 3`. It is Pulse's table
([attract-demo.md](../psp-pulse-usa/attract-demo.md)), and Pulse's grid has the same two branches
([grid.md](../psp-pulse-usa/grid.md)). So `Zone` and `PrimarilyZone` pass the test. No name in the table is a
direction, so a reversed circuit steps forward as ours does; no reversed grid was compared with the original.

Not read: which of Omega's locations author which `Type`. Ours runs neither branch on Omega.

## The other titles

- **2048: ported** (confidence 95). `Race_ComputeGridLayout` (`0x81177472`) holds the same `10.0`, `19.8` and `2.0`, and
  `Race_PlaceGrid` (`0x81177b00`) the same `20.0` ray and a `2.2` (`0x8151f764`). Its own craft, read out of Vita3K
  before this page, went from 0.008-0.050 off to under 0.002 on all eight slots of Modesto Heights and on Empire Climb
  and Queens Mall (`add_on_circuits_ground_truth`).
- **Wipeout HD: ported** (confidence 90). `Race_PlaceGrid` (`0x00058600`) runs the `20.0` ray straight down and places
  the craft **`2.0`** above the hit (`0x008c1448`), not `2.2`. Ours takes the place and heading and stands it at its rest
  height, 2.16: the original settles there during the fly-by (2.13 to 2.19,
  [hd-ride-height.md](../../../physics/hd-ride-height.md)), and ours holds the world at its first tick through it. The blend is the whole
  sixth (next section). Its layout function was not read to the end. The stored RPCS3 pairs' Time Trial craft, 14 seconds into the race
  with nothing pressed, stands on slot 1: on level Moa Therma ours is 0.0002 units and 0.007 degrees off, where it was
  0.70 and 0.17; on the three circuits that slope along the road alone it is within 0.005 across
  (`hd_grid_ground_truth`). The other seven slots are not read on HD.
  Races do not suffer for it: 8 circuits, 12 nudged starts each, 100 s, Venom, wall contact ticks summed over the field
  went from 303 (standard deviation 46) to 282 (47) with this engine's driver and from 26 (17) to 30 (35) with the original's; laps and
  respawns are level.
- **Pulse and Pure: the junction step applies**, being the shared locate's; only a grid at a path's end moves. Pulse's
  drop is along the road's axis by its own reading ([grid.md](../psp-pulse-usa/grid.md)), and stays.

### One record fill for the grid and the opponents

`RaceDefaults::exact_record_scale` is not a grid setting: it also scales the record that places a craft at a fork
(`oag_raceplay::routes`, `own_record`). It leaves the racing line's own samples alone. The originals use one fill for both:

- **HD** (confidence 95): `Race_ComputeGridLayout`, `Craft_UpdateLapProgress` and `Ai_PlanLane` (`bl` at `0x00102618`) all call
  `Track_UpdateCursor`, which ends in `Track_EvaluateSpline` (`0x000a7cc8`); `Ai_SampleLookahead` calls that directly (`0x000fe7a8`).
  It loads `0x3e2aaaab` once (`0x000a7d54`) and multiplies all four weights by it (`0x000a7d8c`, `0x000a7ec0`, `0x000a7f30`,
  `0x000a7f64`).
- **Omega** (confidence 92): `Race_PlaceGrid` and `AI_UpdateCraft` (base `0x012c0480`, calls at `0x012c121c`, `0x012c1eac` and
  `0x012c23cb`) both call `AiTrack_ProjectPosition`, which ends in the evaluator at `0x013b0610` (1.07). Its sixth is `0x3e2aaaab`
  (`0x01860d90`), and the three Newton steps before it use another copy (`0x01860dd4`).

## In this engine

`oag_gameplay::grid_walk` walks and crosses junctions, `RaceDefaults::grid_drop` holds each title's numbers, and
`WalkedGrid` in `oag_raceplay::spawn` drops the slots. `omega_grid_ground_truth` holds the first and last slot of every
circuit to 0.005 units and 0.01 degrees (Square's front slot to what is measured above).
