---
status: measure
titles: [all]
updated: 2026-10-20
summary: "Compare the original-driver leader with the capture at 13_Track row 3073; several-human fields; autopilot leftovers"
---

# The original AI flies every race with opponents: what is left

Every race with opponents flies the recovered original driver, with `oag-game --ai ours` as the
developer switch back (`crates/game/src/ai_choice.rs`; rules in
[gameplay/ai.md](../../docs/gameplay/ai.md), "Which AI flies"). The same page holds the Autopilot
measurements and laws cited below.

## Open

- **The leader falls at `13_Track`'s authored jump behind a lagging human, and so does the
  original's** (ai.md, "The original's own field falls ..."). The original clears with the speed
  pad just before the jump (pad 6): at held thrust 47, 20 of 20 on-pad entries cleared and 16 of
  19 off-pad fell. Its fall loops end (at most 2 in a row at skill level 2); our slot 3 looped 129
  times. Hypothesis: our leader sits on the pad's off side; our lateral there and our AI pad test
  are unmeasured. `05_Track` was not captured on the original.
- **Pure, Chenghou Project** (2026-10-19): slot 2 leaves the ramp at line index 1694-1719 on lap 3
  (VENOM, seed 1, player parked, `use_original_ai(None, 1)`), never lands and is rescued at tick
  8139. `pure_original_ai_ground_truth` allows 1 respawn a craft there and names this.
- **Absorb** (ai.md, "The absorb half, re-landed", "The Turbo gate reads the plan"):
  - More forward lip stops on de Konstruct Black (42.8 to 51.5 per million craft-ticks, seeds
    4-23). About half follow a barrel roll (`Driver::wants_to_roll`, samples ~190-207 of
    `05_Track`); the rest is not attributed.
  - The Turbo gate's 220 is Pulse physics only; HD, 2048, Omega and Pure run it unmeasured.
  - Whether the original driver compensates for a Turbo in its thrust law is unread.
- **A forked circuit still learns the speed plans** when the original flies: the route plans gate
  which routes the coin offers (`RaceSim::steer_branching`). Skipping them means deciding what
  offers a route instead.
- **Races with more than one human keep this project's driver**
  (`ai_choice::Reason::MultipleHumans`): the original field's slot, place and rubber-band handling
  with several humans is unread.
- **Autopilot leftovers**:
  - An opponent's Autopilot flies VECTOR to FLASH at every level and RAPIER at Skilled, Elite and
    Novice, never PHANTOM (`BY_CLASS_AND_DIFFICULTY`). One rule is pooled over all titles.
    Deferred 2026-10-20: 2048 likely needs its own, since its pickup also raises the shield;
    measure that effect first. SUPERPHANTOM is not judged and absorbs.
  - A rule weighing the absorb's shield (about 18) against a stint's exposure is open: two RAPIER
    wrecks on Pulse `16_Track` (weapon damage, `OAG_SWEEP_WRECK_TRACE=1`).
  - Slot 0 under `--autopilot` on three Pulse `05_Track` ticks (seed 1, 2,790-2,850) sat on the
    ring 32-55 units above a craft driving route 1. Not followed.
  - PHANTOM handback: rescues land 60-170 ticks after a stint. A `affords_boost` early handback
    removed the whole gain; a gentler one is untried. The player's own Autopilot at PHANTOM was
    never measured for it.
  - Eliminator: what `Autopilot_Fire`'s running bit does to an opponent the driver already flies
    is unread. 2048 and Omega steer the player's driver with the pilot assist's gains, not read
    whole. HD's `SplitScreenMultiplier` is not applied. Pure's player lane `0` is inherited.
  - Fort Gale Black and HD Ubermall PHANTOM autopilot rescues were traced to our airborne physics
    and collision cage, both since changed; not re-run here. The air laws' effect on our AI is in
    [ai-gates-flip-on-noise.md](ai-gates-flip-on-noise.md), the cage's in
    [the-collision-cages-leftovers.md](the-collision-cages-leftovers.md).
  - A pickup-shaped stint engaged off the line is not measured against the original
    (`scripts/psp-autopilot-rail.py --stint --steer`).

## Next Steps

1. Log our original-driver leader's signed lateral (`oag-trace track`'s `lat`) at spline row 3073
   and each zone entry speed (parked player, VENOM, seed 1). At +1.4 to +2.6 it is off the pad:
   fix the lane or the AI pad test, then re-count respawns. Only if it still loops, choose a speed
   floor (labelled chosen).
2. Decide what offers a route to the original field, then skip the plans on forked circuits.
3. Read the original field with several humans, then lift `Reason::MultipleHumans`.
4. Count `wants_to_roll` rolls before the first `05_Track` jump over seeds 4-23.
