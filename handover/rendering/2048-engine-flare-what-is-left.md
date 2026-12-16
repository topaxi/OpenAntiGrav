---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-16
summary: "2048 sprite flare: Mall on-off glow read (random per-craft start delay, ready to wire); jitter, dispersion, one-grab dropout, Omega open"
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
  query read about two frames late, so ours answers a frame or two sooner).
- **Fragment program: read 2026-12-16** (`engine-flare.md`, "The fragment program and the batch"): it squares the texel
  and averages three alphas, which is what ours does at zero dispersion; the sprite now binds the file's mip chain under
  the loader's -1.5 bias. The `mall` grid streak (ours y 175) is **not a flare draw**: it stays with every flare, sun-pass
  and craft draw removed. Next: find which scenery draws it (a track strip, drawn thin and bright where the original's
  is a dim five-row band) and compare that material; that is a track-material lane, not this one.
- **Dispersion and the depth bias (read, not wired).** The split is `(1 - facing) * 0.3` as a uv shift of three fetches;
  the second axis (`0.5 d`?) needs the vertex program's literal registers checked, and a Vita3K translation
  (`vita3k -s`) of program #52 would lift the read above 85.
- **Radius jitter range (re first).** The draw reads `flare+0x254` (the fourth word of `+0x248`); ours draws 0..1,
  HD's range.
- **Per-craft random start (ready to wire; read and measured 2026-12-16).** The glow is not a flicker: `+0x104` is the
  flare's start time and each craft draws it once on the grid (`engine-flare.md`, "The start delay"): while the craft state
  is 0 (grid and countdown), every update with `rand() % 60 == 0` sets `start = age + rand31 / 2^31 * 3.8`; the ramp
  `clamp((age - start) * 5, 0, 1)` then lights it over 0.2 s, and nothing switches it off again. Ours ramps from the race
  load, so every rival is lit from frame one. **Scope:** measured on the base campaign's Queens Mall (native 2048 craft); on the HD Campaign's Modesto Heights grid (HD-lineage craft) every flare has `+0x104 = 0` and is on from the start, so wire the delay for native craft and keep the immediate ramp for HD-lineage ones (not separated from the campaign; one boot of each). **To wire:** a per-craft `start` (infinite at the race load), the 1 in 60 draw
  per grid tick from the race's seeded `Rng` (never the wall clock; the draw is cosmetic, keep it out of the state hash
  or make it part of the render state), the ramp from `start`. Pin with a test on the draw's law, not on the pixels. The
  mode word `[0x8189bf3c + 0x11d50] == 1` (start chosen on the first update) is unread.
- **One-grab dropout (read: not the query; probably Vita3K).** About 1 lit grab in 12 shows no glow on any craft while the
  draw ran (`+0x190` kept) and the query read 1.00 around it; `engine-flare.md`, "The start delay". Open: a boot at
  `high-accuracy: true`, and one on another circuit.
- **Own-craft sprite (re first).** The draw hides the followed craft only in camera modes `{2, 6, 7, 9, 12}`
  (`camera+0x3c`); ours always hides it (chosen). Which mode is which camera is unread.
- **HD's 0.75 size scale on 2048 (re first).** Ours multiplies the half-height by it (chosen). The draw multiplies the
  rows of the camera matrix from `FUN_81018768` by the half-height; whether they are unit length is unread.
- **Read and not drawn:** `Flare Depth Bias` -0.46 and the chromatic dispersion. The 0.2 s ramp is drawn.
- **Omega: checked, applies, not wired.** It registers the same settings (strings `0x0189d123`, `0x0189d14f` in the
  v1.07 eboot) and names two files, `ShipEffectsTweaks_HDFURY.txt` (`0x0188ef9b`) and `..._2048.txt` (`0x0188efd3`).
  Which craft reads which and its draw function are unread, so ours keeps HD's law there.

## Next Steps

1. ~~Fragment program~~ (read, see Open). Identify the scenery strip at `mall` y 175 by a draw capture (RenderDoc under
   `OAG_WGPU_DEBUG=1`) and hand it to a track-material lane.
2. Jitter: find the writer of `flare+0x254`; ours already advances the engine light's wander per slot.
3. Mall, live: done 2026-12-16 (flare objects found by the word `0x813d774d` at `+4`, 8 per grid, alpha at `+0x190`,
   start at `+0x104`); the dropout above is what is left of it.
