# How Pure steps a particle's size over its life

2026-12-03, lane `pure-stepped-size`. Read off Pure PSP's `BOOT.BIN` (UCUS-98612,
`/pure/BOOT-psp-pure-usa.BIN` in Ghidra, image base `0x08804000`) and checked live on PPSSPP
(software renderer, a private instance). Pulse's page
([particle-channels.md](../psp-pulse-usa/particle-channels.md)) is the same law.

## Summary

| Claim | Answer | Confidence |
| --- | --- | --- |
| Pure's update steps a size channel one baked segment per update, as Pulse's and HD's do | Yes: one test, no loop, the held value drawn before the rate is added | 95 |
| The bake is Pulse's | Yes: same merged timeline, `0.01` merge, evaluation, rates and terminator; the table read from memory equals ours | 92 |
| The original's drawn sizes are the stepped ones, not the keys at the age | Yes: replaying its own steps matches to `4.9e-7` over two boots (600 and 1755 updates); the keys at the age miss by up to `0.78` on a `0.3` to `1.0` range | 95 |
| The update's time step | `0.03337` s mean (`0.03262` to `0.03375`), about `1/30` s: Pure's own game rate ([craft-physics.md](craft-physics.md), [hull-overlay.md](hull-overlay.md), [wreck-big-blast.md](wreck-big-blast.md)), where Pulse's measured `1/60` s | 90 |

Wired as `oag_title::Effects::stepped_size` for Pure, size only.

## Functions

| Address | Name | Confidence | What it does |
| --- | --- | --- | --- |
| `0x0893e2f4` | `ParticleSystem_UpdateParticles` | 95 | The per-particle step below |
| `0x08940e88` | `ParticleSystem_BakeChannels` | 92 | Bakes the alpha, size, roll and frame-rate blocks onto one timeline |
| `0x0893ed8c` | `ParticleSystem_InitParticle` | 85 | Seeds a particle's channels |
| `0x08a3fbfc` | `ParticleSystem_EvalChannel` | 85 | One block's value at a time |
| `0x0893db48` | `ParticleSystem_Update` | 85 | Computes the step and calls the per-particle update |
| `0x0893cea8` | `ParticleSystem_CacheModeFlags` | 80 | Caches which blocks are keyframed |
| `0x0893b57c` | `ParticleSystem_PrepareResource_q` | 65 | Calls the bake, sets resource flag `0x100000` on success, recurses into child resources |

## The step: `ParticleSystem_UpdateParticles` (`0x0893e2f4`)

`s2` is the particle, `s4` the instance, `instance + 0x20` the resource.

```text
0893e6b8..0893e6d0  d = rate(+0x94) * step;  age(+0x90) += d          no clamp at 1.0
0893e734..0893e78c  if +0x34 < age:  +0x30 += 1; +0x34 = res[0x9f0 + 4 * (+0x30 + 1)];
                                     +0x20 = res[0xa70 + 16 * +0x30]  one test, no loop
0893e790..0893e7d8  alpha byte +0x77 = clamp(+0x10, 0, 255)
0893e7e4..0893e804  size +0x70 = +0x14 * inst+0x34                    the held value
0893e998..0893e9b4  +0x10 += +0x20 * d                                after the draw values
```

`ParticleSystem_Update` (`0x0893db48`) makes the step: the frame's time times `60`, capped at `3`
ticks, times the instance's playback rate (`+0x70`), over `60`. Ghidra shows the step global
unrelocated (`0x000b00d0`); in a running game it is `0x08b73f80`, read off the `lui`/`lwc1` pair at
`0x0893e4e4`/`0x0893e6bc`. The size is written only when the size block is keyframed
(`ParticleSystem_CacheModeFlags`: `res + 0x4dc == 0`).

**Seed** (`ParticleSystem_InitParticle`): segment `+0x30 = 0`, next time `+0x34 = res + 0x9f4`,
channel vector `+0x10 = res + 0xc70`, rate `+0x20 = res + 0xa70`, age `+0x90 = 0`. A size block that
is not keyframed writes `+0x70` there from the block, without the severity.

## The bake: `ParticleSystem_BakeChannels` (`0x08940e88`)

Called with the resource's times at `+0x9f0` and the blocks at `+0x5b8` (alpha), `+0x4d8` (size),
`+0x698` (roll) and `+0x778` (frame rate). It returns `0` for a keyframed block with a period.
Otherwise it collects every block's key times, sorts them, keeps a time only when it is more than
`0.01` from the one kept before it, evaluates each block at each kept time
(`ParticleSystem_EvalChannel`: constant is `hi`; keyframed is the bracketing pair's line scaled into
`lo..hi`, not clamped before the first key and `0` past the last or with fewer than two keys), zeroes
random blocks, writes the rates `(v1 - v0) / (t1 - t0)` at `+0xa70`, the vector `(0, 0, 0, 1)` as the
rate after the last time, `FLT_MAX` as the time after it, and the first values at `+0xc70`. This is
Pulse's bake rule for rule, so `oag_fx::psys::stepped::SizeSteps` is unchanged.

## Read live

`scripts/psp-pure-particle-size-probe.py` breaks at `0x0893e998` (size written, channel vector not
yet integrated) on `WO_MISSILE_BOUNCE`'s `drift_down` (size `lo 0.3`, `hi 1.0`, life `60 +- 40`
ticks; the same keys as Pulse's). State `time-trial-vineta-vector-feisar-restart.ppst`
(`data/saves/pure-psp/`), Missile granted at game update 60:

```sh
uv run --with websocket-client python3 scripts/psp-state.py --port $OAG_PPSSPP_PORT --home $PP_HOME \
    load 2 --file data/saves/pure-psp/time-trial-vineta-vector-feisar-restart.ppst --serial UCUS98612_2.00
uv run --with websocket-client python3 scripts/psp-pure-particle-size-probe.py \
    --port $OAG_PPSSPP_PORT --out data/scratch/<lane>/drift.json --skip 60
```

Falsifier, written before the first capture: if the original's `+0x70` follows the keys at the age
where they and the stepped value differ by more than `0.05`, the one-segment step is not what Pure
runs; if the stepped replay of its own age steps against its live table misses by more than `1e-4`,
the law or bake as read is wrong.

The live table reads times `[0, 0.435897, 0.574359, 0.717949, 0.843590, 1.0]`, size rates
`[1.594885, -2.561766, 2.470279, -0.038158, 0.030651, 0]`, start `0.304794`. Ours, baked from the
same `.pob`, is equal to `f32` precision.

| boot | updates | particles | segment mismatches | stepped replay max error | keys at the age max error |
| --- | --- | --- | --- | --- | --- |
| 1 | 600 | 28 | 0 | `3.6e-7` | `0.78` |
| 2 | 1755 | 60 | 0 | `4.9e-7` | `0.78` |

Each boot is its own PPSSPP process loading the same state.

## Ours against the original

The original adds to the age and then draws the value held from the update before, so the `+0x70`
read at an update belongs to the **previous** update's age (`0` for the first). Ours does not age a
particle on its first frame, so ours at that previous age is the same frame since the spawn. Ours is
`SizeSteps` seeded and stepped at `1/60` s over the original particle's own life; "before" is the
size keys at that age. One particle of boot 1 (life `1.466` s):

| update | age | original | ours, stepped (after) | ours, keys at the age (before) |
| --- | --- | --- | --- | --- |
| 0 | 0.000 | 0.3048 | 0.3048 | 0.3048 |
| 9 | 0.205 | 0.6319 | 0.6312 | 0.6319 |
| 19 | 0.433 | 0.9948 | 0.9940 | 0.9948 |
| 20 | 0.455 | 0.9364 | 0.9357 | 0.3514 |
| 21 | 0.478 | 0.8779 | 0.8774 | 0.4079 |
| 23 | 0.524 | 0.7608 | 0.7609 | 0.5207 |
| 25 | 0.569 | 0.6447 | 0.6444 | 0.6327 |
| 31 | 0.706 | 0.9821 | 0.9815 | 0.9701 |
| 32 | 0.729 | 0.9813 | 1.0091 | 0.3635 |
| 33 | 0.752 | 0.9804 | 1.0083 | 0.4893 |
| 35 | 0.797 | 0.9786 | 1.0065 | 0.7392 |
| 37 | 0.842 | 0.9769 | 1.0048 | 0.9887 |

Over the rows where "after" and "before" differ by more than `0.05`:

| boot | rows | after is closer | after max / mean error | before max / mean error |
| --- | --- | --- | --- | --- |
| 1 | 176 | 168 | `0.251` / `0.055` | `0.775` / `0.340` |
| 2 | 669 | 627 | `0.412` / `0.045` | `0.775` / `0.335` |

Over every row the median "after" error is `0.0006` and `0.0008`.

**What remains is the step length.** Ours stepped at `0.03337` s instead, through the same
`SizeSteps`, matches boot 1 to a maximum of `0.004` over all 588 rows (mean `0.0004`) and boot 2 to
a mean of `0.0013` (maximum `0.104`, where a constant step and the original's jittering one pass a
segment end on different updates). Pure updates its particles about 30 times a second and ours runs
60 ([ADR-0007](../../../architecture/adr/0007-fixed-timestep-vs-original.md)), and the one-segment
step depends on the step length: a segment shorter than an update is skipped past differently.

## Not read or not wired

- **Alpha, roll and frame rate** (lanes 0, 2 and 3) step the same way; ours still reads their keys.
- **Templates** stay on the keys; Pure's template update was not read.
- **How many Pure emitters move**: not counted by draw; only `drift_down` was read live.
- **Pixels** were not compared: on Pulse the same emitter is under a unit across and frames did not
  discriminate.

## The other titles

| Title | Outcome |
| --- | --- |
| Pulse PSP, PS2 | Wired already ([Pulse's page](../psp-pulse-usa/particle-channels.md)); PS2 inherits |
| HD, 2048, Omega | [HD's page](../ps3-hdfury-eu/particle-channels.md#the-other-titles) |
