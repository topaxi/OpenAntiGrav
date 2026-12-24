# 2048: the Bomb's and Mine's effects, what a weapon hit leaves on a craft, and the shockwave ring

Functions in `eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image base `0x81000000`.
Read 2026-12-17 from the decompile and the disassembly; **no live run**, so nothing here is above 88.
Omega's executable is a separate compile of the same source and was read beside it ("Omega" below).

Every particle effect goes through the spawner `0x8128c3d2(object, name, tag, matrix, flag, 0)`:
flag `1` keeps the matrix by pointer, so the effect rides it; flag `0` copies it.
`GameMode_IsHdLineage` (`0x81000930`) is true below mode `0x17`; 2048's own events run at `0x17` and up.

## The Bomb

**The laid Bomb wears a halo, in 2048's own events only.** `Bomb_Drop` (`0x811fb00e`) spawns two
effects riding the body's matrix when `+0x130` is set, and the constructor `Bomb_Construct`
(`0x811fabf4`) sets that flag only when the mode is `0x17` or more. Below it, the constructor builds
the model `HD_bomb_halo` instead, pulsed by `3 + 13 * fmod(age * 2, 1)`, with `6` for the `2` past 18 s.

| Effect | Spawned at | Tag | Emits |
| --- | --- | --- | --- |
| `WO_BOMB_HALO` | `0x811fb200` | `BOHA` | from the drop until age `18.0` |
| `WO_BOMB_HALO_FAST` | `0x811fb268` | `BOHF` | from age `18.0` to the blast |

`Bomb_Update` (`0x811fb45c`) tests the age at `0x811fb4b8` against `0x815200e8` (`18.0`) and swaps the
emission bit of the two. Every one of 2048's weapon tables authors `timetodie` 20, so the fast halo shows
for the last two seconds. Both files loop and are in local space. The body's matrix has rows of length
`0.9` in 2048's own events (`0x815200dc`) and `0.4` below them (`0x815200d8`). Both effects are released
at the blast. Confidence 88.

`WO_BOMB_GLOW`, which Pure raises, is not in this executable.

**The blast.** `Bomb_Detonate` (`0x811fb30a`) sets the matrix's up row to the stored track normal
(`+0xc0`), starts the blast with `NormalBombBlast_Start` (`0x811da942`) and runs
`NormalBombBlast_Update` (`0x811d9cd0`) in the same update.

| | 2048's own events | Below mode `0x17` |
| --- | --- | --- |
| `WO_BOMB_SMOKERING` | at the detonation, **2.75 below** it along the normal | at the detonation, no drop |
| `WO_BOMB_RAYS` (`0x811da602`) | first update with age over `0.0`: the same tick | age over `0.5` |
| life | 1.5 s | 3.0 s |
| glowing bodies | none | HD's set |
| shockwave rings (below) | two | two |

**The road cuts the lowered ring's smoke with a hard edge here.** `NormalBombBlast_Start` subtracts the
normal times `2.75` (`vmls` after the immediate at `0x811dab9e`), which puts the puffs' centres under the
road. The particle program is `psys_normal_vp`/`_fp`, and the executable has no `kDepthTexture` or
`kInvSoftness` (Omega's has both), so it cannot fade a puff out against the road. That the draw tests depth on 2048 was
not read (HD's does), and no frame of the original was compared: 60 for the hard edge.

The rays stand at the blast itself, undropped, attached to nothing, scale 1. Their frame takes the view
direction as its forward row and the Bomb's up, made orthogonal to it (`0x813d8878`), as its up row.
Confidence 88, the frame 80.

**An HD-lineage circuit on 2048** (a mode below `0x17`) gets the right column: HD's blast, HD's ring and
late rays, and no halo effect. This project starts no such race: the circuit choice there changes the
track and not the mode this code reads.

## The Mine

**The laid Mine wears two halos by turns, in 2048's own events only** (read 2026-12-17). `Mine_Place`
(`0x811f3376`) spawns both riding the body's matrix (flag `1`) when the byte `+0xfc` is set, starts the first
one's emission (`0x812aa600`) and holds the second's (`0x812aa622`). The constructor (`0x811f2e2c`) sets
that byte only when `GameMode_IsHdLineage` is false; below mode `0x17` it builds a model at `+0xd0` instead.

| Effect | Spawned at | Tag | Emits |
| --- | --- | --- | --- |
| `WO_MINE_HALO` | `0x811f3694` | `MIHA` | from the drop while `1.0` s or more of its life is left |
| `WO_MINE_HALO_FAST` | `0x811f36fc` | `MIHF` | for the rest |

`Mine_Update` (`0x811f329a`) compares the life left (`+0xa8`, which `0x811d8098` counts down) with
`0x815200a4` (`1.0`) and swaps the emission bit of the two. The test is on the life left where the Bomb's is on
its age. The body's matrix has rows of length 1 (normalised at `0x811f3376`, no scale after). Confidence 88.

### A Mine going

`Mine_Update` (`0x811f329a`), when the object's dying bit (`+0x3c & 0x80`) is set, hands both
instances to `0x812a651e` with a third argument of `0` and clears its two handles. That call sets
bit `8` of the instance's flags (`+0x150`); the manager's pass (`0x812a65f6`) takes every
instance with the bit off its list and frees it, particles included (`0x812a7578`). The update
(`0x812a9f0e`) sets the same bit itself once an effect has nothing left. So both halos go with
the mine: nothing of them hangs over the blast ([leach-balls.md](leach-balls.md) reads the same
call as the ball's dead bit). Confidence 85 (read, no live run). Ours had released them, and the
fast halo's particles stayed up more than a second. Omega: **checked, differs**, it spawns no
Mine halo in the modes launched there ("Omega" below), and its teardown was not read.

## A weapon hit

`Ship_ApplyDamage` (`0x811c4414`) does this when the damage comes from a weapon, whatever the mode:

- weapon kind 7 (LeachBeam) sets the flag `+0x258` and returns. `Ship_LeachSparkUpdate` (`0x81271e06`),
  every tick, clears it and spawns `WO_SHIP_SPARK_DAMAGE_LEACHBEAM` riding the craft's damage point
  `+0x1c0`. One burst a drain.
- any other weapon calls `ShipDamageFx_Update` (`0x81271a50`) with the shield that is left.

`ShipDamageFx_Update` is HD's function ([particle-triggers.md](../ps3-hdfury-eu/particle-triggers.md)),
number for number:

| Shield left | Effects |
| --- | --- |
| over 70 | `WO_DAMAGE_MILD` |
| over 40 | `WO_DAMAGE_MODERATE` |
| else | `WO_DAMAGE_CRITICAL` and `WO_DAMAGE_MODERATE` |

A repeat of the same state is held for 3.3 s (`0x40533333`); a new state kills the old one's effects.
All ride `+0x1c0` and take the craft's velocity over 60. **CRITICAL takes it negated** (`vneg` at
`0x81271d1c`); HD does the same at `0x002a1ae8` (`vsubfp` from zero). The Zone family plays
`WO_DAMAGE_ELECTRIC` instead, and the death branch plays the plume except in mode `0xe`. Confidence 88.

Three more callers reach it: the death (`0x812cc892`), the network's pending hit
(`0x811bd214`) and `Ship_SetState` (`0x811c711e`).

`WO_SHIP_SPARK_DAMAGE_WEAPON` comes from a Cannon round on a craft alone: the hit at `0x811e062c` calls
the dispatch `0x811c6282` at the contact point. Confidence 85.

**`hit_spark` is absent.** Pulse throws two sparks from random hull locators on every weapon hit.
2048's damage function has no such branch, and the effect Pulse uses, `WO_SHIP_COLL_SPARK_DAMAGE`, is
here only the one persistent contact object of each craft (`0x811bc59c`, called by `0x811c23e0` and
`0x812cad98`). Confidence 75: the absence of a caller.

## The shockwave ring

A pool of 24 slots of `0x50` bytes at `0x816a4478` holds the **shockwave rings**. `Shockwave_Draw`
(`0x81031f44`) reads it, called once a frame from `Game_Main` (`0x810043be`) with the main target's
colour and depth as its two textures. Each live slot is one draw of a flat ring that faces the camera
and shows the scene behind it, displaced. Both programs and every parameter block below are read in
full; nothing was seen live.

**The programs** (`Shockwave_vp`, program 1 at file offset `0x5263c4`; `Shockwave_fp`, program 28 at
`0x529874`; named at `0x81032860` and `0x8103289e`), confidence 88:

```text
vertex:   p    = worldView * origin + (pos.x, pos.y, 0, 0)        clip = projection * p
          ndc  = clip / w                                         near = 1 - ndc.z
          dir  = normalize(pos.xy);  dir.x *= aspectRatio         (height over width)
          uv0  = ndc.xy * 0.5 + 0.5
          uv1  = uv0 - dir * dist1 * near                         uv2 = uv0 - dir * dist2 * near
          z'   = ndc.z + depthBias * near                         each uv's y is 1 - y
fragment: k    = clamp((depth_texture(uv0) - z') * 10000, 0, 1)
          rgb  = (tex(uv1) + tex(uv2)) * colour.rgb * k * a       alpha = k * a
```

- **The two samples are added, not averaged** (instruction 1, `add.f16`, no half anywhere). At alpha
  `0.5` a ring's middle is as bright as the scene; at alpha `1` it is twice as bright.
- `depth_texture` holds `0.5 * ndc.z + 0.5` and is compared with `z'` as it is. So a ring with no bias
  shows only over what lies well behind it, and the road in front of its lower half cuts it.
- **Target:** target 8, half the frame each way, 8 bits a channel, cleared to 0, blend `ONE`,
  `ONE_MINUS_SRC_ALPHA`, no cull, no depth test. **It is the composite's `alphaTex`**
  ([exposure.md](exposure.md)): `c = alpha.rgb + (1 - alpha.a) * main`, before the exposure's and the
  bloom's terms. The bloom's bright pass and the exposure read the main target alone, so a ring adds to
  neither. `TurbulenceTrail_Draw` draws the wakes into the same target after the rings.
- **Mesh** (`Shockwave_Init`, `0x810315a8`): 32 segments, four circles (`x = sin`, `y = cos`), `0x240`
  indices. A vertex is `0x20` bytes: position (2 floats), `dist1`, `dist2`, colour (4 floats). The two
  middle circles carry `dist1`, `dist2` and the alpha; the innermost and the outermost carry zero in all
  three, so a ring fades to nothing at both edges.
- **Origin:** the point given by pointer (`Shockwave_Add`, `0x81031ae2`: the ring rides it) or by copy
  (`Shockwave_AddAt`, `0x81031a74`). A full pool raises none.
- **Draw gate:** the byte `+0x50d`, only ever written `1` (`0x810177ce`, `0x81017faa`; 80), and the
  init's own flag `0x816a4030`.

`Shockwave_Update` (`0x81031b48`) counts the delay down, drawing nothing; then it builds the vertices
from the time left and takes the step off it. With `t = 1 - left / life`, every pair runs from its start
to its end value along `pow(t, 1 / e)`, with `e` kept at 0.01 or more:

| Field of the parameter block (`0x70` bytes) | What |
| --- | --- |
| `+0x00`, `+0x04` to `+0x24`, `+0x28` | `dist1`, `dist2`; exponent `+0x60` |
| `+0x08` to `+0x14`, to `+0x2c` to `+0x38` | the four radii; exponent `+0x5c` |
| `+0x18` to `+0x20`, to `+0x3c` to `+0x44` | colour; exponent `+0x64` |
| `+0x48`, `+0x4c` | delay, life |
| `+0x50`, `+0x54`, `+0x58` | fade-in time, fade-out time, alpha between them |
| `+0x68` | `depthBias` |
| `+0x6c` | `-1` to run; any other value freezes the time left there |

The exponents of `dist` and of the colour stood the other way round here until 2026-12-17. The fade-out
is tested first: under it the alpha is `a * left / fade_out`, else inside the fade-in
`a * (life - left) / fade_in`.

### The blocks

Filled by the weapons' constructors (the Bomb's by `0x811d8fa2`, the Plasma's by `0x8120a79c` and
`0x811fbd1c`), but for the last, which is static data. Confidence 88 for the numbers.

| Block | `dist1`, `dist2` | Radii | Colour | Delay, life | Fades | Alpha | Exponents (radii, dist, colour) | Bias |
| --- | --- | --- | --- | --- | --- | ---: | --- | ---: |
| Bomb, first `0x818ab978` | 0, 4 | 0 to 16.66, 33.33, 33.33, 53.33 | 1, 0.9, 1 to white | 0, 1.3 | 0.1, 0.3 | 0.5 | 5, 0.9, 2 | 0 |
| Bomb, second `0x818ab9e8` | 0, 3 to 0, 0 | 0, 1, 2, 3 to 63.33, 64, 65.33, 66.66 | white | 0, 1.3 | 0, 1.0 | 0.75 | 1.5, 0.9, 2 | 0 |
| Plasma hit `0x818aea18` | 0, 3 to 0, 0 | as the Bomb's second | 0.5, 0.75, 1 to 0, 0.25, 1 | 0.05, 0.65 | 0, 0.375 | 0.75 | 1.5, 0.9, 2 | 0 |
| Plasma launch, outside `0x818ad8d0` | 0, -1 to 1, -2.5 | 0, 4, 4, 5 to 0, 1, 1, 5 | white to 1, 0.8, 1 | 0, 1.2 | 0.3, 0.3 | 1 | 0.7, 0.4, 0.7 | 0.1 |
| Plasma launch, inside `0x818ad940` | as above | 0, 0.5, 0.5, 1.5 to 0, 1, 1, 1.5 | as above | 0, 1.2 | 0.3, 0.3 | 1 | 0.7, 0.4, 0.7 | 0.1 |
| Quake `0x81948d58` | 0.1, 0 | 0, 0, 8, 16 to 0, 0, 0, 16 | white | 0, 1 | 0, 0.2 | 1 | 1, 1, 2 | 0.6 |
| Absorb `0x81949688` | 0, 0 to -1, -1 | 0, 0.75, 0.75, 1 to 0, 0.2, 0.2, 0.2 | white | 0, 0.6 | 0.2, 0.2 | 1 | 0.1, 0.6, 2 | 0.6 |
| A craft's end `0x8151fd10` | 1, 1 | 0 to 10, 20, 30, 40 | white | 0, 3 | 0, 0.2 | 1 | 1.2, 3, 1 | -1 |

Below mode `0x17` the Bomb's two alphas are `1.0`. A bias of `-1` puts the ring over everything.

### Who raises one

| Site | Where | Gate | Confidence |
| --- | --- | --- | ---: |
| every Bomb blast, **two rings** (`0x811daab0`, `0x811daac0`) | at the blast itself, without the smoke ring's drop | none | 88 |
| the Plasma's hit (`0x8120b35c`) | a copy of the hit's place | 2048's own events only | 88 |
| the Plasma's charge starting, two rings (`0x811fcd6a`, `0x811fcd7a`, in `0x811fcb40`) | riding the bolt (`+0x198`, a copy of its position `+0xe0` made in `0x811fc63c`) | none | 85, the ride 75 |
| a Quake's wave, **one every 0.1 s** (`0x812925de`, in `0x812924e8`) | a random point of the line across the road where the wave is, 3 units over it; it stays there | while the wave travels | 80, the place 72 |
| each `WO_WEAPON_ABSORB` burst as its start delay runs out (`0x81298460`) | riding the burst's locator | alpha 0 while the craft's `+0x55e8` is set (`0x81298362`), which hides the burst too | 80, the byte's meaning 60 |
| the player's craft entering state 6 (`Ship_SetState`, `0x811c7c2a`) | riding its body | race mode 6 (an HD or Fury Zone) or 14 (Detonator), 2.5 s after the end starts | 85 |

**The launch pair is one look for two cameras.** `0x811fc34a` writes the two alphas each update: the
first ring has 1 and the second 0 while the craft is seen from outside (`craft+0x55e7` clear), the other
way round from inside.

**Not settled:** the bolt slides along its own forward row for the first 0.4 s of the charge in the view
from inside (`+0x124` runs from `-1.2` to `0` at 3 a second, `0x811fcc40`); which way is unread and it is
not applied. A twin of the craft's-end block at `0x81525100` is raised by `0x812d463c`, which has no
caller.

| Function | Address | Confidence |
| --- | --- | --- |
| `Shockwave_Init` | `0x810315a8` | 88 |
| `Shockwave_ClearAll` | `0x810319ec` | 80 |
| `Shockwave_AddAt` | `0x81031a74` | 85 |
| `Shockwave_Add` | `0x81031ae2` | 85 |
| `Shockwave_Update` | `0x81031b48` | 85 |
| `Shockwave_Draw` | `0x81031f44` | 88 |

## Wired

- `Trigger::DamageMild`, `DamageModerate`, `DamageCritical`, `LeachHitSpark` and `WeaponSpark` are named
  by 2048 (`crates/raceplay/src/damage_fx.rs`, `hit_sparks.rs`).
- `Trigger::BombGlow` is the slow halo and `BombGlowFast` the fast one; `BombRays` the rays.
  `oag_title::BombEffects` carries the drop, the swap age and the `0.9`
  (`crates/raceplay/src/weapons/visuals/bomb_fx.rs`).
- The negated velocity of `WO_DAMAGE_CRITICAL` applies to HD too.
- Which streaks draw as bars and which emitters spread over their extent is HD's choice taken over, not
  read here (55).

- `Trigger::MineGlow` and `MineGlowFast` are the Mine's two halos, with the swap in `oag_title::MineGlow`
  (same file). A gone Mine's two are killed at once, not released.

- **The rings** are `oag_title::shockwave::Shockwaves`, 2048's own data in `crates/2048/src/shockwave.rs`;
  no other title names any. `crates/raceplay/src/shockwaves.rs` holds the pool, the riders and all six
  sites; `oag_post::wo_composite::rings` is the pass, with the two programs' arithmetic in
  `wo_rings.wesl`. The half-size layer is made on the first ring, and neither drawn nor bound on a frame
  without one.
  - Each view decides which launch ring it draws and whether the absorb's rings show (`0x811fc34a`'s two
    alphas are one pair of globals in the original, written by the last craft updated). The byte `+0x55e8` is
    taken as the view from inside. Both chosen.
  - A Plasma's hit raises its ring in every 2048 race here, as this project starts no race below `0x17`.
  - The craft's end shows on a craft that plays the HD Zone end, so not on a native craft in Zone
    ([zone-craft.md](zone-craft.md)).
  - A ring's samples hold the wakes and the sun's flare, which this renderer draws into the scene; the
    original draws the wakes over the rings. And ours needs 2048's own composite, so a race on a circuit
    that runs another tone map draws no ring.
  - `near` is taken with this renderer's near plane (1.0); the original's is about 1.083, so a ring bends
    slightly less here, the more the closer it is. Not corrected.

Pinned by `tests::bomb_effects`, `tests::damage_fx`, `tests::shockwaves`, the tests of
`oag_2048::shockwave` and `oag_post::wo_composite::rings` and, on the disc's own files,
`a_2048_leach_beam_lays_its_launch_element_while_the_ball_flies`.

## Omega

Read in `eboot.bin` v1.07. Every mode this project launches there is below `0x17`.

| | Address | Result |
| --- | --- | --- |
| the Bomb's update, its ring, rays and life | `0x01385830` | the same two columns and the same numbers (18.0, 2.75, 0.0 or 0.5, 1.5 or 3.0) behind the same `0x17` |
| the halos | `0x01384990` | **checked, differs**: spawned only when `+0x1b0` is set, so not in the modes launched there |
| the Mine's halos | `0x01377cb0` | **checked, differs**: spawned only when `+0x160` is set, the Bomb's gate again |
| `WO_BOMB_RAYS` | `0x01385830` | **ported**: half a second in, as HD |
| the shockwave ring | init `0x01632950`, adds `0x01632cc0` and `0x01632ff0` (patch) | **checked, differs**: it ships two programs of the same name, but they write an offset into the distortion buffer and draw no colour; a block of `0x60` bytes, its own numbers, no Quake ([shockwave.md](../ps4-omega-eu/shockwave.md)) |
| `ShipDamageFx_Update` | `0x0173c810` | **ported**: 70, 40 and 3.3 s |
| the LeachBeam's spark | `0x01738650` | **ported**: its flag is `+0x280`, its point `+0x1e0` |

Pinned on Omega's own files by `a_craft_over_a_magstrip_draws_the_arc_wake`. The Cannon's craft spark
(`0x0176fb90`) keeps HD's law by inheritance. Confidence 85.

## Names

| Address | Name | Confidence |
| --- | --- | --- |
| `0x811fabf4` | `Bomb_Construct` | 85 |
| `0x811fb00e` | `Bomb_Drop` | 85 |
| `0x811fb45c` | `Bomb_Update` | 88 |
| `0x811fb30a` | `Bomb_Detonate` | 88 |
| `0x811f3376` | `Mine_Place` | 85 |
| `0x811f329a` | `Mine_Update` | 88 |
| `0x811da942` | `NormalBombBlast_Start` | 88 |
| `0x811d9cd0` | `NormalBombBlast_Update` | 88 |
| `0x811c4414` | `Ship_ApplyDamage` | 85 |
| `0x81271a50` | `ShipDamageFx_Update` | 88 |
| `0x81271e06` | `Ship_LeachSparkUpdate` | 75 |
| `0x810315a8` | `Shockwave_Init` | 88 |
| `0x810319ec` | `Shockwave_ClearAll` | 80 |
| `0x81031a74` | `Shockwave_AddAt` | 85 |
| `0x81031ae2` | `Shockwave_Add` | 85 |
| `0x81031b48` | `Shockwave_Update` | 85 |
| `0x81031f44` | `Shockwave_Draw` | 88 |

Omega's twin:

| Address | Name | Confidence |
| --- | --- | --- |
| `0x0173c810` | `ShipDamageFx_Update` | 85 |
