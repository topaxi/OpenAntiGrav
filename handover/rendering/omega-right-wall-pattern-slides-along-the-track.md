---
status: measure
titles: [omega]
updated: 2026-12-26
summary: "Four HD-era Omega grids: the right wall's pattern is 6 to 26 px off; likely the walls' unported panel ray march"
---

# Omega's right wall draws its pattern shifted along the track

Seen once the craft stood exactly where the original's does
([grid-layout.md](../../docs/ghidra/functions/ps4-omega-eu/grid-layout.md)). On `omega/anulpha-pass`, `chenghou-project`, `tech-de-ra` and
`vineta-k` the original's right wall panels sit further towards the camera than ours, by 6 to 26 px at 1920 near the frame's edge. The wall's
own long edges, the floor beside it and the left side agree to 1 or 2 px, so it is not the camera or the craft. It was there before the grid moved
(Anulpha `+7.2` and `+13.2` px, now `+5.9` and `+11.7`), and none of the ten 2048-era circuits shows it.

## Open

- **Likely cause, not proved (confidence 65): the walls' displacement march is not drawn.** HD's own pairs of the same four circuits agree to
  0 px in the same regions, so the shared layout and reader are right. Omega's walls name another family than HD's, `*_displacement2out` and
  `track_surface_displaced2out`, with a displacement map, and Chenghou's program carries `Cg_PanelDisplacement`
  ([shader-census.md](../../docs/rendering/shader-census.md)). The law is read for the 2048 roads
  ([panel-displacement.md](../../docs/ghidra/functions/ps4-omega-eu/panel-displacement.md)): it samples the maps at a coordinate shifted along the
  view ray, which slides the pattern most where the wall is seen at a low angle and leaves its edges alone. Not checked: that the other three
  circuits' wall programs march too, and that the size and sign fit.

## Next Steps

1. Read the lightmapped wall program of `track_surface_displaced2out` (Anulpha; patch `data08.psarc`) for the march and its `Depth`
   (`cargo run -p oag-rcs --example gcn_dump`), and work out the shift at 1600,480 in the pair against the measured `+10,+3` px.
2. If it fits, draw it as the 2048 roads' march is drawn, for this family, and re-render the four pairs.
