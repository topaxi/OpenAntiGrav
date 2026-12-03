---
status: ready-to-wire
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-03
summary: "The dev overlay's VIDEO row shows only the decoder's label; add codec, resolution and per-frame decode time."
categories: [tooling]
size: S (80)
difficulty: easy (80)
---

# The dev overlay's VIDEO row names the decoder and nothing else

## Open

- `oag_present::perf` draws `VIDEO <label>` on the dev overlay when a movie plays
  (`crates/present/src/perf.rs`, the `Overlay::Dev` branch; the label is `VideoDecoder::label`,
  `crates/game/src/movie.rs`). It says which decoder serves the movie, not what it decodes or what it
  costs, so a slow boot movie or menu backdrop cannot be told apart from a slow decoder without a profiler.

## Next Steps

1. Carry the stream's codec and resolution and the last frame's decode time (a rolling mean over about a
   second) from the decoder to the overlay, and draw them on the one VIDEO row:
   `VIDEO libav h264 1280x720 3.1 ms`. Every decoder (`libav`, the test double, the web path) reports the
   same fields; a field a decoder cannot know is left out, not guessed.
2. Test: the row's text for a known stream; a screenshot of the dev overlay over a boot movie and the menu
   backdrop, read by eye. Kind: wire. About 45 minutes.
