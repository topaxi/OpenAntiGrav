---
status: measure
titles: [hd]
updated: 2026-12-01
summary: "HD: port the one-tap adaptation ladder and check the front-end encode; Ship Select adapts 10x low; per-circuit spread"
difficulty: medium (40)
---

# The sRGB pair's leftovers

`docs/rendering/hd-track-tone.md`, "The texture unit's decode is the sRGB curve" and "The adaptation averages the
stored bytes". The race scene's adaptation encode is wired.

## Open

1. **The front end's encode** (`hd_bloom.wesl` `fs_reduce_first`, a `Computed` scene: the Fury backdrop, a circuit
   with no `.rcsmodel`) is still the 2.2 power, **chosen, not measured**. The original runs the same chain with the same
   sRGB packer there. The sRGB curve moved ours away from the live values on all four pages, but ours' front-end scene
   is darker than the original's, so that does not decide it. A scene dump of a front-end page
   (`scripts/rpcs3-hd-adapt-probe.py`, its scene address read for that page) run through `scripts/hd-adapt-ladder.py` would.
2. **Ship Select adapts to about 0.0014 on an unpinned `--menu-page` capture** against the original's live 0.0163 (both
   encodes, read through a temporary shader readback). Compare captures pin the value (`--fury-adapted-luma`) and play
   does not, so play likely exposes the backdrop by about 3.95 where the original does by 3.43 (inferred, not read in
   play). Cause not read; the craft not being in the backdrop's scene layer is the candidate
   (`docs/ghidra/functions/ps3-hdfury-eu/front-end-model-lighting.md`).
3. **Per-circuit spread** (stddev bias R G B, ours minus theirs, 2026-12-01): Sebenco +1.70, +0.83, -0.93; Metropia
   +1.01, +0.66, +0.54; `talons-pack` +1.74, +3.33, +2.59; the other twelve HD race pairs are within 1.2 on every
   channel. Not tuned to.
4. **The Anulpha pair's lane and floor under the craft read 2 to 4 grey over** since the adaptation encode moved (more
   glow). The original's readback on that frame's moment (GO board lit) sits high, but the term is not read.
5. **The original's one-tap ladder is not ported.** 1080p sizes: 960x540, 480x270, 240x135, 120x67, 60x34, 30x18,
   16x10, 8x6, 4x4, 2x2, 1x1. Over six frames the exact ladder takes the per-frame error against `+0x25c` from
   -4.2..+5.9 % to -0.3..+3.7 %; the mean goes from +2.0 % to +2.4 %, so judge the port on the per-frame spread, not
   on the mean. 135 to 67 does not fit the halving rule renderer.md reads off `FUN_003b4690`.

## Next Steps

One follow-up lane, `hd-srgb-ladder`, takes both:

1. **Port the original's ladder taps** (item 5), half a day to a day: re-read the size loop of `FUN_003b4690` for other
   resolutions, one bilinear tap per texel, split-screen rectangles, then verify with `scripts/rpcs3-hd-adapt-probe.py`
   over several frames (one frame cannot decide: `docs/rendering/hd-track-tone.md`, "The adaptation averages the stored
   bytes").
2. **Check the front end** (item 1), 1 to 2 hours: dump one front-end page (Campaign Selection is the brightest, so the
   least quantised), run `scripts/hd-adapt-ladder.py` on it, then change the `Computed` re-encode or record why not.
