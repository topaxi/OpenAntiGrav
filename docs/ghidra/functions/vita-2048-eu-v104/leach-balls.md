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

## Wired

`oag_title::Trigger::LeachbeamBall`, named by 2048 alone; `crates/raceplay/src/leach_balls.rs`
follows the table above. The out and back trips are one object of the original, switched off between
them, so they are two instances here. Pinned by `each_state_shows_its_own_balls` and
`a_2048_leach_beam_lays_its_launch_element_while_the_ball_flies`, which counts the live effects per
state on the disc's own file.

**Omega: checked, differs.** Its constructor is gated the same way (`0x0136d190`, `0x0136d360`), and
every mode this project launches there is below `0x17`, so it shows the model
([hd-unlit-programs.md](../../../rendering/hd-unlit-programs.md#the-weapon-glows-on-omega)).

## Read and not wired

- `WO_LEACHBEAM_LAUNCH` (`0x811ec6c8`, state 1), `WO_LEACHBEAM_HIT_TARGET` (`0x811ec7c6`, entering
  state 3 on the target and state 4 on the shooter), `WO_LEACHBEAM_BREAK` (`0x811ec6fc`, leaving
  state 4, at the drain ball's fraction). Confidence 80 each.
- HD builds four ball models the same way where this engine draws the one drain ball.

## Names

| Address | Name | Confidence |
| --- | --- | --- |
| `0x811ebda8` | `LeachBall_SetOn` | 88 |
| `0x811ebbf0` | `LeachBall_Update` | 85 |
| `0x811ec7fc` | `LeachBeam_Construct` | 85 |
| `0x811eacf0` | `LeachBall_SetHeld` | 85 |
