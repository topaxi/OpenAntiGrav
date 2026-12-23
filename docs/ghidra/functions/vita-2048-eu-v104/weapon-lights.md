# 2048: the vertex lights the weapons raise

Functions in `eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image base `0x81000000`.
Read 2026-12-23 from the decompile and the disassembly, **no live run**, so nothing here is above 88.

The producer is `VertexLight_AddCandidate` (`0x8103731c`,
[engine-light.md](engine-light.md)): `(range, &position, &colour, owner)`, range in `s0`. The receiver
is `colour * max(0, N.L) * max(0, 1 - d / range)` per vertex, linear, with **no HD `w` exponent**.
`owner -1` lights everything. A record lives for one frame, so a producer resubmits it every frame it
wants to be seen. Each draw keeps the first six records whose sphere reaches its bound, in insertion
order, so a weapon light competes with the eight engine lights
([engine-light.md](engine-light.md), "The per-draw selection, wired"). `0x8103731c` has exactly 28
`xref`s and only `0x810373a8` (the clear) and the two selectors touch the count besides it, so no
producer inlines the append.

## Ready to wire

Colours are the raw values handed to the producer (they exceed 1 on purpose). `t` is seconds since
the phase started. Every row is `owner -1`.

| Weapon, phase | Trigger | Position | Range | Colour | Over time | Conf. |
| --- | --- | --- | --- | --- | --- | --- |
| Bomb blast, light 1 | each frame of the blast | the blast's translation | `40 s` | `(500, 100 + 100 s, 50)` | `s = (1 - t / 1.5)^2`, gone at 1.5 s | 85 |
| Bomb blast, light 2 | same | same | `100 s` | `(20, 5, 0.5)` | same `s` | 85 |
| Quake, light 1 | each frame, per wave in flight (up to 2) | wave centre `+ 10 up` | `100` | `(30, 6, 0.1)` | constant | 85 |
| Quake, light 2 | same | wave centre `- 30 tangent`, whichever way the wave travels | `23` | `(700, 50, 0)` | constant | 80 (values), 70 (sign of the offset) |
| Rocket in flight | each frame | the rocket, `+0x88` | `28` | `(7, 5, 1)` | constant | 85 |
| Rocket blast on the track | each frame of the blast, up to 3 at once | the blast matrix's translation | `60 f` | `(50, 20, 5)` | `f = (1 - t / 0.4)^2`, gone at 0.4 s | 80 |
| Rocket hit on a craft | the frame it is spawned (see below) | the craft, `y - 2.5` | `100` | `(7, 5, 1)` | one submission | 80 |
| Missile in flight, two lights | each frame | the two heads, `+0x118` and `+0x158` | `30` | `(4, 0.8, 0.1)` | constant | 85 |
| Missile explosion | each frame of the explosion | the explosion matrix's translation | `80 f` | `(50, 20, 5)` | `f = (1 - t / 0.5)^2`, gone at 0.5 s | 82 |
| Missile end spawn | the frame it is spawned, if `f > 0` | the given matrix's translation | `80 f` | `(50, 20, 5)` | one submission | 78 |
| Plasma launch | once, at the fire | the launch point, `+0xa0` | `24` | `(2.2, 1.6, 2.2)` | one submission | 82 |
| Plasma ball, charging and flying | each tick | the ball, `+0xe0` | `15` | `(0.6, 0.3, 0.6)` | constant | 75 |
| Plasma explosion | each frame, age up to 1.3 s | the explosion's translation | `100 (1 - (t / 1.3)^2)` | `(2, 6, 20)` | range only | 85 |
| Cannon round | each frame, every round | the round, `+0x290` | `10` | `(0.3, 0.3, 0.2)` | constant | 80 |
| Cannon muzzle | round's age under `0.1` s | muzzle translation `+ 0.5` along the muzzle's second row | `5` | `(2, 2, 0.4)` | on or off | 75 |
| Leach Beam | each tick the beam runs, and at the fire | the beam point, `0x811ef50a` | `15` | `(0.21, 0.3, 1.0)` | constant | 75 |
| EMP, two lights | each frame each exists | `+0x90` and `+0xd0` | `50` | `(0, 5, 10)` | constant | 80 |
| Detonator bomb blast | each frame | the blast, `+0xf8` | `200 v` | team colour `/ 255 * 0.5` | `v` from a keyed curve, values unread | 70 |
| Detonator bolt muzzle | age under `0.1` s | the muzzle | `2.7` with a bolt model, else `5` | `(0, 30, 40)`, else `(2, 2, 0.4)` | on or off | 70 |
| Detonator bolt | each frame with a bolt model | `+0x170` | `70` | `(0, 0.003, 0.03)` | constant | 75 |
| Shield shell | each frame, one gate unread | the shell's model node, offset | `5` | `(2, 9, 10)` | constant | 70 |

## Wired

2048 and Omega answer `oag_title::Title::weapon_lights` with their own tables
(`crates/2048/src/weapons.rs`, `crates/omega/src/weapons.rs`), which
`crates/raceplay/src/weapon_light/table.rs` turns into records; HD's `None` keeps HD's laws.
Checks: `crates/raceplay/src/weapon_light/tests/title_table.rs`.

| Row | State |
| --- | --- |
| Bomb, Quake, Rocket (flight, track, craft), Missile (heads, explosion), Plasma (launch, ball, explosion), Cannon (round, muzzle) | wired |
| Leach Beam | wired at our drain ball, the point a held beam travels along (the position is read as the beam point `0x811ef50a` returns at the drain's own fraction, confidence 70); the light at the fire is not |
| EMP | already wired, the same numbers as HD's record with no exponent |
| Missile end spawn | not wired: which of our missile endings it is was not established |
| Detonator bomb blast, bolt muzzle (both 70), bolt (75) | not wired: the curve is unread, and when the bolt's model pointer is set in 2048's events is unread |
| Shield shell (70) | not wired: below 75 and its gate is unread |

**Chosen, not measured.** The weapon lights are appended after the engines' and never dropped by
the per-draw six-light selection, where the original competes them in an unread order. A
one-submission light lasts one tick. The Quake's centre is our wave's, `28.1` ahead of the firer
(`oag_title::weapons::QuakeHit::RISE_LEAD`), not the original's `25 + 50 a / b`. The Bomb sits at
the blast's translation, with no lift. Node-bound and skinned circuit draws take no vertex light
("Which draws take them").

**No HD exponent.** HD's records carry a falloff exponent `w`; 2048's have no field for it. Against HD's
numbers in `crates/raceplay/src/weapon_light.rs` ("The call" and the sections after it): the Bomb's
colours and radii are the same; the Rocket's flight light has the same colour and range `28` against
`50`; the Missile explosion is `(50, 20, 5)` at `80 f` against `(500, 200, 50)` at `150 f`, over `0.5` s
against `1.0` s. HD's other weapon lights were not read.

**The Mine raises none.** No site lies in Mine code; `NormalBombBlast_Start` (`0x811da942`) is called
only from `Bomb_Detonate` (`0x811fb30a`), and `WeaponExplosions_Construct` only from the Plasma
(confidence 80).

## All 28 call sites

| Call site | Function | Owner |
| --- | --- | --- |
| `0x811da902`, `0x811da934` | `0x811da7bc` | Bomb blast |
| `0x811dd2dc`, `0x811dd31a` | `0x811dd0bc` | Cannon round and muzzle |
| `0x81293354`, `0x812933dc` | `0x81293296` | Quake |
| `0x81204b14` | `0x81204a86` | Rocket in flight |
| `0x81205256` | `0x81205198` (no function in Ghidra) | Rocket track blast, draw |
| `0x81205368` | `0x81205264` | Rocket track blast, init |
| `0x81206a6e` | `0x81206928` | Rocket hit on a craft |
| `0x811f593a`, `0x811f5976` | `0x811f5818` (no function) | Missile in flight |
| `0x811f75ee` | `0x811f74fc` (no function) | Missile explosion |
| `0x811f7a8a` | `0x811f75fe` | Missile end spawn |
| `0x811fd086` | `0x811fcda6` | Plasma launch |
| `0x811fc4f2` | `0x811fc34a` | Plasma ball |
| `0x8120b6b0` | `0x8120b558` | Plasma explosion (`WeaponExplosions`) |
| `0x811eceae` | `0x811ece94` | Leach Beam (from `0x811ec158` and `0x811eae66`) |
| `0x811e869c`, `0x811e86ea` | `0x811e8650` (`EMP_DrawLights`) | EMP |
| `0x811e4ea8` | `0x811e4d7c` | Detonator bomb blast |
| `0x8120022c`, `0x81200280`, `0x812003f6` | `0x811fffe0` | Detonator bolt |
| `0x812089d6` | `0x812087bc` (`ShipShield_DrawShell`) | a craft's shield |
| `0x811a9364` | `0x811a92ec` | set aside: the ghost and drone craft, range `20` |
| `0x812728ae` | `0x812726d6` | set aside: the engine flare ([engine-light.md](engine-light.md)) |
| `0x811c6536` | `0x811c6486` | set aside: a craft's red light `(100, 50, 50)` |

## The Bomb

`0x811da7bc` (`NormalBombBlast_Draw`) submits both, gated on `0x8151ff34 > 0`, at `0x811da902` and
`0x811da934`. The position is the three floats at `+0x470`, which `0x811da942`
(`NormalBombBlast_Start`) fills with the translation row of the matrix it is given (`vstmia` at
`0x811dab08`). The colour green is `100 + 100 * (+0x2d4)` (`vmla` at `0x811da8e6`), the ranges are
`40` and `100` times `0x8151ff34`.

`NormalBombBlast_Update` (`0x811d9cd0`, [bomb-and-hit-effects.md](bomb-and-hit-effects.md)) adds `dt`
to the clock at `+0x2c8` and resets the object once it passes `1.5` (`0x8151fe9c`; HD's events use
`3.0` at `0x8151fe98`). In 2048's events (`GameMode_IsHdLineage` false, `0x811da594`..`0x811da5c6`)
both `+0x2d4` and `0x8151ff34` are `powf(1 - t / 1.5, 2.0)`. HD's events instead hold them and fade over
the last `0.5` s. **The range and the green channel both shrink with `s`; the red and blue channels
do not**, so the fade is carried by the radius.

At `t = 0` the near light is `(500, 200, 50)` over 40 units, which saturates any surface within reach
to white, and the far light reaches 100 units in orange. No separate screen flash was found in this
function; whether one exists elsewhere is open.

## The Quake

`0x81293296` (`Quake_Draw`, `Quake_Importer.cpp`) submits two lights per wave entry at `0x81293354`
and `0x812933dc`, while `0x81948cb0 != 0`, the byte `0x81948c8c` is set and the entry count
`0x81948cb4` is not zero. Entry `i` is a matrix at `0x81948cd8 + 0x40 i`:

| Row | Content | Written by `Quake_Update` (`0x812929f4`) |
| --- | --- | --- |
| `+0x00` | right | `vst1.8 {d18,d19}, [r5]` at `0x81293056` |
| `+0x10` | up, the track's up (`-down`) orthogonalised | `0x81293042` |
| `+0x20` | forward axis `normalize(e x up)`, `e` = the wave's two ends | `0x81293034` |
| `+0x30` | centre, the midpoint of the two ends | `0x81293030` |

Light 1 is `centre + 10 * up`, range `100`, colour at `0x81948ed0` `(30, 6, 0.1)`. Light 2 is
`centre + 30 * forward`, range `23`, colour at `0x81948edc` `(700, 50, 0)`. `e` runs from the end
`half_width_left` against the node's lateral axis to the end `half_width_right` along it
(`0x8129264e`), so `e` is the lateral axis and `e x up = lateral x (-down) = -tangent` in the frame of
[track.md](../../../formats/track.md). Confidence 70 for the sign: it rests on the handedness of the
track frame, not on a live read.

**The centre is already shifted along travel.** `0x8129264e` moves both ends by
`tangent * (25 + 50 * a / b)` (`a` at `0x81948c98`, `b` at `0x81948c9c`), adding it when the speed
`0x81948cac` is above zero and subtracting it otherwise. A wirer placing the lights from the unshifted
track sample misplaces both. The forward axis does not follow that sign, so light 2 **trails** a wave
travelling along `+tangent` and **leads** one travelling along `-tangent`. Nothing in the draw varies
with time.

The two lights explain the yellow-orange flood: the `(30, 6, 0.1)` light reaches 100 units and the
`(700, 50, 0)` light is red-orange and local.

**No lift.** The centre's `y` gets nothing added: the light heights are the two constants above
and no more. Read at `0x81293316` (`vmls.f32 q7,q0,q5`, `q5 = -10`) and `0x81293376` (`q6 = -30`).
Confidence 90 on the instructions.

**The road program lights the lifted vertex.** In 2048's `StaticQuake` vertex program (program 64
of `fc07_blend_vertred_lambert_2diff.rcsmaterial` in Altima's set, the one-light variant) the wave's
displacement is added to the position before the light vector is taken (`light - position`), and the
normal is the unlifted attribute. So a crest rising above the light `10` over the centre turns dark
on the original too. Confidence 80: read off the program's disassembly, its literals not dumped.

**At the launch the two sides must be matched tick for tick.** The wave leaves at `270` times the
class factor, so a tenth of a second moves the lights more than `20` units. On the pair
`quake-launch` the original's frame is within `0.06` s of the press (its HUD clock), where ours was
taken `0.2` s after. Against ours at the press tick the road box (`x 520..900, y 250..440`) is grey
`182` to the original's `191`; at the next original frame, `0.16` s later, `63` against `66` to `79`.
The flood is not missing.

## Which draws take them

A circuit draw whose mesh object is node-bound (`+0x0b == 2`) or skinned (`3`) never reaches the
light selector: it keeps a light count of zero and takes the variant without vertex lights. In the
main view's loop (`0x813b7fc4`): `ldrb.w r0,[lr,#0xb]` at `0x813b835e`, `cmp r0,#2` at
`0x813b836a`, `cmp r0,#3` at `0x813b8374`, and the branches at `0x813b840a` and `0x813b903c` around
the call to `0x810373d4` (`0x813b90d4`). The loops at `0x813b3fb0`, `0x813b53f8` and `0x813b6b74`
carry the same compares before their calls; their branch targets were not traced one by one.
Confidence 90 on the main loop.

**Seen.** Queens Mall's heart balloon (`anim_Balloons_1:...:Balloon_heartFaceShape`, material
`fc06_lambert_simple`, which ships vertex-light variants) is node-animated, and the original's
frames show it at the same pixel colour before the press and under the Quake's flood. Ours lit it
red. With the gate its box (`x 40..230, y 130..260`) is grey `27` against the original's `26` and
`27` (before: `48` and `79`).

This covers every vertex light, engines' too. The sphere selector's callers, which draw model
instances (the craft), were not checked for a gate and are unchanged.

**Omega: ported, narrower.** Its box loops (`0x015d90b0` and `0x015e3520`, eight calls of
`0x01623270`) each run the selection only for class `1` (`CMP EAX,1`, for example `0x015dbd78`), so
its classes `4` and `5` are left out as well. Confidence 80: the compare is at all eight calls, one
path traced in full. A ninth pick, the sphere one (`0x015e0d34`, in `0x015d90b0`), runs in a loop over
a global list of model instances (`0x01e668a0`, count `0x01e639d0`), with no class test seen; it is
read as the instances' path, not the circuit's (60).

Wired in `MeshObject::takes_vertex_lights`, `oag_mesh::mesh::UNLIT_BOUND` and `psp2::build_race_circuit`, the race
circuit alone (craft, weapon bodies and billboards are model instances): 28,927 triangles of
Altima, 44,337 of Bridge, 22,884 of Vineta K and 113,928 of Omega's Amphiseum
(`psp2_circuit_pads_ground_truth.rs`).

## Where the Bomb's lights sit

At the laid Bomb, with no offset. `Bomb_Drop` (`0x811fb00e`) stores the position it is given as the
translation of the body's matrix (`+0x98`, `vst1.8` at `0x811fb03e`; the rows are scaled after,
the translation is not), `Bomb_Detonate` copies that matrix (`0x811d885a`) and both lights take its
translation. Confidence 85.

The local fire (`0x811dbf92`, called from `0x8120ebd6` with the craft object) passes row `+0x30` of
the matrix at `+4` of that object to the drop (virtual slot `+0x2c`, `0x811dc030`..`0x811dc058`), and
a second entry (`0x811dc112`) passes a position from its argument record.

**What that matrix is, is unread, so the drop point is too.** The first candidate is the rear emitter
anchor behind the body: Pulse's press stores `record+0xa0` into `record+4` for the Mine and the Bomb,
and Pulse and Pure lay there, `4.875` units back
([`mine.md`](../psp-pulse-usa/mine.md), "A real press lays at the rear anchor"). A light behind the
craft would light the faces the chase camera sees, which is what the original's washed-white craft in
the blast frame wants; ours lays at the craft's own position for 2048 and the hull stays dark. Not
established: read the writer of `+4` on the craft object, or the blast's two records at `0x816aea60`
on a running original, which give the positions outright. The hull's own program is the other
candidate.

## The Rocket

- **In flight**: `0x81204a86` (`Rocket_Draw`, `Rocket.cpp`) at `0x81204b14`: range `28.0`, colour
  `(7, 5, 1)`, position `+0x88`, constant.
- **Blast on the track**: `Rocket_Update` (`0x81204248`) calls the spawn pool `0x81207880` (at
  `0x81204992` and `0x81204a78`, string `WO_ROCKET_EXPLO_TRACK`), which allows three at once
  (`+0x144 < 3`) and calls `0x81205264`. That init submits the first light (`0x81205368`). The draw at
  `0x81205198` (no function in Ghidra there) resubmits at `0x81205256` while the flag `+0xc4` is set:
  range `60 * f` (`f` at `+0x14c`), colour `(50, 20, 5)`, position the matrix translation
  (`+0xf8 + view * 0x40`). The update (`0x812050e6`) adds `dt` to `+0x148` and, past `0.4`
  (`0x81520134`), resets; otherwise `f = powf(1 - t / 0.4, 2.0)`.
- **Hit on a craft**: `Rocket_SpawnCraftBlast` (`0x81206928`) submits range `100.0`, colour `(7, 5, 1)`
  at the point its caller passes (the victim's `+0x88` with `y - 2.5`), at `0x81206a6e`, with no
  resubmission: **one record per hit**. Whether it survives to a drawn frame depends on the order of
  this call and the clear (`0x810373a8`, called from `0x8101bc7a` and `0x8101cf42`) against the draw,
  which is unread.

## The Missile

The draw at `0x811f5818` submits one light per head: the launch (`0x811f5992`) copies the launch matrix
into `+0xe8` and `+0x128` and spawns `WO_MISSILE_HEAD` on each, and the lights sit at their
translations. Range `30`, colour at `0x818ad598` `(4, 0.8, 0.1)`.

The explosion draw at `0x811f74fc` submits `80 * f` (`f` at `+0x16c`, only while `f > 0`), colour at
`0x818ad6ac` `(50, 20, 5)`, at the matrix translation `+0x110 + view * 0x40`. Its update (`0x811f7246`)
adds `dt` to `+0x160` and, under `0.5` (`0x815200c4`), sets `f = powf(1 - t / 0.5, 2.0)`, else `0`. The
end spawn `0x811f75fe` submits the same colour and `80 * f` once at `0x811f7a8a`.

## Plasma

- **Launch**: `0x811fcda6` (`Plasma_Launch`) submits once at `0x811fd086`: range `24.0`, colour
  `(2.2, 1.6, 2.2)`, position `+0xa0`.
- **Ball**: `0x811fc34a` (`Plasma_UpdateVisual`) submits every call at `0x811fc4f2`: range `15.0`, colour
  `(0.6, 0.3, 0.6)`, position `+0xe0`. `0x811fc56a` calls it while the age `+0x54` is under `10` and
  flag `4` of `+0x3c` is clear; a second call at `0x811fc626` is not read.
- **Explosion**: `0x8120b558` (`WeaponExplosions_Draw`) while `+0x50 <= 1.3`: range
  `(1 - (t / 1.3)^2) * 100`, colour `(2, 6, 20)` in 2048's events and `(14, 10, 14)` in HD's
  (`GameMode_IsHdLineage`).

## Cannon, Leach Beam, EMP, the Detonator and the Shield

- **Cannon** (`0x811dd0bc`, `CannonBullet_Draw`): each round carries range `10.0`, colour at
  `0x818abdac` `(0.3, 0.3, 0.2)` at `+0x290`. While its age `+0x2a4` is under `0.1`, a muzzle light of
  range `5.0`, colour `(2, 2, 0.4)`, at the translation plus half the normalised second row of the
  matrix `0x811dcff8` returns (the firer's muzzle node).
- **Leach Beam**: range `15.0` (`0x81520070`), colour `0x818acd40` `(0.21, 0.3, 1.0)`.
- **EMP**: range `50.0` (`0x8152006c`), colour `0x818ac5cc` `(0, 5, 10)`.
- **Detonator bomb** (`0x811e4d7c`): range `200.0` (`0x8151fffc`) times a piecewise-linear `v` over the
  keys at `+0x2e0` (values), `+0x2ec` (times) and `+0x2fc` (reciprocal spans), count `+0x304`, phase
  `+0x208` over the period `+0x308`. Colour: the bytes of `0x81024010(slot)` of the craft at
  `+0x58d4`, `/ 255 * 0.5`. The curve's values are not read.
- **Detonator bolt** (`0x811fffe0`): the structure of the Cannon's, with `+0x1a0` (a model pointer)
  choosing the muzzle light and raising the bolt's own at `+0x170`. When that pointer is set in 2048's
  events is not read.
- **Shield** (`0x812087bc`): range `5.0`, colour `(2, 9, 10)`, submitted while `0x81001982(0x8153fc40)`
  returns `0`; what that tests is not read.

## Is the light enough to explain the pictures?

A separate screen flash was not searched for outside the light producers. Judged by eye on `data/reference/2048-weapon-pairs/`, against the numbers above; **no render was made**,
so these are readings, confidence 65.

- **Bomb blast**: the frame at `+0.25` s whitens the road, kerbs and the craft near the camera and
  leaves the sky and the city dark. That is a vertex light (at `t = 0.25`, `s = 0.69`: `(500, 169, 50)`
  over 28 units), not a full-screen flash.
- **Quake launch**: a yellow-orange road and kerbs far ahead. Consistent with `(30, 6, 0.1)` over 100
  units.
- **Missile launch**: an orange tint near the craft, consistent with the two `(4, 0.8, 0.1)` heads.
- **Plasma release**: a blue-white burst at the nose with the road around it unlit. The launch light is
  one frame over 24 units, so the burst is mostly **not** this light; `WO_PLASMA_LAUNCH` is the likely
  source (not tested).

## Checked against Omega

Omega's base executable (`/omega/eboot-ps4-omega-eu.bin`) inlines the append into each producer; the
table is at `0x01fc6e20`, the count at `0x01fc72a0`. Every producer there was found through the count's
writes and its range and colour constants read. **Ported: every range and colour in the table above is
the same number**, with two limits: positions, gates and trigger conditions were not read on Omega, and
of the time laws only the `0.5` s (Missile), `0.4` s (Rocket) and `1.3` s (Plasma) constants were
checked, the Bomb's on [bomb-and-hit-effects.md](bomb-and-hit-effects.md). The Detonator bomb's colour
and `200` match; its curve was read on neither.

| Weapon | Omega producer (base) |
| --- | --- |
| Bomb | `0x01325030` |
| Quake | `0x0171c310` |
| Rocket flight, track blast, craft hit | `0x013681d0`; `0x0136da50`, `0x0136a510`; `0x0136b7b0` |
| Missile flight, explosion, end spawn | `0x0134fe00`; `0x01353320`; `0x01352e10` |
| Plasma launch, ball, explosion | `0x0135df88`; `0x0135c0fb`; `0x01372236` |
| Cannon, Leach Beam | `0x0132cbd0`; `0x01343fe0`, `0x012f2080` |
| EMP, Detonator bomb, bolt, Shield | `0x0133c150`; `0x013386c0`; `0x01363540`; `0x0136ef30` |

Against HD: the Bomb, Rocket and Missile comparison is above; the rest was not checked.

## Wants a running original

In Vita3K, `g_vertex_light_candidates` `0x816aea60` (count `0x816aeee0`, `0x24`-byte records):

1. The Quake's second light against the track tangent (read off the page's frame as `-tangent`, so
   behind a wave travelling forward).
2. Whether the one-submission lights (Rocket craft hit, Plasma launch, Missile end spawn) reach a drawn
   frame.
3. The Detonator bomb's curve values at `+0x2e0` to `+0x304`.
4. The Bomb's records through its 1.5 s, against `s = (1 - t / 1.5)^2`.
