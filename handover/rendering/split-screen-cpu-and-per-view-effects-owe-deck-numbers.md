---
status: blocked-hardware
titles: [all]
updated: 2026-12-24
summary: "Split screen owes Steam Deck numbers for CPU, recording modes and per-view effects; per-view effect buffers remain"
categories: [tooling]
---

# Split screen: what is owed

Evidence: [`split-screen.md`](../../docs/rendering/split-screen.md) ("Cost", "Prepare and record",
"Per-view blur", "Per-view glow", "Per-view exposure", "Per-view FSR 3") and
[`render-bench.md`](../../docs/tools/render-bench.md) ("Split CPU on the notebook", "Encoder finish
and the uniform uploads", "Threaded views", "Overlapped recording"). Bindless on the Deck is in
[its own thread](bindless-textures-could-take-a-fifth-of-a-views-cpu.md).

## Open

- **Steam Deck, not measured.** The encoder-finish commands (`render-bench.md`); the threaded and
  overlapped recording A/B (`OAG_SPLIT_RECORDING`, both measured slower on the notebook, so
  `interleaved` is the default); per-view blur, glow and exposure: pipelined and CPU medians of one
  view, 2h and 2v, with stills (commands in `split-screen.md`).
- **Per-view effect buffers** are what is left of the uploads (exhaust, sparks, clouds, shadow
  geometry, beams, advert cards; `exhaust-upload` alone is about 35 us a view on Pulse).
- **Not built**: a persistent or spinning recording worker (a persistent pool would need `unsafe`
  lifetime erasure).
- **Not looked at**: how the per-view FSR 3 history settles in motion; the overlay's FSR 3 rows are
  idle in a split (no timestamps on the per-view chains).
- **Not drawn in a split**: the zoom streak and Omega's distortion.
- The other circuits' `Tone` values were not read for per-view exposure.
- Pulse and PS2 stills were judged by eye on two circuits only.

## Next Steps

1. One Deck session: run all the commands above (about 15 minutes each block).
