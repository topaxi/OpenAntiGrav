# How HD steps a particle's size over its life

2026-12-03, lane `hd-size-over-life`. The question came from
[particle-fill.md](../../../rendering/particle-fill.md), "The weapon effects' streaks against the
original": ours' Missile bounce and LeachBeam absorb particles shrank much faster than the
original's films show, so neither could be listed for HD's streak bar.

Read on disc 02.00 (`BCES00664`): the executable in Ghidra (PPU), the `MaintainParticles` SPU job
with `scripts/ps3-spu-disasm.py 0x0080a000 0x1b80`. Paired against RPCS3 films of the original
(`data/reference/hd-capture/weapon-streaks/`, `.../blast/`). No emulator run was needed.

## Summary

| Claim | Answer | Confidence |
| --- | --- | --- |
| Where the size over life comes from | A table baked once per emitter record at load: the alpha, size, roll and frame-rate blocks' key times merged into one timeline, each block's value at every time, and the rate between neighbours | 90 |
| How a particle reads it | Not at its age. The update holds the value, moves **at most one** segment per update, draws the held value, then adds `rate * d(age)` | 90 |
| What that does | A segment shorter than one update is never caught up on; a steep first segment is skipped when the first update already passes its end. Short lives and dense keys shrink (or grow) less than the keys say | 90 |
| Is it HD's whole update | Yes: every emitter whose bake succeeds and whose size block is keyframed (a constant block's case is not read further) | 85 |
| Against the original | Three effects' quad sizes in films move from 0.3-0.5x (keys at the age) to 0.75-1.2x (stepped); `FIRESPIKES` is the original's 6.72 wide exactly | 90 |

Played for HD as `oag_title::Effects::stepped_size` (`oag_fx::psys::stepped`), size only.

## The bake: `Psys_BakeChannels` (`0x0028e958`)

Called once per record (and recursively for its child, death-child and sibling records) by
`Psys_PrepareResource_q` (`0x0027f248`) at `0x0027f29c` as
`(record + 0x9f0, record + 0x5b8 alpha, record + 0x4d8 size, record + 0x698 roll, record + 0x778
frame rate)`. It returns 1 on success and the caller ORs `0x100000` into the record's flags
(`+0x20`); the same function then registers the atlas grid (`+0x9a0`), as Pulse's
`ParticleSystem_PrepareResource_q` does.

```text
give up (return 0) if any block has mode 0 (keyframed) and period (+0x00) > 0.0   (*0x008b2ae0 = 0.0)
times  = every key time of the four blocks, mode ignored, sorted ascending (FUN_00677088)
merged = times[0], then each time whose |t - last kept| > 0.01                     (r2+0x55f8 = *0x008b2ad0 = 0.01)
per merged time, per block:
  mode 2 (constant): hi
  mode 3 (random):   Psys_RandFloatRange(lo, hi), later overwritten with 0.0
  mode 0:            fewer than 2 keys -> 0.0
                     walk to the first key whose time >= t; ran out of keys -> 0.0
                     (hi - lo) * (v0 + (v1 - v0) * (t - t0) / (t1 - t0)) + lo     (no clamp before the first key)
record + 0x9f0  times, then FLT_MAX after the last                                 (*(0x008c3640 + 0x28) = 0x7f7fffff)
record + 0xa70  per segment k: (value[k+1] - value[k]) * (1.0 / (t[k+1] - t[k])), a vec4 (alpha, size, roll, frame)
                after the last time: (0, 0, 0, 1)                                  (*0x0076a020)
record + 0xc70  the vec4 at the first time: a newborn's start
```

This is Pulse's `ParticleSystem_BakeChannels` (`0x088f9024`,
[particle-system.md](../psp-pulse-usa/particle-system.md), "The atlas frame advances"): the same
tables at the same offsets.

## The step: `Psys_InitParticle` and `Psys_UpdateParticles`

**Seed** (`Psys_InitParticle`, `0x00289890`, `0x00289b20`-`0x00289b54`): particle `+0xc4` =
`record + 0x9f4` (the second time), the vec4 at `+0xa0` = `record + 0xc70`, the rate at `+0xb0` =
`record + 0xa70`, the segment `+0xc0` = 0.

**Update** (`Psys_UpdateParticles`, `0x0028cc10`; `r3` the particle, `r31` the update context,
whose `+0x41c` is a copy of `record + 0x9f0` and `+0x4a0` of `record + 0xa70`, both made by
`Psys_BuildUpdateContext` `0x00281ec0`):

```text
0028cdec..0028ce0c  d = rate(+0x94) * ctx+0x14;  age(+0x90) = min(age + d, 1.0)     (*0x008b2a84)
0028cfc8..0028cfd4  if age > +0xc4:                                                 one test, no loop
0028cfd8..0028d010      +0xc0 += 1; +0xc4 = ctx[0x420 + 4 * +0xc0]; +0xb0 = ctx[0x4a0 + 16 * +0xc0]
0028d014..0028d054  ctx+0x6a0 set: alpha byte +0x74 = clamp(+0xa0, 0, 255) * ctx+0x6a4
0028d058..0028d07c  ctx+0x6a8 set: size +0x70 = +0xa4 * ctx+0x6ac * +0x10           the held value
0028d1c0..0028d1e8  +0xa0 += +0xb0 * d                                              vmaddfp, after the draw values
```

`ctx+0x6a8` is the render state's `+0xc35`, set by the prologues (`0x00281110`, `0x00286760`,
`0x00288e80`): 1 for a keyframed size block, 0 for a random one; for a constant one it depends on the record's
flag `0x4000` and its `+0xc84` (`0x00281230`-`0x00281254`, not read further).

**The SPU twin agrees.** `MaintainParticles`, image offsets into `0x0080a000`:

```text
c64..c70   lqd +0xc0; fcgt age > next; brz -> cc0          one test, no loop
c74..cbc   +0xc0 + 1; next = ctx[0x420 + 4k]; rate = ctx[0x4a0 + 16k]
eb0..ebc   fma  +0xa0 = rate * d + +0xa0; stqd                after the 0x6a0/0x6a8 reads at cc4..
```

Two independent sites agree on every term. Confidence **90** for the law; the film pairs below
are its third check.

### A newborn and the first draws

A newborn draws the start value; each update draws the value the previous one left. With our
convention that a particle is first drawn at age 0 and its first update comes a tick later
(`Particle::fresh`), the drawn sequence is `v0, v1, v2, ...` with `v(k) = v(k-1) + rate(seg(k)) *
d` and `seg(k)` advanced at most once when `k * d` passes its end. Whether HD's newborn also gets
an update in its birth tick shifts this by a tick at most; the films do not tell the two apart.

### Negative values

Nothing clamps the stepped size. A late steep segment can overshoot below zero (on HD's disc:
`WO_LEACHBEAM_LAUNCH` to -0.26, `WO_PLASMA_LIGHTNING_COLLAPSE` -0.15, both `FIRESPIKES` -0.10).
`PartRender` (image `0x0080bb80`, [particle-render.md](particle-render.md), "The near-camera law")
divides the size by a negative view z, so `-cap > size / z` is false and the quad is drawn
mirrored at the same extent. Ours does the same: no clamp, no cull on the particle pipeline.

## The pairs

Ours, `streak_quads` sweep (`crates/raceplay/src/tests/streak_quads.rs`), four seeds; the
original, `scripts/hd-particle-geometry.py --per-frame` on the films, frames aligned by the film's
lap clock (about 2.25 ticks apart) with the burst's first frame at our tick 1. Median long side,
view units.

**`WO_MISSILE_BOUNCE`** (root, `spark_mblurred`), film `missile-wall35b` (`missile-wall35`
agrees):

| ours' tick | original | keys at the age | stepped | before / after, against the original |
| --- | --- | --- | --- | --- |
| 1 | 2.90 | 2.40 | 2.68 | 0.83 / 0.92 |
| 3 | 2.30 | 0.92 | 1.77 | 0.40 / 0.77 |
| 5 | 2.17 | 0.84 | 1.72 | 0.39 / 0.79 |
| 7 | 1.88 | 0.77 | 1.57 | 0.41 / 0.84 |
| 9 | 1.85 | 0.71 | 1.48 | 0.38 / 0.80 |
| 11 | 1.66 | 0.63 | 1.42 | 0.38 / 0.86 |
| 13 | 1.33 | 0.59 | 1.33 | 0.44 / 1.00 |
| 16 | 1.28 | 0.49 | 0.96 | 0.38 / 0.75 |
| 18 | 1.32 | 0.42 | 1.04 | 0.32 / 0.79 |

**`WO_LEACHBEAM_ABSORB`** (`spark_mblurred_grey`), film `leach-drain2` from its burst at frame
`a01534`:

| ours' tick | original | keys at the age | stepped | before / after |
| --- | --- | --- | --- | --- |
| 1 | 1.56 | 1.49 | 1.55 | 0.95 / 0.99 |
| 3 | 1.20 | 1.02 | 1.24 | 0.85 / 1.03 |
| 5 | 0.85 | 0.78 | 1.03 | 0.92 / 1.20 |
| 7 | 0.76 | 0.50 | 0.80 | 0.65 / 1.05 |
| 9 | 0.67 | 0.36 | 0.65 | 0.53 / 0.98 |

**`WO_ROCKET_EXPLO_TRACK` `FIRESPIKES`** (keys `0 -> 1` in 5 % of the life, then held): the
original's quads are 6.72 wide ([particle-fill.md](../../../rendering/particle-fill.md), "A
Rocket on the wall paired"), which is twice the block's `lo` 3.36. Read at the age the block is at
`hi` 7.0 within a tick, so ours drew 14.0 wide; stepped, the first update already passes the 5 %
key and skips its rate, so the size holds 3.36: ours now draws **6.72**, ticks 2 to 8.

The Quake, the Mine blast and the Missile head, wired earlier against the same films, keep their
numbers within 1 % (the Mine's `streaks_fat` short side at tick 6: 5.26 to 4.68, the original 3 to
6).

**Posed pairs** (`data/reference/compare-page/hd`, re-rendered on scratch copies, before = main's
HD lists with the law off). Of 15 pairs holding a moved effect, two render identical pixels and
the rest move by less than 0.0005 RMSE on the pair's own seed. Eight seeds on the three that moved
most:

| pair | before | after | paired difference (SE) |
| --- | --- | --- | --- |
| `rocket-wall-0333` | 0.09501 | 0.09603 | +0.00102 (0.00020) |
| `rocket-wall-0200` | 0.08457 | 0.08466 | +0.00010 (0.00002) |
| `bomb-craft-hit-0167` | 0.22732 | 0.22752 | +0.00020 (0.00002) |

Each is above the two-standard-error bar the earlier lanes used and at most 1.1 % of the RMSE. The
law is kept title-wide: it is the update every HD emitter runs, and on the Rocket wall the quad
that moves is now the original's size where it was twice it. The posed Rocket volley is narrower
and tighter than the original's (particle-fill.md, "What else the films show"), so the pixel score
there does not isolate the size. What moves on `rocket-wall-0333` (seed of the pair, 6,245 pixels, one
patch under the blast's lower edge, x 857 to 1102, y 477 to 742 of 1920 by 1080): the track
blast's `FIRESPIKES`, now half as wide, no longer saturate that patch, and the wall and smoke show
through (mean RGB 156, 176, 179 to 140, 163, 162). The original's frame is saturated white there
(153, 171, 181 in the patch), from a blast it places lower and wider than ours does, not from
larger spikes. The quads are the original's size; the rise is the placement.

**How many emitters move.** Of HD's 93 emitters with a stepped size block (every effect the title
loads), 21 differ from the keys at the age by more than 10 % of their peak at some draw, for a
life at the centre and either end of its spread: the two `FIRESPIKES` and the Missile bounce near
100 %, then `WO_LEACHBEAM_LAUNCH`, the Detonator dead mine's `streaks_fat`, `WO_PLASMA_LAUNCH`,
`WO_ROCKET_EXPLO` `FIRESPIKES` (44 to 57 %), down to `WO_PLASMA_CHARGING` `RINGS` (10 %).

## Not wired

- **Alpha** (lane 0, `0x0028d014`-`0x0028d054`) runs the same step; ours still reads the alpha
  keys at the age. Not paired.
- **Roll rate and frame rate** (lanes 2 and 3) likewise; ours' `roll` reads the keys before the
  tick, `frames` the keys at the age.
- **Templates** (`Psys_InitTemplateParticle`, `0x0028bb18`) are left on the keys: their seed is not
  read here.
- **A bake that gives up** (a keyframed block with a period): the flag `0x100000` stays clear;
  what the update then reads is not traced. Ours reads the keys.

## The other titles

| Title | Outcome |
| --- | --- |
| Pulse PSP | **Ported.** `ParticleSystem_UpdateParticles` (`0x088f635c`) takes the same one-segment step, read live on PPSSPP ([particle-channels.md](../psp-pulse-usa/particle-channels.md), 95); `Effects::stepped_size` is set |
| Pulse PS2 | Inherits Pulse PSP's outcome (not measured on the PS2) |
| Pure PSP | **Ported.** The update at `0x0893e2f4` takes the same one-segment step, read live on PPSSPP ([particle-channels.md](../psp-pure-usa/particle-channels.md), 95); `Effects::stepped_size` is set |
| 2048 | **Ported.** `Psys_UpdateEmitterParticles` (`0x812a7edc`) takes the same one-segment step at 30 Hz, read live on Vita3K ([particle-bars.md](../vita-2048-eu-v104/particle-bars.md), 95); `Effects::stepped_size` is set. The keys at the age, once read here for the title, are its sprite templates' alone (`0x812ab114`) |
| Omega | **Ported.** `Psys_BakeChannels` (`0x016d6f40`) bakes the same merged timeline and `Psys_UpdateParticles` (`0x016ddf70`) takes the same one-segment step ([particle-channels.md](../ps4-omega-eu/particle-channels.md), 88); `Effects::stepped_size` is set, for both effect directories. No live capture |

## Names

| Address | Name | Confidence |
| --- | --- | --- |
| `0x0028e958` | `Psys_BakeChannels` | 88 |
| `0x0027f248` | `Psys_PrepareResource` | 65 |

`Psys_BakeChannels` is read in full and its tables are what the PPU and SPU updates consume, with
three effects' films agreeing. `Psys_PrepareResource` bakes, registers the atlas grid and recurses
into the child, death and sibling records; what reads the grid list is not traced.
