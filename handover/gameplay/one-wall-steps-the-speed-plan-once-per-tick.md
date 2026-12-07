---
status: measure
titles: [all]
updated: 2026-12-08
summary: "One wall lowers the speed plan one step per tick, so on a coarse line one touch takes a sample several steps down"
size: M (40)
difficulty: hard (40)
---

# One wall steps the speed plan once per tick

Lane `ai-learner` (2026-12-08) fixed the launch from the grid (`docs/gameplay/ai.md`,
"The climb from the grid"). The graze half of its brief, "one graze does not cause dozens of
successive lowerings", is open.

## Open

- **The mechanism.** `SpeedPlan::lower` (`crates/ai/src/plan/lower.rs`) steps once per tick of
  the lookback. A sample the craft spends `k` ticks on comes down by 0.96 to the `k`th power in
  one failure.
  - Pulse's line is about 2.3 units per sample, so `k` is about 1 at racing speed.
  - The fixture oval is 16.8 units per sample and the website's line is also coarse, so `k`
    is several on both.
  - Proof: `plan::tests::a_wall_on_the_climb_lowers_each_sample_once`, ignored, run with
    `OAG_REVIEW_FINDINGS=1`.
- **Both scopes tried regress Pulse** (numbers in the doc section):
  - per sample for every wall made the sweep slower and less clean;
  - per sample on the climb only broke `ai_clean_lap_gate`'s `06_Track` FLASH zero-contact
    row.
- **The site no longer reproduces the graze** with its current geometry and handling.

## Next Steps

1. A spacing-aware step that leaves a Pulse line's step as it is. For example, step a sample
   `ceil(k * reference / spacing)` times, where `reference` has to be a length with a reason,
   not Pulse's sample count. Measure it on `ai_clean_lap_gate` (all 48 rows),
   `speed_plan_ground_truth` and the Ace sweep, before and after.
2. If no reason-bearing reference turns up, close this thread with the measurement.
