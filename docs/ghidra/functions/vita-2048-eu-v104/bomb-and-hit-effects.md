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

The pool that a Plasma hit fills (24 slots of `0x50` bytes at `0x816a4478`) is a pool of
**shockwave rings**. `Shockwave_Draw` (`0x81031f44`) reads it, called once a frame from `Game_Main`
(`0x810043be`) with the main target's colour and depth as its two textures. Each live slot is one draw
of a flat ring that faces the camera and shows the scene behind it, displaced. **Not drawn by this
project.**

- **Program:** `Shockwave_vp` and `Shockwave_fp`, named at `0x81032860` and `0x8103289e`. Vertex
  uniforms `origin`, `depthBias`, `aspectRatio`, `worldView`, `projection`; textures `tex` and
  `depth_texture`; the pass is target 8, blend premultiplied (`ONE`, `ONE_MINUS_SRC_ALPHA`). What the
  fragment program does with the displacement is unread.
- **Mesh** (`Shockwave_Init`, `0x810315a8`): 32 segments, four circles, `0x240` indices. A vertex is
  `0x20` bytes: position (2 floats), `dist1`, `dist2`, colour (4 floats). The two middle circles carry
  `dist1`, `dist2` and the alpha; the innermost and the outermost carry zero in all three.
- **Origin:** the point given by pointer (`Shockwave_Add`, `0x81031ae2`) or by copy
  (`Shockwave_AddAt`, `0x81031a74`).
- **Draw gate:** the lighting schema's flag at `+0x50d`, and the init's own flag `0x816a4030`.

`Shockwave_Update` (`0x81031b48`) counts the delay down, then the time left, and rebuilds the vertices.
With `t = 1 - left / life`, every pair runs from its start to its end value along `pow(t, 1 / e)`, with
`e` kept at 0.01 or more:

| Field of the parameter block (`0x70` bytes) | What |
| --- | --- |
| `+0x00`, `+0x04` to `+0x24`, `+0x28` | `dist1`, `dist2`; exponent `+0x64` |
| `+0x08` to `+0x14`, to `+0x2c` to `+0x38` | the four radii; exponent `+0x5c` |
| `+0x18` to `+0x20`, to `+0x3c` to `+0x44` | colour; exponent `+0x60` |
| `+0x48`, `+0x4c` | delay, life |
| `+0x50`, `+0x54`, `+0x58` | fade-in time, fade-out time, alpha between them |
| `+0x68` | `depthBias` |
| `+0x6c` | `-1` to run; any other value freezes the time left there |

Who raises one:

| Site | Parameter block | Gate |
| --- | --- | --- |
| every Bomb blast, **two rings** (`0x811daab0`, `0x811daac0`) | `0x818ab978`, `0x818ab9e8` | none |
| the Plasma's hit (`0x8120b35c`) | `0x818aea18` | 2048's own events only |
| the Plasma's launch, two rings (`0x811fcd6a`, `0x811fcd7a`) | `0x818ad8d0`, `0x818ad940` | not read |
| a craft's state change (`Ship_SetState`, `0x811c7c2a`) | `0x8151fd10`, static data | not read |
| `0x812925de`, `0x81298460` | `0x81948d58`, `0x81949688` | unread functions |

The blocks at `0x818a....` are filled by the weapons' constructors (the Bomb's by `0x811d8fa2`, the
Plasma's by `0x8120a79c`), so their numbers are code and tables there. Confidence 85 for the pool, the
mesh and the sites, 70 for the fields, 60 for the refraction, which is read from its two inputs.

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
  (same file).

Pinned by `tests::bomb_effects`, `tests::damage_fx` and, on the disc's own files,
`a_2048_leach_beam_lays_its_launch_element_while_the_ball_flies`.

## Omega

Read in `eboot.bin` v1.07. Every mode this project launches there is below `0x17`.

| | Address | Result |
| --- | --- | --- |
| the Bomb's update, its ring, rays and life | `0x01385830` | the same two columns and the same numbers (18.0, 2.75, 0.0 or 0.5, 1.5 or 3.0) behind the same `0x17` |
| the halos | `0x01384990` | **checked, differs**: spawned only when `+0x1b0` is set, so not in the modes launched there |
| the Mine's halos | `0x01377cb0` | **checked, differs**: spawned only when `+0x160` is set, the Bomb's gate again |
| `WO_BOMB_RAYS` | `0x01385830` | **ported**: half a second in, as HD |
| the shockwave ring | not looked for | **open** |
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
