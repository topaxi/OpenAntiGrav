---
status: ready-to-wire
titles: [2048]
updated: 2026-12-17
summary: "2048 map: the badge strip's Profile screen is nearly empty; the rank callout and multiplayer redirect are not drawn"
size: M (40)
difficulty: medium (45)
---

# 2048 menu walk: what is left

Walk and fixes: `docs/formats/2048-frontend.md`, "Menu walk" and "The map's badge strip". Test:
`crates/game/tests/vita_2048_menu_walk_ground_truth.rs`.

## Open

- `Profile`, which the map's badge strip opens, draws only its two arrows: the stat panel and the
  model are not drawn (`docs/formats/2048-frontend.md`, "The map's badge strip").
- The rank callout under the strip (`TouchHomeButton_Draw`, `0x810fa8e0`) is not drawn.
- The strip's multiplayer redirect is not wired: there is no session for it to lead to.
- A screen entered by Back starts on its first tile: unmeasurable (the original has no pad focus).

## Next Steps

1. Read `Profile`'s widgets in the disc's XML and draw the stat panel from the profile store.
