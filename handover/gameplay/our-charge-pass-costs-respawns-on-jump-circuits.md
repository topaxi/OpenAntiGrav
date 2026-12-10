---
status: ready-to-wire
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-10
summary: "05_Track rescue loops are our own driver's lane and throttle on the ramp; the original falls short onto the lower road and never loops"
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
- **The `05_Track` loop is our driver, measured against the original** (2026-12-10,
  `docs/gameplay/leaving-the-track.md`, "`05_Track`'s climbing jump"). Our jump physics and the
  contact under the gap match the original. The original's put-back craft falls short onto the
  lower road and drives on; its opponents never loop. `oag_ai` holds full throttle, mostly 9-14 units left
  of the line on the ramp, leaves at 115-125 u/s, strikes the far face and lies upside down.
  It happens on main without the pass.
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

1. **Fix `oag_ai` on `05_Track`'s ramp** (about 3 h). Keep it near the line on the run-up
   (z about -520, where the original's field and the put-back go), or have it lift after a rescue
   from the same crumb. Verify with `oag_ai` seeds 6, 7, 11 and 12 (12 to 20 respawns for one
   craft today) and the `ai_*` ground-truth boards, which any change to the driver's lane or
   throttle can move.
2. In the sweep, stop counting a craft's respawns at its finish.
3. Read 2048's `0x8119b7b6` loop in full (what a threat is, the `driver+0x160/0x15c/0x148`
   writes) before porting it to `oag_ai::original` under a 2048 `Laws` flag.
