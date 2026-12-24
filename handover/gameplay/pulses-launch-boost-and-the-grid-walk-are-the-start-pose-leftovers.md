---
status: parked
titles: [pulse]
updated: 2026-10-04
summary: "AI launch grade 3 unported; grid-walk junction hop, 25_Track reversed and other titles layouts unread"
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
- **Grid walk**: the junction hop is not built (the walk clamps at a path's end; `03_Track`'s
  front slot is under 0.1 unit off); `25_Track` reversed keeps the node-anchored grid (its node
  is 25.9 units under the nearest sample, original not captured); PS2, Pure and HD layouts are
  unread; the EU PSP build is not compared.
- `04_Track` RAPIER's AI board row is `Died` (tick 17714 of 18000), regenerated, not looked at.

## Next Steps

1. The junction hop in `oag_gameplay::grid_walk::locate`, only if a grid comes within a control
   point of a path end.
