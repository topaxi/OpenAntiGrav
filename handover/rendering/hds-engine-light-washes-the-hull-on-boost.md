---
status: measure
titles: [hd]
updated: 2026-12-25
summary: "HD hull: bay 1.3x too bright, rest flame size, _n1 wing rims, probe blend corners and Deck cost"
---

# HD's hull: the bay is too bright, and the rest flame and `_n1` rims are unmeasured

The boost wash on Assegai and Harimau is the original's (confidence 85,
[renderer.md](../../docs/ghidra/functions/ps3-hdfury-eu/renderer.md), "The original washes
`Assegai` and `Harimau` at a real boost the way ours does"). Do not tune the bloom or drop the
craft binding to hide it. The hull's probes and nozzle jewel are wired
([hd-ship-materials.md](../../docs/rendering/hd-ship-materials.md), "Finding 5"). Capture tool:
`scripts/rpcs3-hd-hull-light.py` (`team`, `flare`, `inject`, `boost`).

## Open

- **The bay is about 1.3 times too bright** on every circuit (Talon's Junction box `927,785
  13x20`: ours (17.2, 24.7, 45.9), original (9.1, 16.0, 33.2); Sol 2 (20.8, 28.8, 46.8) against
  (11.3, 18.7, 39.8)). Candidates: the light's `D` and falloff exponent at the housing, the
  `256/255` round trip, the hull's vertex-colour multiplier. The original's per-vertex `TC2` at
  rest is readable (`HOOK_TGT=f50000` and the hull's fragment program word, attribute 4 at the
  draw's index list end).
- **Rest flame:** ours a little larger and lower; the `LightsShape` per-frame index schedule is
  unread.
- **Probes:** two tight corners blend a section pair two apart where `Probes::locate` takes
  neighbours (weights, confidence 70). 2048's 28 `.probes` (different layout) and Omega's
  `.shprobes` are unread. The Deck cost is estimated; the lever is blending an opponent every
  second tick. Assegai's wings and pods read low in luma (0.29-0.40 against 0.59-0.62).
- **White wing rims on the `_n1` skins** are not the SPU term; whether the original shows them is
  unread. No original nitro frame exists (every `_n1` row is padlocked on a fresh RPCS3 profile)
  and the iridescent overlay is not drawn.

## Next Steps

1. Match the start pose exactly (the original is 1.8 m higher) and measure the rest flame's box
   against the original's 45 x 45 px.
2. Compare per-vertex `TC2` with ours on the same chunks to find the 1.3x.
3. `just bench-render hd` on the Deck, with and without probes (a one-line `Option::filter` in
   `Scene::new`).
4. Walk Team Selection to an `_n1` row and read the wing rims at rest in the original.

The drawn-hull shake has its own thread:
[hds-drawn-hull-shakes-off-its-body.md](hds-drawn-hull-shakes-off-its-body.md).
