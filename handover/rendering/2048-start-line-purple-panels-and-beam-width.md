---
status: measure
titles: [2048]
updated: 2026-12-16
summary: "2048 start line: canopies draw; the original's purple panels at the line's ends and the beam's width/blend are not located"
categories: [rendering]
size: M (50)
difficulty: hard (35)
---

# 2048's start line: the purple panels and the beam, what is left

2026-12-16, `2048-grid-scenery` (after `2048-start-beam`). Landed: Vita alpha tests read the picture's alpha when their own
programs `kill` on it (`oag_rcs::gxp::alpha_kill`), so Queens Mall's and Empire Climb's trees draw, and
`fc06_lambert_scalar_emissive_alpha` adds `D^2 * Constant1` ([2048-material-params.md](../../docs/formats/2048-material-params.md),
"The alpha test reads the diffuse alpha", "The canopy's colour").

## Open

- **The purple panels** at the ends of Queens Mall's start line (and Empire Climb's, fainter) are in no model, material,
  effect or table read ("The start line's purple panels: not found"). Capture the original's draws near the line (Vita3K GPU
  capture; `2048-vita-captures` owns the grid captures) and read the submesh, its material and state.
- **The terrace canopies read darker than the original's** in the wide box (465, 148, 110 by 14): theirs `(72,59,43)`, ours
  `(61,50,38)`. Not explained.
- **The beam** (#1408): about 80 levels of red over the road on Empire Climb against about 10 in the original, one row tall
  against a five-row soft band; blend factors and the width are unread (`2048-material-params.md`, "The start beam is unlit").
  Same capture.
- **Omega: checked, applies, not wired.** 90 `fc06_lambert_scalar_emissive_alpha` files and 33 `fc06_lambert_alpha`; Omega's
  builder already reads the alpha lane for every material, the `D^2 * Constant1` add is `!ps4`-gated until its GCN program is
  read (`crates/rcs/examples/gcn_dump.rs`).
- **The cutout reference** is HD's `0.5`, chosen; the Vita programs carry it in a literal word (`sa10`/`sa14`, an `f16` `0.5`
  in the uniform image) that is not decoded yet.

## Next Steps

1. One Vita3K GPU capture of the Queens Mall grid (about half a day, a capable model not required): draws near x 640 to 700,
   z 1243 to 1247, their blend state and the beam's vertex output.
2. Wire what it names; a thing without its trigger stays undrawn.
