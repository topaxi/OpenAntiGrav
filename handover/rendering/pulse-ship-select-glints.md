---
status: blocked-maintainer
titles: [pulse]
updated: 2026-12-02
summary: "Pulse PSP Ship Select glints: a double add at equal depth in a 480-step range, explained, not reproduced; PS2 unrecorded"
difficulty: medium (55)
---

# Pulse Ship Select: the glints and the PS2

## Open

- ~~Settle the GE's rule for `TEXOFFSET` under shade mapping.~~ Settled: the reference renderer
  applies no UV scale or offset in mode 2, and the coordinates were off because the pass ignored
  the hull's sway node (now wired, `hull_shine::coordinates`; `docs/ui/selection-screens.md`,
  "The glints ride the sway").
- The white line along the left inner wing is a **double add at equal depth**: the craft is drawn
  into 480 depth steps (`zscale -240`, `zcenter 65241`), the extra pass replaces and writes depth,
  and the five `0x2000` batches' ordinary pass adds at `EQUAL` with no write, so where two batches
  share a quantised depth one adds onto the other (`docs/ui/selection-screens.md`, "Where the
  glints come from"). An offline replay of the dump hits 6 of the 8 saturated pixels (8 within one
  pixel) but also marks 49 pixels the original does not brighten, so it is not yet a model to
  paint from. Reproducing it is a render change: draw the Pulse PSP craft in the original's order
  (extra pass replace + depth write, other batches strictly greater, the five batches' ordinary
  pass additive at equal depth) with `frag_depth` quantised to the 480 steps, in
  `oag_game::preview` and the hull's pipelines in `oag_mesh::mesh_render`.
- The PS2's `Team Selection` GE (GS) list is unrecorded; the pass is off there
  (`Looks::menu_hull_shine`, PSP only) because a PCSX2 frame shows no gloss.

## Next Steps

1. Decide whether a depth-precision effect is reproduced (maintainer); if yes, first make the
   offline replay match the over-predicted pixels (PPSSPP's software depth interpolation and
   edge rule, `GPU/Software/Rasterizer.cpp`), then wire the draw order above. Evidence needs the
   `Team Selection` `.ppdmp` (re-record with `scripts/psp-ge-dump.py dump` if it is gone).
2. Record the PS2's draw list in PCSX2 and decide the PS2 rule from it.
