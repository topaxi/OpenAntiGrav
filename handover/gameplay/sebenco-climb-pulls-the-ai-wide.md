---
status: measure
titles: [all]
updated: 2026-12-11
summary: "Feed-forward with no feed past a gap; open: 2048 sol Novice reset loop, split-screen tag fixture, 13_Track adapt floor, Pure 300-335"
size: M (55)
difficulty: medium (50)
---

# Sebenco Climb pulls the AI wide on the climb

Lane `pure-ai-slow-circuits`, 2026-12-10. Manor Top's half of the report is
fixed (`docs/gameplay/ai.md`, "A gap is approached at the plan's pace"); this
is the other half. Evidence: `docs/gameplay/ai.md`, "Sebenco Climb is slow for
another reason: the climb pulls the craft wide".

## Open

- `sol_ground_truth::a_field_of_seven_laps_2048_sol_at_novice` fails with the gap
  law: slot 6 is reset at ring sample 3269-3274 ten times (eight in a row on lap
  2) and never flies a lap. Respawns per craft: gap law [2,0,0,3,1,10,0] (fail),
  no feed-forward [1,0,0,1,0,1,0] and ungated feed-forward [1,0,0,3,0,0,0] (both
  pass). Not traced yet.
- `split_screen_ground_truth::the_stored_name_is_the_tag_over_the_first_seats_craft`
  fails with the feed-forward: seat 1 starts behind seat 2 and seat 2 stays ahead
  at every tick sampled from 60 to 6000 on the default circuit, so seat 2's view
  never frames seat 1's tag. It needs a capture where seat 1 is ahead (another
  circuit, or a setup that puts seat 1 ahead), not a looser assertion.
- `13_Track` PHANTOM (Ace): some adaptations floor sample 1145 at 16 u/s. A
  head-on wall reads 4 u/s on its contact tick and `Lowering::Window` (what
  `SpeedPlan::adapt` uses) lowers that tick too (`docs/gameplay/ai.md`, "A turn
  past a gap is not fed forward").
- `05_Track` PHANTOM field, seed 1: slot 4 is put back by the cage at sample 96
  thirteen times and eliminated. The loop is older than the feed-forward: without
  it, seeds 2 and 4 put a craft back there four times.
- With the gap law, the matrix was re-run on Pulse (both levels) and 2048 Elite
  (four perturbations) only. Pure, HD, Omega and 2048 Novice still have only the
  ungated feed-forward's numbers.
- Pure handling's slow section on Sebenco (300-335) is a different cause,
  unlocated: the craft runs 21-31 units right of the line at 31-47 u/s.
- Blue Ridge under Pulse handling, FLASH Elite: not looked into.
- Karbonis under Pure handling, VENOM Elite: not looked into.
- 2048 keeps a 0.03-0.09 rate shortfall under the feed-forward, from saturated
  turns; not looked into.

## Next Steps

1. Trace slot 6 on 2048 sol Novice (gap law against no feed-forward): the put-back
   pose near 3240, the plan there, and where the gap condition switches the feed
   off. A refinement must be a law (for example, only the run-up the craft is
   grounded for), not a new number.
2. Re-derive the split-screen tag capture: find a circuit and tick where seat 1
   is ahead of seat 2 in seat 2's view (frame diff of a plain and a named run).
3. Decide whether `SpeedPlan::adapt` should skip the contact tick, as
   `Lowering::FromTrough` does. This changes base plans everywhere, so it is its
   own lane with its own matrix.
4. Locate Pure handling's 300-335 loss on Sebenco with
   `crates/game/tests/ai_speed_plan_sweep.rs` (`OAG_SWEEP_PROFILE`,
   `OAG_SWEEP_TRACE`), judged on the null-perturbation floor.
5. Blue Ridge and Karbonis: profile against the class band the same way.
