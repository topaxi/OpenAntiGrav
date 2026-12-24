---
status: measure
titles: [pulse]
updated: 2026-10-13
summary: "Our field closes into formation slower than the original's; capture a Pulse campaign cell and compare"
---

# Pulse's original opponent: close what it does not match yet

Pulse's original driver is built (`oag_ai::original`, `oag_physics::rail::apply`) and flies the
races ([ai.md](../../docs/gameplay/ai.md#the-original-driver-recovered-2026-10-11),
[ai-controls.md](../../docs/ghidra/functions/psp-pulse-usa/ai-controls.md)). This is what it does
not yet match or prove.

## Open

- **Our field closes into formation slower than the original's.** Same law,
  same tables: in `hard-park` the original's medians fall to the `48` lower
  stop by 10 s (median gap `-25` to `-48`); ours hold `75` to `102` on or
  behind their slots. At skill `0.9` the median is `50.2` live against our
  `60.5`. Airbrakes are not it (0.0-0.1 % of samples), and the throttle
  reaches the engine unclamped (`101.7`, asserted). Either the craft's
  speed at a throttle or the line it holds differs; numbers in ai.md.
- **No campaign cell was captured.** The comparison is the Single Race
  capture; `AI_ResolveSkillScale`'s campaign branch has no live leg.
- **The steering and the lane planner have no live leg**, and how much of
  the line the rail holds is not separated (NOP `0x088548dc` and log).
- **Mapped, not measured** (each named in `oag_raceplay::original_ai`'s
  header): own sample, lap progress, lookahead walk, contacts from the wall
  response only (no craft-to-craft), race time from the green light, grid
  order. A cell with no rung shuffles at level 1, chosen.
- **The session hook has no automated test** (it needs a GPU-built stage);
  a windowed front-end walk is its only evidence.
- **Replays** do not record the mode; none records an opponent race yet.
- **`StartBoost`** at the launch (`ai-stats.md`) is still unwired.
## Next Steps

1. Capture a Pulse campaign cell on PPSSPP (`scripts/psp-ai-thrust.py`, after
   `CellSelection_CommitSelection`) and run the same comparison as
   `original_ai_ground_truth.rs` against it: the campaign branch's first live
   leg.
2. Chase the formation gap: log one opponent's speed, throttle and lateral
   error over 10 s on both sides (PPSSPP: `racer+0x50`, `driver+0x0c`, the
   lane point) and compare with `Race`'s own.
3. Give the steering a live leg: log the lookahead sample and the lane ring at
   `Ai_ComputeControls`' entry and recompute the steer.
