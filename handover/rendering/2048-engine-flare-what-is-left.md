---
status: re-first
titles: [2048, omega]
updated: 2026-12-16
summary: "2048 sprite flare: ratio and ramp wired; grid streak still ~3x too bright (fragment program unread); jitter, Mall on-off glow, Omega draw open"
categories: [rendering]
size: M (50)
difficulty: medium (50)
---

# 2048's sprite flare: what is left

The law, the tuning file and what ours draws are on
[engine-flare.md](../../docs/ghidra/functions/vita-2048-eu-v104/engine-flare.md). Addresses below are in
`/2048/eboot-vita-2048-eu-v104.elf`.

## Open

- **Visibility ratio: wired 2026-12-16** (same-frame, on the GPU, in the sun flare's pass; the original's is a hardware
  query read about two frames late, so ours answers a frame or two sooner). The grid is still too bright on the long
  streak: on `mall` ours is about three times the original's excess over the road (see engine-flare.md, "The visibility
  ratio and the ramp"). The ratio does not explain it, so the fragment program below is the lead.
- **Fragment program and colour fringe (re first).** Whether the sprite's program squares the texel, as `LensFlare_fp`
  does ([lens-flare.md](../../docs/ghidra/functions/vita-2048-eu-v104/lens-flare.md)), and what it does with the
  dispersion `(1 - facing) * 0.3`. If it squares, ours is too bright.
- **Radius jitter range (re first).** The draw reads `flare+0x254` (the fourth word of `+0x248`); ours draws 0..1,
  HD's range.
- **Mall's on-off centre glow (measure).** The centre rival (46 units) shows the glow in some grabs and not others of
  one boot, at a ratio of 1.00 while off in one boot. No term of the read law explains it; ours draws it steadily.
- **Own-craft sprite (re first).** The draw hides the followed craft only in camera modes `{2, 6, 7, 9, 12}`
  (`camera+0x3c`); ours always hides it (chosen). Which mode is which camera is unread.
- **HD's 0.75 size scale on 2048 (re first).** Ours multiplies the half-height by it (chosen). The draw multiplies the
  rows of the camera matrix from `FUN_81018768` by the half-height; whether they are unit length is unread.
- **Read and not drawn:** `Flare Depth Bias` -0.46 and the chromatic dispersion. The 0.2 s ramp is drawn.
- **Omega: checked, applies, not wired.** It registers the same settings (strings `0x0189d123`, `0x0189d14f` in the
  v1.07 eboot) and names two files, `ShipEffectsTweaks_HDFURY.txt` (`0x0188ef9b`) and `..._2048.txt` (`0x0188efd3`).
  Which craft reads which and its draw function are unread, so ours keeps HD's law there.

## Next Steps

1. Fragment program (measure the grid streak first: `mall` row y 175 of ours against y 168 of the original): the draw submits to batch class 6 through `0x8128a9b6`; the batch is registered by `0x8128b108`
   and flushed by `0x8128aa8c`, which takes the program from `manager + class * 0x6c + 0x81010`. Find who fills that
   for class 6, then `python3 scripts/vita-usse.py disasm` the program.
2. Jitter: find the writer of `flare+0x254`; ours already advances the engine light's wander per slot.
3. Mall, live: `vita-2048-pair.py --walk --event "2048 - Event 2" --ram-read 'vq=[0x815249a8]+0x0:hex672'` gives the
   ratios per grab. The flare objects were not found by scanning for their vtable word `0x81514e48`; reach them from
   the ship instead and read the alpha at `+0x190`, or patch out the submit at `0x8127260c` for an A/B. Most boots
   stall on the intro card, so allow several.
