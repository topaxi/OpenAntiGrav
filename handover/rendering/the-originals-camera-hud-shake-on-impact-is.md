---
status: measure
titles: [pulse, hd, 2048]
updated: 2026-12-25
summary: "Camera shake: a real hard hit was never produced; cockpit view, PS2 runtime and other titles unchecked"
categories: [rendering, frontend]
---

# Impact shake: the arming side at high severity is unmeasured

Ported and measured against PPSSPP
([collision-shake.md](../../docs/ghidra/functions/ps2-pulse-eu/collision-shake.md), "Measured
against the original"; `crates/render/tests/shake_ground_truth.rs`).

## Open

- **A real hard hit was never produced** (scrapes arm at severity 0.005 to 0.08; 0.3 was forced).
  The `min(|impulse| * 0.0125, 1)` severity and the arm at near 1 are read, not measured.
- The cockpit view goes through the same submit function and was not captured; PS2 runtime unchecked.
- Whether Pure, HD/Fury and 2048 carry the same collision-response shape is unchecked.

## Next Steps

- With a hard wall hit or weapon hit, capture `Camera_ArmShake`'s arguments once (breakpoint at
  `0x08878750`) to confirm `magnitude = severity * 0.3` at the top.
