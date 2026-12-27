---
status: re-first
titles: [hd]
updated: 2026-12-27
summary: "HD spot lights light the road; the craft casts no shadow from them, and two Metropia differences remain"
categories: [rendering]
---

# HD spot lights: what is left

The lights are drawn (`docs/rendering/hd-spot-lights.md`).

## Open

- The craft throws no shadow from a spot light. The original renders a shadow map per light
  (`RenderSpotShadowMaps`) in which only craft cast; our `shadow` factor is 1. At Chenghou Project
  Reverse lap-50 and Metropia lap-83 it is the largest visible difference.
- Chenghou Project Reverse lap-50: the road ahead is brighter than the original's, and the fade
  with distance has no term in the read program (`docs/rendering/hd-spot-lights.md`).
- Lit surfaces read about 1.3 times the original's at Metropia lap-83
  (`docs/rendering/hd-spot-lights.md`, "What does not fit yet").
- Moa Therma Reverse lap-50 lights a wall and road the original leaves dark; check it first once
  the spot shadow map draws.
- The hull is lit by no spot light here; the original's Chenghou hull looks whiter on the wings.
  Whether HD's hull programs have `Spot` variants is not read.
- Metropia lap-83: the glass panel wall on the right is black in ours and shows a brown
  reflection in the original.
- Metropia lap-83: the inner barrier has a white spot mid-frame, smaller and warmer in the
  original.

## Next Steps

Read `RenderSpotShadowMaps` (projection, resolution, filter) and draw the craft into a map per
listed light, bound beside `spot_table`.
