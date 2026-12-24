---
status: measure
titles: [hd]
updated: 2026-12-25
summary: "HD: ships, boost, shields and pads not compared at a matched pose; no original frame of the holographic billboards"
---

# HD/Fury rendering accuracy: what was never compared

The frame darkness, sky luma, bloom, light cone and billboard findings are closed and recorded on
[renderer.md](../../docs/ghidra/functions/ps3-hdfury-eu/renderer.md) and
[rcsmaterial.md](../../docs/formats/rcsmaterial.md).

## Open

- **Not compared at a matched pose:** ships, exhaust, boost, weapons, shield hits and pads.
- **No original frame of the holographic billboards or the `wes_` plumes.** Ours is judged against
  the microcode only; a `Write Color Buffers`-on RPCS3 frame of an Amphiseum or Modesto board would
  settle brightness and hue.
- **`FENCT` sets the condition register** (confidence 60) rests on `dc_lightcone`; a register watch
  on a Talon's Junction cone draw would test it.
- The 29 `sourceImage` binds of `FUN_003b4690` are unread.
- `scripts/hd-frame-compare.py` writes `<pair-dir>-compare/` beside its input, so from a worktree it
  overwrites the shared reference folder: point `--pair-dir` at a scratch copy.

## Next Steps

1. Boot RPCS3 and compare a ship with boost, shield hit and pad at a matched pose.
