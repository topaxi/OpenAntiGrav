# HD/Fury handling against the original (RPCS3), 2026-10-08

**What this page settles:** whether the handling this engine flies on Wipeout HD/Fury's
own data (Pulse's physics, fed HD's handling tables) moves the craft the way the
original does. Measured on RPCS3 with [`scripts/rpcs3-trace.py`](../../scripts/rpcs3-trace.py)
against `oag-game --race --trace-out` from the same scripts, the same pose, the same
team and class. The method and its traps are on
[rpcs3-capture.md](../reverse-engineering/rpcs3-capture.md#a-per-frame-craft-trace-2026-10-08-hd-handling);
the HD functions read here are on
[ps3-hdfury-eu/physics.md](../ghidra/functions/ps3-hdfury-eu/physics.md#the-handling-update-read-against-a-live-trace-2026-10-08-hd-handling).

| Item | Verdict | Numbers (HD against ours) | Confidence |
| --- | --- | --- | ---: |
| Thrust from rest | **matches** Pulse's law on HD's table | 50 runs, 3 boots: within 0.7% through 1.4 s (`59.41`-`59.86` against `59.77` units/s at 1.0 s) | 90 |
| Speed past 2 s | **matches since 2026-11-10** (the body's own `0.01` velocity damping, below) | Feisar, four runs: `100.48` against `100.44` at 2.0 s, `118.04` against `118.02` at 3.0 s, `121.52` against `121.52` at 3.5 s; every frame from 2.0 to 3.5 s within `0.04` (was `+0.61`..`+0.86` fast) | 92 |
| Steering (full lock) | **matches since 2026-10-09** (HD clamps its ramp, below) | heading at 0.8 s `-46.20`..`-46.25` deg (4 runs, 2 boots) against `-46.28` (was `-48.00`); yaw rate within 1.6% on every frame | 90 |
| Steering ramp | **differed until 2026-10-09**: same `8.3` a frame up (`<Turning gain="500">`), but HD's stops at 100 where Pulse's overshoots and cycles `83.3/91.7/100` | read live, every steer run; [craft-inertia.md](../ghidra/functions/ps3-hdfury-eu/craft-inertia.md) | 90 |
| Airbrakes (one side) | **matches since 2026-10-09**: the gap was HD's inertia (mass `1.0`, `I_yy` 24 against 21.6) | right: `-11.22`..`-11.36` deg at 0.5 s against `-11.54` (was `-12.82`); `-32.73`..`-33.07` at 1.0 s against `-33.29` (was `-36.85`); yaw rate `0.99`..`1.00` of ours every frame | 90 |
| Airbrake ramp | **matches**: `+13.3` a frame, `<Airbrake gain="800">` | read live | 90 |
| Pitch | **matches since 2026-10-09** (HD's four-point hover, below) | at 86 units/s, nose-down hold settles at `-2.75`..`-2.79` deg, ours `-2.99` (was `-4.00`); nose-up `+6.28`..`+6.42`, ours `+6.25` (was `+8.24`), at 1.45 s after onset (4 runs, 2 boots) | 88 |
| Sideshift | **present, same gesture, same size** | double-tapped left airbrake: `-8.00`/`-7.91` units sideways at 0.4 s against `-7.89`; right `+7.88`/`+8.05` against `+9.65`, converging by 0.8 s; HD's shift starts about one frame later | 75 |
| Stall rescue | **consistent, not discriminating** | nose-on into either side wall, thrust held 8.7 s: HD never resets the craft; speed bounces between 0.2 and 60, so this engine's under-1-for-2-s rule would not fire either | 60 |
| Barrel roll, weapon slowdown | **not measured** | needs a pose before a jump; Time Trial carries no weapons | - |

## Falsification criteria, written before the captures

- **Thrust**: Pulse's law fails on HD if the speed at matching game time differs by more
  than 5% anywhere in the first two seconds from rest. It does not (0.7%).
- **Steering**: fails if the heading after 0.8 s of full lock, or the late turn rate,
  differs by more than 10%. It did not on 2026-10-08 (2.4% and 0.5%), but only because two
  differences cancelled (below); with both flown it is 0.1% at 0.8 s.
- **Airbrakes and pitch**: the same 10% threshold. The airbrake sat at the edge (9-14%)
  on four runs that agree with each other to 0.4 deg, so it was reported as a difference; since
  2026-10-09 it is within 2% at 0.5 s and 1.0 s.
  Pitch is clearly over it.

## What was fixed in the capture before anything could be compared

Four things made the first captures disagree with ours for reasons that were not
handling. Each is now handled in the tool, and each would have produced a wrong
finding:

1. **Pilot Assist was on in the save** (`options+0x473`). HD authors a per-class
   `<PilotAssist>` steering spring and a `<PilotAssistPenalty thrustPercentOnUse="92">`
   in `/data/xml/handlingstats.xml`; the first probe's throttle read exactly 92, and
   the craft followed the first curve at 120 units/s with no steering input while ours
   hit the wall. The tool clears the flag at the Main Menu.
2. **The team.** The default campaign walk races `feisar_c1` (concept1): `accelcap` 21
   against `feisar`'s 18.5, which made HD look 14% quicker off the line until ours ran
   the same team (`21 / 18.5 = 1.135`).
3. **The step is variable.** The craft's game clock `craft+0x308` advances by each frame's
   own delta, 0.6 to 1.5+ sixtieths on a normal boot and two sixtieths at a time when
   RPCS3 drops to 30 fps. Distance travelled over speed times that delta is `0.996`-`0.999`
   across twenty runs, so the craft integrates with it. A frame-keyed script held a state
   for a different game time on every run, which made one boot's steering look 20-29%
   quicker; keying the script on the game clock collapsed every repeat to within 0.4 deg.
4. **The airbrakes are L2/R2, and analog.** RPCS3's stock evdev profile reads the
   triggers from `ABS_Z`/`ABS_RZ`, so a button press alone never arrived; L1/R1 move
   nothing in HD.

Two smaller alignments: ours logs the *ramped* steering and airbrake state, so HD is
aligned on its own ramps (`craft+0x314`, `+0x318`/`+0x31c`), which start one frame after
`PlayerInput` changes; aligning on the raw input instead manufactures a one-frame lag.

## The tables: this engine reads HD's own values, with HD's own scales

The class block the original holds at `*(craft+0x7c)` (dumped live, Feisar concept1
Venom) carries every `<Class>` value at the load-time scale this engine applies:
`Engine amount 418` as `0.418` (x0.001), `Airbrake amount 8` as `0.0008` and
`slidegrip 60` as `0.006` (x0.0001), `Brakes amount 100` as `-1` (x-0.01), `<Pitch>`
unscaled (`0.2`, `1.0`, `5`, `1.0`). So the scales in `oag_gameplay::handling` hold on HD,
and the per-team, per-class values this engine loads are HD's own: the thrust match
above only appeared once ours flew the same team's `accelcap`. Confidence 90 (one dump,
every value accounted for).

## The differences, and what they are not

- **The airbrake gap was the inertia, and the steering match was two errors cancelling
  (2026-10-09, hd-airbrake).** HD's `Ship_Construct` builds the box tensor with mass `1.0`
  (`I_yy = 24`, read live at `body+0x24`) where Pulse passes `0.9` (`21.6`): one airbrake's yaw rate
  ran `0.900` of ours on every frame. Steering had looked right because ours' unclamped Pulse ramp
  averages `91.7` at full lock while HD's parks at `100`, a `0.917` that hid the `0.900`. Both are
  HD title data now; read on
  [craft-inertia.md](../ghidra/functions/ps3-hdfury-eu/craft-inertia.md).
- **The airbrake gap is not the force law** (the history below). HD's `Craft_UpdateAirbrakes` (`0x000ee730`)
  computes slide `|L-R| * drag * |steer| * 0.01`, the lateral `amount` term and yaw
  `speed * turn * (R-L) * 0.001` from the 800-per-second ramps, with `speed` the previous
  frame's forward speed (`craft+0x340`, equal to the previous row's forward speed to the
  printed precision): Pulse's law term for term. It is not the steering response either,
  which matches. 2026-10-09 ruled out four more: HD's lateral grip (`0x000eff78`), steering
  (`0x000edb50`, the same torque accumulator), angular damping (`0x000eda30`) and the four-point
  hull (flying it moves the airbrake under 2%) are all Pulse's law. HD's yaw rate under one
  airbrake runs 9-13% under ours from the second frame at matching speed, a drive-scale shape,
  not a slip-driven one. Still unread: HD's weathervane, and the inertia frame. See
  [hover-four-point.md](../ghidra/functions/ps3-hdfury-eu/hover-four-point.md#the-terms-the-one-airbrake-gap-is-not-in).
- **The pitch gap was the hover rig, now flown (2026-10-09, hd-pitch-airbrake).** HD hangs on
  four probes at `0.15` each and casts every one every frame; Pulse's two-point law derives the
  rear hit above 50 units/s with a slope gain of `6` where the probes are `9` apart, which leaves
  two thirds of the geometric pitch stiffness. Read on
  [hover-four-point.md](../ghidra/functions/ps3-hdfury-eu/hover-four-point.md); HD's
  `RaceDefaults::hover_rig` now carries it. Per scenario at 1.45 s after onset (HD four runs /
  ours before / ours after): nose up `+6.28`..`+6.42` / `+8.24` / `+6.25`; nose down
  `-2.75`..`-2.79` / `-4.00` / `-2.99`. Side effects on the other scenarios, all inside their
  10% criteria: steering heading at 0.8 s `-48.00` (was `-47.37`, HD `-46.2`); speed at 3 s
  `120.72` (was `120.95`, HD `119.4`-`120.0`); one airbrake unchanged within 2%.
- **The pitch torque law was never the gap.** HD's `Craft_UpdatePitch` (`0x000f0980`) applies
  `pitch * pitch_ground` grounded and `pitch * pitch_air + weight_distribution` airborne,
  the same as Pulse, behind a gate (`dot(up, -ship+0x7850) > 0.9`) that stayed open in
  every run. HD hovers on **four** hull points at body-local `(+/-1.5, -1.125, +/-4.5)`,
  each marched down to `-5.25` (`Craft_IntegrateHull`, `0x000ef450`), where this engine
  runs Pulse's two probes at `(0, -1.125, +/-4.5)`. Same fore-aft arm and drop, twice the
  springs: the restoring side of the pitch balance is the first place to read.
- **The late-speed gap was the rigid body's own damping (2026-11-10, hd-late-speed).** HD ran
  slower than ours, not faster: `Body_Integrate` takes `0.01` per second off the velocity after
  the forces (`velocity -= velocity * dt * body+0x4bc`, `0x000f6fd8`), Pulse's law, which this
  engine had read on Pulse and never flown. One step of ours from each of 203 frames of a
  held-throttle run landed `0.0100 x dt x speed` fast at every speed from 8 to 121 units/s; with
  the term the median residual is `0.00005` units/s. It is not Pilot Assist (the throttle reads
  `100` on every row). Read and measured on
  [body-damping.md](../ghidra/functions/ps3-hdfury-eu/body-damping.md); flown on HD, Omega and 2048 (Pulse and Pure have
  the same law and do not fly it yet, same page).

- **The forward residual in the pose walk was the walk, not a law (2026-10-21,
  `hd-throttle-and-flags`).** Those captures ran with Pilot Assist on, so `craft+0x30c` read
  `88` against a held `100` while the walk stepped with `100`. Stepping with the row's throttle,
  the median forward residual per frame is `+0.02..+0.03` airborne and `+0.02..+0.04` grounded on
  PHANTOM and Venom (was `+0.13..+0.14` and `+0.15..+0.45`).

| t since the first thrust frame (s) | HD (4 runs) | ours before | ours after |
| ---: | ---: | ---: | ---: |
| 1.0 | `53.81`..`53.82` | `53.96` | `53.74` |
| 2.0 | `100.47`..`100.48` | `101.09` | `100.44` |
| 2.5 | `111.68` | `112.45` | `111.66` |
| 3.0 | `118.03`..`118.04` | `118.89` | `118.02` |
| 3.5 | `121.52` | (wall) | `121.52` |

  These runs are Feisar (`accelcap` 18.5, `amount` 412), where the rows above are Feisar
  concept1; the before column is this engine on the same team one commit earlier. Thrust was
  held from well after GO: ours, pressed on the first racing tick, takes the start boost, which
  a craft teleported after the start never has.

None of these is a table the original authors differently. The pitch, inertia, steering-ramp and
body-damping laws were read and are flown (above).

## Captures

Taken by the hd-handling lane and not kept in the repository (guest memory is game content):
one frame-keyed batch of 20 runs, two game-time-keyed batches with two repeats of each scenario,
one batch of wall runs, the matching `oag-game` traces and a class-block dump. Scenarios:
`verification/scenarios/hd-*.inputs`. Talon's Junction, Racebox Time Trial, Venom,
Feisar concept1 (`--team feisar_c1 --variant concept1`), teleported to grid slot 0
`(6.10, -51.91, -195.92)` facing +x after a 60-frame settle.

**Omega**: no live craft to trace (shadPS4 gives no memory readout). The body damping is read
off its executable and flown ([body-damping.md](../ghidra/functions/ps3-hdfury-eu/body-damping.md#the-other-titles)). Statically, the four-probe march is HD's (checked, applies, not wired; see
[hover-four-point.md](../ghidra/functions/ps3-hdfury-eu/hover-four-point.md#omega-and-2048)).
