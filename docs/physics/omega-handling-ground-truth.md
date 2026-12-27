# Omega's handling against the original, 2026-12-21 and 22

**What this page settles:** whether the craft this engine flies in the Omega Collection moves as the
original's does under the same input. Until this day nothing had measured it: Omega flew HD's laws on
Pulse's two hover probes. Now it flies its own, and on both rosters it follows the original to the
third decimal.

The original is the 1.07 executable (US copy, sha256 `3a52e910...ff7f644c`) running in the `wipeout_pc`
native port on Linux, its craft read and placed through `/proc/<pid>/mem`. The laws read off the
same executable are on [craft-update.md](../ghidra/functions/ps4-omega-eu/craft-update.md); this page is
the measurement.

## The answer, by what a player feels

Feisar (HD roster), Venom, Modesto Heights, Single Race, two repeats of each scenario from one boot. Each
row flies the original's own opening state, controls and step lengths through ours, open loop, and gives the
**largest** gap at any moment before the craft first touches a wall. "Before" is what this engine flew
until this change.

| Scenario | The original | Largest gap before | Largest gap now |
| --- | --- | --- | --- |
| Launch from rest, thrust held 3.6 s | `50.6`/`50.9` units/s at 1 s, `99.1`/`99.2` at 2 s, `122.2`/`122.1` at the end | `0.32` units/s, `2.9` units sideways | `0.001`, `0.000` |
| Top speed, 118 units/s, thrust held 2.3 s | settles through `125.3` | `0.32` units/s | `0.001` |
| Coast-down from 120 units/s, 2.6 s | `72.7` at 1 s, `51.2` at 2 s | `0.25` units/s | `0.001` |
| Both airbrakes from 110 units/s | `42.4`/`39.7` at 1 s, at rest by 1.6 s | `0.26` units/s | `0.001` |
| Full stick from 80 units/s, 0.6 s | turns `42.0` / `41.9` deg by 1.0 s | `1.6` units/s, `2.5` deg | `0.003`, `0.008` |
| Half stick, 0.8 s | `27.0` / `26.4` deg | `4.9` deg | `0.001` deg |
| One airbrake, 0.6 s | `28.0` / `27.8` deg | `0.42` units/s, `0.48` deg | `0.001`, `0.002` |
| **Airbrake and stick together** | `55.3` / `52.1` deg, slows from 112 to `100.5` | **`8.0` units/s too fast** by 0.75 s | `0.009` |
| Sideshift (double tap) | pushes for `0.20` s, `6.8` units aside | `0.48` units/s | `0.000` |
| **Nose up held, 86 units/s** | `+4.9` deg at 1 s | **`2.2` deg, `5.1` units/s** | `0.7` deg off one misread frame, `0.005` units/s |
| **Nose down held** | `-3.5` deg at 1 s | **`2.2` deg, `5.6` units/s** | `0.8` deg off one misread frame, `0.003` units/s |
| **Over a crest and through the air, 1.5 s** | 46 units up | **`9.9` units/s, `1.8` units of height, `3.8` deg** | `0.001`, `0.001`, `0.007` |
| A long drop at 165 units/s | falls 120 units in 2 s | `5.6` units/s, `2.3` deg pitch, `12` deg roll | `0.09`, `1.0`, `1.1` |
| Bob after a 7-unit drop, once off the floor | settles within 2 s | `0.8` units/s | `0.001` |

The gaps left on the two pitch rows are the capture's, not the law's: the control record is read a moment after
the craft, so a frame in which the pad moved can carry the next frame's input. Where a ramp shows
which input the craft used it is taken; the pitch input has no ramp. The two repeats
differ from each other by up to 3 units/s because the pad is timed by the host and the frames are not equal.

Confidence **93** for the law as a whole, contacts included (a runtime trace of one binary, read as well).

### The race itself

The rows above step the physics on the original's own frames. This is the whole race, ours from its own grid at its fixed
sixtieth, the original from its own at 25 to 45 frames a second, both idle until long after the start and then on the throttle
(eighth on the grid, Feisar Venom). Neither was given anything of the other's:

| Seconds of throttle | 0.5 | 1.0 | 1.5 | 2.0 | 2.5 | 3.0 | 3.5 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| The original, units/s | `21.79` | `53.23` | `81.55` | `100.44` | `111.83` | `118.32` | `121.89` |
| Ours | `21.92` | `53.49` | `81.62` | `100.38` | `111.74` | `118.22` | `121.82` |

What is left is the step length: the original's explicit integrator is not quite the same at 30 frames a second as at 60. Idle,
both craft slide back down the grid's slope at `0.10` units/s.

### A faster class

The same craft in Rapier (`amount 0.828`, `accelcap 23`, `grip_ground 8.1`, `<Physical>` `1, 5, 115, 85`), one repeat of each
scenario. Largest gap before a wall:

| Scenario | The original | Before | Now |
| --- | --- | --- | --- |
| Top speed, 118 units/s, 2.3 s | `166.6` units/s at 1 s, `177.8` at 2 s | `0.33` units/s | `0.006` |
| Coast-down | `42.7` units/s after 2.6 s | `0.27` | `0.001` |
| Full stick right from 80 units/s | `36.7` deg by 0.94 s | `1.8` units/s | `0.006`, `0.013` deg |
| Airbrake and stick | `53.4` deg by 0.88 s | `15.8` units/s | `0.03`, `0.04` deg |
| Nose up, nose down | `174.6` / `174.5` units/s after 1.8 s | `3.8` / `4.9` units/s, `2.5` / `1.8` deg | `0.006` / `0.014` units/s |
| Over the crest, 1.2 s | `124.7` units/s | `11.1` units/s, `1.6` units of height | `0.002`, `0.003` |

The Rapier launch is not scored: two frames of it carry a jump of 3 to 5 units/s that the same launch on Venom does not.

### A craft of the 2048 roster

`Qirex2048\1` in B Class (`FLASH` here: `amount 0.641`, `accelcap 24`, `grip_ground 6.8`, `<Physical>` `1, 5, 150, 80`) on Altima, a
2048-lineage circuit under the game's 2048 mode, one repeat. The same laws, no difference by roster or mode:

| Scenario | The original | Before | Now |
| --- | --- | --- | --- |
| Launch, 2.7 s | `149.9` units/s | `0.96` units/s | `0.001` |
| Coast-down from 120 units/s, 2.6 s | `43.0` units/s | `0.96` | `0.001` |
| Full stick from 80 units/s, 0.6 s, 1.5 s in all | `24.8` / `26.1` deg | `1.8` units/s | `0.002`, `0.01` deg |
| One airbrake | `33.8` / `32.8` deg | `1.6` units/s, `0.9` deg | `0.003`, `0.01` deg |
| Nose up, nose down | `152.2` / `151.9` units/s after 1.8 s | `4.0` / `5.6` units/s, `3.0` / `2.2` deg | `0.01` / `0.000` units/s |
| **Down the magstrip**, nose 54 deg down, 2.3 s | `160.1` units/s | `6.4` units/s, `3.7` units of height | `0.001`, `0.001` |
| **Steering on the magstrip**, 1.1 s | `52.4` deg | `11` deg, `8` deg of roll | `0.05`, `0.03` deg |

It is evidence about Omega. The craft is Qirex and not Feisar because it is the one the menu opened on.

## One step from every frame

The same rows, seeded afresh from each one and stepped once
(`crates/raceplay/tests/omega_pose_walk.rs`): 3,334 rows with no wall contact. Median and 95th percentile
of the miss, the velocity in units/s per step and the angular acceleration in rad/s^2:

| Rows | Laws | along up | forward | sideways | pitch | yaw | roll |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| launch | before | `0.004`, `0.010` | `0.004`, `0.007` | `0.002`, `0.018` | `0.05`, `0.15` | `0.020`, `0.042` | `0.006`, `0.029` |
| | now | `0.0000` | `0.0000` | `0.0000` | `0.0001` | `0.0000` | `0.0000` |
| airbrake and stick | before | `0.006`, `0.052` | `0.094`, `0.505` | `0.053`, `0.139` | `0.15`, `0.28` | `0.11`, `1.46` | `0.050`, `0.25` |
| | now | `0.0000` | `0.0000`, `0.0001` | `0.0000` | `0.0002`, `0.0012` | `0.0000`, `0.0001` | `0.0003`, `0.0023` |
| nose up | before | `0.128`, `0.167` | `0.099`, `0.120` | `0.006`, `0.023` | `1.61`, `2.13` | `0.019`, `0.034` | `0.016`, `0.035` |
| | now | `0.0000` | `0.0000` | `0.0000` | `0.0001` | `0.0000` | `0.0000`, `0.0001` |
| crest | before | `0.015`, `0.690` | `0.037`, `0.464` | `0.003`, `0.364` | `0.14`, `18.7` | `0.11`, `1.24` | `0.048`, `4.92` |
| | now | `0.0000` | `0.0000` | `0.0000`, `0.0001` | `0.0001`, `0.011` | `0.0001`, `0.18` | `0.0002`, `0.019` |

## The rivals under the same laws

The field flies these laws too. With weapons off, the original's driver, seed 1, all seven rivals finish with no
respawn before and after; the last one home and the field's wall ticks (measured 2026-12-21, before the wall laws below; with next to no wall touched they decide little here):

| Circuit | Class | Before | Now |
| --- | --- | --- | --- |
| Vineta K | Venom | `126.2` s, `0` | `128.3` s, `0` |
| Modesto Heights | Venom | `128.4` s, `0` | `135.8` s, `1` |
| Talon's Junction | Venom | `146.3` s, `0` | `148.4` s, `0` |
| Ubermall | Phantom | `154.7` s, `38` | `160.6` s, `14` |

## What was wrong, and what each law did

| Law | Before | Now | How it shows |
| --- | --- | --- | --- |
| Hover | Pulse's two probes, the rear one derived above 50 units/s | four probes at `0.15`, every one cast, along each hit normal | pitch `1.6` to `2.1` rad/s^2 off with the stick held; the crest |
| Steering ramp | overshot and cycled `83/92/100` | stops at the stick | yaw `1.6` rad/s^2 off at full lock |
| Bank-to-yaw | `30 * right.y` | none | a straight run drifted `0.9` deg in 3.6 s |
| Airbrake force | its slide term pushed a steered craft forward | cut where it runs with the travel | airbrake and stick `8` units/s fast |
| In-air roll levelling | none | `5 * right.y` about the forward axis | roll through a jump |
| In-air `weight_distribution` | always | with `up.y > 0.9` | steep flight |
| Vertical damping | `-0.25 * (1 - grounded)` | with no probe down, else none | `0.10` units/s a step on half contact at `-48` units/s of up speed, `0.1032` predicted |
| Local forces | through the basis the step opened with | through the one it has turned | the grip of a sliding, yawing craft slows it: `0.125` units/s a frame at 40 units/s, 6 sideways and 1.3 rad/s |
| Angular momentum | world-axis rate kept through a turn, tensor turned with the hull | body-axis momentum, tensor diagonal in world axes | `body+0x1b0` equals `R^T diag(I)^-1 R L` to six decimals on 1,430 rows |
| Integration | three sub-steps | one | over 959 rows the share of `dv * dt` already in the move is `0.0000` (one step) and not `1/3` |
| Rolling resistance | a constant `2` | `-v` under 2 units/s | a craft at rest on a slope |
| Brakes | along the velocity | the same with `y` cleared | read, too small to see on Modesto |
| Clip before the step | Pulse's | its own, which slows the craft too | a slam `14.7` units/s off, now `0.000` |
| Hull contacts | every triangle, at its perpendicular depth | the nearest, at its depth along the probe; shared under the 2048 rules | [Wall contact](#wall-contact) |
| Spin of a contact | through the body-axis tensor | through the world-axis one | `0.036` rad/s a contact at the 90th percentile, now `0.00005` |
| Floor contact | restitution `0.4`, two-sided | `1.0`, one-sided, the wall's law | a crest landing `12.9` units/s off, now `0.000` |
| Wall point rate | the local rate along right, up, back | along the rows: left, up, forward | scrapes `0.4` to `1.1` units/s off, now `0.000` |

HD's body damping (`0.01`), gravity with the class scale on the flight term, engine doubling, drag, pitch
gate and box mass, which Omega had inherited, all hold: with them the residual is zero.

## The tables are read right

The class block at `*(craft+0xd0)` was dumped for both craft. Every value equals what this engine loads from
the disc, scale for scale: Feisar Venom `accelcap 18.5`, `amount 0.412`, `<Turning>` `500, 1.8, 1000`,
`<Airbrake>` `800, 500, 0.0008, 9, 2, 0.006, 450`, `<Antigrav>` `5.5, 0.4, 0.3, 2.0, 7.5, 3.0`, `<Physical>`
`1, 5, 110, 80`, `<Pitch>` `0.2, 1.0, 5`, and the speed pad's `100` for `0.27` s. The hover constant reads
`1.3333`, the global scale `0.75`, the class gravity `0.85, 1.0, 1.1, 1.2`. No parameter was misread. Pilot Assist was off
in the save flown (throttle `100` throughout).

## Method

- **Rows.** The body (`0x4f0` bytes), the craft (`0x780`), its control record and the located track section are
  polled until the body changes and then read twice alike: one row a frame. The clock is the game's own: the
  craft's step at `+0x2e0`, and the grid-clamp timer `+0x670`, which rises by it, for the count of steps.
- **The original steps once a frame, or twice in equal halves once the frame passes 0.04 s**, up to `1/15` s:
  every row here is one or the other. At a PS4's 60 frames a second that is one step of `1/60`, this engine's own.
- **Placing.** The craft is held on a pose a rival flew through (position, basis, zeroed velocity, momentum
  and accumulators) for 0.6 s, then given a velocity along its nose.
- **Input** goes through the port's pad file; the save is a copy.
- **Comparing.** Ours is stepped with the row's recorded controls, throttle and step. No constant was fitted.

## Wall contact

2026-12-22. Until then a scrape parted from the original's within a tenth of a second. Three laws were missing, each read in the
executable and each visible in the same captures; [box-mesh-contacts.md](../ghidra/functions/ps4-omega-eu/box-mesh-contacts.md) has them:
a hull point makes one contact, against the nearest triangle, **pushed out by the length of the probe past it**; under the 2048
rules points that touch together share the push; and a step opens with a clip that also slows the craft.

Largest gap from the first touch to the end of the run, open loop from the original's own opening state, controls and step lengths.
Speeds in units/s, one figure a run:

| Scenario | Flown after the touch | Before | Now |
| --- | ---: | --- | --- |
| Into the wall at full stick, Venom | `0.3` to `0.5` s | `2.3`, `0.06`, `4.9`, `0.05` | `0.016`, `0.007`, `0.014`, `0.008` |
| Half stick | `0.4` s | `7.5`, `7.3`; `1.3` units aside | `0.008`, `0.004`; `0.00` units |
| One airbrake | `0.3` s | `9.6`, `8.2`, `4.7`, `7.6` | `0.004`, `0.004`, `0.004`, `0.005` |
| Sideshift | `0.2` s | `20.2`; `2.6` units | `0.001`; `0.01` units |
| Rapier, six scrapes | `0.1` to `0.6` s | `3.5` to `8.8` | `0.006` to `0.064` |
| **Altima, 2048 rules: a launch run into a wall** | `0.9` s | **`45`; `20` deg, `21` units** | `0.010`; `0.01` deg, `0.01` units |
| Altima, two more | `0.4`, `0.5` s | `16`, `20`; `6`, `9` deg | `0.015`, `0.001` |
| Floor slam at `33.6` units/s | one step | `3.7`; `0.40` units | `0.000`; `0.00` units |

**It was not rounding.** With `1e-4` units/s added to every component of each run's opening velocity, the gaps now stay the
same to the third decimal.

What is left comes from before the wall: a sideshift whose start the capture read a frame late (`6.4` and `10` units/s on two runs), and
a craft that comes down off the crest at 40 units/s and meets the wall `0.03` units from where the original's did (`13` and `2.5` units/s after a dozen contacts).
That one is sensitivity: `0.01` units/s on its opening velocity takes the first run's gap from `13.3` to `3.0`.
A hit by another craft is not in the sweep: two runs part at one (the pair law has its own page, `craft-pair-contact.md`).

## What is not matched

- **Craft against craft** is matched since 2026-12-25: elastic (`e = 1`), spun at the contact point, weighted by the craft files' `immovability`. Read in the 1.07 program and run against a capture that logs both craft of eight placed pairs ([the law and the numbers](../ghidra/functions/ps4-omega-eu/craft-pair-contact.md)); `crates/physics/tests/omega_craft_pair.rs`. Open there: the push against a measured depth, a separating contact inside the gate, the damage numbers, and the team collision multipliers (parsed, no reader found).
- **The turned nose** of the 2048 rules (a wall that catches one front corner) is ported from the read; no capture has one.
- **The grid's clamp** is random on the original (`3.0` to `3.077`) and a mean here: `0.01` units/s of bob.
- **Zone's trailing ray** is wired from the read; its reach (last distance + 7) and its pitch torque are read ([craft-update.md](../ghidra/functions/ps4-omega-eu/craft-update.md), "The trailing ray, its reach and its torque") and not wired.

**2048 vs Omega: not checkable here.** Omega's numbers on a 2048-roster craft are evidence about Omega alone; the Vita game
is not on this machine. 2048's title data is unchanged, as are HD's, Pulse's and Pure's.
