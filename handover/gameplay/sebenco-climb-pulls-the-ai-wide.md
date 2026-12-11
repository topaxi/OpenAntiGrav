---
status: measure
titles: [all]
updated: 2026-12-11
summary: "Feed-forward gated, matrix re-run; open: Omega subway walls, 2048 cathedral Novice floor, sol jump loop, 13_Track floor, HD respawns"
size: M (55)
difficulty: medium (50)
---

# Sebenco Climb pulls the AI wide on the climb

Lane `pure-ai-slow-circuits`, 2026-12-10. Manor Top's half of the report is
fixed (`docs/gameplay/ai.md`, "A gap is approached at the plan's pace"); this
is the other half. Evidence: `docs/gameplay/ai.md`, "Sebenco Climb is slow for
another reason: the climb pulls the craft wide".

## Open

- 2048 `sol` Novice's jump at 4390-4510 is marginal under every law, and a
  put-back run replays to the bit, so one miss from there loops (slot 4 misses
  it six times under the committed law and still passes). The AI's airborne
  steering swings between full lock both ways there. Same class as the
  `05_Track` cage loop below: a put-back that restores a state known to fail.
- 2048 cathedral, Novice lone VENOM: +19 % on the matrix, bimodal (slow in
  4 of 6 perturbations under the law, 1 ungated, 0 base). In a slow run the
  plan the craft follows asks 59-61 u/s over 3240-3400 where base's asks
  114-122, so the craft brakes on a straight. Which learning failure floors it
  is not traced (`docs/gameplay/ai.md`, "The matrix on the committed law").
- 2048 bridge, Novice lone VENOM: +2.0 %, bimodal (4 of 6, ungated 2, base
  0); the law's best lap is faster (101.9 against 103.1 s), the slow mean is
  one slow lap. Not located.
- Omega subway, Elite lone VENOM: +1.1 % with the feed-forward (ungated +0.9 %),
  best lap 67.5 against 68.9 s, but 151-260 wall contact ticks per run against
  0-121 without it, at samples 1500-1525, 1825-1875 and 5325. No sample there
  is unsupported and the craft stays grounded, so this is the feed-forward's
  steering, not the gap or ground condition; not traced.
- HD Elite respawns 25 (base), 36 (ungated feed-forward), 45 (law) over the
  matrix; laps not slower. `04_Track` lone FLASH takes one put-back per run
  with the feed-forward. Not traced.
- `13_Track` PHANTOM (Ace): some adaptations floor sample 1145 at 16 u/s. A
  head-on wall reads 4 u/s on its contact tick and `Lowering::Window` (what
  `SpeedPlan::adapt` uses) lowers that tick too (`docs/gameplay/ai.md`, "A turn
  past a gap is not fed forward").
- `05_Track` PHANTOM field, seed 1: slot 4 is put back by the cage at sample 96
  thirteen times and eliminated. The loop is older than the feed-forward: without
  it, seeds 2 and 4 put a craft back there four times.
- Pure handling's slow section on Sebenco (300-335) is a different cause,
  unlocated: the craft runs 21-31 units right of the line at 31-47 u/s.
- Blue Ridge under Pulse handling, FLASH Elite: not looked into.
- Karbonis under Pure handling, VENOM Elite: not looked into.
- 2048 keeps a 0.03-0.09 rate shortfall under the feed-forward, from saturated
  turns; not looked into.

## Next Steps

1. Steer in the air by heading, not by an aim point sliding across the gap,
   and give a put-back run a way not to replay a known miss; check on 2048
   `sol` Novice (slot 4) and `05_Track`'s cage at 96.
2. Trace the cathedral Novice floor: run `ai_speed_plan_sweep`'s lone VENOM
   slice (`OAG_SWEEP_TITLE=2048 OAG_SWEEP_LEVEL=novice OAG_SWEEP_ONLY=cathedral`)
   and log each learning failure's cause and lowering over 3240-3400; compare
   with base, where the plan holds 114-122.
3. Decide whether `SpeedPlan::adapt` should skip the contact tick, as
   `Lowering::FromTrough` does. This changes base plans everywhere, so it is its
   own lane with its own matrix.
4. Locate Pure handling's 300-335 loss on Sebenco with
   `crates/game/tests/ai_speed_plan_sweep.rs` (`OAG_SWEEP_PROFILE`,
   `OAG_SWEEP_TRACE`), judged on the null-perturbation floor.
5. Blue Ridge and Karbonis: profile against the class band the same way.
