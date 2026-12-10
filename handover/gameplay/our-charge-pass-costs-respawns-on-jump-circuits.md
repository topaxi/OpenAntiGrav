---
status: ready-to-wire
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-10
summary: "05_Track rescue loops fixed (put-back lifts on the ramp); the charge pass's respawn excess needs re-measuring against that"
size: M (45)
difficulty: medium (50)
---

# Our charge pass costs respawns on the jump circuits

Lane `ai-mine-avoid` rebuilt `oag_ai`'s `driver/avoidance.rs` (a pass point clear of the run of
charges ahead, a 0.75 s window, noticed after `reaction_ticks`). **That pass is parked on branch
`pulse-mine-lay`, not on main**, as are its sweep (`ai_mine_avoid_sweep`) and the ai.md section
that holds the evidence ("Laid charges: the original does not steer round them").

## Open

- **The respawn excess is rescue loops, not the pass's line.** Sweep over twelve forward Pulse
  circuits, four classes, seeds 1-12, 576 races per arm, rear lay, old lean against the pass
  (`76b351e59`): trips 5,705 against 4,837; respawns 514 against 589. Counting only craft that
  had not yet finished: 346 against 402, of which 294 and 327 on `05_Track`. Excluding craft
  rescued six or more times in one race: 308 against 303. Loop craft: 3 against 11.
- **The `05_Track` loop is fixed on main** (`docs/gameplay/ai.md`, "A put-back craft lifts on
  Black's ramp"): a craft below the plan's flown clearing speed lifts on the off-strip run-up and
  falls short onto the lower road, as the original's does. VENOM seeds 1-12: 74 respawns (20 for
  one craft) to 16 (2). Re-measure the pass's excess above against that main.
- **The sweep flies `oag_ai`, not the original driver** (it never calls `use_original_ai`), so
  its counts describe `--ai ours` and split screen, not a default Pulse race. With the original
  driver, `05_Track` VENOM seeds 1-12 give 28 respawns and no loop.
- **`04_Track`'s Cage loops at put-back sample ~470-500 are all after the craft has finished**: a
  finished opponent keeps driving, reaches 230 u/s on Phantom and cages at sample ~600. The
  original's finished opponents keep racing too, and faster (same page), so this is not a race
  respawn: end the sweep's count at each craft's finish.
- **Tried and not kept**: a pass room taken as the narrowest authored AI bound from the craft to the
  furthest charge, holding where none fits, and no pass on a jump run-up. No change on 04 and 05
  (near-charge respawns 36 to 39), 266 respawns over seeds 1-6.
- **The line-hold gate, not kept.** Skipping the pass in a jump run-up, on an unsupported
  stretch or near a tight plan corner read 228 respawns, 2,554 trips over seeds 1-6, but
  `ai_dekonstruct_black_ground_truth::flash_seed_3` went to 3 destroyed against a bound of 2
  (weapon attrition). Commit `2bc158758` on branch `pulse-mine-lay`.
- **2048's planner avoidance** (`0x8119b7b6`, 45, read for inputs and outputs only) is not
  ported: the original driver on 2048 does not dodge in our code. Omega: unread.

## Next Steps

1. Re-run the pass sweep on main with the `05_Track` lift, then decide on the pass.
2. In the sweep, stop counting a craft's respawns at its finish.
3. Read 2048's `0x8119b7b6` loop in full (what a threat is, the `driver+0x160/0x15c/0x148`
   writes) before porting it to `oag_ai::original` under a 2048 `Laws` flag.
