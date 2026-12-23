# ADR-0132: The resolution budget subtracts every pass it can time

## Status

**Accepted** (2026-12-23), for 2D and 3D. Extends
[ADR-0042](0042-the-dynamic-resolution-budget-subtracts-what-it-can-measure.md) and
replaces one rule of [ADR-0044](0044-the-residual-is-a-learned-upper-bound.md): that the
whole reserve is capped at `RESIDUAL_SHARE` of the period.
[ADR-0073](0073-an-unreachable-resolution-target-falls-to-the-floor.md) stands.

## Context

The budget for what follows the render extent is `period - fixed - residual`. The residual
held the HUD, the filters, the composites and every other separately timed pass together
with what nothing times, and ADR-0044 capped the sum at 0.20 of the period: 3.3 ms at 60 Hz.

A packed 3D frame at 3840x2160 spends about 9 ms in those passes. The controller then
believed in a 13.3 ms budget where about 6 ms was left, read a ratio of 0.80 for a scene of
10.6 ms, and that is inside the deadband: it held at about 80 % while the frame took 20 ms.
The player's minimum was 25 %, and half the size held the rate
(`docs/rendering/dynamic-resolution.md`, "The passes outside the scene").

Two things hid it. The passes had timestamps of their own, but only the overlay read them.
And on a paced display a GPU a little too slow alternates between one refresh and two, so
no single frame says by how much it is behind.

## Decision

1. **The measured passes are subtracted as measured.** `Cost::passes` carries their sum and
   the budget is `period - fixed - passes - untimed`. No share caps `passes`.
2. **Only the untimed rest is learned**, and `RESIDUAL_SHARE` of the period caps that alone.
   Before anything is learned the reserve is the larger of the share and the passes, so a
   machine whose passes fit in the share opens with the budget it had.
3. **A window of 64 frames may raise the untimed estimate**: when its mean frame is over the
   period by 2 % and the timed work nearly fills it. A larger gap is the CPU or a slow
   display, and pixels buy nothing from either.
4. **A short frame within a window of a late one does not lower the estimate.** It is a queue
   catching up, and its missing time is in the late frame.
5. **The floor is the player's minimum in whole pixels**, not a fraction rounded up to the
   next step.

With no timestamps on the passes, `passes` is zero and the budget is ADR-0044's.

## Consequences

- The scale goes on falling until the frame fits or the player's minimum is reached. A
  player whose passes are heavy sees a softer picture at the target rate where they had a
  sharper one below it. The minimum row is the way to refuse that.
- A pass that does follow the extent (glass, shadows) is subtracted at its current cost, so
  its fall is seen one frame later instead of being predicted. The error is on the safe side
  going down, and small going up.
- The passes are read a few frames late, as every timestamp is. A HUD that appears costs the
  budget its time once the reading lands.
- Rules 3 and 4 add two chosen constants (64 frames, 2 %), neither measured on hardware.
