---
status: measure
titles: [pulse]
updated: 2026-12-04
summary: "Pulse PS2 Ship Select: its GS list is unrecorded, so the PSP's extra pass and glints stay off there"
difficulty: medium (50)
---

# Pulse Ship Select: the PS2

## Open

- The PSP's glints are wired: the craft is drawn in the original's order into its 480 depth steps
  (`docs/ui/selection-screens.md`, "Where the glints come from"). Left on the pair: 3 saturated
  pixels the original does not have, each within one pixel of one it does, and 2 of its 8 not
  drawn.
- The PS2's `Team Selection` GE (GS) list is unrecorded; the extra pass is off there
  (`Looks::menu_hull_shine`, PSP only) because a PCSX2 frame shows no gloss, and so are the depth
  steps (`Looks::menu_hull_depth`, PSP only).

## Next Steps

1. Record the PS2's draw list in PCSX2 and decide the PS2 rule from it: whether it draws an extra
   pass, and its craft viewport's depth range if it does.
