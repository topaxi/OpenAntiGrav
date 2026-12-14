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

**Checked, applies, not wired.** Ours blends with PSP's factor on every title, in the grid walk and in the per-tick
locate (`Spline::project`). Passing 1.0 to 2048's grid walk was tried, and moves slot 8 toward the original's read
pose (xz distance, units):

| Circuit | With PSP's 8190/8192 | With 1/6 |
| --- | ---: | ---: |
| Moa Therma | 0.101 | 0.008 |
| Empire Climb | 0.337 | 0.032 |
| Queens Mall | 0.407 | 0.031 |
| Vineta K (DLC) | 0.378 | 0.334 |

It is held back by what it moves besides: on 2048 Sol at Ace a craft of the field of seven no longer finishes a flying
lap (`sol_ground_truth::a_field_of_seven_laps_2048_sol_at_ace`), no opponent raises a Shield in
`fire_law_inherit_ground_truth::a_2048_single_race_fires_on_the_original_law`, and Modesto Heights' pair rises 0.94
mean grey with no pose read there. Why a 0.1-unit slot change stalls a craft at Sol is not investigated.

Omega: **checked, applies, not wired** (confidence 60). The Omega executable holds no `0x3e2aa000`, PSP's blend
value, anywhere, and many `0x3e2aaaab`; its locate function itself is not identified. Ours runs no grid walk on Omega
(the slot walk is gated to Pulse PSP and 2048), so there is no factor to change there.

## Not ported

The bucket's **cache**. A hit returns the paths stored by whichever query first filled that 64-unit cell, so the original's
choice can depend on earlier queries (the cameras' and the AI's cursors); ours scans every time, which is what a miss does. Where
a cell's first query was elsewhere on the track, the original's three candidates can omit the path ours keeps. The `-2.0`
preferred-path bias and the cursor seed are not ported either (no caller on the grid passes a preferred path).

## Other titles

- **Pulse**: **checked, applies, not distinguished.** The grid-walk ground truth (`01_Track`, `16_Track`, Metropia reversed:
  `grid_walk_ground_truth`, `start_pose_ground_truth`) passes unchanged with the cross-section choice, because those circuits
  have one road at the node. `AiTrack_LocatePosition` `0x0887ce78` was not read for the metric.
- **Omega**: **checked, applies, not wired.** Ours does not run `grid_walk::walk` on Omega: its grid is the
  node-anchored one, and the Omega executable's locate was not read.
