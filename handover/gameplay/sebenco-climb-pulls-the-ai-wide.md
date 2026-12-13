---
status: measure
titles: [all]
updated: 2026-12-13
summary: "Open: Sebenco walls rise as contact falls; Pure-circuit AI difficulty; Citta Nuova slalom; fork re-commit, cathedral slide; finished field is traffic"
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
  `docs/gameplay/ai.md`, "Blue Ridge's line sits above its road"). Novice
  PHANTOM field is 1.09 of the class median, just outside the band (this
  project's driver; the original now flies these races).
- ~~Weaponless contact eliminations on Pure's circuits with Pulse craft~~
  (lane `pure-contact-eliminations`, 2026-12-12): a load fallback flew this
  project's driver there; the original now flies them, 0 eliminations in 64
  races per circuit (`docs/gameplay/ai.md`, "Pulse's craft on Pure's circuits
  fly Pulse's driver"). Left from it:
  - ~~**This project's driver rides nose to tail.**~~ (lane `ours-nose-to-tail`,
    2026-12-12): the original's contact push is ported to our driver and a nose in a
    craft is a full lift (`docs/gameplay/ai.md`, "This project's driver does not push a
    craft nose to tail"). Contact loss per craft falls 52 to 86 % on Pulse 01, 05 and
    Sebenco (Sebenco eliminations 21 to 0), laps flat or faster. Left from it:
    - **Wall ticks rise**: the walls that follow a contact are fixed by the lane ring
      (`ours-lane-ring-delivery`, 2026-12-12). Walls far from a contact still rise on
      Sebenco and `01_Track` PHANTOM Elite; see Next Steps item 6.
  - **A Pulse field on a Pure circuit flies at skill 2.0 at every
    difficulty**: Pure's `stats.xml` has no skill curve, so Novice laps
    Sebenco in 33.6 s against Elite's 33.8. Which skill it should fly is not
    recovered.
  - Pure's craft on a Pulse circuit still fall back to this project's driver:
    the legacy block reads its tweak from the circuit's `stats.xml`.
  - ~~Sebenco Climb's original-driver contact loss above the Pulse band~~
    (lane `sebenco-pulse-driver-contact`, 2026-12-12): not Pulse's driver.
    Against each driver's own band on Pure circuits, Sebenco costs both
    drivers about 1.5 times (Pulse 9.3 against 6.3-6.4, Pure 6.1 against
    3.9-4.2, 64 seeds), and Pulse's driver costs about 1.5-1.6 times Pure's
    on every Pure circuit (`docs/gameplay/ai.md`, "Sebenco Climb's craft
    contact is the circuit's"). Left open from it:
    - Why Sebenco as a whole costs both drivers 1.5 times: about a third of
      it is samples 100-400, where the authored AI corridor pinches under
      one hull on a 41-71-unit road (widening it does not help); the rest is
      spread. More episodes, same cost each.
    - ~~**Citta Nuova V with Pulse craft**~~ (lane `citta-nuova-contact`,
      2026-12-12): not the two Sebenco factors multiplied. It is the climbing
      slalom (samples 500-1500), where Pulse's schedule thrust carries Pulse
      craft over three crests 20-25 % faster than Pure's; 56 long flights
      against 1, 58 put-backs in 64 races against 0. Outside it walls are equal
      and contact is the usual 1.66 driver factor (`docs/gameplay/ai.md`,
      "Citta Nuova V: Pulse's craft fly its climbing slalom too fast"). No fix:
      the original has no crest law, a cap would be fitted. Left open: the
      slalom's cost to Pure's own driver (8.0 wall per craft) is not located
      further.
      Settle (2026-12-12, `recommit_board` `OAG_AI=original OAG_WEAPONS=off`, PHANTOM,
      64 seeds, Pulse craft): 188 ± 7 of 542 ± 8 wall ticks per race (35 %) fall within
      60 ticks of the same craft's last craft contact at Elite, 132 of 445 (30 %) at Novice.
    - **Pure's own craft on Chenghou: the drain is barrel rolls (2026-12-12).**
      PHANTOM Elite, weaponless, original driver, 4 seeds x 7 craft: a mean
      drop of 60.8 per craft is walls 3.4 + craft 3.9 + weapons 0.0 +
      **rolls 53.6** (9.3 rolls a race at 8 percent of the pool each), nothing
      unexplained. **Fixed**: the original driver's slots arm no roll
      from their stick on every title (`docs/gameplay/ai.md`, "The original's
      opponents never roll"); drop 59.2 to 6.9 over 8 seeds. HD, 2048 and
      Omega inherit by lineage, not read.
      Board: `crates/raceplay/tests/shield_drain_board.rs`).
- Karbonis under Pure handling, VENOM Elite: not looked into.
- 2048 keeps a 0.03-0.09 rate shortfall under the feed-forward, from saturated
  turns; not looked into.
- ~~2048 `sol` put-back loop~~ (lane `ai-lane-ring-delivery`, 2026-12-13): a pass that
  meets the far deck of 3556-3622 at the tick phase that pins it (the pre-integration clip
  holds the craft while its front hover probe starts under the deck's plane) is replayed to
  the bit by every reset from the same crumb. A repeat reset is now staggered within the tick
  (`docs/gameplay/ai.md`, "A put-back does not replay a miss"); all seven `sol` fields green.
  Left from it:
  - **A finished race's field is all traffic**: once craft finish, `RaceSim::field_for`
    measures gaps between frozen `Standing`s, every rival reads within a unit, and drivers fly
    their full character where a plan holds them to the line. On `sol` that is most resets
    past tick 12,000 (2048 142, Omega 83 over 24,000 ticks; 2048 Skilled slot 5 misses the
    pad 35 times in a row). After the finish only. Next: read the gap from the craft's lap
    progress, or leave a finished craft's field empty; check a three-lap `sol` field over
    24,000 ticks.
  - **The pin itself**: hull `feisar2048\3` on the line lands on about half its passes. Not
    a physics change for an AI lane; a live read of the original's clip against a hull over a
    gap edge would settle whether the original pins too.

## Next Steps

1. Steer in the air by heading, not by an aim point sliding across the gap; check on 2048
   `sol` Novice (slot 4) and `05_Track`'s cage at 96. ~~A put-back run's way not to replay a
   known miss~~ landed 2026-12-13 (`breadcrumbs::stagger`, a repeat reset's tick phase).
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
5. Karbonis: profile against the class band the same way.
6. **Landed 2026-12-12** (`ours-lane-ring-delivery`; `docs/gameplay/ai.md`, "The push
   reaches the aim through the original's lane ring"): our contact push travels through the
   original's lane ring. Walls within 60 ticks of a contact are back to the pre-push level in
   every cell, and contact loss keeps 82-100 % of the push's reduction. Total walls are back
   within 1 standard error on `05_Track` and `01_Track` RAPIER Elite.
   - **Open**: walls far from any contact still rise as contact falls in every Sebenco
     cell (+1.9 to +3.7 se against main before the push). `01_Track` PHANTOM Elite (+2.0 se)
     is partly the ring's own delivery: walls within 180 ticks of a contact read 43 before the
     push, 60 at once and 55 through the ring. On Sebenco Novice (48 seeds) each rule alone leaves walls at pre-push
     level, and both together raise them with or without the ring. Craft that stop bumping
     each other take the climb faster and meet item 1's wall problem.
   - Next: rerun the Sebenco Novice wall bins (`recommit_board` `OAG_EVENTS=1`, `WALL` lines
     with `contact before`) after items 1 and 3 land. Do not retune the push to hide it.
   - Re-measured against main 2026-12-13 (16 seeds, `docs/gameplay/ai.md`, "Re-measured
     against main"): walls at or below main in 12 of 16 cells; contact loss up in 13, and on
     Sebenco 7.3-13.1 per craft against main's 6.1-9.2 (+2.7 to +3.8 se in three cells,
     end-of-run shield -2.7 to -3.5), above the push's 2-6 band. Open: how much of Sebenco's
     push reduction the ring keeps on current main (needs a no-push run of current main).

## Head-to-head board

`docs/gameplay/ai.md`, "Ours against the original, head to head", and
`crates/raceplay/tests/ai_head_to_head_board.rs` put both drivers on the same
circuits, classes and seeds. Pure's original driver is refused (no tables), so a
Pure comparison against the original is not available; the Pure rows (Blue Ridge,
Sebenco Climb) are ours alone, and the 16-seed `craft ticks` there (3,960 to
10,547 per race) can be read beside Pulse's (1,746 to 5,543).
