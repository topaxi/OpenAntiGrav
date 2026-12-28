---
status: ready-to-wire
titles: [pulse]
updated: 2026-12-28
summary: "Internal view: HD cockpit tilt of 0.5 is read and not wired; the cockpit rolls against the original's direction, undecided; stick shaping is deferred"
---

# Chase camera and head tilt: what is not wired

The chase rig and the internal view's `headtilt` roll are ported and measured
([camera.md](../../docs/ghidra/functions/psp-pulse-usa/camera.md),
`crates/raceplay/tests/chase_camera_ground_truth.rs`). Only a lagging camera shows a fault here: all
models agree at rest.

## Open

- The original's internal view tilts twice and bobs its aim (camera.md, "The tilt is applied twice, and the look-around offset"): wired under ORIGINAL alone. Whether the default view should do the same is an open question to the project.
- HD's and Omega's cockpit tilts by `0.5 * lean`, a literal; ours draws HD's untilted.
- In a barrel roll the original's cockpit turns against the hull, ours with it, under both CHASE CAMERA settings (captured, 97; camera.md, "The tilt is applied twice, and the look-around offset"). Changing it changes the default view, so it waits for a decision. PS2 Pulse, Pure, HD and Omega are not captured.
- **The original shapes the analog stick** before the record the lean and the steering read: a
  scripted `stick_x=-0.5` settles at about -11, ours at -50
  ([input.md](../../docs/ghidra/functions/psp-pulse-usa/input.md): 0.25 deadzone, 1.25 gain).
  Porting it is deferred (decided 2026-10-12: keep our 15% linear deadzone).
- Omitted, chosen not measured: the `+/-10` terms from `entity+0x8a4`/`0x8a8` and the negate on `entity+0x860 & 2`.
- The writer of `OPT_CLOSE` into a fresh profile (a literal, or a default argument of `Settings_GetString`'s caller) is not located; the measurement does not need it, a code-level confirmation would.

## Next Steps

1. Decide the cockpit's roll direction, then flip it in `oag_mesh::camera::internal::up` (both branches).
2. Wire HD's literal `0.5`, checked against a cockpit capture; then Omega's.
