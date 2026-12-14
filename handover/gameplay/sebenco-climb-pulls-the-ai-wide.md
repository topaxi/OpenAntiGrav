---
status: measure
titles: [all]
updated: 2026-12-14
summary: "Open: Sebenco walls rise as contact falls; Pure-circuit AI difficulty; Citta Nuova slalom; fork re-commit, cathedral slide"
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
  - ~~**A finished race's field is all traffic**~~: landed 2026-12-13, a finished craft keeps
    its fix and `field_for` folds the gap (`docs/gameplay/ai.md`, "A put-back does not replay
    a miss"); `sol` over 24,000 ticks resets only before the finish.
  - **The pin itself**: hull `feisar2048\3` on the line lands on about half its passes. Not
    a physics change for an AI lane; a live read of the original's clip against a hull over a
    gap edge would settle whether the original pins too.
- Under Pulse's doubled engine this driver's Sebenco walls rise and why is not
  traced, and Pure-on-Pulse figures from before ADR-0113 are stale
  ("Sebenco's wall ticks on current main, bisected", below).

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
     Sebenco 7.0-13.2 per craft against main's 6.1-9.2 (+1.2 to +4.2 se, end-of-run shield
     0.7 above to 3.5 below main's). The 2-6 band and the 2026-12-12 Sebenco rows predate
     ADR-0113 and are stale (bisected below); judged against current main with the same
     seeds, Sebenco walls are within 1 se of main in all four cells (PHANTOM Elite 100 against
     102, Novice 1,053 against 978, RAPIER Elite 40 against 41, Novice 707 against 709).
     Split with the push off (`docs/gameplay/ai.md`, "Split with the push off"): no push
     20-50 per craft, main's push 6.1-9.2, the ring's 7.0-13.2, so the ring keeps 82-95 % of
     the push's reduction on current main; its cost there is +0.9 to +4.0 contact loss per
     craft.

## Head-to-head board

`docs/gameplay/ai.md`, "Ours against the original, head to head", and
`crates/raceplay/tests/ai_head_to_head_board.rs` put both drivers on the same
circuits, classes and seeds. Pure's original driver is refused (no tables), so a
Pure comparison against the original is not available; the Pure rows (Blue Ridge,
Sebenco Climb) are ours alone, and the 16-seed `craft ticks` there (3,960 to
10,547 per race) can be read beside Pulse's (1,746 to 5,543).

## Sebenco's wall ticks on current main, bisected (2026-12-14)

**The rise is `6e3f301b4` (ADR-0113): a cross-disc race flies the craft by the
craft title's laws.** The 2026-12-12 Sebenco rows (the table in Next Steps item
6 and in `docs/gameplay/ai.md`) were measured with Pulse craft under Pure's
`CraftLaws`. Under ADR-0113 they fly Pulse's. No AI change is involved, and it
is the intended law, so the rows are a stale baseline rather than a regression.

Sebenco wall ticks per race (`recommit_board`, `OAG_AI=ours OAG_WEAPONS=off
OAG_CONTACTS=1 OAG_NO_LONE=1`, 16 seeds, field; mean ± standard error):

| class, difficulty | `21e47ae4f` and `6ac67f1ab` (before) | `6e3f301b4` and main `6b6a58ab6` |
| --- | --- | --- |
| PHANTOM Elite | 34 ± 5 | 102 ± 15 |
| PHANTOM Novice | 361 ± 49 | 978 ± 50 |
| RAPIER Elite | 35 ± 3 (at `6ac67f1ab`) | 41 ± 8 (at `6e3f301b4`) |
| RAPIER Novice | 371 ± 43 (at `6ac67f1ab`) | 709 ± 63 (at `6e3f301b4`) |

PHANTOM Novice lap 56.16 to 57.75 s; shield per lap (last lap) 128.8 to 120.0;
shield at end of run 133.4 to 124.3. PHANTOM Elite lap 41.35 to 43.98 s; per lap
86.8 to 77.2; end of run 84.3 to 77.8.

- **`01_Track` did not move**: PHANTOM Elite 146 and Novice 748 are identical at
  every commit measured. 748 is the committed push's own figure (664 is the
  figure before the push). A Pulse circuit with Pulse craft is single-disc, so
  ADR-0113 does not touch it. The reading that it rose is against the 48-seed
  table on the lane-ring branch, whose push-at-once column reads 730 (pre-push
  656): seeds 1-48 against 1-16, not a commit.
- RAPIER Elite (35 to 41) is within spread; do not judge a change against it.
- **Craft contact loss per craft moved with it** (`pair`, same runs, before to
  after): PHANTOM Elite 5.6 to 9.2, Novice 5.7 to 8.5; RAPIER Elite 4.4 to 6.1,
  Novice 5.3 to 6.9. So Next Steps item 6's "2 to 6 per craft" band is stale on
  Sebenco too. `01_Track` reads 2.6 and 4.7 at both.
- `656efb434`, the commit before (the start boost read off the craft's disc):
  PHANTOM Novice 347, within seed spread of 361.
- **Which law** (`6e3f301b4` with `CraftLaws` fields set one group at a time,
  PHANTOM): putting Pure's whole `CraftLaws` back gives 34 and 361 exactly;
  putting the circuit's `<Global>` back instead gives 109 and 1104, so
  `<Global>` is not it. Setting every differing `CraftLaws` field to Pulse's
  value reproduces main's rows bit for bit.
  - **Novice**: the engine's doubled output is the necessary term. All of
    Pulse's laws but the doubling: 288 (all of them: 978).
  - **Elite**: not one field. All but the doubling reads 146 against 102 with
    it; from Pure's laws the bank-to-yaw gain alone (50 to 30) reads 78 and
    doubling plus ground drag 141.
  - From Pure's laws, the code pitch block with the pitch gate and air bias
    (364) and the field's start boost (347) leave Novice where it was.
- Where (PHANTOM Novice, 16 seeds, `OAG_EVENTS=1`, wall episodes of 30 ticks or
  more): 32 episodes (2,085 ticks) become 164 (7,955), across line samples
  200-1599, not only on the climb. Why the driver meets the wall more under the
  doubled engine is not traced.
- **Open**: every other Pure-on-Pulse figure dated before 2026-12-12 22:25
  (contact loss, the head-to-head Pure rows, the Citta Nuova and Chenghou
  findings) was taken under the mixed laws and is not re-measured. The bend
  bound in `pure_race_ground_truth` already was (`6ef3b7755`).
