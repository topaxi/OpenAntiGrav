---
status: measure
titles: [hd]
updated: 2026-12-25
summary: "Flipped magstrip floor and sea plane not compared with an original; Amphiseum grid light differs"
---

# HD's flipped magstrip floor and sea plane are not checked against the original

The flip through a temporary (`1 - v` then a `MOV`) is fixed and compared on the pit-box floor and
Talon's start wall ([rcsmodel.md](../../docs/formats/rcsmodel.md), "The flip also arrives through a
temporary"). 2048 and Omega read their own flips (`mesh::rcs::psp2::uv_flip`).

## Open

- `mageffect08`, `mageffect08_lh` and `reflectplane_dc_seawater` now flip by the same rule and no
  pair frame holds the magstrip floor or the `03_track` sea.
- Amphiseum grid floor RMSE is 30 against Talon's 25 on an already-right floor: ours keeps lightmap
  noise from `ile_mesh_combine_tracksurface_01-lmap`, where the original's floor is smoother. The
  pit boxes' lightmap atlas decodes to streaked noise on all three circuits and the chart UVs were
  not rasterised onto it.

## Next Steps

- Capture a magstrip stretch on Amphiseum or Talon's, before and after (15 minutes if already in a
  pair set, otherwise an afternoon with the RPCS3 drive script).
