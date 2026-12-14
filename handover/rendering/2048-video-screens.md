---
status: re-first
titles: [2048, omega]
updated: 2026-12-14
summary: "2048's screens read about 2x brighter than the original's, the scrolling variant draws without its overlay; Omega's Subway and Square still show stubs"
size: M (50)
difficulty: medium (50)
---

# The track screens: brightness on 2048, stubs on Omega

Evidence: [2048-status.md](../../docs/formats/2048-status.md), "Video screens". 2048's play their
movie; this is what is left.

## Open

- Ours is about 2x brighter than the original on the Empire Climb reference frame, with a bloom
  halo and no broad horizontal bands. The overlay law is read and wired
  ([2048-material-params.md](../../docs/formats/2048-material-params.md), "The video screens' cell
  overlay"); the gap is unexplained.
- `videoscreen_fc02_patternoverlay_scrolling` (71 submeshes) draws without its overlay
  (`Uv2_uv1`, scrolled by `TimeScaler`); the faulty screens' distortions are not drawn.
- Omega ships the same `videoscreen_*` materials with a `ScreenCellTextureSampler`; the cell
  overlay is not wired there and its pixel programs are unread.
- Omega draws stubs on 5 screen draws (Subway 4, Square 1). No movie file ships in its archives
  and its executable holds no `bb2048`/`videobillboard` string.
- Unread: the executable's frame-to-screen bind and the loop flag (`vtable+0x1c(1)` in
  `FUN_8102f41c`). This build loops, chosen.

## Next Steps

1. Explain the remaining 2x: read the original's screen pixels live (Vita3K), or the post
   chain's `alphaTex` and tint, which `wo_composite` leaves unread.
2. Wire the scrolling variant's overlay.
