---
status: measure
titles: [2048]
updated: 2026-12-16
summary: "2048's flame, ribbon, turbulence trail and wingtips are wired off the eboot; open: ribbon blend, trail place at rest, a boost picture"
---

# 2048's exhaust law has three live reads left

Evidence: [`exhaust.md`](../../docs/ghidra/functions/vita-2048-eu-v104/exhaust.md), every quantity with its confidence.

## Open

- **The ribbon's blend** (40, inherited): the material's state word names no factors. Only an HD or Fury craft draws one.
- **Where the turbulence trail stands on a craft at rest**: our two smears stand about 25 pixels of 544 above the
  original's on the `mall-speed-pad` pair, whose craft was held by memory writes. On a free craft after GO the places agree.
- **A picture of a moving boost**: the boost's numbers are live memory reads, but no original frame shows one.

## Next Steps

1. One Vita3K race with a DLC3 craft, captured with RenderDoc: the blend of the draw that binds the ribbon's textures.
2. In the same race, with the craft stopped after GO, read slot `s` at `0x816a504c + s * 0x8d4` (byte 0 in use; from `+4`,
   62 points of `0x24` bytes: place, motion, glow, size, alpha) and the craft's node matrix (`*(ship+0x612c)+0x34`), and
   compare the first point with the law.
3. A frame while the flare's timer (`+0x130`) is above 0.2 over a speed pad.

Boots stalled twice of three at load averages of 30 and more: wait for a quiet machine.
