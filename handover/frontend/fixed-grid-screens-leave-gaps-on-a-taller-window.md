---
status: measure
titles: [all]
updated: 2026-11-28
summary: "Some screens keep the original's fixed grid on a 4:3 window, leaving bars top and bottom; top and bottom should meet the viewport's edges"
categories: [frontend]
---

# Fixed-grid screens leave gaps on a taller window

2026-11-28, the maintainer: "some screens that don't follow the native original resolution,
example the Pulse PSP end result screen on a 4:3 screen, has a gap on top and bottom, instead the
top and bottom should be properly aligned with the top and bottom of the actual viewport."

## What exists

- A source's front end places widgets in its own grid (`oag_display::space::Space`: the PSP's
  480x272, the PS2's 640x448 shown at 480/272). `crate::render::letterbox` fits that grid into
  the window without distortion, so on a window taller than the grid (4:3, a phone held
  upright, a 16:10 Deck at some sizes) the grid is centred with empty bands above and below.
- Some screens already lay out against the viewport rather than the fixed grid (the menus with
  safe-area handling, the HUD), so the behaviour differs screen by screen. Which screens do
  which has not been listed.
- **The fly-by panel already does this** (maintainer, 2026-11-28; `docs/gameplay/race-intro.md`,
  "The panel on a window that is not 480:272"): on a taller window the top bar is flush to the
  top edge and the bottom bar to the bottom edge, each drawn against a 480:272 viewport at that
  edge; on a wider window the bars extend sideways in whole `hex_bg.mip` tiles; at 480:272 it is
  byte-identical. Code: `DrawLists::extend_width`, `frame_bottom` and `Overlay::draw`. It only
  shows under `aspect = "free"`: the default `psp` aspect keeps the viewport at the authored
  shape. **That is the mechanism to reuse**, not a second one.
- Reported example: Pulse PSP's end-of-race results screen (`docs/ui/endrace-screens.md`) on a
  4:3 window shows a gap at the top and the bottom.

## Open

1. **Census (measure first).** For each front-end and end-race screen on each title, at 4:3
   and at 16:10, does it fill the viewport's height, or is it boxed? A headless screenshot per
   screen per aspect (`oag-game --screenshot` with a forced window size, read by eye) and a
   table here. Include the end-race screens of every title, the pause menu, loading, the
   campaign screens, the launcher, and the split-screen end-race layout.
2. **The rule to wire.** Top-anchored widgets sit on the viewport's top edge, bottom-anchored
   ones on its bottom edge, and the background fills the whole viewport (stretched or extended
   by its own art, never a bar), while the grid keeps its aspect horizontally. What counts as
   top- or bottom-anchored comes from the screen's own layout: the original's XML positions (a
   widget in the grid's top or bottom band) or our TOML layouts' anchors where we author them
   (`docs/architecture/menus.md`). Decide per family whether to extend the grid vertically
   (more rows of space between the bands) or anchor bands; reuse the fly-by panel's (above), so there is one.
3. **Do not regress the original's own look at its own aspect.** At 16:9 (the PSP's 480/272)
   every screen must stay byte-identical to today's; the compare pairs are taken there.

## Next Steps

1. A scout or sonnet `oag-capture`-style census lane (headless screenshots at 4:3 and 16:10,
   every title's screens), filling the table above. About 2 hours, confidence 50.
2. A wire lane per screen family the census finds boxed, starting with Pulse's end-race
   results, with acceptance: at 4:3 the screen's top widgets touch the viewport's top within a
   pixel and its bottom widgets the bottom, no empty band; at 16:9 byte-identical to main.
