---
status: re-first
titles: [hd]
updated: 2026-12-27
summary: "HD: what still shows at a glance after the last fidelity lane: a light beam, a far rock face, cloud roll"
categories: [rendering]
---

# HD: visible misses that are left

The green floor strips, Sebenco's walls and ice tunnel, Ubermall's road and Vineta K's tunnel glass
are drawn (`docs/formats/rcsmaterial.md`, the four sections of 2026-12-27, and
`docs/ghidra/functions/ps3-hdfury-eu/gantry-clock.md`, "The circuit's material curves"). These were
seen beside them and not followed.

## Open

- **Anulpha Pass Reverse lap-33:** the original has a light beam over the green tower that ours does
  not draw. The chevrons there are also at another phase, and the billboards are brighter in the
  original.
- **Vineta K lap-67, the left pane:** the far rock face behind the glass is a flat dark teal in the
  original; ours shows its texture. Fog or light of one `0x20` chunk in the behind-the-glass target.
- **Sol 2 Reverse lap-67 (rmse 0.147):** the clouds' roll. The pair does not record the draw count
  it depends on (`docs/ghidra/functions/psp-pulse-usa/clouds.md`, "Open differences").
- **Omega and 2048 draw `d_s_n_r` without its maps** (Omega 169 chunks, generic; 2048's program
  unread), and Omega's `track_coloured_specular_displacement*` (239) and `mr_coloured_specular` (86)
  generic. Read on HD, wiring open.
- **The capture clock's lag.** `FLAME_CLOCK_LAG_S` (`scripts/compare_env.py`) was fitted on the engine
  flame and now also shifts the circuit's material curves, where lag 0 scores better at The Amphiseum
  lap-83 (rmse 0.052 against 0.068). So the lag is probably the flame's own and not the clock's.
  Settle it by reading, not by a new fit. Captures only; a live race has one clock.

## Next Steps

1. Vineta K: tint the behind-the-glass target (`OAG_TINT_MATERIALS=1` with `OAG_DUMP_BEHIND_GLASS`)
   to name the chunk, then compare its fog pair with the envsettings' alternate one.
2. Anulpha: list the blended materials near the tower that the loader report calls undrawn.
3. Sol 2: read the sprite records of `CloudGroup_Draw` (`0x002e8548`) in the pause of the frame.
4. The lag: read which write of the frame context's `+0xc4` the flame's `time` and a material curve
   each take within one frame (`docs/ghidra/functions/ps3-hdfury-eu/gantry-clock.md`).
