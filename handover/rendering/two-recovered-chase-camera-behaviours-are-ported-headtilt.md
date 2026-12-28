---
status: ready-to-wire
titles: [pulse, hd]
updated: 2026-12-28
summary: "Cockpit and chase rules are wired; left: the analog stick shaping (deferred), small omitted lean terms, and unported edges of the pull-in"
---

# Chase camera and head tilt: what is left

The chase rig, the pull-in, the cockpit's tilt, bob and roll, and HD/Omega/2048's
`0.5 * lean` are wired ([camera.md](../../docs/ghidra/functions/psp-pulse-usa/camera.md),
`crates/raceplay/tests/chase_camera_ground_truth.rs`,
`crates/raceplay/tests/cockpit_camera_ground_truth.rs`).

## Open

- **The original shapes the analog stick** before the record the lean and the steering read: a
  scripted `stick_x=-0.5` settles at about -11, ours at -50
  ([input.md](../../docs/ghidra/functions/psp-pulse-usa/input.md): 0.25 deadzone, 1.25 gain).
  Porting it is deferred (decided 2026-10-12: keep our 15% linear deadzone).
- Omitted, chosen not measured: the `+/-10` terms from `entity+0x8a4`/`0x8a8` and the negate on `entity+0x860 & 2`.
- The original eases between CLOSE and FAR across a switch (one distance `g`); ours opens settled.
- Only Pulse PSP's cockpit barrel roll was captured; PS2 Pulse and Pure, which offer ORIGINAL, were not.
- 2048 skips its lean roll while a per-player setting word is `2` (meaning unread).
- The writer of `OPT_CLOSE` into a fresh profile is not located; the measurement does not need it.

## Next Steps

1. Read what 2048's `+0x8c == 2` setting is, and whether HD and Omega have the same skip.
