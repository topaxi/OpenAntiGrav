---
status: measure
titles: [2048]
updated: 2026-12-23
summary: "2048 start line: the beam's blend is wired; teal speed pads show under it on mall, and Omega's beam program is unwired"
categories: [rendering]
size: S (40)
difficulty: hard (35)
---

# 2048's start line: the beam's blend

2026-12-16, `2048-grid-scenery` (after `2048-start-beam`). Landed: Vita alpha tests read the picture's alpha when their own
programs `kill` on it (`oag_rcs::gxp::alpha_kill`), so Queens Mall's and Empire Climb's trees draw, and
`fc06_lambert_scalar_emissive_alpha` adds `D^2 * Constant1` ([2048-material-params.md](../../docs/formats/2048-material-params.md),
"The alpha test reads the diffuse alpha", "The canopy's colour").

## Open

- **Teal under the beam** on `mall`: the far speed pads (slot 0) lie under the see-through beam in ours, the original
  frame has no teal there (columns 470 to 530, up to 80 levels of green). Mall's road around the beam carries the
  emulator's purple fault, so Empire Climb is the better reference for this beam.
- **Vineta K's start line** (DLC1) draws `cf_startline` with `fc01_effects_vscroll_emissive_alpha`, ours lit and
  alpha-over. Arena's and bridge's blend is inferred from the `_glow` capture (confidence 70).
- **Omega's beam: checked, applies, not wired.** Its program is unlit like the Vita's and ours draws it lit
  ([2048-material-params.md](../../docs/formats/2048-material-params.md), "The start beam is unlit").
- **The terrace canopies are closed**: our path computes the program's terms, and the darker box was the original's
  view sitting about 10 px lower (measured; its camera tripod shake is the inferred cause) ([2048-material-params.md](../../docs/formats/2048-material-params.md),
  "The canopy's colour").
- **The purple panels, the floor light under them and Altima's violet are closed**: a Vita3K decoding artefact, nothing to
  draw ([2048-material-params.md](../../docs/formats/2048-material-params.md), "The short-level fault over the compare
  pairs", lists the untrustworthy boxes per pair). Only a console picture could add to it.
- **Omega: checked, applies, not wired.** 90 `fc06_lambert_scalar_emissive_alpha` files and 33 `fc06_lambert_alpha`; Omega's
  builder already reads the alpha lane for every material, the `D^2 * Constant1` add is `!ps4`-gated until its GCN program is
  read (`crates/rcs/examples/gcn_dump.rs`).
- **The cutout reference** is HD's `0.5`, chosen; the Vita programs carry it in a literal word (`sa10`/`sa14`, an `f16` `0.5`
  in the uniform image) that is not decoded yet.

## Next Steps

1. Find why the far speed pads show teal under the start beam where the original's frame has none (pad state during
   the countdown, or the camera sitting lower there).
