---
status: measure
titles: [pulse, pure]
updated: 2026-12-28
summary: "Unread: whether the finish director's start takes the latched station; Pure and PS2 Pulse have no destroy camera stations in ours."
size: S (50)
difficulty: medium (50)
---

# The wreck camera's latched station: what is left

The latch, the cut and the re-pick are wired on Pulse (PSP), HD, 2048 and Omega:
[camera.md](../../docs/ghidra/functions/psp-pulse-usa/camera.md) ("The craft's latched station"),
[destroy-camera.md](../../docs/ghidra/functions/ps3-hdfury-eu/destroy-camera.md) (the same section).

## Open

- **The finish director's start** (`finish_camera`) takes the node nearest the player. Whether the
  original's start goes through `Camera_SetSubject`, which would prefer the latch, is unread.
  `race-finish.md` has the d-pad's left and right calling it, for other craft (which never latch).
- **A wreck does not slide in a headless time-trial capture** (the race ends on it), so the
  re-pick has not been seen on a picture of ours; the original re-picks at frame 169 at the first
  Talon's place.
- **Pure** latches (`ship-destroy.md`, `0x08925f00`) but ours reads no `Camera` nodes off its
  circuits (`circuit_effects` is unread for Pure), so a Pure wreck keeps the chase camera.
- **PS2 Pulse**: station aims not wired (the port is PSP-disc only), so no camera there either.

## Next Steps

1. Wreck-free capture on PPSSPP: finish a race with the player's latch on a station other than the
   nearest (pick the line position from the census), read the director's node on `F+61`.
2. Census Pure's `track.vex` for `Camera` nodes with aims, then wire its `circuit_effects`.
