---
status: re-first
titles: [2048, omega]
updated: 2026-12-26
summary: "2048 grid places right; the pitch at rest is the spawn pose's, so wire the whole-pose hold"
---

# 2048's grid pose is not ours' placement: three circuits, three different terms

2026-10-26, lane `2048-queens-offset`. The 2048 compare pairs sit 2 to 8 px off in the **world** and 0 to 2 px in the hull. The hull
shake (HD's, patched out in the original's memory) is not the cause; the craft's resting pose is. Read live out of Vita3K's guest
memory with `vita-2048-pair.py --read-pose`, original minus ours, identical on every cold boot (three of Queens Mall):

| Pair | Position (units) | Heading | Pitch at rest | Ours put on the original's pose |
| --- | --- | --- | --- | --- |
| Queens Mall | `(0.000, +0.047, -0.017)` | `-0.35` degrees | **`+1.15`** (original `+0.29`, ours `-0.86`) | floor and scenery within 2 px |
| Empire Climb | `(+0.465, +0.026, +1.453)` | **`-2.05`** degrees | `-0.13` | scenery 0, floor 1 px |
| Vineta K (DLC1) | `(+0.532, +1.846, -0.002)` (the `y` is the HD hull's node, see below) | `-0.62` | `0.00` | within 1 px with ours' height |

Evidence and method: [compare-page.md](../../docs/tools/compare-page.md), "The hull shake and the grid pose"; the hull shake itself
on 2048 and Omega: [vita-2048-eu-v104/hull-shake.md](../../docs/ghidra/functions/vita-2048-eu-v104/hull-shake.md),
[ps4-omega-eu/hull-shake.md](../../docs/ghidra/functions/ps4-omega-eu/hull-shake.md); grid state: [grid-state.md](../../docs/physics/grid-state.md).

## Open

- **The placement is recovered and wired** ([grid-layout.md](../../docs/ghidra/functions/ps4-omega-eu/grid-layout.md)): the slots are
  within 0.002 units. What is left is the **pitch at rest**: the original's `+0.29` (Mall) and `-1.06` (Empire) are the spawn pose's own,
  read as `+0.291` and `-1.061` in Omega on the same slots; ours hovers into `-0.86`. So 2048 holds its waiting craft in the whole pose, as Omega
  does on these circuits ([grid-hold.md](../../docs/ghidra/functions/ps4-omega-eu/grid-hold.md), "The whole pose"). Not wired: its ship update was not
  read, and Modesto's live height is 0.06 under the spawn pose.
- **The DLC pair's `+1.846` in `y`**: the original's drawn node of the HD-derived Feisar sits that far above ours' craft position while the floor
  agrees to 1 px at ours' height, so it is the hull's pivot, not the placement. Not read where it comes from.
- **The camera's own shake stays on** in every original capture (the third `HullShake_Apply` call, `0x811be926`, is the chase camera's node with `invert = 1`
  and cannot be overwritten). It moves the hull by +-4 px between boots. Ours draws no camera shake on the grid.
- **Empire Climb's grid pose: closed** (2026-12-06, confidence 80). The original's `locate` picks the path whose road cross-section the query is nearest to, not the
  nearest centreline, and keeps three candidate paths per 64-unit cell ([ai-locate.md](../../docs/ghidra/functions/vita-2048-eu-v104/ai-locate.md)).
  `grid_walk::locate` now does the same. Empire Climb slot 8 against the original: heading `178.93` to `177.47` (original `177.508`), position error 1.7 to 0.3 units;
  Mall and Vineta K did not move. Still open there: the bucket cache is not ported (a hit returns the paths the cell's first query stored), the pitch (`-0.94`
  against `-1.062`, Mall `-0.86` against `+0.29`). The 0.3 units along the track on Empire and Mall closed 2026-12-16 with the record's
  whole-1/6 blend: 0.032 and 0.031 left, Moa Therma 0.008. The two `trace.csv` pose overrides on the Empire Climb pairs
  can go once the pairs are re-rendered (`just compare-rerender-ours`).
- **Which craft stands in which slot cannot be matched on an event pair**: the original shuffles
  the authored grid per boot (`M_BSHUFFLEGAMEMODEGRID`,
  [2048-grid-field.md](../../docs/gameplay/2048-grid-field.md)).

## Next Steps

1. Read 2048's ship update for the grid arm: the store of the ship's spawn matrix back into the body in state 0. `Race_PlaceGrid`
   (`0x81177b00`) hands each ship that matrix through `0x811c4150` and `0x811bf522`; their field is the anchor.
2. Wire it as `UpdateLaws::grid_holds` and the whole pose for 2048, then re-render its grid pairs; pitch at rest is the check.
3. Seed ours' hull-shake spline with the constructor's `rand() % 500` steps (`hull-shake.md` on 2048), a view-side change.
