---
status: parked
titles: [pulse]
updated: 2026-10-04
summary: "AI launch grade 3 unported; 25_Track reversed and PS2 and Pure layouts unread"
---

# Pulse's start pose: the grid walk is what is left

The launch boost and the grid walk are built
([launch-boost.md](../../docs/physics/launch-boost.md),
[grid-state.md](../../docs/physics/grid-state.md),
[grid.md](../../docs/ghidra/functions/psp-pulse-usa/grid.md)). Left:

## Open

- **The AI's launch grade 3 is not ported** (read from both ends, static, not watched). The
  in-rule version (the field timing its first thrust into the perfect window) was tried and
  reverted: ten `test-data` failures, eight `ai_dekonstruct_black` seeds over their
  destroyed-craft bounds among them, cause not isolated (launch-boost.md, "Open").
- The PS2 and other PSP discs get the launch boost by extension.
- **Grid walk**: `25_Track` reversed keeps the node-anchored grid (its node
  is 25.9 units under the nearest sample, original not captured); PS2 and Pure layouts are
  unread; the EU PSP build is not compared.
- `04_Track` RAPIER's AI board row is `Died` (tick 17714 of 18000), regenerated, not looked at.

## Next Steps

1. Read where the original puts the eight craft on `25_Track` reversed (PPSSPP, the racer table during the countdown).
