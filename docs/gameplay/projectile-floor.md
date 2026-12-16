# A projectile follows the floor, and what decides wall from floor

How a Rocket (and the Missile, Plasma and Shuriken with it) rides the track,
why it used to leave the circuit through the barrier or blow up on a dip, and
what the fix was. Implemented in
[`oag_weapons::projectile`](../../crates/weapons/src/projectile.rs)
(`Projectiles::advance`) and
[`projectile/geometry.rs`](../../crates/weapons/src/projectile/geometry.rs)
(`nearest_hit`); the recovered model is on
[rocket-visuals.md](../ghidra/functions/psp-pulse-usa/rocket-visuals.md#flight-follows-the-track).

## Read this first: what is recovered and what is ours

| Piece | Status | Confidence |
| --- | --- | --- |
| Probe `6.0` (Rocket) / `12.0` (Missile, Plasma, Shuriken) along the ridden normal, ride `3.0` above a hit, fall `50.0` units/s^2 on a miss | **recovered** | 82-92 |
| **The branch is on the surface class of the hit**: wall (`0`) or outside the collision cage (`4`, wired 2026-11-11, "Wired" at the end of the cage section; not a craft) ends the flight, floor or mag floor is ridden, nothing means fall | **recovered 2026-09-13**, `Collision_SweepSegment` (`0x0883198c`) read at decompiler level | 85 |
| A floor met across the travel segment is *landed on* (`hit + normal * 3.0`), for all four weapons | **recovered 2026-09-13**, `Rocket_Update` and `Missile_Update` decompiles | 85 |
| On that landing the Missile moves and nothing else - no normal adopted, no velocity written - where the Rocket and Shuriken adopt the normal and recompute velocity | **recovered 2026-09-13**, the same two decompiles | 85 |
| A wall found by the *probe* detonates a Rocket or a Plasma and does nothing to a Missile or a Shuriken | **recovered 2026-09-13** | 80 |
| A floor met across the segment, per title | **recovered**: Pulse and Pure write `(next - prev) / dt` raw on the Rocket's and Shuriken's sweep arm and only move the Plasma and Missile (`FloorArms::SteerToRidePoint`); **HD, 2048 and Omega run no arm for the Rocket or Plasma**, move the Missile, and write raw for the Shuriken (`FloorArms::ParallelToFloor`, "HD's floor arms" below) | 85 |
| The fall is along world `-Y` for the Rocket, Missile and Shuriken, and absent for the Cannon; the Plasma's is along the carried normal on Pulse and world `-Y` on HD, 2048, Omega and Pure | **recovered**: Pulse `velocity -= surface * (dt * 50)` (`plasma.md`); the others `velocity.y -= dt * 50`, HD's re-pinned to the speed ramp (`Weapons::plasma_fall`) | 85 |
| The normal a projectile is born riding: the firing craft's up for the Rocket, Missile, Shuriken and Plasma (`Rocket_Init`, `Missile_Init` `+0xd0`, `Shuriken_Init` `+0x150`, `Plasma_Launch` `+0x110` all store `-(craft+0xb10)`) | **recovered 2026-10-07**, `Missile_Init`/`Shuriken_Init` decompiled; **the located track's up, not the craft's up (2026-11-11, confidence 88), wired 2026-11-12 on every title** (HD, 2048 and Omega read in [projectile-launch-normal.md](../ghidra/functions/ps3-hdfury-eu/projectile-launch-normal.md)): `Craft::launch_normal` through `spawn_riding`, `spawn_guided`, `throw` and the Plasma's reseat; the Cannon and Disruptor keep the craft's up ([rocket-visuals.md](../ghidra/functions/psp-pulse-usa/rocket-visuals.md#wired-the-launch-normal-2026-11-12-launch-normal-wire)). A seed of world up (`Vec3::Y`) remains only for tests | - |

## The Cannon is not in this table at all

**Recovered 2026-10-07, confidence 82.** `Cannon_UpdateRound` (`0x0886593c`)
has no surface probe, no ride height and no fall: it moves `position +
velocity * dt`, sweeps that segment through `Collision_SweepSegment`
(`0x0883198c`) and branches on the code - `0x7f` keeps flying, `0`/`4` is a
wall (flags `0x14`, `WO_CANNON_SPARKS`), anything else reflects the velocity
about the normal and sets `position = hit + normal * 3.0`. Until then the
Cannon ran the generic follower above, seeded with world up, so on a banked or
looping track its first probe went straight down the *world*, found a floor
that was not under the craft and snapped the round up to 7 units off its
muzzle (and about 1 unit down on flat track). Report from play: on a tilted
track, for example the Moa Therma loop, the cannon fires with an offset to the
side of the craft.

Measured on Moa Therma (`03_Track`), autopilot lap, a burst every 1.5 s, 496
rounds, offset of each round after its first tick from `cannon::launch` plus
one step: worst 7.05 units before, 0.00 after; the 271 rounds from a craft banked
past 18 degrees (`up.y < 0.95`) averaged 0.91 units off the muzzle before and
the 225 on flatter track 1.04 (the drop to ride height). The spawn
itself (`cannon::launch`, built from the craft's right and forward) was never
at fault: where the probe missed, the residual was exactly zero. Pinned by
`oag_weapons::projectile::cannon::tests` (a craft rolled 0 to 135 degrees over
a floor) and the disc-backed
`crates/raceplay/tests/cannon_tilt_ground_truth.rs`.

**Lineage.** HD authors a Cannon (`weaponstats_Race.xml`, drawn by
`hd_weapon_scene_ground_truth`) and runs the same `Race::advance_cannons` and
`Projectiles::advance`, so HD's Cannon now flies straight too: **checked,
applies, wired by sharing the code**, with Pulse's law inherited and no HD
`Cannon_UpdateRound` read (**not checkable** here without an HD capture). 2048
and Omega name their own weapon tables (`weaponstats_Race_2048.xml`,
`WeaponStats_Race.xml`) but whether those author a Cannon block was **not
checked** this lane; if they do, they inherit the same flight. The Missile,
Shuriken and Plasma seed reaches every title through the same shared code.

## The report

A player on HD/Fury in `oag-game`: "rockets don't properly follow the
path/floor - in a looping or wavy section the rockets disappear or go
straight, instead of going with the floor." Treated as a reliable oracle,
and it was one.

## What was measured

`crates/raceplay/tests/rocket_floor_trace.rs` (a scratch trace, `#[ignore]`d and
gated on `OAG_ROCKET_TRACE`) flies the player on the autopilot, fires a volley
every two seconds, and re-runs each rocket's own probe and sweep against the
race's own `CollisionWorld` (`RaceSim::collision`) every tick, so the tick a
rocket stops on names why. 90 seconds a circuit, VENOM, single race with the
field on. The columns that matter: how many rocket-ticks were spent *falling*
(probe miss), and how many rockets **expired** - flew their whole 10 s cap
without meeting anything, which on a closed circuit means they had left it.

| Circuit | Title | falling ticks before -> after | expired before -> after | ends before -> after |
| --- | --- | --- | --- | --- |
| 15 Anulpha Pass | HD | 37,215 -> 111 | 58 of 123 -> 0 of 129 | wall 43, hull 22, expired 58 -> wall 113, probed wall 1, hull 15 |
| 12 Sol 2 | HD | 16,025 -> 9,361 | 27 of 129 -> 16 of 132 | wall 83, hull 19, expired 27 -> wall 96, probed wall 1, hull 19, expired 16 |
| Amphiseum | HD | 26,541 -> 421 | 39 of 121 -> 0 of 134 | wall 57, hull 25, expired 39 -> wall 96, probed wall 4, hull 34 |
| 10 Sebenco Climb | HD | 2,449 -> 86 | 4 of 123 -> 0 of 120 | wall 104, hull 15, expired 4 -> wall 89, probed wall 18, hull 13 |
| 16 Talon's Junction | Pulse | 34,402 -> 107 | 52 of 120 -> 0 of 126 | wall 50, hull 18, expired 52 -> wall 98, probed wall 4, hull 24 |
| 03 | Pulse | 15,541 -> 248 | 26 of 128 -> 0 of 126 | wall 79, hull 23, expired 26 -> wall 98, probed wall 2, hull 26 |
| 07 | Pulse | 9,021 -> 3,543 | 15 of 129 -> 6 of 126 | wall 96, hull 18, expired 15 -> wall 107, probed wall 1, hull 12, expired 6 |
| 10 | Pulse | 4,385 -> 1,590 | 7 of 129 -> 2 of 132 | wall 109, hull 13, expired 7 -> wall 111, probed wall 3, hull 16, expired 2 |

"wall" is a detonation on the travel sweep, "probed wall" one on the surface
probe (the original's code `0` on either query), "hull" a craft. The HD
autopilot beaches on Sebenco Climb at t=1560, so that row's later volleys
fire from a standing craft against the barrier; Sol 2 and Anulpha Pass are the
two HD rows the autopilot laps.

**What is left is jumps, and it is the recovered model doing what it says.**
Every rocket that still expires - 16 on Sol 2, 6 on Pulse's 07, 2 on 10 - was
fired up a ramp that ends in the air: Sol 2's climb at 23 degrees, 07's at 43.
Riding the ramp turns the velocity along it, so the rocket leaves the lip
with 108-190 units/s of climb against a fall of `50.0` units/s^2, reaches its
apex two to four seconds later and comes down a kilometre away. That is the
Pulse-measured constant at the Pulse-measured speed, and this project does not
retune it to suppress a symptom; whether the original's rockets sail off the
same lips is a play-test question, recorded as open.

**Pulse broke the same way as HD**, so the cause was the shared geometry and
HD was incidental. Nothing about HD's collision world was at fault: every
circuit loads its full floor (9,018 floor triangles on Anulpha Pass, 9,420 on
Sebenco Climb, all wound with `normal.y > 0` where the road is upright), the
half-widths (48-110 units) sit beside Pulse's (49-79), and the rocket flies the
same 277.8 units/s (`800 + 200` km/h over 3.6) on both.

## The mechanism, tick by tick

Every rocket that left a circuit did it the same way. From the Anulpha Pass
trace, before the fix:

```text
t=500 slot=2 age=20 pos=(-1113.4,-18.6,-203.8) n=(0.01,1.00,0.01) RIDE probe=hit d=3.00 Floor sweep=-
t=501 slot=2 age=21 pos=(-1117.9,-18.5,-204.8) n=(0.01,1.00,0.01) FALL probe=MISS sweep=hit d=1.68 facing=0.25 Wall
t=502 ... FALL probe=MISS sweep=-          (and so on for 578 more ticks, to y=-865)
```

The rocket rode the floor until its chord met the **barrier at a shallow
angle** - `facing` is `-normal . direction`, and `0.25` is about 75 degrees
off the wall's normal. `nearest_hit` dropped any geometry hit under
`WALL_FACING` (`0.25`) as "the floor being clipped", so the rocket passed
through the wall, found no floor on the far side, and fell at `50.0` units/s^2
until its 10 s cap reaped it. On a wavy or banked stretch the aim line
diverges from the road sooner, so that is where it showed.

The other half is the same constant from the other side: a floor the chord
met at *more* than 75 degrees - the far side of a dip, after a crest had put
the probe out of reach - passed the filter and **detonated**, where the
original lands on it.

Both were one mistake. `Projectiles::advance` carried a doc comment saying
"the original picks detonate or deflect from a collision code its query
returns; this engine's raycaster has no such code, so the test is geometric."
The raycaster has always returned `RaycastHit::surface`, and
`Collision_SweepSegment` (`0x0883198c`) returns exactly that: the struck
collider's `+0x6c` surface type, `0` wall, `1` floor, `3` mag floor, `0x7f`
for nothing, `4` for a segment end outside the collision cage (read as a
craft test until 2026-11-11, see "On a tilted track ours fall off and the
original's do not: the cage" below). `Rocket_Update`'s switch is on that number, not on any angle.

## The fix

`nearest_hit` reports every geometry hit and carries its `Surface`;
`Projectiles::advance` branches on it:

- **probe** - nothing: fall; floor/mag floor: ride (adopt the normal, sit
  `3.0` above; the velocity is steered to the ride point, written raw for the
  Shuriken, or turned parallel, per title, "Wired: the floor arms" below); wall: Rocket and Plasma detonate,
  Missile and Shuriken do nothing this tick;
- **travel segment** - craft: detonate; wall: Rocket and Plasma detonate, the
  Missile mirrors up to its budget, the Shuriken mirrors without one;
  floor/mag floor: each title's own arm, below. HD, 2048 and Omega run none for
  the Rocket and the Plasma.

`WALL_FACING` and `RIDEABLE_COS` are gone. The Pulse-measured `6.0`, `3.0` and
`50.0` are untouched, and nothing here is on the title axis: HD needed no
number of its own.

The gameplay determinism reference (`crates/gameplay/tests/determinism.rs`)
did not move: its scenario is a rocket over a flat floor into a face-on wall,
which both models resolve identically.

## Still open

- **Any floor-tagged triangle is now ridden, at any angle.** That is the
  original's own rule - it has no angle test - and the trace has the case it
  admits: `t=1206 slot=15 ... probe=hit d=0.97 cos=0.09 MagFloor` on Pulse's
  03, a near-vertical mag-floor face adopted as the ride surface for a tick.
  Recorded rather than guarded, because a guard would be the same invention
  this page removed.
- **A probe wall hit spends one blast here** where `Rocket_Update` falls
  through to its travel sweep and can spawn a second `WO_ROCKET_EXPLO_TRACK`
  on the same tick. Deliberate.
- **The born normal.** A rocket is spawned riding `Vec3::Y`; the original
  seeds `self+0x100` from the firing craft. Fired down Amphiseum's drop the
  probe along `-Y` missed the near-vertical road for 24 ticks before the
  rocket landed at the bottom. One tick on a flat grid, a second of free
  flight on a drop.
- **Jump lips**, as above: a play-test of the original on Pulse's 07 ramp
  would say whether its rockets sail the same way.

## Do the other projectiles share the Cannon's bank fault? (2026-10-08)

Report from play on HD after the Cannon fix: a similar issue might be
going on with rockets - asked of the Missile, Plasma and Shuriken too, across
all titles. **Answer: no. The Rocket, Missile and Shuriken ride a bank
correctly; one real fault was found, the Plasma's fall axis, and fixed.**

The Cannon's fault was a ridden normal seeded with world up, so its first probe
landed on a different deck. The four other floor followers now carry the craft's
up from birth (2026-10-07) and probe along it, so they cannot repeat that.
`crates/raceplay/tests/projectile_tilt_ground_truth.rs` flies each one off the
autopilot's craft, fired through the pad every 30 ticks, on Pulse's Moa Therma
(`03_Track`, the loop) and HD's Vineta K (`01_vineta_k/track.vex`), and on every
tick a projectile is in the air casts the weapon's own probe along `-surface`
(`6.0` Rocket, `12.0` the rest). Floor classes only. Measured on this tree
(roughly 4,000 judged ticks per weapon per title, 20 or more shots from a craft
tilted past 18 degrees each):

| Weapon | Pulse worst angle / height error | HD worst angle / height error |
| --- | --- | --- |
| Rocket | 15.0 deg / 0.47 | 5.0 deg / 0.36 |
| Missile | 0.0 deg / 0.00 | 1.2 deg / 1.02 |
| Plasma | 14.5 deg / 0.00 | 13.2 deg / 0.00 |
| Shuriken | 14.9 deg / 0.87 | 3.1 deg / 1.01 |

**The fault found: the Plasma fell along world `-Y`.** `Plasma_Update`'s `0x7f`
arm is `velocity -= surface * (dt * 50.0)` (`plasma.md`, confidence 85); this
engine gave it the Rocket's `velocity.y -= dt * 50.0`. Wired in
`flight.rs`; pinned by
`projectile::tests::seed::a_plasma_bolt_over_nothing_falls_along_its_carried_normal`
(fails on the old code). **That law is Pulse's alone**: HD's, 2048's and Omega's updates fall on
world `-Y` ("HD's floor arms", below). Control run: with every seed forced back to world up
*and* the old fall, the Plasma's ride test fails (worst angle 70.9 deg on Pulse,
39.0 on HD); that is the seed's doing (the seed alone breaks it), not the
fall arm's.

**What the ground truth does not prove.** The Plasma's fall fix is pinned by the
unit test alone: a disc-backed check of the velocity change over consecutive
no-floor ticks found 103 fall ticks on HD and none on Pulse, and **none with the
carried normal off world up**, so it cannot tell the two axes apart and was not
kept. Likewise, with the seeds alone forced back to world up the Rocket,
Missile and Shuriken ride tests still pass: the first floor
hit adopts the real normal, and on these two circuits' banks the wrong first
probe is rarely enough to leave the floor. The seeds are pinned by the unit
tests in `projectile/tests/seed.rs` (each fails if its seed is dropped) and the
Missile's by `a_missile_fired_on_a_bank_is_born_riding_the_craft_up`; the ride
test is the guard that nothing re-introduces the Cannon's displacement, not a
seed discriminator.

**The Cannon round was drawn rolled to world up (found and fixed here).**
`Projectiles::spawn` seeds `surface = Vec3::Y`; the Cannon never probes, so the
round carried world up for its whole life, and `projectile_model_matrices` reads
`surface` as the body's up. Measured on the loop: the least dot of round up with
the firing craft's up was 0.04 on Moa Therma (a round drawn nearly 90 degrees
rolled) and 0.78 on Vineta K; after the fix 0.99999 on both
(`cannon_tilt_ground_truth`, 255 and 217 rounds). `advance_cannons` now spawns
the round carrying the craft's up (`spawn_riding`). **The law is a reading, not a
measurement:** `Cannon_Init` (`0x088648ec`) copies the craft's muzzle anchor
into the round's basis (measured live as `(up x f, up, f)`, but only on a near-flat
track where world up and craft up agree), so a round off a banked craft carries
the craft's up; the draw from that basis is the old confidence-70 inference.
`surface` is hashed state for a Cannon round now, see the regeneration note in
the report.

**Trails and the other drawn poses.** The HD rocket ribbon builds its rows from
`projectile.surface` (`rocket_smoke.rs`), so it follows the bank. The Pulse
Missile's two orbiting flares use world up as `up`, **which is the original's**
(`missile.md`: `world_up` is a hardcoded `(0, 1, 0)`, instruction level,
confidence 80), and the Plasma and Missile flare frames were never read (see the
note at `RaceView::advance_projectile_flares`), so they keep world up; **not
checked on a bank against the original.** This engine draws no Missile body model (`projectile_sprites`' own note), so there is no pose to roll.

**Mine and Bomb.** Laid where the craft is, to the bit, on every tilted drop
(Pulse 482 mines / 225 bombs, HD 204 / 98 on a craft past 18 degrees), and the
Bomb's pose (Pulse) and both charges' pose (HD, the frozen craft pose) have the
craft's up where the craft's is (pose.up above 0.99). Pulse's Mine spins by
design (`Mine_PoseNode`).

**Early deaths on a bank were the craft, not the weapon.** The first HD run
showed 39 of 57 rockets ending within a few ticks from craft at up.y 0.8; every
one sat at one spot (-743, -23, -140) where the autopilot craft was wedged
against a wall, a Wall class one to two units ahead. Not a tilt effect.

**The HD rocket basis (`up = -surface`).** `rocket-trail.md` reads row 1 = `-up`
and row 0 = `forward x row 1` off the *ribbon's* node, a matrix with determinant
`-1`. The six fins sit at 60 degree steps, a set unchanged by flipping up, so the
trail is the same picture either way and does not depend on roll; it is not the
rocket body's matrix and was not touched. Pulse's basis for the body
(`row0 = n x f`) equals HD's row 0, so only the sign of the middle row differs.

**Pictures.** `pulse-rocket-bank.png` (Moa
Therma, at the loop's foot, three rockets climbing the wall) and
`hd-rocket-bank.png`, `hd-missile-bank.png` (Vineta K, at (-282, 86, 106) where the
autopilot's craft read up.y -0.68): the volley follows the track surface and the
trails lie along it. There is no before/after pair, since nothing in the
Rocket/Missile/Shuriken flight changed.

**Lineage.** Pulse and HD: **ported** (the shared code, a ride test each).
Pure shares the code and authors the Rocket, Missile, Plasma and Shuriken:
**checked, applies, not wired** (no circuit with a bank chosen, no Pure test).
2048 and Omega: **checked, applies, not wired** - the shared code reaches them,
no weapon is raced on either (`docs/overview/status.md`).

## HD Plasma, launch boost on: the 2.37 is the ride's own ripple, not a ride-law error (2026-11-04)

`projectile_tilt_ground_truth` pins `start_boost = None`. With HD's inherited launch
boost left on, the HD Plasma test's worst height error reads 2.37 against 2.0 (off:
1.21; same 294 shots, 4,487 against 4,480 judged ticks, worst angle 4.9 both ways).
Per-tick log of every judged Plasma tick, one run each (the sim is deterministic):

- The 2.37 is tick 5090, `01_Vineta_K` at (768.5, -130.5, 370.7), craft up.y 0.997 (flat,
  not a bank), 116 speed. The bolt reattaches there after a miss (probe distance 9.30, a
  dip in the road of about 3 units) and rides 6.37, 3.42, 6.01, 3.60, 4.25, 4.00: a
  period-2 overshoot that decays in five updates, the ride law's own shape.
- The unboosted craft crosses the same dip: tick 5780 at (770.3, -131.0, 369.3) reads
  5.87, 3.20, 4.85, 3.88, 4.01, 4.00 (errors 1.87, -0.80, 0.85, -0.12). Its ripple is
  the same; it is mostly hidden because the bolt reaches the dip at update 5, inside the
  test's "settling" window (updates 5 and 6), so only 0.85 is judged. The boosted bolt
  reaches it at update 8 to 12, outside the window.
- Unboosted worst, 1.21, is the same kind: (-629.9, -141.3, 397.9), tick 440. Boosted
  errors above 1.0: 9 ticks, all at the two dips (x ~770..785, y -131; x ~-640, y -139);
  unboosted: 1.
- Bolt and craft speed at the worst ticks match the unboosted line (116 against 117);
  the boost moves the firing point by a few metres, not the speed at the bolt.

**Verdict (a), firing point.** The error follows the dip, not the boost speed. The
test's settling window covers the first ride after the release, not a reattach
after a dip, so a shifted firing point can put the dip's ripple inside or outside it.
The pin stays. Not measured: whether the original's Plasma shows the same ripple over
that dip (needs an HD capture at that stretch, not taken; confidence the ripple is the
original's own: 55, from the ride law matching on flat road, 0.00 error in 16-tick
runs). Ran on two of two HD runs only (one seed each; the sim is deterministic).

**2026-11-10 (`hd-late-speed`): the ripple is left out of the height.** HD's body damping
(`docs/ghidra/functions/ps3-hdfury-eu/body-damping.md`) slowed the craft by under a percent and
the same dip came up again with the boost off: tick 2420, reattach at 9.09 and then 6.16 (2.16
off) on update 10, outside the settling window. The test now skips the height for the reattach
update and the four after it on a Plasma (`PLASMA_REATTACH_RIPPLE_UPDATES`), the five updates
the ripple takes to decay; HD's worst is then 1.17, at the other dip (-644, -139, 390). The
angle is still judged on every one of those ticks.

## On a tilted track ours fall off and the original's do not: the cage (2026-11-11, `weapon-bank-follow`)

Report from play: on tilted track our weapons (plasma and others) fall off the track along
gravity, instead of following the track as in the originals. Measured on Moa Therma White's
85 degree banked helix and on Outpost 7's first ramp against PPSSPP; evidence, numbers and the
recovered law are on
[rocket-visuals.md](../ghidra/functions/psp-pulse-usa/rocket-visuals.md#2026-11-11-code-4-is-the-collision-cage-and-what-a-bank-does-to-every-flyer-weapon-bank-follow).
**Wired 2026-11-11** (lane `projectile-cage-wire`, Pulse only): see the end of this section.

**The ride laws are not at fault.** From the original's own states, one update of ours lands on
the original's next position to 0.000 unit for the Rocket (48 updates), the Cannon (24) and the
Shuriken (57), and within 0.012 for the Plasma once it rides.

**What differs is the ending.** Code `4` of the query (the "craft test" of the first table on this
page) is the **collision cage** tested on the segment's end. On the bank the original's Plasma
reaches the kerb at the top edge, its probe ends outside the tube, and it detonates there (update
49); the Shuriken is destroyed the same way (update 58), a Cannon round sparks on it (update 25),
and three rockets fired up Outpost 7's ramp die 21 to 28 units up within 0.37 s. Ours has no cage
test for projectiles, so the same shots pass the last floor triangle, take the fall arm and fly
out their lifetime: the Plasma and the Shuriken ten seconds and two to three kilometres, two of
the three rockets five seconds, the Cannon round 440 units. "Along gravity" is the `50.0` fall on
world `-Y` (the Plasma's along its carried normal).

**Corrections to this page.**

- First table, "wall or craft ends the flight": the query has no craft arm. `0` is a wall, `4` is
  the cage; a craft is met by each pool's own craft sweep.
- "Jump lips" under "Still open" and "What is left is jumps, and it is the recovered model doing
  what it says": the recovered model was missing the cage. The original's rockets do not sail.
- First table, last row: the normal a projectile is born riding is the track's up at the craft's
  located point (`craft+0xb10` is the located track point's down), not the craft's up. They agree
  within 0.3 degrees on a craft held to the track and differ by 5.24 on a craft pitching onto a ramp.
- "The Missile's fall axis is not separately read": read, world `-Y` (`missile.md`).

**Two smaller things the same captures showed**, both on the linked page: the probe misses of a
projectile's first updates are the firing craft's own box collider (the query answers "nothing"
when a craft box is nearer than the floor), which replaces the Plasma's 0.04 s age gate; and the
Cannon's round flies 2.7 times faster in the original than here
([cannon-quake-leachbeam.md](../ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md#2026-11-11-the-cannon-checked-on-a-bank-the-flight-is-exact-the-speed-is-not-and-the-cage-ends-a-round-weapon-bank-follow)).

**Lineage.** Pulse PSP measured; Pulse PS2 inherits it. Pure, HD, 2048 and Omega run no cage off
the track header, so a wire that reads `Spline::cage()` changes nothing for them: **checked,
differs** (Pure, by the header census), **not checkable** here for HD's own code `4`.

**Wired (2026-11-11, lane `projectile-cage-wire`), Pulse PSP and PS2 only** (the loader reports `collision cage: on, 862 control point(s)` on both images' default circuit). `Projectiles::advance`
asks the race's cage (`Spline::cage()`, through `oag_physics::cage::Containment` on
`oag_gameplay::cage::CageTrack`) about the probe's end and the travel sweep's end, after the mesh
query and before the surface class, with no craft limits (`MAX_POINT_DISTANCE`, `MAX_DEPTH` are
`Cage_ResolveCraft`'s):

| | Probe's end outside | Travel sweep's end outside |
| --- | --- | --- |
| Rocket, Plasma | ends at the boundary point, `blast: false` | the same |
| Missile, Shuriken | nothing: neither rides nor falls | ends at the boundary, no bounce, `blast: false` (chosen: the `flags \|= 0x14` teardown reaches the explosion and no damage, `missile.md`, `shuriken.md`) |
| Cannon | no probe | ends at the boundary with its sparks, `blast` as on a wall |

The point tested is the mesh hit's point when there is one (any surface class: a floor past the tube
is a wall to a projectile), else the segment's end (probe: `to - surface * probe_length`). A hull hit
stays what it is. A probe the firing craft's own box hides (Pulse, see "Own-craft box" below) or a Plasma
within the chosen window of a title without the box law still asks the cage about the probe's
end. Acceptance
(`crates/raceplay/tests/projectile_cage_ground_truth.rs`, each red without the cage): Plasma from
update 45 ends on update 49 within 0.5 unit of the original's boundary point, Shuriken (re-seeded each
update until the floor arms were wired, 2026-11-12; chained since) on
update 58, the Cannon round on update 25, the Outpost 7 rocket on update 21, and all 17 recorded
code-4 queries are outside at the original's boundary point and normal. `rocket_floor_trace` on
Pulse `07` and `10`: rockets that "expired" at their five seconds went from 14 and 7 to 0, and the
longest flight from 299 ticks to 107 and 156.

**Still different, not wired here:** the travel sweep's own box meeting. The Missile's last wall spends no blast
either since 2026-12-16 ([missile.md](../ghidra/functions/psp-pulse-usa/missile.md#2026-12-16-the-endings-run)).

### Wired: the floor arms (2026-11-12, lane `pulse-floor-arms`)

HD's, 2048's and Omega's column below is superseded by "HD's floor arms".

`Weapons::floor_arms_steer_to_ride_point` (Pulse measured `true`, Pure inherited from Pulse, HD,
2048 and Omega measured `false`) selects `projectile::FloorArms` for `Projectiles::advance`:

| Arm | `SteerToRidePoint` (Pulse, Pure) | `ParallelToFloor` (HD, 2048, Omega) |
| --- | --- | --- |
| Rocket, Plasma probe | steer: velocity `(ride point - start) / dt`, rescaled to the class speed | velocity turned parallel to the floor, class speed |
| **Missile probe** | the same steer (`missile.md`, 84) | velocity turned parallel to the floor |
| **Shuriken probe** | velocity `(ride point - start) / dt`, no rescale: the speed drifts (`shuriken.md`, 88) | the same |
| **Rocket sweep** | normal adopted, velocity `(hit + normal * 3.0 - start) / dt` raw (`rocket-visuals.md`, 84) | **no arm** |
| **Shuriken sweep** | as the Rocket's | the same as Pulse's |
| **Plasma sweep** | moves to `hit + normal * ride`, nothing else (`plasma.md`, 84) | **no arm** |
| Missile sweep | moves only | moves only |

A sweep with no arm keeps the probe's end, and a craft on the same step is still struck.

Acceptance: `moa_therma_white_shuriken_ends_at_the_cage` now chains the nine recorded states from
update 50 with no re-seed, holds the blade's velocity to within 2 units/s of the original's at each
next update (278 against 299 units/s at update 52 without the law) and ends it on the cage at update 58;
`crates/weapons/src/projectile/tests/floor_arms.rs` pins each arm's formula on a flat floor, both
ways. The Missile's per-update errors and the Rocket's ramp-face exit (`(-65.0, 155.6, -7.1)`) were not
kept as recorded states, so those two arms are unit-tested only, not disc-backed.

### Pure's own law, and Pulse on its steepest bank (2026-11-25, lane `psp-floor-law`)

**Pure is not Pulse.** Its `Rocket_Update` and `Plasma_Update` run the travel sweep first, then
probe and ride along the normal the projectile was launched with (the craft's up row, 0.75 long)
and never change it; a miss falls along world down for both. `FloorArms::LaunchNormal`
(`Weapons::floor_arms_ride_launch_normal`, Pure measured) runs that for the Rocket and the Plasma;
Pure's Missile keeps Pulse's arms, while its own update sweeps first and probes after, and glances off a wall its
probe finds ([missile-endings.md](../ghidra/functions/vita-2048-eu-v104/missile-endings.md#pure)). Evidence, ten live flights and the chained
test: [floor-follow.md](../ghidra/functions/psp-pure-usa/floor-follow.md).

| Arm | `LaunchNormal` (Pure Rocket, Plasma) |
| --- | --- |
| order | sweep, then probe |
| sweep, floor | move to `hit + hit_normal * 3`, nothing else |
| probe | 9 along the carried normal |
| probe, floor | steer to `hit + carried * 2.25` (Rocket) or `* 4.5` (Plasma), rescaled to the pinned speed; the normal is kept |
| probe, nothing | `velocity.y -= 50 dt` |

**Pulse, re-checked live on Moa Therma's 85.8 degree helix**, the steepest bank of its twelve
circuits: three Rockets and a Plasma chained from the original's update-1 state stay within 0.002
(Rockets) and 0.44 (Plasma) units of it and end at the cage on its update; the parallel turn misses
by 15 to 21 units ([rocket-visuals.md](../ghidra/functions/psp-pulse-usa/rocket-visuals.md#2026-11-25-pulse-on-the-steepest-bank-psp-floor-law)).
Test: [projectile_bank_ground_truth.rs](../../crates/raceplay/tests/projectile_bank_ground_truth.rs).

### Wired: the own-craft box (2026-11-13, lane `pulse-own-craft-box`)

`Weapons::own_craft_box_hides_track` (per title; the values below, "The other titles")
selects `projectile::OwnCraftProbe` for `Projectiles::advance`. On Pulse every flyer that probes
(Rocket, Missile, Plasma, Shuriken; not the Cannon, which has no probe) asks the firing craft's box
before the mesh: centre on the body, rows `(-right, up, forward)`, half dimensions `(width, height,
length) * 0.75 * 0.5` from `<Misc>`, the segment gated through the transposed rotation
(`Collision_RaycastBox`) and then the nearest face of the true box. A box face nearer than the mesh
hit makes the probe code `0x7f`: the bolt falls this update, and the cage is still asked about the
full segment's end. The reach ahead of a Venom is 4.875 axis-aligned and 2.06 at 45 degrees of yaw; on
the mag strip's 85 degree roll the gate rejects the start and the bolt rides at once. The Plasma's
chosen 0.04 s window is gone on Pulse; a title without the law keeps it (chosen,
`UNMEASURED_PLASMA_PROBE_WINDOW` in `oag_raceplay`'s `access.rs`).

Acceptance: `crates/weapons/src/projectile/tests/craft_box.rs` (the seven records the page prints:
red on the rows' own frame; reach 4.875 and 2.06; a Rocket falling inside the reach and riding
outside it; the mag-strip roll) and `projectile_cage_ground_truth::
the_grid_craft_hides_the_floor_from_its_own_first_probes_on_pulse` (the grid craft's row 0 is
`(-1, 0, 0)`, a Rocket 3 ahead falls, 6 ahead rides). **Not ported:** the 2,302-probe replay of 56
captures (`scripts/psp-craft-box-replay.py`): the capture files were scratch and are gone, so only
the page's records are a Rust test. Open: the travel sweep's own box meeting (65), Pure by
inheritance. An opponent's box is wired, "Any craft's box" below.

### The other titles (2026-11-13, lane `own-craft-box-other-titles`)

`Weapons::own_craft_box_hides_track` is now an `OwnCraftBox`, one value per title, each read on the
title's own executable:

| Title | Value | Confidence | What the executable does | Page |
| --- | --- | ---: | --- | --- |
| Pulse | `Falls` | 90 | the box hit is `0x7f`, the fall arm (live) | [rocket-visuals.md](../ghidra/functions/psp-pulse-usa/rocket-visuals.md) |
| Pure | `Holds` | 84 | Pulse's raycast, gate and box, but the weapons branch on `kind == 1` themselves: a box hit runs neither the fall nor the ride, the bolt keeps its velocity | [own-craft-box.md](../ghidra/functions/psp-pure-usa/own-craft-box.md) |
| HD | `Falls` | 92 | the box answers `0x7f` through Pulse's transposed gate (live); what follows differs, below | [own-craft-box.md](../ghidra/functions/ps3-hdfury-eu/own-craft-box.md) |
| 2048 | `Absent` | 84 | the projectile query walks track meshes only | [own-craft-box.md](../ghidra/functions/vita-2048-eu-v104/own-craft-box.md) |
| Omega | `Absent` | 84 | the same walk, read on its own binary | [own-craft-box.md](../ghidra/functions/ps4-omega-eu/own-craft-box.md) |

`OwnCraftProbe::CraftBoxHolds` (Pure) skips the probe's arms and its cage question on an update the
box blocks; `OwnCraftProbe::NoBox` (2048, Omega) lets every flyer, the Plasma included, probe from its
first update. No shipped title keeps the chosen 0.04 s window now. Pure's probe lengths (Rocket `12.0`)
differ from Pulse's and are written down on its page, not wired.

### HD's floor arms (2026-11-27, lane `hd-projectile-arms`)

Read off HD's `Rocket_Update`, `Plasma_Update`, `Missile_Update` and `Shuriken_Update`, and off
Omega's and 2048's own copies of the first three, which agree
([projectile-floor-arms.md](../ghidra/functions/ps3-hdfury-eu/projectile-floor-arms.md)). Static
only: the recorded HD flights never put a floor across a sweep, so no capture separates the arms.
Wired: the table above, plus `Weapons::plasma_fall` (Pulse along the carried normal; HD, 2048,
Omega and Pure world Y) and, under `ParallelToFloor`, the Plasma's speed ramp re-pinned after its
fall. Tests: `crates/weapons/src/projectile/tests/floor_arms.rs`.

Wired since: the 2048 and Omega Rocket does not fall in open air and their probes reach `6.0`, both
as HD's ("The other titles" and "HD's box" below), and the Missile's speed step ("The Missile's speed
step").

### HD's box and open-air Rocket (lane `hd-own-box`)

Measured live on RPCS3 (three boots), confidence on the linked page
([own-craft-box.md](../ghidra/functions/ps3-hdfury-eu/own-craft-box.md), "Measured live"):

| Law | HD | Wired as |
| --- | --- | --- |
| the firer's box in a probe | answers `0x7f`, transposed gate (0 of 347 box calls mispredicted) | `Weapons::own_craft_box_hides_track` = `Falls` |
| probe length | Rocket, Missile, Plasma `6.0` (Shuriken `12.0`, static: HD never builds one) | `Weapons::surface_probe_lengths` = `ProbeLengths::HD` |
| Rocket on `0x7f` (box or open air) | no fall: turns parallel to its carried normal at the class speed | `Weapons::rocket_open_air` = `TurnsAlongNormal` |

The Missile's `0x7f` arm is a fall on world Y, Pulse's law (23 live updates, confidence 92), and HD
builds no Shuriken in any mode (88; its dead update reads as a fall too), so neither needs a title
value ([open-air-arms.md](../ghidra/functions/ps3-hdfury-eu/open-air-arms.md)). HD's Plasma falls
on world Y ("HD's floor arms" above).

Tests: `crates/weapons/src/projectile/tests/hd_box.rs` (three recorded box segments, the recorded
Rocket update, the recorded Missile fall, the Shuriken's fall, the 6.0 reach), `projectile_cage_ground_truth::
the_grid_craft_builds_hds_own_box` (HD's `<Misc>` and rows match the original's collider) and
`projectile_tilt_ground_truth`, which now judges with each title's own reach. On HD's Vineta K that
judge counts 3,707 Missile and 4,330 Plasma ticks on a floor against 3,872 and 4,483 with the `12.0`
probe: the shorter probe loses the floor more often.

**Lineage.** 2048 and Omega: the box **checked, differs** (absent from their query). Probe lengths
(`6.0` for Rocket, Missile, Plasma) and the Rocket's open-air arm: **ported**, each read on its own
update ([projectile-floor-arms.md](../ghidra/functions/ps3-hdfury-eu/projectile-floor-arms.md#omega-and-2048)),
tests `access.rs::omegas_and_2048s_flyers_probe_six_and_their_rocket_holds_in_open_air`.
Whether they build a Shuriken: 2048
**checked, applies, not wired** (55), Omega **checked, applies, not wired** (60), both by census
([open-air-arms.md](../ghidra/functions/ps3-hdfury-eu/open-air-arms.md#cross-title)).

### The Missile's speed step (lane `projectile-cages`)

HD's, Omega's and 2048's `Missile_Update` end every update by rescaling the velocity to the ramp at
the age after the tick, times `0.2777` ([open-air-arms.md](../ghidra/functions/ps3-hdfury-eu/open-air-arms.md#the-speed-step),
95 HD live, 90 the other two). So an unguided Missile in open air keeps its fallen heading but climbs
from its launch speed to the class speed; Pulse's does not rescale there. Wired under
`FloorArms::ParallelToFloor`; the Missile's ramp reads the age after the tick on those titles.
Tests: `projectile/tests/hd_box.rs`.

### Any craft's box (lane `projectile-cages`)

The probe query skips no collider, so an opponent's box hides the track from a bolt that is not its
own, as the firer's does: Pulse (75, [rocket-visuals.md](../ghidra/functions/psp-pulse-usa/rocket-visuals.md),
"The own-craft box is a rotated frame"), Pure (84, skip index `-1`) and HD (the call passes no
collider to skip, 75, static,
[own-craft-box.md](../ghidra/functions/ps3-hdfury-eu/own-craft-box.md); only the firer's own box
was captured). `projectile::any_box_blocks` asks every active craft, in Pulse and
HD's flight and Pure's. 2048 and Omega: **checked, differs** (no box in their query). Test:
`craft_box.rs::another_crafts_box_hides_the_track_as_the_firers_does`.


### What the three changes do to a seven-craft field (lane `projectile-cages`)

2048 `sol` and its Omega re-ship, VENOM Ace, slot 0 out, 12,000 ticks, each commit against the one
before. **The direct effects are the laws above; the end-of-race numbers are not.**

| Change | First differing update | Omega end shields | 2048 `sol` test |
| --- | --- | --- | --- |
| Omega, 2048 probes and Rocket air arm | Omega: a Rocket over open air keeps its vertical speed (it fell `50 dt`); 2048: a Missile finds no floor at `6.0` and falls | identical | 9334 to 8870 ticks |
| Missile speed step | a guided Missile flies 0.34 % faster on its first update and hits the same craft on the same tick | one craft ends at 0.00 (56.14 before) | unchanged |
| Any craft's box | none: bit-identical (no box in these titles' query) | identical | unchanged |

Both moves are a small difference amplified by the race. After the changed hit one craft sits
0.001 to 0.09 unit from where it did, and the field diverges from there. The Omega craft then meets
a different race: about 27 points of Cannon rounds (a weapon neither change touches), a Missile, a
Bomb and a Rocket. A control on the **unchanged** code moves the same numbers as far: shifting one
craft 1 to 8 mm once gives `sol` either 9334 or 8870
ticks, and the Omega craft's end shield anywhere from 20.29 to 100 over 28 runs. Over those runs
the Omega field's mean end shield is 68.8 before and 69.5 after (20 runs, shifts at ticks 1000 to
5000), with one craft destroyed in 28 runs after and none before, too few to tell apart. So one
craft's end shield or this test's tick count in a single run is not evidence about a weapon law.
