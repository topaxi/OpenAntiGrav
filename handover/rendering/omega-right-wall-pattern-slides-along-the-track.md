---
status: measure
titles: [omega]
updated: 2026-12-26
summary: "On four HD-era Omega grids the right wall's pattern sits 6 to 26 px off along the wall; camera, floor and left side agree"
---

# Omega's right wall draws its pattern shifted along the track

Seen once the craft stood exactly where the original's does
([grid-layout.md](../../docs/ghidra/functions/ps4-omega-eu/grid-layout.md)). On `omega/anulpha-pass`, `chenghou-project`, `tech-de-ra` and
`vineta-k` the original's right wall panels sit further towards the camera than ours, by 6 to 26 px at 1920 near the frame's edge. The wall's
own long edges, the floor beside it and the left side agree to 1 or 2 px, so it is not the camera or the craft. It was there before the grid moved
(Anulpha `+7.2` and `+13.2` px, now `+5.9` and `+11.7`), and none of the ten 2048-era circuits shows it.

## Open

- Whether the pattern is the wall's texture coordinates or its geometry: the wall is one profile drawn along the track, so a shifted panel looks the
  same either way. Not looked at in the model.

## Next Steps

1. Subtract the panel positions of the right wall from the left wall's in Anulpha Pass's track model, and compare with the picture's shift
   back-projected onto the wall (about an hour). A constant distance along the track points at the texture coordinates or a node transform.
2. Check HD's own pairs of the same four circuits for it.
