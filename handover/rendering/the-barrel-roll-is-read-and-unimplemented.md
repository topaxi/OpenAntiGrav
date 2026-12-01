---
status: measure
titles: [pulse]
updated: 2026-10-20
summary: "Barrel roll: live leg of the gates, craft+0x2a4, the roll counters, roll_floor re-measure and PS2 are open"
---

# Barrel roll: what is left after the mechanic and its drawing landed

Evidence:
[input-bindings.md](../../docs/ghidra/functions/psp-pulse-usa/input-bindings.md#the-tap-history-path-is-the-barrel-roll)
and its "The roll is drawn" section, [camera.md](../../docs/ghidra/functions/psp-pulse-usa/camera.md),
[craft-flags.md](../../docs/ghidra/functions/psp-pulse-usa/craft-flags.md), and
[ai.md](../../docs/gameplay/ai.md) "Our AI barrel-rolls on purpose, and the original's never did".

## Open

- The gates are static reads. Live leg: read `ship+0x78` for an AI craft (null expected, confidence 85), watch
  `craft+0x88c` on a grounded player (grounded gate, 88), and watch `+0x87c` and `craft+0x1c0 & 0x400` across a
  bump after a roll.
- `settings+0x238` (completed-roll counter) has no identified consumer; what `settings+0x23c` counts is unknown
  (it did not move on a second arm).
- `craft+0x2a4 == 1` gates `Ship_UpdateEngine`'s turbo add and nothing decodes the enum, so a rolled turbo here can
  fire where the original might not (noted in `ship.rs`).
- The disc measurement that the AI shield floor never fires predates the per-pilot `roll_floor` and was not re-run.
- PS2 (`SCES_547.48`) is unchecked: its stick makes the axis leg behave differently.

## Next Steps

1. The live leg above, with `scripts/psp-drive.py` scripting a d-pad alternation.
2. Read `settings+0x238`'s reader and check the gesture on PS2.
