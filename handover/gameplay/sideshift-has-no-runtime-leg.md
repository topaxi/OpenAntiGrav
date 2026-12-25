---
status: measure
titles: [pulse]
updated: 2026-08-30
summary: "Sideshift displacement unconfirmed on PPSSPP (needs a camber-free straight); the novice flick never captured"
---

# Sideshift has no runtime leg

Both control schemes are built. The veteran double-tap's timers are confirmed live on PPSSPP
(tap window `0.25 s`, force `0.2 s`, gap about `1.2 s` because the `1.0` lockout starts when the
force ends; [input-bindings.md](../../docs/ghidra/functions/psp-pulse-usa/input-bindings.md),
runtime sections). The scheme is read once at startup and applies to the next race.

## Open

- **The veteran gesture's lateral displacement is unconfirmed** (our sim says 11.7 units left).
  Talon's Junction's run-up drifts about `-4.5` to `-5` units/s from camber and pins the control
  run on a wall from about tick 148, so a position difference mixes the kick with the wall.
  Velocity confirms sign and rough size only (input-bindings.md).
- **The novice flick has never been captured**: `psp-drive.py` and `psp-trace.py` cannot select
  the control scheme.

## Next Steps

1. Find a camber-free straight (try Moa Therma `03_Track` or reversed Metropia `18_Track` with
   `psp-autopilot.py`'s spline data), or measure the effect in velocity instead of position.
2. Add Options -> Control Type to `psp-drive.py`'s menu walk, then capture
   `sideshift-flick.inputs`.
