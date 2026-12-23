---
status: ready-to-wire
titles: [2048]
updated: 2026-12-23
summary: "2048 start line: wire the beam's measured alpha-over blend; the purple panels were a Vita3K artefact; terrace canopies still darker"
categories: [rendering]
size: M (50)
difficulty: hard (35)
---

# 2048's start line: the beam's blend and the terrace canopies

2026-12-16, `2048-grid-scenery` (after `2048-start-beam`). Landed: Vita alpha tests read the picture's alpha when their own
programs `kill` on it (`oag_rcs::gxp::alpha_kill`), so Queens Mall's and Empire Climb's trees draw, and
`fc06_lambert_scalar_emissive_alpha` adds `D^2 * Constant1` ([2048-material-params.md](../../docs/formats/2048-material-params.md),
"The alpha test reads the diffuse alpha", "The canopy's colour").

## Open

- **The beam** (#1408), ready to wire: `SRC_ALPHA`/`ONE_MINUS_SRC_ALPHA` on colour and alpha, depth test on, depth write
  off, no extrusion, after the depth-writing blended draws.
  Keep the alpha write: the beam leaves `a^2 + dst_a * (1 - a)` in the target, which feeds the glow
  ([2048-material-params.md](../../docs/formats/2048-material-params.md), "The start beam is unlit"). Replaces the HD
  `SRC_COLOUR`/`ONE` equivalence for the Vita file. Omega: not checkable, no GPU capture and its header carries no factor.
- **The terrace canopies read darker than the original's** in the wide box (465, 148, 110 by 14): theirs `(72,59,43)`, ours
  `(61,50,38)`. The original's program is read ("The canopy's colour": `D^2 * (NOVAColor.rgb + sun * NOVAColor.a +
  Constant1)`); whether our build does that on these submeshes is unchecked.
- **The purple panels, the floor light under them and Altima's violet are closed**: a Vita3K decoding artefact, nothing to
  draw ([2048-material-params.md](../../docs/formats/2048-material-params.md), "The short-level fault over the compare
  pairs", lists the untrustworthy boxes per pair). Only a console picture could add to it.
- **Omega: checked, applies, not wired.** 90 `fc06_lambert_scalar_emissive_alpha` files and 33 `fc06_lambert_alpha`; Omega's
  builder already reads the alpha lane for every material, the `D^2 * Constant1` add is `!ps4`-gated until its GCN program is
  read (`crates/rcs/examples/gcn_dump.rs`).
- **The cutout reference** is HD's `0.5`, chosen; the Vita programs carry it in a literal word (`sa10`/`sa14`, an `f16` `0.5`
  in the uniform image) that is not decoded yet.

## Next Steps

1. Wire the beam's blend (under an hour; no capture needed) and compare on the `mall` and `empire-climb` pairs.
2. Check our path for the tree submeshes (`nova_vertex` with `PROGRAM_PICTURE_ADD`) against the law above.
