# The wall response: HD's resolver, restitution table and steer-away torque

2026-10-20, lane `hd-wall-resolver`. The question
[physics.md](physics.md#the-wall-response-is-not-in-the-pair-narrowphase-2026-10-19)
left open: where HD resolves a craft against a wall, and whether its law is
Pulse's ([contact-response.md](../psp-pulse-usa/contact-response.md)). It is
Pulse's resolver with four differences, three of them HD's own and live-measured:
the restitution is `0.8` instead of `0.4`, the normal impulse is one-sided, a
steer-away yaw torque follows every contact, and the point velocity mixes frames.
Friction, the denominator, the `0.1` angular scale, the push-out and the shield drain
are Pulse's.

Program `/hdfury/EBOOT-ps3-hdfury-eu.elf`, TOC `0x008ad4d8` for every function here.

## How it was found: a string, not a breakpoint

The brief's route was a write watchpoint on the velocity quad. That needs the patched
RPCS3 (`scripts/build-rpcs3-watchpoints.sh`), which is not built on this host. A
string search found the resolver first:

1. `shipWallCofR` (`0x007813d8`) sits in a run of attribute names (`grip_air`,
   `weaponHitMassFactor`, `shipShipCofR`, `shipWallCofR`, `windowStart`, ...). HD's
   global `Data/XML/HandlingStats.xml` (`DATA02.PSARC`, the only copy on the disc)
   authors `<Collision weaponHitMassFactor="0.9" shipShipCofR="1.0f" shipWallCofR="0.80f"/>`.
2. `Handling_ParseCollision` (`0x000c67a8`) compares each attribute name and stores
   the parsed float through TOC slots `-0x4dbc`, `-0x4db4`, `-0x4dac`, which hold
   `0x008c1738` (`g_WeaponHitMassFactor`), `0x008c1564` (`g_ShipShipCofR`) and
   `0x008c156c` (`g_ShipWallCofR`).
3. `0x008c156c`'s only reader is `Collision_PairRestitution` (`0x000bdec0`), whose only
   caller is `Collision_AddContact` (`0x00033af0`). The contact array it fills is read
   back through `Collision_GetContact` (`0x00033618`), whose only caller is
   `Physics_StepWorld`'s contact loop, which calls `Body_ResolveContact`
   (`0x000f7770`).

## The coefficient tables

`Collision_PairRestitution` (`0x000bdec0`) and `Collision_PairFriction` (`0x000be068`)
take the two colliders' material words (`collider+0x84`), order them, and return a
float from one table at `0x008c1564` (TOC `-0x50ec` of either function). Defaults as
compiled, then live (2026-10-20, Time Trial and Single Race, Talon's Junction):

| Offset | Pair | Read by | Compiled | Live | Meaning |
| ---: | --- | --- | ---: | ---: | --- |
| `+0x00` | `(0, 0)` | restitution | `0.1` | `1.0` | `shipShipCofR` |
| `+0x04` | `(0, 2)`, `(0, 4)` | restitution | `1.0` | `1.0` | |
| `+0x08` | `(0, 3)` | restitution | **`0.4`** | **`0.8`** | `shipWallCofR` |
| `+0x0c` | `(1, 1)` | restitution | `0.5` | `0.5` | |
| `+0x10` | `(1, 2)`, `(1, 4)` | restitution | `0.3` | `0.3` | |
| `+0x14` | `(1, 3)` | restitution | `0.01` | `0.01` | |
| `+0x18`..`+0x20` | `(5, 2)`, `(5, 4)` | restitution | `0.05`, `2.5`, `0.5` | same | a random pick, `Libc_Rand` |
| `+0x24` | `(5, 3)` | restitution | `0.1` | `0.1` | |
| `+0x28` | `(0, 0)`, `(1, 1)` | friction | `0.035` | `0.035` | `(0, 1)` returns `0.0` ([collision-cues.md](collision-cues.md), "2026-11-23: which records carry no friction, and the spark they throw") |
| `+0x2c` | `(0, 3)` | friction | **`0.035`** | **`0.035`** | ship against wall |
| `+0x38` | `(0, 3)` on four mode ids | friction | `0.025` | | mode mask `0x206040`, not seen |
| `+0x30`, `+0x34` | type `5` pairs | friction | `0.025`, `0.05` | | |

A pair outside the table returns `0.0` (TOC `-0x50e8`). The compiled ship-wall
restitution is Pulse's `0.4` and the friction Pulse's combined `(0.05 + 0.02) / 2`: HD
collapsed Pulse's per-collider friction into a pair table and kept the numbers. The
XML is what makes HD's restitution differ. `RPCS3 GDB` reads of the table on two boots
gave `1.0` and `0.8` at `+0x00` and `+0x08`, so the `f` suffix in `"0.80f"` is ignored
by the parser, as `atof` would. The craft's collider (`body+0x4cc`) has material `0`;
every one of 26 player contacts measured below was against material `3`.

**Confidence 92** for `g_ShipWallCofR = 0.8` reaching every craft-wall contact: the
parser, the table read and 26 of 26 live contact records (`+0x30 = 0.800`) agree.
**85** for the pair layout, the `Libc_Rand` branch and the mode-masked friction being
read only. Single Race and Time Trial both gave `0.035`; Zone or the other masked modes
were not run.

## `Collision_AddContact` (`0x00033af0`)

Called through a function pointer (OPD `0x00871110`) by the narrowphase. It appends a
`0x40`-byte record at `world+0xd760 + 0x40 * n` (`world+0xf760` is the count):

| Offset | Field | Live |
| --- | --- | --- |
| `+0x00` | contact point | world |
| `+0x10` | unit normal | out of the wall |
| `+0x20`, `+0x24` | the two colliders | craft `0`, wall `3` |
| `+0x28` | depth | `0.015`..`0.606` |
| `+0x2c` | `Collision_PairFriction(matA, matB)` | `0.035` |
| `+0x30` | `Collision_PairRestitution(matA, matB)` | `0.8` |
| `+0x34` | the world's tick (`world+0x40`) | |

## `Physics_StepWorld`'s contact loop (`0x000f88d0`-`0x000f8964`)

After `Collision_ProcessPairs`, for each record from `Collision_GetContact`: a contact
whose first collider has no owning body (`collider+0x80`) resolves the second body
alone, the reverse likewise (`Body_ResolveContact`, `0x000f8a50`); two owners where
neither body has bit `0x2` of `+0x4c8` set go to `Body_ResolveContactPair`
(`0x000f7bc0`, `0x000f8a7c`). Each side's `+0x210` is set to the other's material
first. The pair resolver is [craft-pair-contact.md](craft-pair-contact.md).

This runs **after** the third body loop, where each body is integrated
(`Body_Integrate`, `0x000f6870`) and its accumulators cleared
(`Body_ClearAccumulators`, `0x000f5810`, four quads `+0x150`..`+0x180`). So a torque a
contact adds is integrated on the **next** step.

## `Body_ResolveContact` (`0x000f7770`)

`r4` the contact, `r5` the body.

```text
r      = contact.point - body+0x200                     # 0x000f77a8, the position
v_p    = body+0x190 + cross(r, body+0x1a0)              # 0x000f77e0-0x000f7850, no rotation of omega
vn     = dot(v_p, contact.normal)                       # stored at sp+0x130
if !(0 >= vn) return                                    # 0x000f7880 vcmpgefp., blt cr6
invMass = body+0x4b4 ? body+0x4b0 : body+0x4a8          # 1.0 live
D      = invMass + dot(cross(M90 * cross(r, n), r), n)  # M90 = body+0x90
if D == 0 return                                        # 0x000f79ac
j      = vn * (-1.0 - contact+0x30) / D                 # -1.0 at TOC -0x418c
p      = j * n
if contact+0x2c > 0 and v_t != 0: p -= contact+0x2c * v_t   # v_t = v_p - n * vn
Body_ApplyImpulseAtPoint(body, contact.point, p, 1)     # 0x000f6348
Body_Translate(body, contact+0x28 * n)                  # 0x000f5ca0
Body_RecordContact_q(body, point, n, p, friction, ...)  # 0x000f56d0
s      = -clamp(dot(body+0x1d0, p), -20.0, 20.0)        # right row; TOC -0x4180/-0x417c
Body_AddTorque(body, body+0x1e0 * s * 5.0)              # up row; 5.0 at TOC -0x4188; 0x000f5848
```

`Body_ApplyImpulseAtPoint` (`0x000f6348`): `v += p * invMass`; `L(+0x1c0) -= M110 *
cross(r, p) * body+0x4c0`; `omega(+0x1a0) = Md0 * L`. `M110` is the basis transpose,
`body+0x4c0` reads `0.1` live (Pulse's `body+0x394`), and `Md0` is the inverse inertia
in the body frame.

### Live, 2026-10-20: sixteen wall hits

Time Trial, Talon's Junction, Venom, Feisar, interpreter decoder. `Z0` alternated
between `0x000f78b8` (past the separating gate) and `0x000f7ba8` (after the torque),
player body only, reading the contact record and the body's `+0x180..+0x210` either
side. `p` is the impulse on the stack (`sp+0x90`). The world-axis denominator uses the
diagonal `1/(17.333, 24, 17.333)`, which `body+0x90` holds live.

| # | speed | `vn` | `j` | denominator, implied | denominator, world-axis | `mu`, fitted | `Δv - p` | `ΔL / (0.1 r x p)` | kick `s` | `Δτ·up` |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 132.3 | -15.13 | 13.75 | 1.982 | 1.982 | 0.0350 | 0.0000 | 1.000 | 14.197 | 70.986 |
| 2 | 98.7 | -13.44 | 12.40 | 1.951 | 1.951 | 0.0350 | 0.0000 | 1.000 | 12.804 | 64.019 |
| 3 | 118.1 | -53.29 | 57.12 | 1.679 | 1.679 | 0.0350 | 0.0000 | 1.000 | 20.000 | 100.000 |
| 4 | 98.1 | -1.58 | 1.62 | 1.748 | 1.748 | 0.0350 | 0.0000 | 1.000 | 0.452 | 2.260 |
| 5 | 94.7 | -0.74 | 0.75 | 1.785 | 1.785 | 0.0350 | 0.0000 | 1.000 | -0.236 | -1.180 |
| 6 | 96.6 | -4.67 | 4.30 | 1.954 | 1.954 | 0.0350 | 0.0000 | 1.000 | -4.783 | -23.914 |
| 7 | 91.1 | -46.92 | 40.59 | 2.081 | 2.081 | 0.0350 | 0.0000 | 1.000 | -20.000 | -100.000 |
| 8 | 93.8 | -9.04 | 7.54 | 2.159 | 2.159 | 0.0350 | 0.0000 | 1.000 | 7.403 | 37.013 |
| 9 | 89.0 | -8.51 | 14.38 | 1.066 | 1.066 | 0.0350 | 0.0000 | 1.000 | 14.335 | 71.677 |
| 10 | 84.9 | -12.08 | 10.38 | 2.095 | 2.095 | 0.0350 | 0.0000 | 1.000 | 10.423 | 52.113 |
| 11 | 93.9 | -39.30 | 38.91 | 1.818 | 1.818 | 0.0350 | 0.0000 | 1.000 | -20.000 | -100.000 |
| 12 | 88.8 | -3.99 | 3.47 | 2.070 | 2.070 | 0.0350 | 0.0000 | 1.000 | 3.273 | 16.367 |
| 13 | 84.9 | -10.66 | 18.24 | 1.052 | 1.052 | 0.0350 | 0.0000 | 1.000 | 18.022 | 90.111 |
| 14 | 80.8 | -3.13 | 2.73 | 2.064 | 2.064 | 0.0350 | 0.0000 | 1.000 | 2.804 | 14.020 |
| 15 | 89.8 | -5.04 | 8.49 | 1.069 | 1.069 | 0.0350 | 0.0000 | 1.000 | -8.607 | -43.036 |
| 16 | 86.1 | -12.02 | 10.66 | 2.030 | 2.030 | 0.0350 | 0.0000 | 1.000 | -10.856 | -54.279 |

"Implied" is `-(1 + e) vn / j` with `vn` from the recorded state; "world-axis" is the
denominator predicted from geometry alone. They agree to the third decimal on all
sixteen, with `e = 0.8` from the record. Ten more contacts in a Single Race (weapons
on) gave the same `e` and `mu`.

What each column settles:

- **Restitution `0.8`, friction `0.035`, the denominator.** Implied and predicted
  denominators match, `mu` fits to four decimals. Pulse's law with HD's `e`.
- **Inverse mass `1.0`, push-out by `depth`.** `Δv = p` exactly; the position moved by
  `depth * n` to the printed digit on all sixteen.
- **The angular scale is `0.1`.** `|ΔL| = 0.1 |r x p|` exactly, and `ΔL = -0.1 R^T (r x
  p)` component for component.
- **The kick.** `Δτ(+0x180) = up * 5 * s` with `s = -clamp(dot(right, p), -20, 20)`
  exactly, including the three clamped hits (3, 7, 11). Nothing else touches `+0x180`
  in the resolver.

### The point velocity mixes frames

`body+0x1a0` is the **negated body-local** angular velocity, measured over 39
consecutive `Body_Integrate` entries while steering: the rotation the basis rows make
from one entry to the next gives `omega_world`, and `body+0x1a0 = -R^T omega_world` on
every pair (`0.15` rad/s of yaw read as `+0.150` against `-0.150`, pitch and roll
components matching sign and size). The resolver uses it in `cross(r, body+0x1a0)`
with `r` in world space, so its point velocity is `v + (R^T omega) x r`. The textbook
`v + omega x r` was tested and fails: it implies denominators of `2.419`, `3.276` and
`1.019` on hits 4, 5 and 7 against the geometry's `1.748`, `1.785` and `2.081`. Pulse
rotates its stored rate back to world before the cross product
([contact-response.md](../psp-pulse-usa/contact-response.md#the-full-read-of-body_resolvecontact-0x0884e968));
HD does not. The two agree for a level craft (yaw is the up component in either frame)
and diverge with pitch or roll. **Confidence 85**: sixteen hits, three of them
discriminating, and the frame of `+0x1a0` measured independently.

### The normal impulse is one-sided

`0x000f7880`: `vcmpgefp. v9, v9, v0` with `v9 = 0` and `v0 = vn`, `blt cr6` to
`0x000f78b8` when `0 >= vn`; otherwise straight to the epilogue. Live, a `Z0` at the
shared exit `0x000f7888` read the stored `vn` (`sp+0x130`): four calls with `vn = 2.62,
3.07, 10.24, 10.36` left the player body's velocity untouched. PSP Pulse applies the
impulse unconditionally (a two-sided constraint); its PS2 build gates like HD. **Confidence
88.**

### The steer-away torque

`Body_AddTorque` (`0x000f5848`) adds to `+0x180`; the airbrake and pitch torques go
through `Body_AddBodyTorque` (`0x000f5dd8`) into `+0x170`. Fitted over twelve
consecutive integrator steps, `L(+0x1c0)` advances by `dt * (tau170 + R^T tau180)`
(`14.929 + 0.070` against `14.997`, `-1.321 + 0.070` against `-1.253`). With `L` and
`omega` both stored negated, the torque the craft actually feels is
`up * 5 * clamp(dot(right, p), -20, 20)`. A wall on the craft's right pushes along
`-right`, so the torque is about `-up` and the nose turns left, away from the wall.
At the clamp that is `100` units of torque for one step, `0.07` rad/s of yaw on the
`24` yaw inertia. Pulse's resolver ends at the impulse, the translate and the record
(`0x0884eea8`-`0x0884ef04`); it has no such term. **Confidence 85** for the law, 80
for the one-step delay (read from the loop order, not timed).

## The shield drain is Pulse's

`Body_RecordContact_q` (`0x000f56d0`) pushes the contact into the body's eight-entry
ring (`+0x220`, `0x50` a record, count `+0x4a0`): point at `+0x230`, impulse at
`+0x240`, normal at `+0x250`, the friction at `+0x260`, the other collider's `+0x74`
at `+0x264`. That float is the friction, not a length as
[xfade.md](xfade.md) read it from the caller. The craft update `FUN_000eadb8` walks the
ring from `0x000ec234` and scales `|p|` by `0.035` (TOC `-0x43f0`, `0x008a90e8`).

Live, Single Race, weapons on, ten contacts over eight frames: the shield
(`ship+0x5fa0`) fell by `0.035 * sum |p|` per frame on every frame (`|p| = 3.874`:
`140.000 -> 139.864`; two records `9.501 + 3.574`: `139.672 -> 139.214`; `16.077`:
`138.676 -> 138.113`). Pulse's `CONTACT_DAMAGE_SCALE`, per record. HD's impulses are
larger for the same approach (`e = 0.8`), so a hit costs more, through the impulse
alone. **Confidence 90.** The weapons-off halving was not measured on HD.

## 2048 and Omega

**Ported, both resolvers read (2026-11-11).** Both executables carry `weaponHitMassFactor`,
`shipShipCofR` and `shipWallCofR` (2048 `0x814901b0`.., Omega `0x018143e9`..), Pulse's does not,
and their global `handlingstats.xml` (2048 `data.psarc`, Omega `data00.psarc`) are byte-identical
(md5 `40719679c4e801d70ee5329067fa1689`) and author the same `<Collision>` element. Each title's
`Body_ResolveContact` (2048 `0x811d3eaa`, Omega `0x0131fe60`) is this function term for term:
the separating gate, `-(1 + e)`, the friction, the `5 * clamp(.., -20, 20)` steer-away torque,
and the unrotated stored rate in the point velocity. Static, confidence 82 to 84:
[vita-2048-eu-v104/craft-laws.md](../vita-2048-eu-v104/craft-laws.md),
[ps4-omega-eu/craft-laws.md](../ps4-omega-eu/craft-laws.md).

## Names

| Address | Name | Confidence |
| --- | --- | --- |
| `0x000f7770` | `Body_ResolveContact` | 90 |
| `0x000f7bc0` | `Body_ResolveContactPair` | 95 |
| `0x000f6348` | `Body_ApplyImpulseAtPoint` | 88 |
| `0x000f6870` | `Body_Integrate` | 82 |
| `0x000f5810` | `Body_ClearAccumulators` | 78 |
| `0x000f5848` | `Body_AddTorque` | 85 |
| `0x000f5dd8` | `Body_AddBodyTorque` | 78 |
| `0x000f5ca0` | `Body_Translate` | 88 |
| `0x00033af0` | `Collision_AddContact` | 88 |
| `0x00033618` | `Collision_GetContact` | 85 |
| `0x000bdec0` | `Collision_PairRestitution` | 90 |
| `0x000be068` | `Collision_PairFriction` | 85 |
| `0x000c67a8` | `Handling_ParseCollision` | 82 |
| `0x008c1564` | `g_ShipShipCofR` | 88 |
| `0x008c156c` | `g_ShipWallCofR` | 92 |
| `0x008c1738` | `g_WeaponHitMassFactor` | 80 |

`0x000f56d0` keeps its row from [xfade.md](xfade.md) (`Physics_QueueRayProbe`, 62);
the reading above says it is the body's contact record, `Body_RecordContact` by Pulse's
naming, and that lane's owner should take the rename.

## Reproducing it

`rpcs3-drive.py serve` under `--interpreter` from `hd-timetrial-talons-venom-start`
(`scripts/emu-restore-state.sh <lane> <state> --interpreter`), hold `cross` with the
stick hard over, and alternate `Z0` between `0x000f78b8` and `0x000f7ba8` with the
`hd-flare-owner-break.py` hop pattern (`resume`, `wait_for_stop`, `pause`, `drain`
between packets: a bare `resume`/`pause` pair leaves a queued stop reply that times out
the next command). Read `r30` (contact) and `r31` (body) at the first, the body's
`+0x180..+0x210` at both, and `sp+0x80..+0xb0` at the second. A killed run leaves a
breakpoint armed and the stub wedged; restore the state again.

## Ported (2026-10-20)

Four laws, one commit each, every one scoped to **wall** contacts (`Surface::Wall`, the
measured material `3`). Our hull's contacts also reach the resolver against `Floor` and
`MagFloor`; HD's pair table gives those other values and nothing measured shows HD's floors
reaching this resolver at all, so they keep Pulse's law. The first, unscoped attempt at the
one-sided law failed `hd_ai_craft_laws_ground_truth::lone_opponent_on_amphiseum` (one wall
tick) through floor contacts; scoped, it is clean.

| Law | Where | Title data | Confidence |
| --- | --- | --- | ---: |
| Restitution `0.8` | `oag_physics::laws::Laws::wall_restitution`, `restitution_against` | the disc's `<Collision shipWallCofR>` (`oag_tables::handling::Collision`), Pulse's `0.4` where absent | 92 |
| One-sided normal impulse | `Laws::wall_one_sided` | `CraftLaws::wall_one_sided`: HD measured, Omega and 2048 read statically, Pure Pulse's | 88 |
| Steer-away yaw torque | `oag_physics::wall::steer_away_torque`, `ShipState::wall_torque` | `CraftLaws::wall_steer_away` | 85 |
| Body-local point rate | `Laws::wall_point_rate_body_local` | `CraftLaws::wall_point_rate_body_local` | 85 |

Unchanged because they are Pulse's: friction `0.035`, the world-axis denominator, the `0.1`
angular scale, the push-out by depth and the `0.035 * |p|` shield drain.

HD `opponent_autopilot_sweep::races_others` (the off branch; 12_sol_2, Talon's Junction,
Ubermall, Amphiseum; novice and Ace; four seeds), before the lane and with all four laws:

| circuit | difficulty | lap s, median | wall ticks | rescues | wrecks | shield per lap, mean | shield end, mean |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 12_sol_2 | novice | 47.5 -> 47.3 | 7964 -> 7716 | 0 -> 1 | 0 -> 0 | 78.8 -> 77.4 | 69.4 -> 66.6 |
| 12_sol_2 | ace | 39.3 -> 39.2 | 358 -> 401 | 1 -> 1 | 0 -> 0 | 92.0 -> 90.5 | 90.6 -> 85.1 |
| talons_junction | novice | 50.6 -> 50.2 | 3127 -> 1616 | 0 -> 0 | 0 -> 0 | 87.3 -> 88.9 | 85.0 -> 86.7 |
| talons_junction | ace | 43.3 -> 43.5 | 512 -> 280 | 0 -> 0 | 0 -> 0 | 85.0 -> 86.3 | 80.5 -> 80.8 |
| 05_ubermall | novice | 45.6 -> 45.4 | 761 -> 501 | 0 -> 0 | 0 -> 0 | 90.4 -> 93.8 | 88.0 -> 91.8 |
| 05_ubermall | ace | 39.9 -> 39.9 | 433 -> 324 | 1 -> 0 | 1 -> 2 | 75.4 -> 80.1 | 64.0 -> 69.1 |
| amphiseum | novice | 58.3 -> 57.9 | 3502 -> 3527 | 0 -> 0 | 1 -> 1 | 84.1 -> 85.5 | 76.3 -> 78.2 |
| amphiseum | ace | 50.4 -> 50.3 | 403 -> 450 | 0 -> 0 | 0 -> 1 | 81.3 -> 80.8 | 73.0 -> 71.8 |

Totals: wall ticks 17,060 -> 14,815, rescues 2 -> 2, wrecks 2 -> 4, laps within 0.4 s.
"Shield per lap" is the mean of each lap's end-of-lap shield; "shield end" is the shield at
the end of the run. The two extra wrecks are open: the sweep does not say what wrecked them.

**Wipeout 2048 held the body-local point rate until 2026-11-11.** With it on, under the
`0.9` box mass both titles then inherited from Pulse,
`vita_2048_original_ai_ground_truth::the_field_finishes_tower` failed: the law-off field
finished in 292.3 s, the law-on field was still on lap 3 at 300 s, so the law was
`Sourced::chosen(false)` on 2048 while Omega inherited it from HD and passed. That hold was this
engine's AI, never a statement about 2048.

**Both resolvers are now read, and both have the term.** 2048's `Body_ResolveContact`
(`0x811d3eaa`) and Omega's (`0x0131fe60`) cross the world lever arm with the stored rate
unrotated, while each title's craft-craft resolver rotates the same field through the basis rows
first, which is static evidence the field is body-local on both
([vita-2048-eu-v104/craft-laws.md](../vita-2048-eu-v104/craft-laws.md),
[ps4-omega-eu/craft-laws.md](../ps4-omega-eu/craft-laws.md), confidence 82 each). Both titles are
`measured(true)`. With the measured mass `1.0` in place the 2048 field finishes Tower with the
law on (`2048 - Event 1` in 277.6 s, every opponent on lap 4, no respawns), so nothing is held.

## The contact against the original (2026-12-23, `hd-wall-hits`)

The question the port left open: this engine's craft was thought to stay on a wall far longer than
Wipeout HD's, `471` grind starts in 60 s against `10` in 150 s
([collision-cues.md](collision-cues.md), "Grind held back"). Three causes, in order of size: the
two counts were not the same race (Pilot Assist), this engine integrates in three sub-steps where
HD takes one, and the body-local point rate was ported with two of its three signs turned.

Measured with [`scripts/rpcs3-hd-wall-contacts.py`](../../../../scripts/rpcs3-hd-wall-contacts.py)
on RPCS3 0.0.44-20683: Racebox Time Trial, Talon's Junction, Venom, Feisar's concept craft
(`feisar_c1`: `accelcap` 21, `amount` 418), 60 s of game time from rest, `cross` held, the stick
`A sin(2 pi t / 2.5 s)` on the **game's** clock. No autopilot on either side. The script logs every
physics step: the body, the contact array and the largest impulse. A step is in contact when the
array holds a record of the craft's own collider with a friction; an episode is an unbroken run.

### Pilot Assist was the count

`craft+0x380`'s corridor spring ([pilot-assist.md](pilot-assist.md)) keeps a craft off the walls,
and the profile every one of these captures boots has it **on** (`options+0x473` reads `01 01`).
This engine's default is off, and `zz_contact_sweep` never set it. With the flag written both ways:

| Stick `A`, assist | original: steps / episodes / longest / median | original: grinds, hits, mean speed | ours, before | ours, now |
| --- | --- | --- | --- | --- |
| `1.0`, on | 8 / 6 / 2 / 1; again 7 / 5 / 2 / 1 | 5, 3, 111.2; 5, 2, 110.6 | 2 / 2 / 1 / 1; 2, 1, 111.0 | 12 / 7 / 4 / 1; 6, 1, 113.6 |
| `1.0`, off | 708 / 444 / 46 / 1; again 652 / 430 / 27 / 1 | 513, 27, 61.5; 473, 37, 63.8 | 1004 / 317 / 73 / 1; 502, 33, 53.4 | 613 / 386 / 30 / 1; 404, 50, 58.4 |
| centred, off | 2762 / 326 / 575 / 1 | 1500, 1, 42.2 | 3207 / 34 / 928 / 6; 1612, 1, 33.0 | 2650 / 362 / 412 / 1; 1450, 2, 45.3 |
| `0.5`, off | 2611 / 358 / 581 / 1; again 923 / 352 / 67 / 1 | 1438, 3, 45.3; 569, 23, 68.5 | 1785 / 265 / 108 / 1; 967, 14, 53.0 | 914 / 586 / 31 / 1; 702, 21, 67.3 |
| centred, on | 0 | 0, 0, 115.4 | 0; mean 117.6 | 7 / 2 / 5 / 5; 1, 0, 117.6 |

Ours starts from the captures' own rest pose. "Grinds" and "hits" on the original are its own cue
law run over its own logged impulses, not a count of voices. Two runs of the original on the same
script part by 8 % of the steps at `A = 1.0` and by a factor of three at `0.5`, so ours is inside
the original's own spread wherever there are two runs to say so. With the assist on and the stick
centred the two craft stay within `0.6` units of each other across the track for 20 s and part
over the jump after it; ours then brushes one wall, 7 steps in two episodes, that the original
clears. Before, the craft leant on the wall in 34 long episodes where the original hops 326
times. The old "10 in 150 s" fits the assist-on rows and the old "471" the assist-off rows: each
engine was right about the race it was flying. **Confidence 92.**

### The rate lies along HD's rows

`Body_ResolveContact` hands `body+0x1a0` to `cross(r, rate)` as if it were a world vector, so which
component is `x` is part of the law. The field is `-R^T omega` with `R`'s rows as HD stores them,
`+0x1d0` (`up x forward`), `+0x1e0` (`up`), `+0x1f0` (`forward`). The port computed
`orientation.inverse() * omega`, whose axes in this engine are the *other* side, up, and the tail:
the yaw component agreed and the pitch and roll components had the opposite sign. The sixteen hits
of 2026-10-20 that found the term were evaluated in HD's rows; the port was not.

One step of ours from each captured pose of the centred run, against the next captured pose:

| | first hit, `j` | second | third | velocity off after a hit, median / 90th percentile |
| --- | ---: | ---: | ---: | ---: |
| the original | 7.120 | 4.261 | 3.938 | |
| the port as it was | 6.945 | 4.172 | 3.876 | 0.049 / 0.206 |
| in HD's rows | 7.122 | 4.262 | 3.939 | 0.001 / 0.004 |

**Confidence 94** for the component order: 2,692 contact steps with one step taken in both rows, and
the residual falls by a factor of fifty.

### One Euler step

`Body_Integrate` (`0x000f6870`) is straight-line code with no backward branch, and
`Physics_StepWorld` calls it once per body, at `0x000f8854` under `body+0x4d0`. So HD advances
`position += velocity * dt` once, by the velocity of the start of the step, where Pulse's
`Body_Integrate` loops three times over `dt / 3` (`0x0884e230`,
[rigid-body.md](../psp-pulse-usa/rigid-body.md)). With the forces held, `n` sub-steps carry the
body `a dt^2 (n - 1) / 2n` further along its acceleration than one does: `a dt^2 / 3` for three.

That is `0.006` units at the impulses of a craft leaning on a wall, and the original's own contacts
there are `0.001` deep at the median and `0.0085` at the 90th percentile. The craft hops along the wall because each step ends just
outside it or just inside it; three sub-steps push it back in.

3,627 steps of the centred run, stepped once each:

| | steps with the original's contact count | steps in contact (original 2,762) | position off, median / 90th percentile |
| --- | ---: | ---: | --- |
| three sub-steps | 3,319 | 3,029 | 0.00575 / 0.0062 |
| one step | 3,608 | 2,756 | 0.0000 / 0.00002 |

**Confidence 95**: the instruction read (no loop, one call) and the position residual vanishing on
every axis, on and off the wall.

### What is left

- **Where wall panels meet.** Seven steps (857, 1,316, 1,363, 1,554, 1,741, 1,786, 1,795) where the
  original records a contact and ours none, the four read back `0.010` to `0.016` deep, and eleven
  where it records two and ours one. Not explained.
- **The magnetic drop** (steps 2,898 to 3,160 of the centred run) reads up to `4` units/s off: the
  walk seeds no maglock state. It says nothing about the wall.
- A hit on a banked wall leaves the rotation rate up to `0.01` rad/s off.

### 2048 and Omega

- **2048: ported.** Its `Physics_StepWorld` (`0x811d41c4`) calls the integrator `0x811d2742` once
  per body (`0x811d4242`), and that function has no loop
  ([vita-2048-eu-v104/craft-laws.md](../vita-2048-eu-v104/craft-laws.md), "One Euler step"). The
  wall resolver's rate is stored along `+0x08`, `+0x18`, `+0x28`, HD's row order, and the
  steer-away term reads `+0x08` with HD's sign, so the component order is HD's too.
- **Omega: ported.** Its step function `0x013463f0` holds the integrator inline, one pass over each
  body at the whole splatted `dt`
  ([ps4-omega-eu/craft-laws.md](../ps4-omega-eu/craft-laws.md), "One Euler step"); the rows are
  `+0x10`, `+0x20`, `+0x30` in the same order.
- **Pulse and Pure: unchanged.** Both loop three times
  ([pure-physics.md](../../../physics/pure-physics.md)), and neither has the body-local rate.

### The AI fields

Both laws reach every craft, so the original-AI fields of the three titles were flown with and
without them on 24 race seeds each, 16 races: 768 races, player parked, 330 s limit. Mean per race,
without -> with:

| Race | finish, s | wrecks | wall ticks | shield per lap | shield at the end |
| --- | --- | --- | --- | --- | --- |
| HD Talon's Junction, Venom | 148.2 -> 148.9 | 0.58 -> 0.50 | 6.7 -> 7.4 | 86.4 -> 85.5 | 74.6 -> 73.6 |
| HD Ubermall, Phantom | 172.5 -> 173.1 | 1.17 -> 1.29 | 36.3 -> 34.5 | 83.3 -> 82.5 | 63.5 -> 60.7 |
| HD Amphiseum reversed, Flash | 211.2 -> 209.5 | 1.08 -> 1.29 | 20.3 -> 23.2 | 85.9 -> 81.9 | 70.3 -> 62.5 |
| Omega Vineta K, Venom | 124.4 -> 125.7 | 0.75 -> 0.46 | 3.7 -> 10.5 | 84.5 -> 85.9 | 69.1 -> 74.0 |
| Omega Talon's Junction, Venom | 148.7 -> 148.8 | 0.79 -> 1.12 | 4.0 -> 5.0 | 83.0 -> 84.2 | 66.9 -> 63.6 |
| Omega Ubermall, Phantom | 171.8 -> 170.2 | 1.17 -> 1.38 | 44.3 -> 39.9 | 82.3 -> 82.5 | 62.2 -> 61.0 |
| Omega Amphiseum reversed, Flash | 200.8 -> 203.2 | 0.71 -> 1.17 | 19.4 -> 24.8 | 83.8 -> 82.0 | 72.3 -> 64.4 |
| 2048 Tower (`2048 - Event 1`) | 272.9 -> 270.6 | 0.04 -> 0.00 | 57.2 -> 61.8 | 125.0 -> 125.5 | 119.0 -> 121.1 |
| 2048 Bridge (`2048 - Event 2-1`) | 312.3 -> 306.3 | 1.21 -> 1.08 | 16.6 -> 19.2 | 115.7 -> 114.8 | 89.1 -> 89.9 |
| 2048 Mall (`2048 - Event 2`) | 204.5 -> 208.4 | 1.00 -> 1.17 | 0.7 -> 0.7 | 106.9 -> 107.1 | 82.1 -> 78.7 |
| 2048 Square (`2048 - Event 4`) | 188.7 -> 183.7 | 0.75 -> 0.50 | 16.9 -> 18.0 | 114.1 -> 113.5 | 96.7 -> 97.6 |
| 2048 Park (`2048 - Event 4-1`) | 228.4 -> 225.1 | 1.17 -> 1.42 | 21.5 -> 26.2 | 109.9 -> 107.8 | 84.5 -> 79.2 |
| 2048 Arena (`2049 - Event 1`) | 191.1 -> 188.9 | 0.96 -> 0.79 | 51.6 -> 32.8 | 110.3 -> 115.3 | 86.9 -> 93.1 |
| 2048 Cathedral (`2049 - Event 2`) | 178.1 -> 176.5 | 0.67 -> 0.50 | 155.5 -> 89.6 | 114.3 -> 113.5 | 93.1 -> 99.0 |
| 2048 Subway (`2049 - Event 4`) | 205.7 -> 200.5 | 0.88 -> 0.75 | 56.2 -> 48.2 | 120.3 -> 120.9 | 100.1 -> 102.8 |
| 2048 Altima (`2050 - Event 1`) | 188.5 -> 190.2 | 0.29 -> 0.33 | 54.0 -> 53.6 | 115.5 -> 115.9 | 102.7 -> 101.3 |

2048's fields do not slow down, so nothing is held for it. Omega's Amphiseum reversed is the one row
that stood out (wrecks `z = 3.4`, the largest of 16); on 72 further seeds it was `0.83 -> 0.96`
(`z = 1.1`), so it was the draw. The wrecks traced there are weapon kills: 45 to 90 shield gone in
one tick on the open track.

`omega_original_ai_ground_truth::the_field_finishes_vineta_k` allowed no wreck and is a draw: over
44 airborne-gravity perturbations 12 races lose a craft without the two laws and 14 with them; the
unperturbed race went from the one side to the other. It allows one now, as Talon's Junction does.
Those perturbations share a race's history up to the first jump, so 44 of them are far fewer than 44
samples; the seeds above are the independent ones.

### Reproducing it

```sh
scripts/emu-restore-state.sh <lane> data/saves/hd-fury/hd-timetrial-talons-feisar-venom-rpcs3-20683.SAVESTAT.zst --no-gdb
OAG_RPCS3_ATTACH=1 uv run --with evdev python3 scripts/emu-run.py --silence 200 --total 400 -- \
    python3 -u scripts/rpcs3-hd-wall-contacts.py --out <file>.jsonl --assist off --weave 2.5 --seconds 60
python3 scripts/rpcs3-hd-wall-contacts.py --summary <file>.jsonl
python3 scripts/rpcs3-hd-wall-contacts.py --flatten <file>.jsonl
OAG_HD_WALL=<file>.flat cargo nextest run -p oag-raceplay hd_wall_contact_ground_truth::walk_a_capture \
    --run-ignored all --no-capture
```

`crates/raceplay/tests/hd_wall_contact_ground_truth.rs` keeps ten captured steps (seven hits and
three near misses) and three of the minutes above as tests.
