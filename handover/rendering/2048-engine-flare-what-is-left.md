---
status: re-first
titles: [2048, omega]
updated: 2026-12-16
summary: "2048 sprite flare: the query is wired; grid shuffle, sun sphere, dispersion, dropout, camera modes, Omega open"
categories: [rendering]
size: M (50)
difficulty: medium (50)
---

# 2048's sprite flare: what is left

The law, the tuning file and what ours draws are on
[engine-flare.md](../../docs/ghidra/functions/vita-2048-eu-v104/engine-flare.md). Addresses below are in
`/2048/eboot-vita-2048-eu-v104.elf`.

## Open

- **The grid shuffle (re first, gameplay).** The flag is read, how the original permutes is not; a plain seeded shuffle
  would be ours. An event with `M_BSHUFFLEGAMEMODEGRID` deals its authored seven into a new
  slot order each race; ours keeps the authored order, so on the Mall the centre rival is always AG Systems 3, the one ship
  whose query reads 1.00 and whose glow therefore sits on the cap (`engine-flare.md`, "The line-up moves the centre rival").
  This is what is left of "too static" at the start line. The order must come off the roster seed (replays, network play).
  Seen on `2048 - Event 2` (slots 1 to 7; `3` is AG Systems 3, `x` is AG Systems 1 or 2, which the capture cannot tell apart):
  authored order `x x x x x 3 3`, run A `x x x x 3 x 3`, run B `x x x 3 3 x x`, run C `x x 3 x x x 3`.
  Start at the field's name string `m_bShuffleGameModeGrid` (`0x814dc240`, v1.04 eboot): its registration gives the offset in
  the game mode object, beside `m_pGridShipModelData`
  ([game-mode-base-fields.md](../../docs/ghidra/functions/vita-2048-eu-v104/game-mode-base-fields.md)); then find what reads
  that byte where the grid's craft are created.
- **On the cap after GO (measure).** Ours' rivals sit on the 0.75 cap 24 to 26 % of the time against the original's 46 to
  55 %, at the same spread. Not the query; distances and who hides whom are not separated (`engine-flare.md`, "The alpha").
- **The sun's query (ready to wire).** The original draws the same sphere for the sun, radius 120, and leaves what the frame
  clips out of both counts; ours is a disc of radius 60 that counts it as hidden (`lens-flare.md`, "What our code has").
- **Flicker near 0.6 at speed (measure).** About 8 % of the original's steady-flight reads; an update the emulator skipped?
- **2048's speed widening (measure).** Ours' view scale peaks at 1.39 against the original's 1.49, runs not aligned.
- **Visibility ratio: wired 2026-12-16**, with the original's sphere, centre, one-update lag and 30 Hz jitter (same-frame, on the GPU, in the sun flare's pass; the original's is a hardware
  query read about two frames late, so ours answers a frame or two sooner).
- **Fragment program: read 2026-12-16** (`engine-flare.md`, "The fragment program and the batch"): it squares the texel
  and averages three alphas, which is what ours does at zero dispersion; the sprite now binds the file's mip chain under
  the loader's -1.5 bias. The `mall` grid streak (ours y 175) is **not a flare draw**: it stays with every flare, sun-pass
  and craft draw removed. Next: find which scenery draws it (a track strip, drawn thin and bright where the original's
  is a dim five-row band) and compare that material; that is a track-material lane, not this one.
- **Dispersion and the depth bias (read, not wired).** The split is `(1 - facing) * 0.3` as a uv shift of three fetches;
  the second axis (`0.5 d`?) needs the vertex program's literal registers checked, and a Vita3K translation
  (`vita3k -s`) of program #52 would lift the read above 85.
- **Per-craft random start: wired 2026-12-16** (`engine-flare.md`, "What ours does with the start delay"). Open behind
  it (re first): what keeps the HD Campaign's craft at start 0 (craft or campaign not separated, confidence 60), and
  whether a first entry with the intro cameras leaves a longer state-0 window than the 5.1 s read after Retry. Next
  read: the three callers of `0x812c7e2c` (`0x812b47e2`, `0x812c1e8c`, `0x812c8164`); whether the HD ship path reaches
  them separates craft from campaign.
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
2. Read how `M_BSHUFFLEGAMEMODEGRID` permutes the seven, wire it (first Open item), then look at the start line again.
3. Mall, live: done 2026-12-16 (flare objects found by the word `0x813d774d` at `+4`, 8 per grid, alpha at `+0x190`,
   start at `+0x104`); the dropout above is what is left of it.
