---
status: measure
titles: [all]
updated: 2026-12-08
summary: "A wall on a flying lap still lowers the speed plan one step per tick: on a coarse line one touch takes a sample several steps down"
size: S (50)
difficulty: medium (40)
---

# A flying-lap wall still steps the speed plan once per tick

Lane `ai-learner` (2026-12-08) fixed the launch and the climb from the grid
(`docs/gameplay/ai.md`, "The climb from the grid"). A wall on the climb now lowers
each sample once. Every other wall still lowers it once per tick of the lookback:
`Step::PerTick` in `crates/ai/src/plan/lower.rs`.

## Open

- **One touch on a flying lap.** Where the line's samples are further apart than a tick's
  travel, one wall takes a sample down 0.96 to the `k`th power, `k` being the ticks the
  craft spent on it.
  - Pulse's line is about 2.3 units per sample, so `k` is about 1 at racing speed.
  - The fixture oval's line is 16.8 units per sample, and the website's is also coarse, so
    `k` is several there.
  - No flying-lap case has been seen yet. The website's graze was on the standing lap.
- **Per sample for every wall made Pulse worse** (measured in the same lane): over the Ace
  `ai_speed_plan_sweep` the lone rows went 76 to 73 clean, the field rows 132 to 113, and
  `07_Track`'s lone lap went 49.0 to 54.5 s. The per-tick compounding is what makes a slow
  hairpin converge inside `MAX_TRIES`, so this rule cannot simply be widened.

## Next Steps

1. Find a flying-lap wall on a coarse line that the per-tick step over-lowers. Candidates
   are the website's track with its current grid, or a custom track. If none turns up,
   close this thread.
2. If one does turn up, scale the step by line spacing rather than switching rule: step a
   sample `ceil(k * spacing / pulse_spacing)` times. A Pulse line keeps today's step that
   way. Measure it on `speed_plan_ground_truth` and the sweep before and after.
