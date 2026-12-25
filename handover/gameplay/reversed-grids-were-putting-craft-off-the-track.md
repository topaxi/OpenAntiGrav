---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "Three small unknowns of the start grid: the node-on-the-left layout, per-slot heading, the reversed branch"
size: S (60)
difficulty: medium (50)
---

# What is not known about the start grid

Reversed grids stand on the track on every circuit of every title, and a craft bouncing in place is put
back. What the grid still takes on trust is in
[grid.md](../../docs/ghidra/functions/psp-pulse-usa/grid.md#the-stagger-is-about-the-corridor-midpoint-not-the-node-2026-09-29).

## Open

- The node-on-the-left branch (`01_Track`, `17_Track`) has no original capture; neither circuit is
  reachable from the front end.
- Per-slot heading: the original derives each slot's orientation from its own sample (`FUN_0882663c`); ours
  shares the node's.
- What the reversed branch of `Race_ComputeGridLayout` (`+0x164 & 0x20`) does when it is taken; a reversed
  race does not take it.

## Next Steps

1. Read `FUN_0882663c`'s use in the layout and compare the eight headings with a captured grid on a curve.
