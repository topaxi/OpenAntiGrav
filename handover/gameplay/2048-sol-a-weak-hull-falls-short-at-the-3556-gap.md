---
status: measure
titles: [2048, omega]
updated: 2026-12-16
summary: "The weak Feisar on Sol lands or falls by tick phase at the 3556 gap; 2 of 98 shifted Novice fields lose it"
---

# Sol: a weak hull falls short at the 3556 gap

Our driver's `feisar2048\3` (slots 1, 2, 4 and 6 of the measured field) reaches the far deck of `sol`'s gap at 3556 to 3622 about
1.4 units under the line and lands or falls by where in the tick it meets the edge, then is put back at 3276 to do it again
([ai.md](../../docs/gameplay/ai.md), "A put-back does not replay a miss" and "The line between two pads").

## Open

- **A field can still lose that craft**: 2 of 98 fields at Novice, 0 of 98 at Ace, Elite and Skilled (`grid_shift_losses`, 12,000 ticks).
  Runs of four or more resets in a row at 3270: 8 at Ace, 19 Elite, 50 Skilled, 47 Novice.
- **A fall there is answered with less speed.** `oag_ai::plan`'s `Cause::of` reads a full-throttle fall off a diving takeoff as
  `TooFast` and lowers the run-up. The obvious condition does not match: the last grounded samples are 3556 and 3558,
  `is_diving_takeoff` ends at 3555, and the fall is longer than the 45-tick lookback. Not tried with a condition that does.
- **Resets from the crumb at 3990** (gap at 4325, whose pad's edge is 2.75 units off the line): more since the plan got faster, no loops.

## Next Steps

1. Count what a change does with `grid_shift_losses` at `OAG_SHIFT_LEVELS=novice,skilled`, before and after; one race proves nothing here.
2. Find the margin: more pace at the lip for the weak hull, or a lip pose that meets the deck higher. `Cause::of` runs in every title's
   plan search, so a change there needs the Pulse, Pure and HD state hashes compared.
