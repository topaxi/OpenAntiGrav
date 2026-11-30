---
status: measure
titles: [hd, 2048, omega]
updated: 2026-11-30
summary: "Open: 2048/Omega score Eliminator slower without the Repulser (expected); 2048/Omega draws are unread; HD's weapons screen is unbuilt"
size: S (40)
difficulty: medium (45)
---

# HD's pickup draw still differs from ours beyond the roster

Evidence: [pickup-draw.md](../../docs/ghidra/functions/ps3-hdfury-eu/pickup-draw.md). 2048 and
Omega draw HD's roster with HD's score pace terms by lineage.

## Open

- **2048's and Omega's score Eliminators got longer with HD's roster, and HD's terms do not win it
  back** (2048 Novice median 501 to 673 s, Elite 525 to 967 s; Omega Novice 536 to 744 s, Elite 826
  to the 1,000 s cap). Both ship HD's inherited terms. Omega's length follows from its own measured
  Eliminator scales of `1.0` (HD's row injected: Elite 464 s), so nothing is wired there. 2048
  already runs HD's row and slowed all the same. **The maintainer expects the slowdown** (2026-11-30):
  the Repulser, which damages every craft in range, is no longer granted, so fewer eliminations
  per minute is the expected consequence, not a defect; the weapon split in Next Steps 1 would
  confirm it and is not queued. Figures and shields:
  [race-modes.md](../../docs/gameplay/race-modes.md#2048-and-omega-take-hds-roster-and-terms-by-lineage-2026-11-30).
- **2048's and Omega's own draw and mask are unread**: the roster, the person's pass-on, the AI's
  repeat rule and the exclusions on both are inherited from HD.
- **HD's Cannon limit of 2 on a 2048 event is inherited and unmeasured on 2048** (2050 Event 5,
  `Cannons Only`). Where the exclusions would leave an event's set with no weapon, ours lifts them
  (chosen). Grants per craft-minute there: 1.33 before the roster, 0.20 with the exclusions as
  inherited, 1.33 with the lift.
- **HD's weapons screen toggles bits 0 to 10** for a custom or online race, with an "at least 4"
  line. This project has no such screen.
- `0x000168b0` copies the masks from an imported record whose source is unread.

## Next Steps

1. Find why 2048's score Eliminator slows with HD's row, roster and terms: split `sweep_race_length`
   by weapon (grants and time held) on 2048's `_2048` tables, as the HD sweep did. **Lead from the
   scale injection:** HD's row in Omega's place brings Omega's Vineta K to 402 s (Novice) and 388 s
   (Elite) from 688 and 892 s, yet 2048 already runs that row and still slows, so the scales are
   not the whole cause (`sweep_race_length` with `OAG_SWEEP_AI_FROM`).
2. Read 2048's or Omega's draw (static, half a day).
