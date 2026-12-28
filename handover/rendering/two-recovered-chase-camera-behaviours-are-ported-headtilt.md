---
status: ready-to-wire
titles: [pulse]
updated: 2026-12-28
summary: "Internal view: the second head tilt and the aim bob are read and not wired; stick shaping is deferred"
---

# Chase camera and head tilt: what is not wired

The chase rig and the internal view's `headtilt` roll are ported and measured
([camera.md](../../docs/ghidra/functions/psp-pulse-usa/camera.md),
`crates/raceplay/tests/chase_camera_ground_truth.rs`). Only a lagging camera shows a fault here: all
models agree at rest.

## Open

- The original's internal view tilts twice and bobs its aim with the craft's acceleration; both laws are read and replay exactly (camera.md, "The tilt is applied twice, and the look-around offset"), and neither is wired. The second tilt is PSP Pulse's and Pure's alone, so it needs a per-title rule. The bob moves the view by up to 10.6 degrees.
- **The original shapes the analog stick** before the record the lean and the steering read: a
  scripted `stick_x=-0.5` settles at about -11, ours at -50
  ([input.md](../../docs/ghidra/functions/psp-pulse-usa/input.md): 0.25 deadzone, 1.25 gain).
  Porting it is deferred (decided 2026-10-12: keep our 15% linear deadzone).
- Omitted, chosen not measured: the `+/-10` terms from `entity+0x8a4`/`0x8a8` and the negate on `entity+0x860 & 2`.
- The writer of `OPT_CLOSE` into a fresh profile (a literal, or a default argument of `Settings_GetString`'s caller) is not located; the measurement does not need it, a code-level confirmation would.

## Next Steps

1. Wire the second tilt as title data (on for PSP Pulse and Pure, off for PS2), with the replay as a ground truth.
2. Decide whether the internal view should bob as the original's does, then wire it.
