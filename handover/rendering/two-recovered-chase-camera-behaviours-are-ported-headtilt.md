---
status: re-first
titles: [pulse]
updated: 2026-12-26
summary: "Chase camera: 0.26 rad of the tripod up unexplained; look-around offset unread; stick shaping is deferred"
---

# Chase camera and head tilt: what is unexplained

The chase rig and the internal view's `headtilt` roll are ported and measured
([camera.md](../../docs/ghidra/functions/psp-pulse-usa/camera.md),
`crates/raceplay/tests/chase_camera_ground_truth.rs`). Only a lagging camera shows a fault here: all
models agree at rest.

## Open

- The roll's sign and scale are supported (best fit at `+0.3 * lean` for a ship authoring 0.3) but 0.26 rad of the recorded tripod up is unexplained: `tgt += craft[0x810]` (a look-around offset) and the node rows behind `craft+0x374`/`+0x37c` are neither ported nor fitted. Confidence 70 on the roll, 90 on the lean.
- The internal view over a loop (PPSSPP, Assegai, Talon's Junction White, level ticks included) rolls the horizon `atan(0.6 * lean)` against ours `atan(0.3 * lean)`: the tilt is twice the authored `headtilt`, which accounts for the 0.26 rad at full lean (`0.3 * 0.87`). The eye agrees exactly. Cause not read. The view direction differs by 0.4 to 2.7 degrees in level flight and up to 10.6 (presumably `craft+0x810`).
- **The original shapes the analog stick** before the record the lean and the steering read: a
  scripted `stick_x=-0.5` settles at about -11, ours at -50
  ([input.md](../../docs/ghidra/functions/psp-pulse-usa/input.md): 0.25 deadzone, 1.25 gain).
  Porting it is deferred (decided 2026-10-12: keep our 15% linear deadzone).
- Omitted, chosen not measured: the `+/-10` terms from `entity+0x8a4`/`0x8a8` and the negate on `entity+0x860 & 2`.
- The writer of `OPT_CLOSE` into a fresh profile (a literal, or a default argument of `Settings_GetString`'s caller) is not located; the measurement does not need it, a code-level confirmation would.

## Next Steps

1. Read `tgt += craft[0x810]` and the node rows to close the 0.26 rad.
