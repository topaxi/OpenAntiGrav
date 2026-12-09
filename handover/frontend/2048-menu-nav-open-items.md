---
status: ready-to-wire
titles: [2048]
updated: 2026-12-09
summary: "2048 menu walk closed three dead ends; left: FE_ADHOC, the mode tap's fade-in gate, end-page strip walk"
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
- The map's bottom-right mode tap is wired (`docs/formats/2048-frontend.md`, "The map's mode tap");
  its two icons are drawn from the disc's `mini_spcampaign`/`mini_mpcampaign` art (pixel-matched to
  the original's frame); not wired: the fade-in gate, the multiplayer redirect and the badge strip's
  `ProfileRedirect`.
- A screen entered by Back starts on its first tile: unmeasurable (the original has no pad focus).
- The end-race strip's buttons (`RaceSummary`, `ObjectiveSummary`) were not walked one by one: the
  exit and Escape are covered by `campaign_return_2048_ground_truth`.

## Next Steps

1. Extend `no_tile_the_pad_reaches_is_a_dead_end` to the end pages once a cheap route to them exists.
