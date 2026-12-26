# AI track locate (Wipeout 2048)

**Binary:** `vita-2048-eu-v104` `eboot.elf`, image base `0x81000000`.

**Status:** read 2026-12-06 (decompile only, headless Ghidra import of `patch-v104/eboot.elf` with the stock ELF loader and
`ARM:LE:32:v7`), then checked against the original's grid pose read out of Vita3K
([compare-page.md](../../../tools/compare-page.md), "The hull shake and the grid pose"). The Pulse page for the same law is
[track.md](../../../formats/track.md), "Locating a ship on the track".

| Address | Name | Confidence |
| --- | --- | --- |
| `0x8121476a` | `AiTrack_LocatePosition` | 80 |
| `0x81214150` | `AiTrack_LocateCandidates` | 75 |
| `0x81214074` | `AiTrack_NearestPointOnPath` | 80 |
| `0x81213e76` | `AiTrack_CrossSectionDistance` | 80 |
| `0x81177230` | `Grid_ComputeHeading` | 75 |

## The shape is Pulse's

`AiTrack_LocatePosition` (`0x8121476a`, six arguments after the position: track, record, cursor, excluded path, neighbour record,
preferred path) copies the cursor, calls `AiTrack_LocateCandidates`, and on success fills the record (`0x81213a64`).
`AiTrack_LocateCandidates` hashes the position, `(p + 25000) / 64` per axis (`-24968` on one flag), into a 128-bucket table
with an LRU stamp (`0x81222afc`, three probes). On a miss it scans every path (`AiTrack_NearestPointOnPath`, the nearest control
point's index and squared distance per path) and keeps the **three nearest paths** in the bucket. Both the hit and the miss
then refine each candidate with `AiTrack_CrossSectionDistance` and take the smallest; a candidate equal to the preferred path
gets `-2.0`, an excluded path is skipped, a result over `100` units from the cursor re-runs with the hash bypassed.

## What the choice measures: the road's cross-section, not the centreline

`AiTrack_CrossSectionDistance` walks from the stored control point to a local minimum of the distance to the control point,
then returns the distance from the query to the **segment through the control point along its lateral axis (`+0x30`), clamped
to `-(+0x44)` to `+(+0x48)`**, the left and right half-widths:

```text
v = query - cp                         // cp +0x00, the lifted position
t = clamp(dot(v, cp.lateral +0x30), -cp.half_width_left +0x44, cp.half_width_right +0x48)
distance = | v - cp.lateral * t |
```

So where two paths cover the same ground, the path chosen is the one whose road section the query is nearest to, not the one
whose centreline is. Empire Climb (`tower`) has nine AI paths and two over the grid: path 5 (centre `x = 285.3`, half widths
24 each side) and path 1 (centre `x = 300.5`, half widths 9.7 and 39.3). The authored `Start Position` `(286.07, 7.97, 1221.62)`
is 0.7 units from path 5's nearest control point and 14.8 from path 1's, yet its distance to the cross-section is **2.28 units
on path 1 and 2.48 on path 5** (worked by hand from the control points `path1 #210` and `path5 #206`), so the original locates
it on path 1.

`Grid_ComputeHeading` (`0x81177230`) is `FUN_0882663c`'s counterpart: it locates the position, steps `20.0` (`0x41a00000`)
along the located tangent, locates again and returns the unit sum of the left-edge and right-edge chords. Its two locates are
independent calls on a fresh cursor, so they can land on different paths: on Empire Climb the look-ahead point lands on path 5.

## Evidence

Original (Vita3K, `original.pose_read` in `data/reference/compare-page/2048-vita/empire-climb/pair.json`) against ours with
`grid_walk::locate` choosing as above:

| | Original | Ours before | Ours now |
| --- | --- | --- | --- |
| position | `(295.866, 8.281, 1223.119)` | `(295.330, 8.259, 1221.436)` | `(295.801, 8.235, 1222.806)` |
| heading | `177.508` | `178.933` | `177.469` |
| pitch | `-1.062` | `-0.925` | `-0.942` |

Slot 8 on path 1 alone, the located centreline `z = 1223.1237` against the original's `1223.1191`. Queens Mall and the DLC's
Vineta K have one road at the node and do not move (heading `0.000` against `0.0`, `89.43` against `89.52`).

## The record's weights are a whole sixth

**Confidence: 92** (2026-12-14, `2048-moa-wall-lightmap`; disassembly plus four grids).

Pulse PSP's `FUN_0887c7e8` blends a located record with weights built from `vfim.s 0x3155`, `0.16662598` for `1/6`, so
every record is `8190/8192` of the true blend ([grid.md](../psp-pulse-usa/grid.md)). The Vita's record fill
(`0x81213a64`, blend in `0x8121358a`) loads `movw r1,#0xaaab; movt r1,#0x3e2a`, `0x3e2aaaab`, a whole `1/6`; the
Gauss-Newton helper `0x812138ae` uses `0.16666667` too. No scale.

**Wired** (2026-12-16): 2048's `oag_raceplay::Spline` carries `EXACT_RECORD_SCALE`, and the grid walk
and the per-tick locate (`Spline::project`) both blend with it. It moves slot 8 onto the original's
read pose (xz distance, units):

| Circuit | With PSP's 8190/8192 | With 1/6 |
| --- | ---: | ---: |
| Moa Therma | 0.101 | 0.008 |
| Empire Climb | 0.337 | 0.032 |
| Queens Mall | 0.407 | 0.031 |
| Vineta K (DLC) | 0.378 | 0.334 |

Moa Therma, Empire Climb and Queens Mall are pinned by
`add_on_circuits_ground_truth::*_grids_the_player_where_the_original_does`. Vineta K's 0.334 is not
the blend's and is open.

**Modesto Heights, every slot (2026-12-16, lane `2048-vita-captures`).** Its pose was read at last: Vita3K, the HD
Campaign's first node with the track name rewritten to `modesto_heights` (`DLC1`), the eight craft read out of the craft
array before GO by `scripts/vita-2048-flare-probe.py` (the Fury node itself was locked on the profile used), position at
the first HUD frame and at the last grid grab equal within 0.01 xz. Ours, `Race::start` on the same track, xz distance
per slot (slot 8 is the player), units:

| Slot | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| xz distance | 0.024 | 0.023 | 0.024 | 0.027 | 0.031 | 0.035 | 0.042 | 0.050 |

All eight within 0.06, so the blend with a whole sixth holds on a fifth circuit and the rivals' slots follow the player's
(confidence 75: one boot; the earlier "pair rose 0.94 grey" says nothing against it). The residual grows by 0.004 per
slot toward the player; the original's `y` agrees to 0.03 (e.g. slot 1 196.03 against 196.04). Pinned by
`add_on_circuits_ground_truth::modesto_heights_grids_every_slot_where_the_original_does`; reaching 0.04 turns it red on
slot 8. The same test is the first to cover the rivals, which the three other circuits' tests leave unchecked.

**The per-tick locate reads the same constant** (confidence 90, disassembly, 2026-12-16).
`AiTrack_LocatePosition` is the one way to a record: 36 call sites, `Ai_PlanLane` (`0x8119c700`,
every tick) among them. It fills the record only through `0x81213a64`, whose one blend is
`0x8121358a`, and that loads the constant once (`0x812135c2`), before every branch. No path can
blend with another factor. Ours uses the per-tick record for the fork re-commit score alone.

**The drop** (2026-12-26). What was left of these distances was the placement, not the walk: the slot is raised 2.0 along
the road's axis and dropped straight down. With it every read above is within 0.002 except Moa Therma's (0.0075, a
two-decimal reading) and Vineta K's, which was not run again.

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x81177472` | `Race_ComputeGridLayout` | 92 | the only code with `19.8`; looks up `start position 8`/`1`, locates, calls `Grid_ComputeHeading`, writes eight matrices |
| `0x81177b00` | `Race_PlaceGrid` | 92 | its one caller: a ray `20.0` down per ship, `+ 2.2` on a hit, the matrix handed to the ship and its slot stored |

[Omega's page](../ps4-omega-eu/grid-layout.md) has the law.

Omega: **ported** ([grid-layout.md](../ps4-omega-eu/grid-layout.md)). Its executable holds no `0x3e2aa000`, PSP's blend
value, anywhere, and many `0x3e2aaaab`, and its grid fits the whole sixth to 0.002 units on 21 of 22 circuits.

## Not ported

The bucket's **cache**. A hit returns the paths stored by whichever query first filled that 64-unit cell, so the original's
choice can depend on earlier queries (the cameras' and the AI's cursors); ours scans every time, which is what a miss does. Where
a cell's first query was elsewhere on the track, the original's three candidates can omit the path ours keeps. The `-2.0`
preferred-path bias and the cursor seed are not ported either (no caller on the grid passes a preferred path).

## Other titles

- **Pulse**: **checked, applies, not distinguished.** The grid-walk ground truth (`01_Track`, `16_Track`, Metropia reversed:
  `grid_walk_ground_truth`, `start_pose_ground_truth`) passes unchanged with the cross-section choice, because those circuits
  have one road at the node. `AiTrack_LocatePosition` `0x0887ce78` was not read for the metric.
- **Omega**: **ported.** Its grid is walked, and the poses of all eight craft on all 22 circuits agree
  ([grid-layout.md](../ps4-omega-eu/grid-layout.md)).
