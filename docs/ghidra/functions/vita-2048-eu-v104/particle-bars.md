# How 2048 spawns, steps and draws a particle at 30 Hz

2026-12-25, lane `2048-ship-hits`. 2048 (Vita, EU v1.04, `/2048/eboot-vita-2048-eu-v104.elf`), read
statically and then on Vita3K (v0.2.1, 4285-885f9168): both craft held at one pose on Queens Mall, the
rival 25 units ahead, a Missile and Rockets fired into it, and the particle pool read at every update of
the race clock (`0x81960dd8`) with the emulator stopped. The question was what a Missile and a Rocket
look like on the craft they hit.

## Summary

| Claim | Evidence | Confidence |
| --- | --- | --- |
| Emission, update and draw run in that order in one 30 Hz frame, with a step of two ticks | the order at `0x812aa370` and `0x812aa3a4`; live step `1.997` at instance `+0x10`, clock steps of `0.0333` s | 95 |
| A streak's tail is its head as last **drawn**, so its first frame has no length and stands upright | `0x8128db48`; live, the Missile's lines are upright at 0.034 to 0.087 s and radial at 0.153 s | 95 |
| A particle is freed by the first update that finds its life already spent, so one born without life is never drawn | `0x812a7f80`..`0x812a7f8c`; live counts of `FASTSPARKS` 16, then 31 to 34 | 90 |
| The keyframed size is stepped one baked segment per update, as HD steps it | `0x812a80e6`..`0x812a8122`; live, one spark's values over nine updates | 95 |
| The Missile's explosion is spawned through a camera-facing frame a **quarter** long | `0x811f75fe`; live rows of length `0.25` | 95 |
| Shape 4 with velocity mode 0 is radial, as on HD and Pulse | `0x812a5708`; live, 16 sparks leave one origin exactly radially (worst miss `7e-5`) | 95 |

## The functions

| address | name | what it does | confidence |
| --- | --- | --- | --- |
| `0x812a9f0e` | `Psys_UpdateInstance` | one instance's frame: templates, emission, then its particles' update | 85 |
| `0x812a9450` | `Psys_EmitParticles` | an emitter's bursts, each particle through the instance's rows | 80 |
| `0x8128f60a` | `Psys_DrawInstances` | draws an instance's children, itself and its templates, then its sibling | 85 |
| `0x8128e580` | `Psys_DrawInstanceParticles` | one instance's particles, by render mode | 82 |
| `0x8128db48` | `Particle_PushBarBatch` | render mode 5: the two-point bar | 85 |
| `0x811f75fe` | `MissileExplosion_Start` | spawns `WO_MISSILE_EXPLO` once per viewport, facing its camera | 85 |

`SpriteBatcher_Submit` only appends, and `SpriteBatcher_Flush` walks the records as they were
appended, so particles are drawn in the order `Psys_DrawInstances` reaches them.

## The bar (`0x8128db48`)

`w = size`, `h = aspect * size`. The head is the particle, the tail the head this function drew last,
stored back into the particle as it draws. Both ends take the farther of their two view depths, and
a bar nearer than one unit is dropped. With no length the bar falls back to the vertical:
`2 * size` wide and `2 * aspect * size` tall. That is what the Missile's short yellow lines are at
0.05 s: 16 radial sparks on their first frames, before any has a direction to stretch along.

## A particle's life (`0x812a7edc`)

An update tests the life left at particle `+0x84`. At or below zero, the particle is freed and not
drawn. Otherwise the update runs whole, `life -= dt`, and it is drawn even if that took the life below
zero, at an age held at `1`. So a life of `L > 0` ticks is drawn for `ceil(L / 2)` frames.

`WO_MISSILE_EXPLO`'s `FASTSPARKS` author `20 +- 172` ticks: 44 % are born spent, never drawn, and free
the emitter's cap of 50 for the next burst. A floor of one tick instead keeps all 32 of the
first burst and stops the second.

## The size (`0x812a80e6`)

`if age > next { segment += 1; next = times[segment]; rate = rates[segment] }`, one test and no loop, then
the held value times the particle's scale (`+0x10`) is the size drawn (`+0x68`), then `value += rate * d`.
This is [HD's step](../ps3-hdfury-eu/particle-channels.md). `Psys_UpdateTemplateParticle` (`0x812ab114`)
is another function and does read the keys at the age; it was once taken for the title's only law.

At 30 Hz a segment is overshot more often. `WO_ROCKET_EXPLO`'s `SPARKS` author a size from `0.8` to `0`
that is never negative; one of them, life `60 / 0.898763` ticks and scale `1.0434`, read live:

| update | 2 | 3 | 5 | 6 | 7 | 9 |
| --- | --- | --- | --- | --- | --- | --- |
| age | 0.0598 | 0.0897 | 0.1500 | 0.1799 | 0.2098 | 0.2697 |
| size drawn | 0.6180 | -0.0906 | -0.1337 | -0.1392 | -0.1447 | -0.1557 |

A shorter-lived one reached `-6.2`. The bar is drawn by the magnitude, so these are the large soft yellow
streaks around a Rocket's hit. Ours reproduces the table to `2e-3`
(`a_half_rate_size_steps_once_a_frame_as_2048_reads_live`).

## The Missile's frame (`0x811f75fe`)

The rows are the viewport camera's, each multiplied by `0.25` (`vmov.f32 q9,#0x3e800000` at
`0x811f7742`, the products at `0x811f775a`, `0x811f775e` and `0x811f776a`), and the effect is spawned at
`0x811f7ab2`. A matrix scales what goes through it: the spawn offsets and the speeds, not the drawn sizes.
Live, `FASTSPARKS` leave at `1.45` to `1.77` units a tick, a quarter of the file's `7.5 +- 1`, from a shell
of radius `2.5`, a quarter of its `10`. The Rocket's craft blast (`0x81206928`) is spawned through unit rows.

## What is spawned at a hit

- A Missile on a craft: `WO_MISSILE_EXPLO`, and one update later `WO_DAMAGE_MILD`.
- A Rocket on a craft: `WO_ROCKET_EXPLO`, and `WO_DAMAGE_MILD` one update later. Four shots, no second
  Rocket's blast beside the craft in any of them.

What still glows around the craft at 0.46 s is `WO_MISSILE_EXPLO`'s own root emitter, whose lines and
extent carry it out around the hull. The Rocket's white fire is `WO_ROCKET_EXPLO`'s own root: six
particles of `127 +- 103` ticks whose table is black over entries 1 to 31, so the short-lived ones are
white while the long-lived ones are still black. **Where the fire sits is a random draw**: on the four
shots it stood above, nowhere, behind and to the right of the craft.

## Wired

`oag_title::Effects::half_rate_particles`, `stepped_size` and `spawn_frames`, and the two hits' effects
with `WO_DAMAGE_MILD` and the wall burst in `extents` and `far_bars`. The laws of the bar and the extent
belong to the executable's builders and not to an effect, so the effects 2048 does not list yet are not
exceptions in the original; they are not paired against a frame.

**What the half rate moves.** Every emitter of every 2048 effect: 283 in the 102 files of
`data/particles2048`, 260 in the 66 of `data/particles`. Of the first, 58 in 40 files are shape 4 with
velocity mode 0 (51 with an extent), 89 are bars, and 34 can draw a life at or below zero.

## The other titles

- **HD: checked, differs.** `MissileExplosion_Start` (`0x00155568`) spawns through unit rows, and HD updates
  at 60 Hz. The size step is HD's.
- **Omega: checked, differs.** Its Missile explosion (`0x0137f760`, spawned at `0x0138079c`) builds the same
  camera-facing rows with no `0.25`. Confidence 75, static. Its update runs at 60 Hz; the order of its
  emission and first update was not read. Its size step is already wired.
