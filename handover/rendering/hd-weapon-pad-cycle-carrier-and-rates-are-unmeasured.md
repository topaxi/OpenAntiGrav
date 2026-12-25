---
status: measure
titles: [hd]
updated: 2026-12-25
summary: "HD weapon pad: the code carrying pad+0x1b0 into W_Cycle is unfound; cycle rate and cooldown length unmeasured on video"
---

# HD weapon pads: what is left after the red cycle and the light bar glow

Both are wired. Evidence: [rendering/pads.md](../../docs/rendering/pads.md),
[ps3-hdfury-eu/pads.md](../../docs/ghidra/functions/ps3-hdfury-eu/pads.md).

## Open

- **The code that carries `pad+0x1b0` into the program's constant** (`W_Cycle`, `0xce5c4410`) is not
  found: not a pad or base virtual, no `lis 0xce5c` immediate. Needs a read watchpoint.
- The cycle rate (3 keys a second, `DAT_008b4324`) is not timed against video, nor the cooldown
  length (HD's `refresh_time` was not read here) or the cooling constant on screen.
- The `_ne` normal-map lighting terms of the pad program are our own `pad_normal`.
- `specular_exponent_chain` matches its `MUL`/`EX2` by register, not lane (1,449 of 13,948 chains;
  [renderer.md](../../docs/ghidra/functions/ps3-hdfury-eu/renderer.md), 2026-10-12 notes). Not
  pad-specific.

## Next Steps

1. `just build-rpcs3-watchpoints`, then a read watchpoint on a ready pad's `+0x1b0`.
2. Dump the constant on a `place --settle 0.25 --recheck 0.1` frame of a cooling pad.
