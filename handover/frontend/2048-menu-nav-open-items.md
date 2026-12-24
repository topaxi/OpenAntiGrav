---
status: ready-to-wire
titles: [2048]
updated: 2026-12-24
summary: "2048 Profile: statistics and HD campaign pages not drawn; map rank callout and multiplayer redirect open"
size: M (40)
difficulty: medium (45)
---

# 2048 menu walk: what is left

Walk and fixes: `docs/formats/2048-frontend.md`, "Menu walk" and "The map's badge strip". Test:
`crates/game/tests/vita_2048_menu_walk_ground_truth.rs`.

## Open

- `profile_stats` draws no panel: seven counters (speed pads, weapon pads, laps, zones, barrel
  rolls, side shifts, photos) our profile does not record
  (`docs/ghidra/functions/vita-2048-eu-v104/profile-panel.md`, "The statistics page").
- `profile_hdCampaign` (`ProfileHDCampaign`) is not loaded, so `Profile`'s right arrow is grey
  where the original's is live; the panel's grow-in, the hull's drag turntable and its livery
  colour are not drawn.
- The rank callout under the strip (`TouchHomeButton_Draw`, `0x810fa8e0`) is not drawn.
- The strip's multiplayer redirect is not wired: there is no session for it to lead to.
- A screen entered by Back starts on its first tile: unmeasurable (the original has no pad focus).

## Next Steps

1. Statistics page: read the writers of the seven counters, record them from then on, draw
   `0x810ca2da` and `0x810ca0ca`.
