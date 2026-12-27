# Omega's craft against craft: elastic, spun at the point, weighted by immovability (2026-12-25)

How two craft's boxes meet in the Omega Collection: which point, how hard, what each takes, who pays. Read in the 1.07
patch executable (image base `0x01000000`; REA/Ghidra on a slice of the program, and the instruction listing for the shape
test) and held to the four craft-against-craft hits the original's logs contain
([the measurement](../../../physics/omega-handling-ground-truth.md)). Implemented as
`oag_physics::pair::respond_by` under `oag_physics::laws::PairLaws`; 2048 flies the same law, HD the same without the weights, and
Pulse and Pure keep `PairLaws::PULSE`.

## Where it is

There is no separate pair function. The craft pair pass is inlined in the world step `Physics_StepWorld` (`0x013463f0`,
[craft-update.md](craft-update.md)): the box (`0`) against box (`0`) arm of the contact generator (`0x0134814d` to `0x01347d1d`, the record
writer at `0x01347c10`) and, after every contact is generated, the resolve loop (`0x01348e30` to `0x013496ac`). A contact with
one owner goes to `Body_ResolveContact` (`0x013496b0`, the wall's); a contact with two goes through the code below.

| 1.07 | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x0134814d` | `Collision_TestBoxBox` (inlined arm) | 88 | six face axes choose normal and depth, the two "up" axes must beat half the best depth (`vmulss 0.5` at `0x0134848f`, `0x01347527`), nine edge axes reject only; point `(cA + cB) * 0.5` (`0x01347c9a`) |
| `0x01348e30` | `Physics_ResolvePair` (inlined loop) | 85 | reads both bodies' point rate, the denominators, the weights, the impulse, the push; writes velocity, momentum, rate and the two rings |

## The shape test is Pulse's

Same six face axes with the half-depth bias on each box's up axis, same nine reject-only edge axes, same midpoint of the
two box centres as the contact point, half extents from `<Misc>` times `0.75` (`collider+0x60`). The axis order is left,
up, forward (ours is right, up, forward); it changes nothing except an exact tie. Refused when the world byte `+0x8890` is
clear (Multiplayer Time Trial, [mp-time-trial-collision.md](mp-time-trial-collision.md)) or either collider's enable byte is
clear. `oag_physics::pair::overlap` is this. Confidence 88 (read, not run).

## The record

Per pair: point, normal, depth (`+0x34`), friction (`+0x38`), restitution (`+0x3c`) from the class-pair chain. Two craft
(class `0` against `0`): friction `0.035` (`0x01860314`), restitution = the global `shipShipCofR` (`0x019a77c0`), which the
disc's `Data/xml/handlingstats.xml` sets, `<Collision weaponHitMassFactor="0.9" shipShipCofR="1.0f" shipWallCofR="0.80f"/>`.
**`1 + e = 2.0`, where Pulse's resolver has a literal `1.1`.** Confidence 90.

## The response

`A` is the first collider, `B` the second, `n` points from A to B, `P` is the record's point, `d` its depth.

1. Skip if either body's flag `+0x4bc` bit 0 is set.
2. Point velocity of each body: `v + omega x r`, `r = P - position`. The stored rate (`+0x1b0`) is combined along the body rows
   (`+0x10`, `+0x20`, `+0x30`) into the world rate first, so this is the textbook form; it is not the wall's body-local
   reading ([wall response](../ps3-hdfury-eu/wall-response.md), "The rate lies along HD's rows"). The stored rate is the
   negative of the physical one (the same sign `L = -rows . (0.1 r x J)` carries), which the pair capture below separates
   from the other sign at `1e-5`. Confidence 90.
3. `vn = n . (vB_p - vA_p)`; resolve only if `vn - 0.5 <= 0` (`-0.5` at `0x018602f0`), Pulse's gate.
4. `D = 1/mA + 1/mB + n.((IA^-1 (rA x n)) x rA) + n.((IB^-1 (rB x n)) x rB)`, the world-axis tensor, the wall's `D`. The inverse
   mass is `body+0x4a4` where the byte `+0x4a8` is set, `body+0x94` otherwise: `1.0` for a craft.
5. `j = -(1 + e) vn / D`.
6. **Immovability.** `craft+0x78` is copied every `Craft_Update` from the team block (`0x01340071`, `0x01340077`: `team+0x478`),
   which is the craft file's `<BespokeStats><Misc immovability>`: `0.4` on every 2048 craft's file numbered `1`, `0.6` on
   Qirex's `4`, `1.0` on Auricom's `4`, none (`0`) elsewhere and on every craft without a `<BespokeStats>`. With both bodies
   owned by a craft (`body+0x4d8`) and either above `0`, `delta = immB - immA`:

   | | impulse weight | push along `n` |
   | --- | --- | --- |
   | A | `min(1, 1 + 0.8 delta)` | `(-0.25 - 0.2 delta) d` |
   | B | `min(1, 1 - 0.8 delta)` | `(+0.25 - 0.2 delta) d` |

   (`0.8` at `0x01860324`, `0.2` at `0x01860328`; no lower clamp.) Otherwise both weights are `1` and each is pushed a quarter
   of the depth, Pulse's. So the sturdier craft takes less of the impulse and is pushed less, the other the rest. Confidence
   95: read, and measured on a pair (`0.4` against `0.0`, below).
7. `JA = -j n * weightA`, `JB = +j n * weightB`; `v += J / m` (stored at `body+0xa0`, `w` cleared).
8. **Spin.** For each body: `momentum (+0x210) -= 0.1 * rows * (r x J)` (`body+0x4b4 = 0.1`, the `ANGULAR_IMPULSE_SCALE` share),
   then the rate (`+0x1b0`) is the world-axis inverse-inertia columns (`+0x170`, `+0x180`, `+0x190`) times the momentum: the
   wall's angular half, `Body_ResolveContact`'s. **Pulse's pair applies none** (its lever arm is zero). No friction impulse and no
   steer-away torque are added. Confidence 90 (below).
9. Each body gets a ring record (limit 8, count at `+0x4a0`, stride `0x50` from `+0x220`): kind `1` (a wall's is `0`), point
   `+0x230`, the scaled impulse `+0x240`, friction `0.035` at `+0x260`.

## Who pays

The ring walk of the ship update (`0x01304ab0`, [weapon-hits.md](weapon-hits.md)) charges each craft its own ring: amount
`0.035 * |J|` (`0x0185fcc4`) into `Ship_TakeDamage` (`0x01309ad0`, `vtable+0x60`) with the kind as its second argument; the
function halves it with weapons off (`0x0185fcf4`, `0.5`). `oag_physics::damage::apply_pair` is this, now given each craft's own
impulse. **Open: the team collision multipliers** (`<BespokeStats><Misc normal_collision_multiplier zone_collision_multiplier>`,
`0.005` and `0.035` on every 2048-lineage craft file, stored at `team+0x4ac` and `team+0x4b0`). No instruction in the 1.07 text
loads either outside the parser's copy (`0x011eabe1`), and `Ship_TakeDamage` reads none, so they are parsed and unused. Confidence
70 (an instruction search, not a trace).

## What the captured hits check

The logs hold the player's body and its ring and not the other craft's, so only the A side is checkable: the impulse the ring
records, applied through the mass and at the point. Four ring records of kind `1`:

| Capture | Row | `|J|` | What it checks |
| --- | ---: | ---: | --- |
| s3 (Feisar, weight `1` whatever B is) | 125 | 98.96 | A at rest on the grid, hit nose on: the logged velocity after is `J` through unit mass (`-1.7553, 2.0967, -98.826` against `-1.766, 2.099, -98.926` on a `0.1` start); the stored rate moved by `(0.0185, -0.0753, 0.0006)` against the law's `(0.0187, -0.0756, 0.0006)`, all three components within 1 % |
| s3 | 145 | 5.08 | a shove from a standing start: yaw rate `-0.0101` against `-0.0099`; the hover forces move the other two over the step |
| s3 | 155 | 2.80 | applied through the mass; the spin is lost in the throttle's torque over the step |
| g2 (Qirex2048 `/1`, `immovability 0.4`) | 2367 | 6.57 | yaw momentum `+0.86` against the trend of the steps either side; B's `immovability` unknown, so the weight is `0.68` or `1` |

The impulse's direction is a face axis of one of the two boxes in all four (row 125 is A's forward to three digits; row 2367
is B's), the point lies `4.49` units from A's centre along A's forward in row 125 (half a `13` long hull's `0.75` scale is
`4.88`, `12` long is `4.5`), which is the midpoint of the centres at a touch, and the ring's friction slot reads `0.035` in
all four. `crates/physics/tests/omega_craft_pair.rs` runs the response over rows 125 and 145 and the elastic, spin and
immovability terms on synthetic pairs.

## What the pair capture says (2026-12-25)

The four hits above could only check one side. A second capture put two craft of the field against each other on the
Altima start straight (Single Race, weapons as the default, the Qirex2048 player and a field craft written into place
with their velocities, then both left to the original), eight scenes twice, **both bodies and both rings logged every
step**: tail closing at 20, 60 and 120 units/s, a side nudge at 20 and 5, a nose into a craft lying across the track at 40, the
same tail hit at 60 against a craft of a different immovability, and a 5 units/s kiss (it never touched: the other craft drove
away). 31 contact steps, 27 of them with a record on both craft. The pre-impulse state is the logged one less the ring's impulse
(the impulse is the last thing in the step). Method: the original (1.07, under the PS4 port) on a private copy of the player's save, a probe
that reads each craft's body (`0x4f0` bytes, the ring included) and craft block (`0x780`) after every simulation step; between scenes the
game is held with a stop signal and only the two craft's pose, velocity, rate and momentum words are written; each scene ran twice (the raw
log, `6648` bytes a step, is kept under `data/`). The law, run on it:

| Claim | Result | Confidence |
| --- | --- | ---: |
| `e = 1.0`, `1 + e = 2` (not Pulse's `1.1`) | `j = 2 vn / D` equals the ring's impulse in 25 of 27 steps, median relative error `2.5e-6`, worst `2e-4` over closings from `0.11` to `117` units/s; `1.1` would give `0.55` of it. The two others are the first contact after a placing, whose rate was still the placing's | 95 |
| the denominator `D`, the tensor and arm terms | `D` reads `2.000` on a centred hit and `2.0` to `2.7` on the side hits, and the impulse follows it; the same 25 steps | 93 |
| the point rate is `v + omega x r` with `omega` the world rate **the stored rate reads negated** (`omega = -(stored rate along the rows)`, the sign the momentum already carries: `L = -rows . (0.1 r x J)`); with the other sign the side hits are `0.01` to `6 %` off, with this one `1e-5` | tags `side-5`, `side-20`, `nose-40`: `3.382`, `17.110`, `39.665` against the same three from the law; the other sign gives `3.580`, `17.131`, `39.661`. Confidence 90 |
| the impulse is equal and opposite for equal immovability | `|J_A| = |J_B|` exactly in every equal pair (the same float) | 95 |
| the immovability weights | `0.4` against `0.0`: the `0.4` craft took `40.389` and `39.489` of a `j` of `59.396` and `58.073` (`0.680` of it to three digits twice), the `0.0` craft the whole `j`; `delta = -0.4` gives `min(1, 1 - 0.32) = 0.68` and `min(1, 1.32) = 1` | 95 |
| the push (`0.25 -/+ 0.2 delta` of the depth) | displacement along `n` beyond the step's own move: equal craft `-0.047` and `+0.046` (nose-40), `-0.32` and `+0.30` (tail-120); the unequal pair `-0.055` and `+0.091`, the sturdier craft moved less, a ratio `1.7` where `0.33/0.17 = 1.9` is read. The depth is not logged, so this is one estimate with a step of noise | 78 |
| spin of the struck craft | the player's logged momentum yaw `+0.076`, `+0.097`, `-0.078` against the law's `+0.078`, `+0.099`, `-0.078` (side-20, side-5, nose-40): 2 %; the other craft's is under its own steering, not separable | 90 |
| the gate at `vn - 0.5 <= 0` | contacts resolve at closings down to `0.11` units/s. A separating pair inside the `0.5` was not produced | 70 |
| damage `0.035 |J|` per craft, halved weapons off | not read in this capture (the shields were not logged); the read stands | 80 |

The test over the logged pairs is `crates/physics/tests/omega_craft_pair.rs`
(`both_craft_of_a_captured_pair_take_the_logged_impulse`, `a_side_hit_turns_the_players_craft_as_the_original_does`).

**Open after the capture:** the push against a measured depth (it needs the boxes' overlap, not the centres), separating
contacts under the gate, the damage numbers, and the team collision multipliers; none of them can move the law's
four numbers.

## A race of eight, Pulse's pair law against Omega's (2026-12-25)

What the change does to a whole race, the one number the law alone cannot give. `crates/raceplay/tests/omega_pair_law_sweep.rs`
(`#[ignore]`d, `OAG_SWEEP=1`): the four circuits of `omega_original_ai_ground_truth` (Vineta K and Talon's Junction, Venom and
Phantom), seeds 1 to 6, the player's slot parked and the other seven flying the original driver with weapons as the race has
them, 24 races a law, the same craft, the same seeds; "Pulse's" switches off the three laws of this page
(`UpdateLaws::{pair_restitution_from_file, pair_spins, pair_immovability}`). Every figure is the field's seven craft pooled;
a touch is a run of consecutive ticks one craft spends in contact, so a touch between two rivals counts for each; a hit's throw and
turn are the change of the craft's velocity and angular velocity across the first tick of its touch.

| | Pulse's law | Omega's law |
| --- | ---: | ---: |
| touches a race | `259` | `291` |
| ticks in contact a race | `1336` | `406` |
| throw of a hit (`|dv|`), median / p90 / p99, units/s | `1.8` / `10.8` / `60` | `3.9` / `20.3` / `104` |
| turn of a hit (`|domega|`), median / p90 / p99, rad/s | `0.025` / `0.086` / `0.18` | `0.042` / `0.145` / `0.45` |
| shield taken by craft contact, a race (pool units) | `75` | `100` |
| worst single craft in a race, whole sweep | `42` | `67` |
| craft finishing / wrecked / lost | `151` / `17` / `0` of `168` | `152` / `16` / `0` of `168` |
| respawns | `0` | `0` |

So with the elastic law the craft touch about as often (`+12 %`) but spend a third of the time touching, because an `e = 1` hit
parts them where Pulse's `e = 0.1` leaves them grinding; each hit throws about twice as far and turns about twice as much, and
the field pays a third more shield for contact. The field still finishes: every craft that does not finish has an empty pool
(wrecks by weapons and contact, as before: `17` against `16`), none is stuck, none respawns, and no craft's contact cost reaches a
pool alone. Confidence in the numbers 80: two dozen races a law on four circuits, the player parked, weapons on and not isolated
from contact; a race is chaotic, so a single pair of runs says little (the sweep prints each).

## Ours before the read law

Pulse's pair law, run on the same four hits, differs in three places: `1.1` against `2.0` for `1 + e` (a craft at rest struck
at `99` units/s got `98.9` from the original; `1.1` would need a closing speed of `180`), no spin at all (row 125's
yaw momentum `-1.82` would be `0`), and a quarter of the depth each way whatever the craft.

## 2048 and Omega

**Ported (2026-12-26).** 2048's resolver (`0x811d38f6`) is this law term for term and 83 contacts of the running game hold it
([its page](../vita-2048-eu-v104/craft-pair-contact.md)); it also measures the push, `0.25 -/+ 0.2 delta` of the depth, which this
page could only estimate. HD's (`0x000f7bc0`, [its page](../ps3-hdfury-eu/craft-pair-contact.md)) has no weights and resolves each
pair once from either craft's side. 2048 lists a pair once; **whether Omega does was not read**, and ours does it once.
