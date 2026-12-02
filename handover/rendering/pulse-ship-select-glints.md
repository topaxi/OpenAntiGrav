---
status: measure
titles: [pulse]
updated: 2026-12-02
summary: "Pulse PSP Ship Select: the hull's extra pass is wired but the original's white glints are not reproduced; the PS2 screen is unrecorded"
difficulty: medium (45)
---

# Pulse Ship Select: the glints and the PS2

## Open

- The six `TEXMAPMODE` 2 PRIMs of the PSP screen carry `TEXOFFSET` v = -0.2028 and the camera's
  own axes as lights. With both wired as read, the craft washes out (box mean 35 against 22.6);
  without the offset the original's white glints along the left inner wing are missing. Settle
  the GE's rule for `TEXOFFSET` under shade mapping (PPSSPP's software transform and the
  hardware's `Team Selection` list), then wire it in `oag_game::preview::hull_shine`.
- The PS2's `Team Selection` GE (GS) list is unrecorded; the pass is off there
  (`Looks::menu_hull_shine`, PSP only) because a PCSX2 frame shows no gloss.
- A craft turned side-on by the right stick runs off the left screen edge (no fit on Pulse).

## Next Steps

1. Re-record the PSP list at two model seconds (`scripts/psp-ge-dump.py`) and compare the
   glint's position against the coordinates the pass generates.
2. Record the PS2's draw list in PCSX2 and decide the PS2 rule from it.
