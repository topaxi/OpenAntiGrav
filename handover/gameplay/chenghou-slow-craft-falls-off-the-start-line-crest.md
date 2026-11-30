---
status: measure
titles: [pure]
updated: 2026-11-30
summary: "Pure Chenghou Project: an original-driver craft at speed ~60 falls off the start-line crest and its rescue re-feeds the same fall, seven times"
categories: [gameplay]
---

# Chenghou Project: a slow craft falls off the start-line crest

A defect to fix. `docs/gameplay/ai.md`, "Chenghou Project: a slow craft falls off the start-line
crest", has the observation; `pure_original_ai_ground_truth::the_field_finishes_chenghou_project`
allows slot 6 seven respawns until it is fixed (was two).

## Open

- Why slot 6 climbs to the start line at speed ~60 in lap 3 (Venom, holding a Disruptor, shield
  ~96): a stun, a slow-down, the driver's own speed target, or the Disruptor's arm.
- Why it drops off at line index ~70 at that speed and not at racing speed.
- Why the rescue at ~3124 re-feeds the same climb: the rescue point, or the speed it leaves with.

## Next Steps

1. Reproduce: `OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all -E
   'test(/pure_original_ai_ground_truth::the_field_finishes_chenghou_project/)' --no-capture`,
   print slot 6's `driver.index`, speed, `pickup.weapon` and stun/slow timers from tick 10900 (1 hour).
2. Fix the cause, then set the allowance back to two.
