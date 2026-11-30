---
status: measure
titles: [pure]
updated: 2026-11-30
summary: "One Pure front-end text widget writes `scale= \"0.8\"` with a space; it reads now, the screen is unchecked"
size: XS (60)
---

# A spaced `scale= "0.8"` on one Pure front-end widget

Pure's `Hud` layout writes `scale= "0.8"` on one front-end text widget (`Data.wad` entries 426 and 443). The
attribute reader has accepted the space since the HUD outline work, so the widget's scale changed with it.

## Open

- Whether that screen now matches the original has not been looked at.

## Next Steps

1. Find the screen those entries lay out, render it and compare it with a PPSSPP software frame.
