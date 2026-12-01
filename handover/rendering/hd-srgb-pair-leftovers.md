---
status: ready-to-wire
titles: [hd]
updated: 2026-12-01
summary: "HD: Ship/Track Select craft is not in the backdrop's bloom scene; port the one-tap adaptation ladder; per-circuit spread"
difficulty: medium (50)
---

# The sRGB pair's leftovers

`docs/rendering/hd-track-tone.md`, "The texture unit's decode is the sRGB curve" and "The adaptation averages the
stored bytes". The race scene's adaptation encode is wired. The front end's adaptation was measured on the original's
own scene: `docs/ghidra/functions/ps3-hdfury-eu/front-end-model-lighting.md`, "The adaptation on the front end's own
scene".

## Open

1. **The craft is not in the front end's bloom scene** (Ship Select, capture and live; Track Select's circuit model
   likewise, inferred there: its original reads 0.0041 with the cloud hidden and its scene was not dumped). The
   original draws the craft into the scene the ladder reads; ours draws it after the chain at a constant exposure, so the backdrop
   adapts to the cloud alone (0 hidden, 0.0014 shown, against 0.0145 and 0.0163 to 0.017) under the track block, and
   play exposes the backdrop by about 3.97 where the original does by 3.4 to 3.5 (computed from the read adapted
   values and the two blocks, not read in play).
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

1. **Wire item 1** (half a day to a day): draw the preview into the backdrop's scene layer
   (`Renderer::prepare_fury_scene`, `settle_fury_backdrop`; today only `oag_game::flyer` uses it) from both
   `capture::preview_pass` and `picker_stage`, with the `0.5` output scale and no `adapted_fury` tone; keep
   `--fury-adapted-luma` pinning the chain. `SceneLayer` hands out no depth buffer, so the preview needs its own. Expected: ours
   adapts near 0.0177 to 0.0183 against 0.0145, one 8-bit step high. **Accept** on ours' adapted
   value within `1 / 255` (0.0039, one 8-bit step) of `+0x25c`, or exposure within 4 %, not on 3 % of the luma:
   one step there is 27 %. 0.0177 passes, today's 0 fails.
2. **Then items 2 and 3**, `hd-srgb-ladder` (half a day to a day): one bilinear tap per texel, split-screen
   rectangles, `scripts/rpcs3-hd-adapt-probe.py` and `scripts/hd-adapt-ladder.py` to check, several frames a page.
