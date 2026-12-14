---
status: re-first
titles: [2048, omega]
updated: 2026-12-14
summary: "2048's screens read about 3x brighter than the original's (ScreenCellTexture unread); Omega's Subway and Square still show stubs"
size: M (50)
difficulty: medium (50)
---

# The track screens: brightness on 2048, stubs on Omega

Evidence: [2048-status.md](../../docs/formats/2048-status.md), "Video screens". 2048's play their
movie; this is what is left.

## Open

- Ours is about 3x brighter than the original on the Empire Climb reference frame, with a bloom
  halo and no scanlines. Those screens are `videoscreen_fc02_patternoverlay`, which samples
  `ScreenCellTexture` (`videocell_scanlines*.gxt`) and this renderer does not; its program and
  `fc01_video_emissive`'s are unread.
- Frame budget unsettled: the bench had 6 of 12,951 frames over 16.7 ms with the movie and
  none with `advert_cards = off`, one loaded run each.
- Peak memory is about 250 MB higher with the movie (blob, then a demuxed copy of the packets).
- Omega draws stubs on 5 screen draws (Subway 4, Square 1). No movie file ships in its archives
  and its executable holds no `bb2048`/`videobillboard` string.
- Unread: the executable's frame-to-screen bind and the loop flag (`vtable+0x1c(1)` in
  `FUN_8102f41c`). This build loops, chosen.

## Next Steps

1. Read the `videoscreen_fc02_patternoverlay` and `fc01_video_emissive` fragment programs, wire
   them, and re-judge on the Empire Climb pair.
2. Rerun `just bench-render 2048 --advert-cards on` and `off` on an idle machine, two runs each;
   if the gap stays, upload only when a screen is in view (the advert pass's `Seen`).
