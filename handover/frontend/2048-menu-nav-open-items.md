---
status: ready-to-wire
titles: [2048]
updated: 2026-12-08
summary: "2048 menu walk closed three dead ends; left: FE_ADHOC, a pointer route map to mode grid, resting tile on Back, end-page strip walk"
size: S (20)
difficulty: easy (25)
---

# 2048 menu walk: what is left

Walk and fixes: `docs/formats/2048-frontend.md`, "Menu walk". Test:
`crates/game/tests/vita_2048_menu_walk_ground_truth.rs`.

## Open

- `FE_ADHOC` on the mode grid is the measured enabled blue and still refused by note. The capture shows
  an ad-hoc game list behind it (`10-adhoc-game-list.png`); wiring a "no ad-hoc session" page would
  need a decision on the look.
- A pointer-only player cannot go from the map to the mode grid on screen (home square to `Home`, its
  tick back to the map). Read what `TouchHomeButton`'s `moderedirect="GameModeChoice"` is for in
  `eboot.elf` (about 20 minutes).
- A screen entered by Back starts on its first tile, not the one left from; unmeasured.
- The end-race strip's buttons (`RaceSummary`, `ObjectiveSummary`) were not walked one by one: the
  exit and Escape are covered by `campaign_return_2048_ground_truth`.

## Next Steps

1. Read `moderedirect` in the 2048 executable, then give the map a pointer route to the mode grid.
2. Extend `no_tile_the_pad_reaches_is_a_dead_end` to the end pages once a cheap route to them exists.
