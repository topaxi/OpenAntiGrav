---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-04
summary: "2048's combat craft do not clear Sol's gap under our driver; a Sol race box field can hold rivals that never lap"
size: M (40)
difficulty: medium (35)
---

# 2048's combat craft do not clear `sol`'s lip

Our driver's defect, exposed by lane `2048-grid-field` (2026-12-04) when 2048-era grids began
flying each rival's own hull. **AI behaviour: spawn on opus or stronger.**

## Open

- Seven combat craft (`<Team>2048\1`) at VENOM: four of five teams complete no flying lap in
  12,000 ticks. Table and cause analysis of the earlier hulls:
  [`ai.md`, "A lip on a descent is taken nose up"](../../docs/gameplay/ai.md#a-lip-on-a-descent-is-taken-nose-up-2026-11-17).
- A drawn field of agility and speed craft only still failed at Novice (one craft of seven with no
  flying lap), so the rule is marginal for those too.
- `2050 - Event 6-1` and `2050 - Event 8` author seven combat craft on `sol`; ours at their class
  was not run. Omega's `sol` with a 2048-era pick draws the same craft and was not run.
- `sol_ground_truth`'s 2048 field is pinned to the hulls the rule was measured on.

## Next Steps

1. `OAG_REVIEW_FINDINGS=1 OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all -E 'test(/combat_craft_clear_the_gap/)'`
   is the failing case; the fix removes the guard, the `#[ignore]` and the pinned field.
2. Measure the authored events' own class, and Omega's `sol` with a `Feisar2048` pick.
