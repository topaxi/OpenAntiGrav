---
status: measure
titles: [pulse]
updated: 2026-12-26
summary: "PS2 Vostok Reef: PCSX2 frames show no caustic web where ours draws one; whether the pass is submitted there is unread"
categories: [rendering]
size: S (50)
difficulty: medium (45)
---

# Pulse PS2: Vostok Reef's caustic web against frames that show none

Measured account: [caustic-pass.md](../../docs/ghidra/functions/psp-pulse-usa/caustic-pass.md),
"What this engine draws", and [compare-page.md](../../docs/tools/compare-page.md), "Outside the ten".

## Open

- The PCSX2 frames of the Vostok Reef tours (hardware renderer) show no web on road or walls at the
  places looked at; ours draws one, weaker since it takes the vertex colour.
- Not known whether the PS2 submits the pass there, submits it with an input that adds nothing, or
  PCSX2's hardware renderer loses it.

## Next Steps

1. Take a GS dump at `vostok-reef-white` 83 % (`scripts/pcsx2-gsdump.py`) and look for draws bound to
   a 128x64 4-bit caustic frame with additive blend; read their RGBAQ and alpha.
2. If none are submitted, find what gates `FUN_001dd198` (`SCES_547.48`); if they are, compare the
   software renderer's picture.
