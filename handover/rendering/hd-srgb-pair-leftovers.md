---
status: ready-to-wire
titles: [hd]
updated: 2026-12-01
summary: "HD: Track Creation model not in the bloom scene; per-circuit spread; Vineta K and Metropia read brighter after the ladder (ladder ported)"
difficulty: medium (45)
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
2. ~~The original's one-tap ladder is not ported.~~ **Ported** (`hd-srgb-ladder`, 2026-12-01): the level sizes read off
   `FUN_003b4690` (the first halving truncates, so 135 gives 67), one tap per texel, 8 bits a level, over the stored
   bytes, with the sRGB curve on the Fury backdrop's chain. Ship Select 0.01878 to 0.01450 against the original's
   0.01451, `Cell Selection` 0.04865 to 0.04272 against 0.04270, on this machine's RADV; **the 8-bit rounding is the
   GPU's** and llvmpipe lands Ship Select a byte high (0.01724). `front-end-model-lighting.md`, "The one-tap ladder,
   ported". Open: what a GPU other than RADV reads on Ship Select (one 8-bit step there is 27 %).
3. ~~The front end's re-encode is the 2.2 power.~~ **Wired** with item 2: `Params::adapt_srgb`, set on the Fury
   backdrop's chain. A circuit with no `.rcsmodel` still shares the `Computed` arm with the 2.2 power, **not measured**.
4. **Per-circuit spread** (stddev bias R G B, ours minus theirs, 2026-12-01): Sebenco +1.70, +0.83, -0.93; Metropia
   +1.01, +0.66, +0.54; `talons-pack` +1.74, +3.33, +2.59; the other twelve HD race pairs are within 1.2 on every
   channel. Not tuned to.
5. **The Anulpha pair's lane and floor under the craft read 2 to 4 grey over** since the adaptation encode moved (more
   glow). The original's readback on that frame's moment (GO board lit) sits high, but the term is not read.
6. ~~Ship Select's craft rotates in 60 Hz steps~~ **Wired** (`menu-tweens`): the craft is redrawn over the backdrop's
   kept field between backdrop frames with the chain's adaptation held (`docs/rendering/between-ticks.md`, "The front
   end"); the bloom and adaptation measurements are untouched, each backdrop frame still adapts once.

## Next Steps

1. **Item 1** (a capture, then half a day of wiring).
2. **Vineta K and Metropia pairs rose** (grey MAE +0.146 and +0.104) when the ladder lowered ours' adapted value there
   (0.2810 to 0.2717, 0.2338 to 0.2247): more glow on frames where ours already read bright. The original's
   `+0x25c` on those two circuits has not been read; one probe each
   (`scripts/rpcs3-hd-adapt-probe.py`) says whether the ladder or the glow is the residual.
