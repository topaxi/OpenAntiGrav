# 2048: the LeachBeam's balls

Functions in `eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image base `0x81000000`.
Read 2026-12-17 from the decompile and the disassembly; **no live run**, so nothing here is above 88.

A beam owns four ball objects and every craft one more. In an HD-lineage mode (`< 0x17`) a ball
shows the model `hd_leachbeam_ball_bloomring`; in 2048's own events it raises the effect
`WO_LEACHBEAM_BALL` instead ([weapon-models.md](weapon-models.md), "The bodies only an HD-lineage
mode builds").

## A ball

| Field | What |
| --- | --- |
| `+0x08` | its point |
| `+0x18`, `+0x20` | the model and its matrix |
| `+0x60`, `+0x64` | the effect's handle and emitter |
| `+0x68` | on flag |
| `+0x6c` | size |

- `LeachBall_SetOn` (`0x811ebda8`, 88): on the rising edge it creates the effect by name
  (`0x8128c3d2`, tag `LBBA`); on the falling edge it releases it through `0x812a651e(.., 0)`, the
  dead bit, so the particles go with it.
- `LeachBall_Update` (`0x811ebbf0`, 85), every tick: the emitter moves to the point, and
  `size * 0.5405405` goes to the emitter's `+0x3c`. `0x812a7aee` multiplies speed and drawn size by
  that over the whole emitter tree, which is this engine's severity (`psys::Stage::rescale`).

## A beam's four (`LeachBeam_Update`, `0x811e9984`)

The place is a fraction of the strip, 0 at the target and 1 at the shooter. The sizes are written by
the beam's constructor (`LeachBeam_Construct`, `0x811ec7fc`: `0x4019999a`, `0x40400000`).

| Ball | Size | State 2, 0.4 s | State 3, 0.3 s | State 4, held |
| --- | --- | --- | --- | --- |
| part `+0x30` | 2.4 | `1 - 2.5 t`, out to the target | `3.3333 t`, back to the shooter | off |
| part `+0xa0` | 3.0 | off | 0, the target end | 0 |
| part `+0x110` | 3.0 | off | 1, the shooter end | 1 |
| part `+0x180` | 2.4 | off | off | the drain trip's own fraction (`0x811ec158`) |

Leaving state 4 switches all four off. Confidence 88.

## The held ball

The craft's object at `+0x7320` goes on when the craft picks up a LeachBeam (`0x811ee206` calls
`LeachBall_SetHeld`, `0x811eacf0`, 85, which also raises `WO_LEACHBEAM_CHARGING`). Its size runs
0 to 2.4 over 0.8 s, and 2.4 to 0 over 0.6 s once the weapon is gone, then it is switched off
(`0x811ec0ae`).

`0x811eae66` places it each tick from the matrix of the node at `craft + 0x55d8`: the position plus
one row 2, and minus 2.6 row 1 while `craft + 0x55e7` is set. The node is the muzzle: the Plasma's
charge (`0x811fc07e`) takes its position from the same node and its direction from the same row 2
(80). `+0x55e7` is taken for the internal view (**55**: the flag splits the same two placements in
the Plasma's charge; its writer is unread).

## The launch, the hits and the break

`LeachBeam_Update` (`0x811e9984`) raises three more effects, none of them behind
`GameMode_IsHdLineage`, so every mode has them. All go through `0x8128c3d2` with the fifth argument
`1`, which keeps the matrix by pointer: the emitters ride it. Scale 1.

| Effect | Raised by | When | Rides |
| --- | --- | --- | --- |
| `WO_LEACHBEAM_LAUNCH` | `0x811ec6c8`, tag `LBLE` | state 1, one update long: once a beam | `shooter + 0x73a8`, the held ball's matrix (above) |
| `WO_LEACHBEAM_HIT_TARGET` | `0x811ec7c6`, tag `LBHT` | leaving state 2, clock `>= 0.4` | the **target's** body, `*(craft + 0x5f84) + 8` |
| the same | the same | leaving state 3, clock `>= 0.3` | the **shooter's** body |
| `WO_LEACHBEAM_BREAK` | `0x811ec6fc`, tag `LBBE` | leaving state 4 | nothing: the strip's point at the drain trip's fraction (`+0x24`), identity rotation |

Confidence 85 (the calls, their arguments and the switch's states; no live run).

- **The end flags are read in state 4 alone.** `+0xb729` (broken: range, a craft out of state 1, the
  line of sight `0x811ef54e`) and `+0xb72a` (expired) are tested in no other case, so a beam cut while
  its ball still flies goes on to both hits and breaks 0.7 s after the launch. Confidence 85.
- The break is skipped when the beam is broken with `+0xb728` set. Only `0x811e9876` sets it, on a beam
  that starts in state 4 already broken: the press with no target (75). That beam raises none of the
  three.
- The break is also skipped when the strip has no point to give (`0x811ef50a` returns 0).

## Wired

`oag_title::Trigger::LeachbeamBall`, named by 2048 alone; `crates/raceplay/src/leach_balls.rs`
follows the table above. The out and back trips are one object of the original, switched off between
them, so they are two instances here. Pinned by `each_state_shows_its_own_balls` and
`a_2048_leach_beam_lays_its_launch_element_while_the_ball_flies`, which counts the live effects per
state on the disc's own file.

**Omega: checked, differs.** Its constructor is gated the same way (`0x0136d190`, `0x0136d360`), and
every mode this project launches there is below `0x17`, so it shows the model
([hd-unlit-programs.md](../../../rendering/hd-unlit-programs.md#the-weapon-glows-on-omega)).

The launch, the hits and the break are `Trigger::LeachbeamLaunch`, `LeachbeamHitTarget` and
`LeachbeamBreak`, named by 2048 and Omega; `crates/raceplay/src/leach_bursts.rs`. The simulation
retires a cut beam 0.5 s after the cut (Pulse's linger), so the view follows a copy of each beam to
its own break. Pinned by `leach_bursts::tests` (order, times, a beam cut in flight, a press with no
target) and, on the discs' own files, by the disc test above and by
`a_craft_over_a_magstrip_draws_the_arc_wake` on Omega.

**Omega: ported.** Its update (`0x0136a490`) has the same states and clocks and raises the launch
(`0x0136ea80`), both hits (`0x0136dba0`) and the break (`0x0136df30`) with no mode test on the way
(85).

**HD: open.** Its three spawners are named and nothing is known to call them
([particle-triggers.md](../ps3-hdfury-eu/particle-triggers.md)), so HD raises none here.

## Read and not wired

- The balls and the strip of a beam cut in flight stay until its break on 2048; ours go at the cut.
- `WO_LEACHBEAM_CHARGING` rides the held ball's matrix (`0x811ead6e`); ours rides the craft's body.
- HD builds four ball models the same way where this engine draws the one drain ball.

## Names

| Address | Name | Confidence |
| --- | --- | --- |
| `0x811ebda8` | `LeachBall_SetOn` | 88 |
| `0x811ebbf0` | `LeachBall_Update` | 85 |
| `0x811ec7fc` | `LeachBeam_Construct` | 85 |
| `0x811eacf0` | `LeachBall_SetHeld` | 85 |
| `0x811ec6c8` | `LeachBeam_SpawnLaunchEffect` | 88 |
| `0x811ec7c6` | `LeachBeam_SpawnHitTargetEffect` | 88 |
| `0x811ec6fc` | `LeachBeam_SpawnBreakEffect` | 88 |

Omega's twins, in `eboot.bin` v1.07:

| Address | Name | Confidence |
| --- | --- | --- |
| `0x0136a490` | `LeachBeam_Update` | 85 |
| `0x0136ea80` | `LeachBeam_SpawnLaunchEffect` | 85 |
| `0x0136dba0` | `LeachBeam_SpawnHitTargetEffect` | 85 |
| `0x0136df30` | `LeachBeam_SpawnBreakEffect` | 85 |
