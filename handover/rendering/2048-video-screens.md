---
status: re-first
titles: [2048, omega]
updated: 2026-12-15
summary: "2048 videoscreen box reads 1.2x at every movie frame (a gain, not a phase); faulty distortions undrawn; Omega overlay unwired, stubs on Subway and Square"
size: S (60)
difficulty: medium (50)
---

# The track screens: the 1.1x left on 2048, the overlay and stubs on Omega

Evidence: [2048-status.md](../../docs/formats/2048-status.md), "Video screens", and
[2048-material-params.md](../../docs/formats/2048-material-params.md), "The video screens' cell
overlay", "The scrolling variant" and "The video screens' brightness". 2048's play their movie
through the atlas law.

## Open

- One `videoscreen_*` box on the Empire Climb reference reads about 1.2x the original at every movie frame
  (grid frame 56,55,48 against 68,66,57): a constant gain of 0.83 across the movie, not a phase
  ([2048-material-params.md](../../docs/formats/2048-material-params.md), "The video screens' brightness").
  The `fc01_video_emissive` screen beside it matches to 1 level. Open: the texels Vita3K samples of
  `videoCell_scanlines` against ours' decode (period-4 rows 198, 228, 247, 228).
- Which of an advert card and the movie wins a cell in the original, for a manifest slot: unread
  (we keep the card).
- The faulty screens' own distortions (vertical drift, static, RGB wave) are not drawn.
- Omega ships the same `videoscreen_*` materials (with `_scrolling`, `Bloom` and `RT` forms) and a
  `ScreenCellTextureSampler`; the cell overlay and scroll are not wired there and its programs are
  unread.
- Omega draws stubs on 5 screen draws (Subway 4, Square 1). No movie file ships in its archives
  and its executable holds no `bb2048`/`videobillboard` string.
- The advert-card models are drawn into the same atlas, whose surface encodes sRGB on write:
  whether the cards need the same treatment is unchecked.
- Unread: the loop flag (`vtable+0x1c(1)` in `FUN_8102f41c`). This build loops, chosen. The original holds the
  movie's last frame for at least 1 s after its end (box flat from burst frame 84), but the camera moves after
  GO, so one boot does not tell a hold from a loop.
- Omega: the finding does not carry over as a measurement (no movie file, no memory readout); the cell texture
  `videoCell_scanlines` ships there too, so the decode check applies once the texel read settles it.

## Next Steps

1. The 1.2x: read the texels Vita3K samples of `videoCell_scanlines` (RenderDoc of the screen draw) against
   ours' decode; if they differ, the PVRTII decode of a narrow two-colour pattern is the cause.
2. Compare an advert card against the original with the atlas's encode applied.
