---
status: re-first
titles: [pulse, hd]
updated: 2026-12-25
summary: "Who writes the per-frame depth override (display+0x1180, instance+0x11c) is unread in both titles"
categories: [rendering, tooling]
---

# Draw order: the depth override's writer is unread in Pulse and HD

The sort (one queue, twelve bits of layer over twenty of depth) is recovered in both titles:
[draw-order.md](../../docs/rendering/draw-order.md) (with its named divergences) and
[renderer.md](../../docs/ghidra/functions/ps3-hdfury-eu/renderer.md), "The enqueue idiom". The
`SortRoot.cpp` lead is refuted and `FrontendRoot`'s queue entry is a layer-boundary matrix swap,
not a HUD draw (same page).

## Open

- **Writer of the override.** Pulse `display+0x1180`, HD `instance+0x11c` (initialised to the
  `0xffffffff` sentinel by `RenderManager_Construct`). A sweep of `stw`/`stfs`/`sth` at `+0x11c`
  (153 hits in 123 functions) is negative: an indexed store or a second base.
- What the `0x40000000` set holds and what its distance test is (draw-order.md).
- Which class each of HD's five enqueue sites belongs to (under 50): `0x00084e08`, `0x000a3c38`
  (file `Camera.cpp`, weakest), `0x000ba268`, `0x00109028` (`MagstripWake.cpp`), `0x0012fba8`
  (`BombManager.cpp`, computes its own depth). They have no static caller, so only a vtable search or
  a live trace names them. The second live-queued vtable (`0x00867e58`) is unidentified.
- `oag_mesh::mesh::rcs` leaves every PS3 chunk on `LAYER_DEFAULT`.

## Next Steps

- Find the write of `instance+0x11c` (bracket an enqueue site, or a write watchpoint).
- Read `MagstripWake.cpp`'s other functions for a vtable naming `0x00109028` at slot `0x1c`.
