---
status: measure
titles: [all]
updated: 2026-12-12
summary: "Feed-forward gated; open: fork re-commit timing (ours' own score), cathedral adapt slide, sol jump loop, 13_Track floor, HD respawns"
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
- 2048 cathedral, Novice lone VENOM: +19 %, bimodal. Traced: the VENOM
  hull's `SpeedPlan::adapt` leaves 12 wall ticks at 1100-1104 unresolved, so
  the race follows the reference (slot 0's hull) at its yaw ratio 0.578, and
  the Novice is held to 120 × 0.88 × 0.578 = 61 u/s on an unlimited stretch.
  - The contact ends a grounded slide. The craft runs 25-27 units wide at full
    lock through 941-1030 and swings to 11.5 left at 1061.
  - The learner lowers and rewinds at the contact, so it restarts already
    outside a ±4 corridor and floors it at 16 u/s to no effect.
  - Base touched the wall inside the bend and lowered there.
  - A grounded slide has no `Cause` that lowers back to where the craft left
    the corridor (`docs/gameplay/ai.md`, "The matrix on the committed law").
- 2048 bridge, Novice lone VENOM: +2.0 %, bimodal (4 of 6, ungated 2, base
  0); the law's best lap is faster (101.9 against 103.1 s), the slow mean is
  one slow lap. Not located.
- Omega subway, Elite lone VENOM: +1.1 %, contacts 167-260 per run. Traced:
  not the steering. At tick 9604 the fork re-commit moves the driver from
  ring 4915 to a sibling's 1450, a line 23 units above the craft. `fit` reads
  no height, and the law was 0.7 units wider there than base.
  - Candidate nearest the driver's located point: 0 contacts, but it fails
    the shove and Zone 05 re-commit tests.
  - Candidate nearest the craft: green, but makes the same jump.
  - `0x0887d4d4` read 2026-12-11 (`ai-branch-choice.md`, "The sibling
    locate"): the 3D-nearest sibling point to the craft's lap-cursor control
    point. Ported alone (anchor = own-line sample nearest the craft), subway
    goes to 0 contacts, but park, cathedral, altima and `05_Track` field
    regress (Omega park lone VENOM 52 to 1088 contacts, 2 respawns): a craft
    committed to the wrong side is not moved back. Not wired.
  - Omega's sibling locate is not found yet (`FUN_012c0480`'s state 2).
  - The whole of state 2 ported (2026-12-11, lane `ai-choosebranch-port`):
    path-level lap locate, reset, sibling locate with the three-nearest gate,
    one-in-eight cadence. Subway clean on both titles, but park doubles and
    2048 cathedral, bridge, arena and square regress. In ours the reset never
    fires on park, because the cursor stays on the route the craft was
    re-committed to at the mouth (for the original, inferred, 65). Cathedral's craft pinned on a fork nose
    is freed only by main's windowed search. Zone 05 ends at shield 93.1 of
    95. Not wired (`ai-branch-choice.md`, "Tried 2026-12-11, not wired: the
    whole of state 2").
  - The player's own Autopilot (`RaceSim::autopilot_controls`) still steers
    twice on a tick where `drive_original_autopilot` returns `None` after the
    steer and `our_autopilot_controls` takes over. A rare fallback. The
    opponent's double steer is fixed (`ai-branch-choice.md`, "Re-commit and
    the Autopilot").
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
- Blue Ridge: the slow laps were its line reading as one long gap (fixed,
  `docs/gameplay/ai.md`, "Blue Ridge's line sits above its road"). Left: its
  field's craft contact is two to four times most Pure circuits', spread over
  the whole lap, and with Sebenco's it is what eliminates a weaponless craft
  (2 Blue Ridge and 3 Sebenco eliminations in 32 field races each, 4 seeds).
  Novice PHANTOM field is 1.09 of the class median, just outside the band.
- Karbonis under Pure handling, VENOM Elite: not looked into.
- 2048 keeps a 0.03-0.09 rate shortfall under the feed-forward, from saturated
  turns; not looked into.

## Next Steps

1. Steer in the air by heading, not by an aim point sliding across the gap,
   and give a put-back run a way not to replay a known miss; check on 2048
   `sol` Novice (slot 4) and `05_Track`'s cage at 96.
2. **Measured 2026-12-11** (`ai-branch-choice.md`, "Re-commits on `05_Track`,
   measured"): the original re-commits on 0.61 of `05_Track` fork passages,
   ours on 0.45. Both mostly move primary-coin craft onto the alternate about
   50 control points in, at touchdown on its deck. So the gap is our steering
   after a re-commit, and its timing. Ours lands at the same place but moves
   34-183 ticks later (median 92), because its own score (best `fit` in a
   ±48-sample window, less `RECOMMIT_MARGIN`) reads 0.0-0.4 where the
   original's lap-cursor record reads 8-71. The airborne guard is not the cause.
   Ours also skips the original's pre-merge re-commit (path 0, points 215-220).
   - Next: score ours' own side the original's way, `fit` on the lap-locate
     sample of the committed line rather than the windowed best. Check that
     `05_Track` re-commits move to touchdown, then rerun park and cathedral.
     That is about 2 h of wire and matrix.
   - The same capture on Omega park cannot be made (no memory readout on
     shadPS4).
   - 2048 cathedral needs a Vita3K capture lane.
3. Give a grounded slide out of the corridor a learning cause that lowers
   back to where the craft left it, as `Cause::LeftTheRoad` does for a
   flight; check on cathedral Novice (adapt, 941-1104). Then decide whether
   `SpeedPlan::adapt` should skip the contact tick, as
   `Lowering::FromTrough` does. This changes base plans everywhere, so it is its
   own lane with its own matrix.
4. Locate Pure handling's 300-335 loss on Sebenco with
   `crates/game/tests/ai_speed_plan_sweep.rs` (`OAG_SWEEP_PROFILE`,
   `OAG_SWEEP_TRACE`), judged on the null-perturbation floor.
5. Karbonis: profile against the class band the same way. Then the craft
   contact on Blue Ridge and Sebenco Climb: why a field there touches two to
   four times as often as on Vineta K or Modesto (corridor width, speed
   spread), judged on contact per craft per lap over 16 seeds.

## Head-to-head board

`docs/gameplay/ai.md`, "Ours against the original, head to head", and
`crates/raceplay/tests/ai_head_to_head_board.rs` put both drivers on the same
circuits, classes and seeds. Pure's original driver is refused (no tables), so a
Pure comparison against the original is not available; the Pure rows (Blue Ridge,
Sebenco Climb) are ours alone, and the 16-seed `craft ticks` there (3,960 to
10,547 per race) can be read beside Pulse's (1,746 to 5,543).
