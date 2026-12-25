---
status: measure
titles: [2048, omega]
updated: 2026-12-25
summary: "Our driver still misses Sol's gaps at 3556 and 4325 once or twice a lap in 2048's combat craft; no longer a loop"
size: M (40)
difficulty: medium (35)
---

# Our driver misses `sol`'s gaps in the weaker hulls

A craft that falls at one gap three times is put past it (`docs/gameplay/ai.md`, "The third fall at one
place"), so no craft is lost there any more: 0 of 98 shifted fields at Novice and at Skilled
(`grid_shift_losses`; 2 of 98 at Novice before), and 2048's own event on Sol finishes. What is left is the
time and the picture of a craft that keeps falling.

## Open

- **Seven combat craft (`<Team>2048\1`), VENOM Skilled:** 1 to 7 put-backs each in 12,000 ticks and one of
  seven with a flying lap. They fall at line samples 3556-3622 (put back at about 3270) and at about 4325
  (put back at 4100 to 4130). `sol_ground_truth::combat_craft_clear_the_gap` (`OAG_REVIEW_FINDINGS=1`).
- **`feisar2048\3`** reaches the far deck of the first gap about 1.4 units under the line and lands or falls
  by where in the tick it meets the edge.
- **A fall there is answered with less speed.** `oag_ai::plan`'s `Cause::of` reads a full-throttle fall off a
  diving takeoff as `TooFast` and lowers the run-up. The last grounded samples are 3556 and 3558,
  `is_diving_takeoff` ends at 3555, and the fall is longer than the 45-tick lookback.
- **Pure's Manor Top, PHANTOM**, is the same shape: the plan settles on the least speed that clears the lip
  at 376 (77 to 78 u/s; 80 clears every time), because the search lowers it for a wall at about 444.

## Next Steps

1. More pace at the lip for the weak hull, or a lip pose that meets the deck higher. Count with
   `grid_shift_losses` at `OAG_SHIFT_CIRCUITS=sol OAG_SHIFT_LEVELS=novice,skilled` (its respawn totals: 244 and 183
   at Novice, 161 and 107 at Skilled for the two blends).
2. `Cause::of` runs in every title's plan search, so a change there needs the Pulse, Pure and HD state
   hashes compared and `stuck_census` run (`OAG_SWEEP=1`).
