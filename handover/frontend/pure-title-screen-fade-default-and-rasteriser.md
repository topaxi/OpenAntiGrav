---
status: re-first
titles: [pure]
updated: 2026-12-25
summary: "Pure title screen: the 0.1 s default fade is not applied to enabled widgets; the widget rasteriser is unlocated"
---

# Pure's `Title Screen`: the fade default and the rasteriser

The wordmark, the corner logo, the thirteen reveal wipes and the wordmark's 0.1 s fade are drawn:
[title-screen.md](../../docs/ghidra/functions/psp-pure-eu/title-screen.md) and
[pure-status.md](../../docs/formats/pure-status.md).

## Open

- **The original gives every freshly built widget a 0.1 s fade, we apply it only to
  `StartEnabled="false"` images** (`oag_ui::screen::resolve_fade_in`). Widening it waits on where
  the default is written (`FUN_08a3a928`, the allocator `Widget_CreateFromElement` calls) and on
  Pulse's binary sharing the value.
- **The rasteriser that reads a widget's computed rect (`+0x48..+0x54`) is unlocated**, so the
  wipe being a crop and not a stretch rests on one live capture.
- **The Japanese wordmark (`Data.wad` entry 536) is unwired.** No Japanese Pure disc is held.

## Next Steps

1. Read `FUN_08a3a928` for the class default, then the same site in Pulse.
2. Find the draw call behind `Element_UpdateTree`.
