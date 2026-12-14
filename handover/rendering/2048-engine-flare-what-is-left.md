---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-14
summary: "2048 sprite flare: visibility ratio to wire; fragment program, jitter range, Mall on-off glow and Omega's draw unread"
categories: [rendering]
size: M (50)
difficulty: medium (50)
---

# 2048's sprite flare: what is left

The law, the tuning file and what ours draws are on
[engine-flare.md](../../docs/ghidra/functions/vita-2048-eu-v104/engine-flare.md). Addresses below are in
`/2048/eboot-vita-2048-eu-v104.elf`.

## Open

- **Visibility ratio (ready to wire).** The draw `EngineFlare_DrawSprite` `0x81271e94` returns at a ratio of 0.1 or
  less and multiplies it into the alpha; ours uses 1. Live on Mall it reads 0.2 to 1.0.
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
- **Read and not drawn:** the 0.2 s ramp from `flare+0x104` (saturated long before a grid frame) and
  `Flare Depth Bias` -0.46.
- **Omega: checked, applies, not wired.** It registers the same settings (strings `0x0189d123`, `0x0189d14f` in the
  v1.07 eboot) and names two files, `ShipEffectsTweaks_HDFURY.txt` (`0x0188ef9b`) and `..._2048.txt` (`0x0188efd3`).
  Which craft reads which and its draw function are unread, so ours keeps HD's law there.

## Next Steps

1. Wire the ratio (about one session). The query centre is `flare - 0.75 * node Z` (`EngineFlare_Update`
   `0x8127143c`), its size the authored `Flare Occluder Radius` 1.2, the ratio `passed / total` lagged by a triple
   buffer (`VisQuery_DrawAll` `0x8129e1e4`, `VisQuery_Resolve` `0x8129e104`). Ours has a depth probe of the same kind
   for the sun (`oag_fx::sun_flare`). Check it against the live ratios on the engine-flare page.
2. Fragment program: the draw submits to batch class 6 through `0x8128a9b6`; the batch is registered by `0x8128b108`
   and flushed by `0x8128aa8c`, which takes the program from `manager + class * 0x6c + 0x81010`. Find who fills that
   for class 6, then `python3 scripts/vita-usse.py disasm` the program.
3. Jitter: find the writer of `flare+0x254`; ours already advances the engine light's wander per slot.
4. Mall, live: `vita-2048-pair.py --walk --event "2048 - Event 2" --ram-read 'vq=[0x815249a8]+0x0:hex672'` gives the
   ratios per grab. The flare objects were not found by scanning for their vtable word `0x81514e48`; reach them from
   the ship instead and read the alpha at `+0x190`, or patch out the submit at `0x8127260c` for an A/B. Most boots
   stall on the intro card, so allow several.
