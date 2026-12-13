---
status: re-first
titles: [2048, omega]
updated: 2026-12-13
summary: "2048's track ad screens show videobillboardN stubs; the original plays bb2048.mp4 on them (3x4 atlas, one cell per screen)"
size: M (55)
difficulty: medium (55)
---

# 2048's track video screens show their stubs

Evidence: [2048-status.md](../../docs/formats/2048-status.md), "Video screens". The loader report names the draw count;
`oag_render::gantry::video_screen_draws` finds them.

## Open

- Nothing plays on the screens (ten native circuits, 12 to 97 draws each; Park's start-grid panel is one).
- Unread: how the executable binds the video's frames and remaps each screen's UVs to a cell (the cell order is inferred
  from the stubs' team tags, confidence 75). `FUN_8102f41c` stores the player at `DAT_8151c570`; `FUN_8102f624` is called
  from `FUN_8115f3ac`.
- Omega: no `bb2048` string, no `.mp4`, and no loaded draw binds a stub; what its screens show is unread.

## Next Steps

1. Read the bind (xrefs to the player's frame texture) and confirm the cell order against an original frame.
2. Cheap first step: one decoded frame a screen, through the movie pipeline (`oag_video` demux, `oag_avcodec`).
3. Then playback in race: decode off the render thread, upload per frame, `just bench-render` before and after.
