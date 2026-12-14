---
status: re-first
titles: [2048, omega]
updated: 2026-12-14
summary: "2048 videoscreen box reads 1.1x at matched movie time, faulty distortions undrawn; Omega screen overlay unwired, its Subway and Square show stubs"
size: S (60)
difficulty: medium (50)
---

# The track screens: the 1.1x left on 2048, the overlay and stubs on Omega

Evidence: [2048-status.md](../../docs/formats/2048-status.md), "Video screens", and
[2048-material-params.md](../../docs/formats/2048-material-params.md), "The video screens' cell
overlay", "The scrolling variant" and "The video screens' brightness". 2048's play their movie
through the atlas law.

## Open

- One `videoscreen_*` box on the Empire Climb reference is still about 1.1x the original at the
  movie position of its grid frame (62,59,50 against 56,54,47); the `fc01_video_emissive` screen
  beside it matches to 1 level, so the movie's conversion and the atlas law are not the cause.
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
- Unread: the loop flag (`vtable+0x1c(1)` in `FUN_8102f41c`). This build loops, chosen.

## Next Steps

1. The 1.1x: read the player's movie position at the grid under Vita3K (or two captures a second
   apart) and compare the box at the same frame.
2. Compare an advert card against the original with the atlas's encode applied.
