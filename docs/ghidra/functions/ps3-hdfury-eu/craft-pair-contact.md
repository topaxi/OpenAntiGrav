# HD's craft against craft: elastic, spun at the point, resolved from both sides (2026-12-26)

How two craft meet in Wipeout HD/Fury: how hard, where the impulse acts, what each pays. Read off the instruction listing
(the decompiler gets the vector registers wrong here) and held to 27 contacts of the running original, both craft of each.
Implemented as `oag_physics::pair::respond_by` under `oag_physics::laws::PairLaws`.

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x000f7bc0` | `Body_ResolveContactPair` | 95 | the law below, 27 of 27 contacts on both craft |
| `0x00035760` | `Collision_TestObbObb` | 88 | box against box: six face axes, the two up axes must beat half the best depth, nine edge axes reject only, point the midpoint of the centres (logged to `1.1e-5`) |
| `0x00038428` | `Collision_ProcessPairs` | 88 | lists a touching pair from each craft's side, seen live |

## The law

`Physics_StepWorld` (`0x000f8610`) calls it at `0x000f8a7c` for a contact with two owners. `n` points from A to B, `P` is the
contact's point, `d` its depth, `e` its restitution (contact `+0x30`, the file's `<Collision shipShipCofR>`, `1.0`):

```text
v_p  = v + omega x (P - x)
vn   = (v_B,p - v_A,p) . n                  returns if vn > 0.5
D    = 1/m_A + 1/m_B + n.((I^-1 (r_A x n)) x r_A) + n.((I^-1 (r_B x n)) x r_B)
j    = -(1 + e) vn / D
v_A -= j n / m_A          v_B += j n / m_B
L   += 0.1 * R^T (r x J)  for each, at the contact point
x_A -= 0.25 d n           x_B += 0.25 d n
```

There is no immovability weight, no friction impulse and no steer-away torque. Against Pulse: `1 + e` is `2` where Pulse has the
literal `1.1`, and the impulse acts at the contact point where Pulse hands each body its own centre and so never spins one.

## The turn

The momentum `L` (`+0x1c0`) is in body axes and the stored rate (`+0x1a0`) is written from it through the inverse tensor
(`+0x90`) in **world** axes: `rate = R^T I^-1 R L`. On `nose-on-160` a momentum change of `(0, -15.801, 0)` moved the rate by
`(0.00205, -0.65840, 0.00051)`, the world tensor's answer to the last digit; the body-axis tensor gives `(0, -0.65838, 0)`. So
`oag_physics::pair` applies the tensor in world axes on every title that spins the craft.

## Resolved from both sides

`Collision_ProcessPairs` lets every object with byte `+0x70` set ask the broadphase (`0x00079b30`, `0x00078450`) and appends
`(i, j)` for each hit but itself (`0x00038978`-`0x000389b4`). Nothing drops `j < i`, so two touching craft are listed as `(A, B)`
and as `(B, A)`, and the resolver runs on both. All contacts are made before any is resolved, so the second run has the first
one's point, normal and depth. Confidence 95, seen in nearly every logged step.

- After a hit the pair parts faster than `0.5` and the second run does nothing.
- On a touch below `0.5` units/s the second run takes the bounce back and pushes the craft apart a second time. Both rings hold
  both impulses, so the shield pays twice.

2048 lists a pair once ([its page](../vita-2048-eu-v104/craft-pair-contact.md)).

## Who pays

The ring walk of `Ship_UpdateEntity` (`0x000ec234`) charges each craft `0.035 * |J|` (`0x008a90e8`) over its own ring, halved with
weapons off, and Zone Battle charges a fixed amount by source instead. Logged with weapons on, on craft that had one contact in
the step: `0.684`, `2.061`, `2.032`, `0.584`, `0.553`, `1.406`, each `0.035 * |J|`. Confidence 92. This is
`oag_physics::damage::apply_pair`, and the amount is Pulse's: only the impulse is new.

## The measurement

`scripts/rpcs3-hd-craft-pair.py`, RPCS3 0.0.43-20574, a Single Race on Talon's Junction with weapons. The player's craft and one
rival are written into place with chosen velocities, then both bodies are logged at the resolver's call and at the instruction
after it, so nothing else runs in between. The tolerance was fixed before the first capture: velocity within `0.001 + 1e-4 |J|`,
position within `0.0005`, momentum within `0.1 %`.

| Kinds covered | Closing speed | Result |
| --- | --- | --- |
| tail (centred and off centre), side, nose on, nose into a side, and contacts of the pack | `0.08` to `118` units/s | 27 of 27 inside on both craft; worst error `1.2e-5` in velocity, `1e-5` in position |
| pairs parting at `0.089` to `0.414` | inside the gate | resolved, as the gate says |
| pairs parting faster than `0.5` | outside it | untouched |

Other laws on the same rows: `1 + e = 1.1` misses 27 of 27, the point rate left out misses 23, its other sign 24, no lever arms
in `D` 20. Not captured: an oblique hit at 30 units/s, and a placed pair already spinning (rates up to `0.79` rad/s occurred).

`crates/physics/tests/hd_craft_pair.rs` runs ten single and seven double contacts through ours.

## What one hit costs a player, Pulse's law against this one

The captured contacts put through both laws, two craft of pools `133` to `147`. Where a cell has two turns they are the two craft's.

| Hit | Closing speed | Speed change | Shield | Turn after, deg/s |
| --- | ---: | ---: | ---: | ---: |
| into a tail | `20` | `11` -> `20` | `0.38` -> `0.68` | `0` -> `0` |
| into a tail, off centre | `59` | `32` -> `58` | `1.12` -> `2.03` | `0` -> `10` |
| into a tail | `118` | `63` -> `114` | `2.19` -> `3.98` | `0` -> `36` / `11` |
| side by side | `5` | `2.6` -> `4.7` | `0.09` -> `0.17` | `0` -> `0` |
| side by side | `18` | `9.2` -> `16.7` | `0.32` -> `0.58` | `0` -> `6` |
| nose on | `40` | `22` -> `40` | `0.77` -> `1.41` | `0` -> `3` |
| nose on | `99` | `52` -> `94` | `1.81` -> `3.28` | `0` -> `38` / `0` |
| nose into a side | `28` | `15` -> `28` | `0.53` -> `0.97` | `0` -> `5` |

A hit throws and costs `1.8` times as much, and one off centre turns the craft.

## A race of eight, Pulse's pair law against this one (2026-12-26)

`crates/raceplay/tests/pair_law_sweep.rs` (`#[ignore]`d, `OAG_SWEEP=1`): Talon's Junction and Ubermall at Venom, Vineta K and Sol 2 at Phantom, twelve nudged starts a circuit, both laws from the
same start, 48 races each. The player's slot is parked, seven craft fly the original driver, weapons are on, and a race ends when every craft is
home or wrecked. Mean and standard deviation over races; the last column is the mean of the paired differences with its standard
error.

| A race | Pulse's law | Own law | Difference |
| --- | ---: | ---: | ---: |
| ticks in contact, all craft | `945 +- 430` | `279 +- 103` | `-666 +- 64` |
| touches | `180 +- 79` | `191 +- 69` | `+11 +- 14` |
| throw of a touch, median, units/s | `2.2` | `4.8` | `+2.6 +- 0.3` |
| throw, nine in ten below | `12.5` | `23.5` | `+10.9 +- 1.4` |
| turn, nine in ten below, rad/s | `0.09` | `0.17` | `+0.077 +- 0.006` |
| shield lost to contact, seven craft | `62 +- 32` | `73 +- 29` | `+11 +- 4` |
| the same, worst craft | `17.8` | `20.1` | `+2.3 +- 1.4` |
| finished / wrecked, of 336 | `311` / `25` | `313` / `23` | |
| respawns, all races | `0` | `1` | |
| last craft home, s | `150.5` | `150.1` | `-0.3 +- 1.7` |

Craft spend a third of the time against each other and are thrown twice as far; the field pays a sixth more shield and the results do not move. One start says nothing: a single pair of races differs by more than any mean here except the ticks in contact. A lone craft flies
the same state bit for bit under both laws.

## The other titles

- **2048**: the same law with immovability weights, listed once ([page](../vita-2048-eu-v104/craft-pair-contact.md)).
- **Omega**: as 2048 ([page](../ps4-omega-eu/craft-pair-contact.md)). Whether it lists a pair once was not read.
- **Pure, Pulse**: Pulse's own resolver.
