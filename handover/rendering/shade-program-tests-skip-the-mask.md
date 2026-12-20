---
status: blocked-hardware
titles: [hd, 2048, omega]
updated: 2026-12-20
summary: "ADR-0123 step 1a is wired (every program test asks the 64-bit mask, pixels equal); only the Deck and S24 scene-GPU numbers are owed"
categories: [rendering]
size: S (65)
difficulty: easy (65)
---

# Program tests ask the mask: the Deck and S24 numbers are owed

Landed: every compare on a row's program in `shade.wesl` and `mesh.wesl` goes through `program_in`,
and the mask is 64 codes (`program_codes`, `program_codes_hi`). Pixels are equal on every title and
Zone; the desktop `scene` GPU numbers are in `docs/rendering/hires-gpu-levers.md` ("A program from 31
up shares bit 31"): 2048 Altima -8 % at 4K, HD Talon's Junction inside noise.

## Open

- The Steam Deck and S24 `scene` GPU span, old against new, at 800p, 1080p and 4K (ADR-0123,
  decision 4).

## Next Steps

1. On the Deck, build `main` before the change (`c284286cd6`) and after (the commit that lands this),
   each `cargo build --release -p oag-game --features perf-probe`, and alternate them at each size
   with `OAG_RENDER_GPU_BENCH=100 <bin> <image> --race --no-audio --mode single_race --ticks 300
   --size WxH --screenshot <png>`, reading the median of `Scene::render GPU` and `track solid,
   shaded` (`docs/tools/render-bench.md`, "On the Steam Deck"). Same on the S24. Quote the
   minimum of four medians each side, on HD Talon's Junction and 2048 Altima.
