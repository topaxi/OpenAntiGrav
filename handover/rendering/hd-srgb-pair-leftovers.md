---
status: ready-to-wire
titles: [hd]
updated: 2026-12-01
summary: "HD: port the one-tap adaptation ladder (Ship Select now the clean check); Track Creation model not in the bloom scene; per-circuit spread"
difficulty: medium (50)
---

# The sRGB pair's leftovers

`docs/rendering/hd-track-tone.md`, "The texture unit's decode is the sRGB curve" and "The adaptation averages the
stored bytes". The race scene's adaptation encode is wired. The front end's adaptation was measured on the original's
own scene: `docs/ghidra/functions/ps3-hdfury-eu/front-end-model-lighting.md`, "The adaptation on the front end's own
scene".

## Open

1. **`Track Creation`'s circuit model is not in the front end's bloom scene.** Ship Select's craft is (capture and
   live, `front-end-model-lighting.md`, "The craft wired into the scene": ours' scene luma 0.01811 against 0.01749,
   adapted 0.01895 against 0.01451, the rest is item 2). The circuit model is inferred to be in the original's scene
   (it reads 0.0041 with the cloud hidden) but its scene was not dumped. Dump one frame there
   (`scripts/rpcs3-hd-adapt-probe.py --scene-addr 0xC1920000`) before wiring it the craft's way
   (`capture::preview_pass::SceneCraft`, `menu_stage::craft_layer`).
2. **The original's one-tap ladder is not ported.** 1080p sizes, the same on a race and on the front end: 960x540,
   480x270, 240x135, 120x67, 60x34, 30x18, 16x10, 8x6, 4x4, 2x2, 1x1. Over six race frames the exact ladder takes the
   per-frame error against `+0x25c` from -4.2..+5.9 % to -0.3..+3.7 % (mean +2.0 to +2.4 %). On the front end's dark
   still pages it decides more: `Cell Selection` reads +13.9 % today, and the ladder on ours' own scene bytes +2.9 %.
   Its rounding is not pinned (no one rule fits every dump). 135 to 67 does not fit the halving rule renderer.md reads
   off `FUN_003b4690`.
3. **The front end's re-encode** (`hd_bloom.wesl` `fs_reduce_first`, the `Computed` arm) is the 2.2 power. The dumps
   say the sRGB curve (the inverse of what the Fury present decodes with). Alone it closes nothing (`Cell Selection`
   +10.6 %, Campaign -2.6 %), so land it with item 2, scoped to the Fury backdrop's chain: a circuit with no
   `.rcsmodel` shares the `Computed` arm and was not measured.
4. **Per-circuit spread** (stddev bias R G B, ours minus theirs, 2026-12-01): Sebenco +1.70, +0.83, -0.93; Metropia
   +1.01, +0.66, +0.54; `talons-pack` +1.74, +3.33, +2.59; the other twelve HD race pairs are within 1.2 on every
   channel. Not tuned to.
5. **The Anulpha pair's lane and floor under the craft read 2 to 4 grey over** since the adaptation encode moved (more
   glow). The original's readback on that frame's moment (GO board lit) sits high, but the term is not read.

## Next Steps

1. **Items 2 and 3**, `hd-srgb-ladder` (half a day to a day): one bilinear tap per texel, split-screen
   rectangles, `scripts/rpcs3-hd-adapt-probe.py` and `scripts/hd-adapt-ladder.py` to check, several frames a page.
   Ship Select is now the clean check: ours' scene is within 3.5 % of the original's, so the ladder alone should take
   0.01895 to about 0.0145. `menu backdrop: adapted luma` at debug gives ours' value on any `--menu-page` capture.
2. **Then item 1** (a capture, then half a day of wiring).
