# How Pulse steps a particle's size over its life

2026-12-03, lane `pulse-stepped-size`. HD's update moves a keyframed channel one baked segment per
update rather than reading the keys at the particle's age
([particle-channels.md](../ps3-hdfury-eu/particle-channels.md)). This page reads Pulse PSP's own
(`BOOT.BIN`, UCUS-98712, in Ghidra) and checks it live on PPSSPP (software renderer, a private
instance, `time-trial-talons-venom-grid.ppst`, one Missile fired with a real press).

## Summary

| Claim | Answer | Confidence |
| --- | --- | --- |
| Pulse's update steps a size channel one baked segment per update, as HD's does | Yes: one test, no loop, the held value drawn before the rate is added | 95 |
| The bake is HD's | Yes: same merged timeline, `0.01` merge, evaluation, rates and terminator | 92 |
| The original's drawn sizes are the stepped ones, not the keys at the age | Yes: 600 and 600 and 2600 updates over two boots agree to `6e-7`; the keys at the age miss by up to `0.75` on a `0.3` to `1.0` range | 95 |
| The update's time step | `1/60` s in these captures (mean `0.01670`, range `0.01630` to `0.01703`), the same step ours runs | 90 |
| Pulse PS2 | Takes the PSP's law (inherited, not measured there) | inherited |

Wired for Pulse as `oag_title::Effects::stepped_size` (`oag_fx::psys::stepped`), size only.

## The step: `ParticleSystem_UpdateParticles` (`0x088f635c`)

```text
088f6714..088f672c  d = rate(+0x94) * DAT_08b6207c;  age(+0x90) += d        no clamp at 1.0
088f678c..088f67e0  if +0x34 < age:  +0x30 += 1; +0x34 = res[0x9f0 + 4 * (+0x30 + 1)];
                                     +0x20 = res[0xa70 + 16 * +0x30]          one test, no loop
088f67e4..088f6830  alpha byte +0x77 = clamp(+0x10, 0, 255) * inst+0x40       (DAT_08b62068)
088f6834..088f6850  size +0x70 = +0x14 * inst+0x34                            (DAT_08b62069) the held value
088f6964..088f6984  +0x10 += +0x20 * d                                        after the draw values
```

`DAT_08b6207c` is this update's step in seconds (`ParticleSystem_Update`, `0x088f5b9c`: the frame's
time times `60`, capped at `3` ticks, times the instance's playback rate, over `60`).
`DAT_08b62069` is "the size block is keyframed" alone (`ParticleSystem_CacheModeFlags`,
`0x088f4dcc`); it does not ask whether the bake succeeded. HD clamps the age to `1.0`; Pulse does
not, which changes nothing for the size because the rate after the last time is `0`.

**Seed** (`ParticleSystem_InitParticle`, `0x088f7310`..`0x088f7370`): segment `+0x30 = 0`, next time
`+0x34 = res+0x9f4`, channel vector `+0x10 = res+0xc70`, rate `+0x20 = res+0xa70`. A size block that
is not keyframed writes `+0x70` there from the block (`0x088f7378`..`0x088f74d8`), without the
severity; a keyframed one leaves it for the first update.

## The bake: `ParticleSystem_BakeChannels` (`0x088f9024`)

The alpha, size, roll and frame-rate blocks' key times (every mode) are sorted, and a time within
`0.01` of the one kept before it is dropped (`if (0.01 < |kept - t|)`). Each channel is evaluated at
each kept time by `ParticleSystem_EvalChannel` (`0x088f8ec0`: constant is `hi`; keyframed is the
bracketing pair's line scaled into `lo..hi`, not clamped before the first key and `0` past the
last, or with fewer than two keys), random blocks are zeroed, the rates are
`(v1 - v0) / (t1 - t0)`, the rate after the last time is `(0, 0, 0, 1)` (`0x08a90a00`) and the time
after it `FLT_MAX`. A keyframed block with a period makes it return `0` for the whole record, and
`ParticleSystem_PrepareResource_q` (`0x088f3b68`) then leaves flag `0x100000` clear. This is HD's
bake rule for rule, and `oag_fx::psys::stepped::SizeSteps` is unchanged.

## Read live

`scripts/psp-particle-size-probe.py` breaks after the size is written and before the channel vector
is integrated (`0x088f6964`) on `WO_MISSILE_BOUNCE`'s `drift_down` (size `lo 0.3`, `hi 1.0`,
life `60 +- 40` ticks), and logs each particle's `+0x70`, age, segment and the step. `drift_down` is
a good discriminator: its keys saw-tooth (`1.0` at `0.436`, `0.0137` at `0.4385`) and the pairs sit
inside the `0.01` merge, so the keys at the age and the stepped value differ by up to the whole
range.

Falsifier, written before the capture: if the original draws `keys(age)` at an update, the one-segment
step is not what it runs. The table the loader baked reads `times [0, 0.4359, 0.5744, 0.7179, 0.8436,
1.0]`, size rates `[1.595, -2.562, 2.470, -0.038, 0.031, 0]`, start `0.3048`.

One particle (life `1.46` s, third capture), against ours at the same update index (`k`; ours draws
at `1/60` s a step, the original's first draw is one step older):

| k | original (age) | ours, stepped | ours before, keys at the age |
| --- | --- | --- | --- |
| 0 | 0.3048 (0.012) | 0.3048 | 0.3048 |
| 20 | 0.6691 (0.240) | 0.6685 | 0.6685 |
| 36 | 0.9605 (0.423) | 0.9594 | 0.9594 |
| 40 | 0.9381 (0.468) | 0.9373 | 0.3530 |
| 45 | 0.7922 (0.525) | 0.7913 | 0.4938 |
| 55 | 0.7871 (0.639) | 0.7861 | 0.7755 |
| 65 | 0.9831 (0.754) | 0.9819 | 0.4318 |
| 75 | 0.9804 (0.868) | 0.9792 | 0.3559 |
| 85 | 0.9839 (0.982) | 0.9827 | 0.8626 |

Over every logged update (all particles from their birth, replaying the original's own steps against
the baked table): stepped max error `4.1e-7` (boot 1, 600), `2.6e-7` (boot 2, 600), `6.0e-7`
(boot 2, 2600, a whole life); keys at the age max `0.72`, `0.73`, `0.75`. The segment index agreed
on every row.

**Screens.** Ours before and after at the same shot (ticks matched to the original's Missile bounce
frames) differ by 38 to 161 pixels of 480 x 272 around the burst: `drift_down` is under a unit across
and far from the eye, so the frames cannot discriminate and the memory read is the measurement.

## How many emitters move

Of Pulse PSP's 53 keyframed, non-template size blocks, 10 differ from the keys at the age by more
than 10 % of their peak at some draw (at `1/60` s, for a life at the centre or either end of its
spread), 5 by more than 25 %: `WO_MISSILE_BOUNCE` `drift_down` (69 %), `WO_CANNON_SPARKS`
`plasma_goo` (67 %), `WO_PLASMA_FLASH` (66 %), `WO_MISSILE_EXPLO` `drift_down` (64 %),
`WO_LEACHBEAM_CHARGING` (39 %), then `WO_PLASMA_HEAD` `plasma_spikes` (23 %), `WO_SHIP_EXPLOSION`
`FIRESPIKES` and `WO_QUAKE` `fireballs` (19 %), `WO_ROCKET_EXPLO` `FIREMUSHROOM` (14 %),
`WO_ROCKET_EXPLO_TRACK` `Fire_Emitter` (13 %). Only `drift_down` was read live.

Seven emitters carry a keyframed size block the bake gives up on, and all seven are sprite templates,
which this update does not walk (`WO_BLUE_WELDER` `GLOW`, `WO_MISSILE_HEAD` `redbar`,
`WO_PLASMA_HEAD` `Glow`, and the `glow` of four spark effects).

## Not read or not wired

- **Alpha** (lane 0) steps the same way; ours still reads the alpha keys at the age. Not paired.
- **Roll and frame rate** (lanes 2 and 3) likewise.
- **Templates** stay on the keys: `ParticleSystem_UpdateParticleFields` (`0x088f7e64`) is not read
  for this.
- **A slow frame.** The original's step is the frame's time, up to `3` ticks. A frame longer than
  `1/60` s skips segments a `1/60` step would not; ours runs a fixed step
  ([ADR-0007](../../../architecture/adr/0007-fixed-timestep-vs-original.md)).

- **Severity on a size block that is not keyframed.** `ParticleSystem_InitParticle` writes `+0x70`
  without `inst+0x34` and this update never rewrites it, so read statically a constant or random
  size is not scaled by the severity, where ours scales every mode. The draw was not read for
  it and nothing was measured live.

## The other titles

| Title | Outcome |
| --- | --- |
| Pulse PS2 | Wired, inherited from the PSP |
| Pure PSP | **Checked, applies, not wired.** The update at `0x0893e2f4` has the same single test and advance (`0x0893e734`..`0x0893e78c`) and draws `+0x70 = vec[1] * inst+0x34`, then adds the rate (`0x0893e998`..`0x0893e9b4`); no pair yet |
| HD, 2048, Omega | [HD's page](../ps3-hdfury-eu/particle-channels.md#the-other-titles) |
