---
status: re-first
titles: [hd]
updated: 2026-12-25
summary: "HD strip menu: label 8.7 units low, title scramble undrawn, underline blink and arrow dimming unsettled, HD-style backdrop unvalidated"
categories: [frontend, rendering]
---

# HD's strip menu: what is left

The tab, underline, chrome title font, settings rows and pause blocks are drawn as
`Block_Item.cpp` draws them: [menu-blocks.md](../../docs/ghidra/functions/ps3-hdfury-eu/menu-blocks.md),
[hd-frontend.md](../../docs/formats/hd-frontend.md), "Still open on the strip". The Fury point-cloud
backdrop has its own thread, [fury-backdrop-pass-graph-is-measured-and-ours-differs.md](fury-backdrop-pass-graph-is-measured-and-ours-differs.md).

## Open

- **The strip label sits 8.7 authored units too low inside its tab** (real cap top 8.27 below the
  tab's top, ours 17.0). It is our font atlas' ascender headroom. Correct it with per-role `.fnt`
  metrics, not a negative `TAB_TOP_PAD` (`crates/ui/src/menu/skin.rs`).
- **The main menu title authors `random="true"`**, a character scramble reveal; we draw it plain.
- **The underline blink** (8 ticks on, 9 off at 60 Hz, `HorizMenu_LayoutBlocks`) is implemented at
  confidence 70, but five captures all show it lit.
- **`FrontEnd_IsFuryStyle`'s writer is unread**; the served page's colour stands in
  (`oag_game::boot::sprites::fury_style`). Look at the settings-save handler `0x0024b408`.
- **The list arrows' dimming** when a step is impossible (`0x3fffffff` in the capture) is unread.
  Ours lights both except on a disabled row.
- **`transition_secs` is 0.5 where `<HorizMenu>` authors `transition="0.4"`** and `delay="0.2"`
  (`crates/hd/src/frontend.rs`). Unsettled whether it is a page change time or the widget's own
  screen-entry animation.
- **The HD style's `<BackgroundAnim>` backdrop draws nothing on HD** (`menu_scene` is Omega only).
  Whether the original draws it is not validated
  ([menu-backdrop-scene.md](../../docs/ghidra/functions/ps3-hdfury-eu/menu-backdrop-scene.md), "Not drawn").

## Next Steps

1. `just rpcs3-record` a few seconds of the HD main menu: settles the blink, and on the HD style
   settles whether a backdrop is drawn.
2. Find what reads `<HorizMenu>`'s `transition` in `EBOOT.elf`, or time a page change and a screen
   entry from that recording.
