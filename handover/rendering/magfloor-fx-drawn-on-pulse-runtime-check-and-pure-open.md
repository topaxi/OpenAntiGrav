---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "Magfloor glow: bloom and blur not compared; an exact per-frame add needs a paused A/B on the original"
categories: [rendering, audio]
---

# Pulse magstrip effect: what is left of the comparison

Drawn on every Pulse craft (`crates/raceplay/src/mag_floor_fx.rs`,
[magfloor-fx.md](../../docs/ghidra/functions/psp-pulse-usa/magfloor-fx.md)). Pure has none
([magfloor-absent.md](../../docs/ghidra/functions/psp-pure-usa/magfloor-absent.md)).

## Open

- The original's bloom and blur are not part of the comparison, and a `MagFloorFx_Show` breakpoint
  hit is still uncaught.
- MagEffect2's track down comes from the nearest spline sample (chosen), not the located sample
  `craft+0xb10`.
- HD/Fury, 2048 and Omega use `MagstripWake`, a different effect.

## Next Steps

1. Optional: toggle Show on a paused frame of the original for an exact per-frame add.
   `OAG_MAGFX=on` forces the effect on for a matched view.
