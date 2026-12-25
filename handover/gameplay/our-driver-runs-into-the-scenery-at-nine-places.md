---
status: re-first
titles: [pulse, 2048, omega]
updated: 2026-12-25
summary: "Nine places where our driver steers a craft into a wall and loses four seconds before it is put back"
size: M (40)
difficulty: medium (50)
---

# Our driver runs into the scenery at the same few places

A craft pinned there is put back after four seconds (`docs/gameplay/ai.md`, "A craft pinned in one place").
Why it steers in is not read. 99 of 20,640 craft in the census stay that long, nearly all at these places;
the original's driver has four such stays, elsewhere.

## Open

- Pulse `07_Track` (line samples 2140 and 2370) and `23_Track` (1850 and 2050), Novice: traced once at 07, seed 1,
  PHANTOM slot 2, ticks 860 to 950. In the turn after the climb the craft steers away from its own line at
  95 to 135 u/s (1 unit across it at tick 884, 54 at tick 940, steer command 55 to 98 throughout) with no
  other craft within 44 units, and stands with its nose in the wall 57 units off the line.
- 2048 and Omega `arena` (2740), `mall` (4115), `tower` (7000), `cathedral` (4620, the fork nose) and `bridge` (7780).

## Next Steps

1. `OAG_SWEEP=1 OAG_CENSUS_TITLES=pulse OAG_CENSUS_CIRCUITS=07_Track OAG_CENSUS_CLASSES=PHANTOM
   OAG_CENSUS_DRIVERS=ours OAG_CENSUS_LEVELS=novice OAG_CENSUS_TRACE=2,780,960,4` on `stuck_census`: find which
   term asks for that steer (lane, dodge, a pad or the plan's point) before changing one.
