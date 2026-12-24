# What ends a Missile, and when

`/2048/eboot-vita-2048-eu-v104.elf`, read statically (disassembly and decompile), 2026-12-16. The
same code was read in HD/Fury's, Omega's, Pulse's and Pure's executables. **Pulse's alone was run**
([missile.md](../psp-pulse-usa/missile.md#2026-12-16-the-endings-run)). A round's fields: flags `+0x3c` (bit `0` live, `0x4` ending), age `+0x50`, wall count `+0x68`,
where this update ended `+0xa0` and started `+0xc0`.

| Address | Name | Reading | Confidence |
| --- | --- | --- | ---: |
| `0x811f981a` | `MissileManager_Update` | Flies, tests and ends every round, once a frame | 88 |
| `0x811f9492` | `MissileManager_TestCraftHits` | The swept test against every craft; raises `0x24` | 85 |
| `0x811f89fa` | `MissileManager_TestLaidCharges` | The test against every laid Mine and Bomb | 86 |
| `0x811f937e` | `Missile_PushNearbyCraft` | The blast push | 80 |
| `0x811f5992` | `Missile_Init` | Age and wall count to zero, launch speed, target | 85 |
| `0x811f6976` | `Missile_GetSweep` | A round's end and start points this update | 80 |

## The life is 5.0 seconds from launch (90)

`MissileManager_Update` ends a live round whose age is **strictly over `5.0`** (`0x811f9a1a`, a `vcmpe`
whose `bls` skips the ending). Nothing is tested before it that a shorter time would reach:

- `Missile_Init` stores `0.0` to the age (`0x811f5bae`) and `Missile_Update` (`0x811f5ef6`) adds `dt` at its top
  (`0x811f5f1a`). No other instruction in the Missile's code (`0x811f5400`-`0x811f9d00`) writes `+0x50`.
- The `5.0` is a literal. No table field and no mode reads into it.
- Both launches, the local one (`0x811f9d04`) and the network one (`0x811f9f20`), call the one `Missile_Init`, so an
  event race, a named mode and a prototype's Missile all live the same time.

## The endings, in the order one update tests them

1. **The firer is gone** (`0x8120a29e`): the round ends in silence. With a local grid the firer's slot is never
   empty; the second half of the test is multiplayer's. Not wired.
2. **A wall**, in `Missile_Update`'s travel sweep. Bytes 4, 5 and 6 (wall, force field, track wall) raise the count
   and then test it: under 5 the round mirrors its velocity, stands `0.1` off and plays `WO_MISSILE_BOUNCE`; at 5
   it takes flags `0x14`. So it **glances off four walls and the fifth detonates it** (90). Byte 8, the cage, takes
   `0x14` at once (`0x811f68ec`), but no 2048 track ships a byte 8 ([2048-collision.md](../../../formats/2048-collision.md)).
   These two sites are the only writers of bit `0x10`. Leaving the track (byte `0xe`) ends nothing.
3. **A craft** (`MissileManager_TestCraftHits`): flags `0x24`, the damage and the push.
4. **A laid charge** (below): flag `0x4` alone.
5. **The life** (above).

### Laid charges (86)

For every live Mine and then every live Bomb, whoever laid it, with that weapon's own `trigger_radius` (the Mine's
`stats+0x19c`, stored at `0x8100fe7e`; the Bomb's `stats+0x164`, stored at `0x81010052`, in the block that reads
`damageradius`):

- The charge is **within its radius of the round's end point**: the charge goes off (its flag `0x80`) and the
  round ends.
- Else the charge is behind the end point, ahead of the start point and less than its radius off the line between:
  the charge goes off. A **Mine** there ends the round too (`0x811f9098`); a **Bomb** does not (`0x811f8c5c`-`0x811f8c74`
  stores to the Bomb alone, and so does the network copy at `0x811f8cf6`).

## What each ending plays and spends (88)

The teardown of a round with flag `0x4` starts `WO_MISSILE_EXPLO` (`0x811f75fe`) whatever ended it, and then posts:

| Ending | Flags | Cue, on the round's emitter in `MissileHit` (150/900) |
| --- | --- | --- |
| a wall past the last glance | `0x14` | `ROCKEXPLWALL` |
| a craft | `0x24` | `ROCKEXPLSHIP` |
| the life | `0x4`, posted as it is set | `ROCKEXPLWALL` |
| a laid charge, or the firer gone | `0x4` | none |

`Missile_PushNearbyCraft` has two callers, the craft test and the network's remote-destroy handler
(`0x811fa084`), and the damage is written in the same two, so **the last wall, the life and a laid charge
hurt and push nobody**.

## A craft hit: who pays

Read 2026-12-24.

- `MissileManager_TestCraftHits` (`0x811f9492`, 85) skips the firer in its hit test
  (`slot != round+0x40`). On a hit it writes `blastdamage` times the firer's multiplier to the
  **struck craft alone** (`+0xf4`, with the slowdown into `+0x120`), then calls the push.
- `Missile_PushNearbyCraft` (`0x811f937e`, 80) walks every craft but the one in `param_3`, the
  firer, the struck craft included, and adds `(1 - d / blastradius) * blastforce` away from the
  round's end point to the pending impulse (`+0x110`) of each inside `blastradius`. No damage.
- A wall, the life and a laid charge reach neither (above), so the firer pays nothing there either.

**The other weapons on 2048** (85, static). The Rocket (`0x81206a9e`, push `0x8120680e`) and the
Plasma (`0x811fe9b8`, push `0x811fe8a4`) do the same. The Bomb (`0x811db7f6`) damages its tripper
alone and pushes every craft in the radius, the one that laid it included; its callers are the
trip (`0x811dbb5a`) and the network's (`0x811dc318`, `0x811dc3aa`), so its fuse hurts nobody. The
Mine (`0x811f453e`, `0x811f43a2`) touches its tripper alone.

**Omega: ported** (85, read in the v1.00 executable; the Missile's block is the same at
`0x01380cfa` in the 1.07 one). Each writes the struck slot's `+0x104` (damage times the firer's
`+0x4c4` multiplier) once, then walks the crafts for the push into `+0x120`:

| Weapon | Damage | Push loop | Left out of the push |
| --- | --- | --- | --- |
| Missile | `0x0135483e` | `0x013548a0`-`0x013549b7` | the firer (`round+0x78`; `test rdx, rdx`, `je`) |
| Rocket | `0x0136b877` | `0x0136bf90`-`0x0136c08a` | the firer |
| Plasma | `0x0135f473` | `0x0135f4d0`-`0x0135f5d8` | the firer |
| Bomb | `0x0132694b` | `0x013269d0`-`0x01326ab8` | nobody |
| Mine | `0x0134ec41` | none: `0x0134ecc3` is the tripper's own | everybody but the tripper |

The Missile's hit test leaves the firer out too (`0x01354630`: `cmp r12d, [r14+0x78]`). Every title side
by side: [weapon-lineage.md](../../../gameplay/weapon-lineage.md#who-a-hit-damages-and-who-it-pushes).

## Pulse, HD and Omega

| | Life | Glances | A laid charge ends it | The last wall spends | and plays |
| --- | --- | --- | --- | --- | --- |
| 2048 | 5.0 | 4 | yes | nothing | `ROCKEXPLWALL` |
| HD/Fury | 5.0: `0x00143884` loads TOC cell `0x008aad00` (88) | 4: `0x0011dde8` adds 1, `cmplwi 4`, `bgt` detonates (88) | yes, `0x00142780`, a passed Bomb excepted (82) | nothing (85) | `MISSILEEXPWALL` (88) |
| Omega | 5.0: `0x013557f3` loads `0x01802458` (88) | 4: `0x01351b4b` adds 1, `cmp 4`, `ja` detonates (88) | yes, in the update itself (`0x01354d59`, `0x0135503b`, `0x013553fb`; 78) | nothing (80) | `ROCKEXPLWALL` (85) |
| Pulse PSP, live | 3.0: `0x08869588` (90) | 4: `++count < 5` in `0x0885a918` (95) | yes, `0x08869bd0`, a passed Bomb excepted (93) | nothing (90) | `MISSILEEXPWALL` (95) |
| Pure PSP | 3.0: `0x088535f4` (88) | 4: `++count < 5` in `0x0885cf30` (85) | **no**: the charge goes off, the Missile flies on (85) | nothing (86) | `MISSILEEXPWALL` (86) |

**HD/Fury.** One disc, one executable for both; read in the disc's own (`BCES-00664`, version 01.03). The 02.51 update is
compiled anew and its Missile was not read; the plain HD download's executable is encrypted and was not read. The
wall raises flags `0x14` (`0x0011d40c`). The teardown (`0x00143934`-`0x00143b00`) releases the two trails, stops the
travel voice, places the explosion, posts a cue and frees the slot. `Missile_PushNearbyCraft` (`0x00142258`) has two
callers, the craft test (`0x001434a0`) and `0x0014265c`, neither in the teardown. Each ending has its own name there:

| Ending | Test | Cue (TOC cell) |
| --- | --- | --- |
| a wall past the last glance | flag `0x10`, `0x00143a78` | `MISSILEEXPWALL` (`0x008aacf8`), the one a glance plays |
| a craft | flag `0x20`, `0x00143a84` | `MISSILEEXPSHIP` (`0x008aacfc`) |
| the life | posted as it is set, `0x00143bc4` | `SHURIKENEXPL` (`0x008aacf0`) |

**Omega.** Read in the v1.00 executable. The wall raises `0x14` (`0x01351c87`). Nothing in `MissileManager_Update`
tests flag `0x10` but the teardown (`0x01355ac1`), which posts `ROCKEXPLWALL` for it, `ROCKEXPLSHIP` for a craft
(`0x01355ac6`) and calls no damage or push; the life posts `ROCKEXPLWALL` (`0x013558df`). The 1.07 patch holds the
same count and `cmp 4`; its life and its posts were not read.

### Pure

`/pure/BOOT-psp-pure-usa.BIN`, read statically 2026-12-16, nothing run. Flags are at `+0x40`, the rest where Pulse has it.

- **The life.** `MissilePool_Update` (`0x088535f4`) ends a live round whose age is over `3.0`. **It plays no cue there**:
  the teardown posts `MISSILEEXPWALL` (cell `0x08a4817c`) for bit `0x10` and `MISSILEEXPSHIP` for `0x20`, and nothing else.
  Pure's `weapons.bnk` has no `SHURIKENEXPL`, so the engine's expiry cue is silent there with no rule for it.
- **The last wall** raises `0x14` (`0x0885d32c`). The damage (`0x08853120`) and the push (`0x08853030`) are called from the
  craft test (`0x0885319c`) and the remote destroy (`0x08852b48`) alone.
- **Laid charges** (`MissilePool_TestLaidCharges`, `0x08853b90`): Pulse's two radii tests over Mines and then Bombs, but each
  of its flag stores writes the charge's own `+0x40`. The Missile's flags are never touched, so it flies on from all four cases.
  The charge's teardown spends no blast (`Mines_Update`'s second loop, `BombPool_Detonate` `0x0884f214`).
- **A second place glances are counted, not wired.** `Missile_Update` sweeps its travel first and then probes `12.0` below
  the new position. A wall found by that probe adopts the wall's normal, counts at `0x0885d414`, mirrors the velocity and
  pushes off `0.1`, with no burst and no cue; the fifth ends the round (`0x0885d4b0`). Pulse's probe takes a wall as nothing.
  This engine flies Pure's Missile in Pulse's order, probe first, and ignores a wall there.

The EU executable has the same pool update (`0x088533cc`) and laid-charge test (`0x08853968`); its `Missile_Update` was
not located.

| Binary | Address | Name | Confidence |
| --- | --- | --- | ---: |
| HD/Fury | `0x00142780` | `MissileManager_TestLaidCharges` | 82 |
| Omega | `0x013543b0` | `MissileManager_Update` | 82 |
| Pulse PSP | `0x08869bd0` | `MissilePool_TestLaidCharges` | 93 |
| Pure PSP | `0x088535f4` | `MissilePool_Update` | 86 |
| Pure PSP | `0x08853b90` | `MissilePool_TestLaidCharges` | 85 |
| Pure PSP | `0x0885319c` | `MissilePool_TestCraftHits` | 82 |
| Pure PSP | `0x0885cf30` | `Missile_Update` | 85 |

A charge a Missile sets off spends no blast in this engine: read on Pulse (88) and Pure (82), **inherited** on HD, 2048 and
Omega, where what the charge's flag `0x80` does in its own teardown is unread.

## Wired: HD and Omega

`oag_title::weapons::Weapons::missile_endings` is `MissileEndings::HD` and, on Omega, 2048's. Omega's cue table gives
the craft hit and the life the names above. Opponents on each title's default circuit, Talons Junction and
Amphiseum, three minutes a race, twelve seeds each, the player parked (`oag-raceplay`'s `missile_endings_sweep`):

| Title, opponents | Launched | On a craft | On a charge | Of age | On a wall | Longest | Shields |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| HD, ours, before | 57 | 57 | 0 | 0 | 0 | 1.5 s | 86 |
| HD, ours, after | 58 | 57 | 1 | 0 | 0 | 1.5 s | 86 |
| HD, the original's, before | 71 | 71 | 0 | 0 | 0 | 2.4 s | 159 |
| HD, the original's, after | 71 | 70 | 1 | 0 | 0 | 2.4 s | 159 |
| Omega, ours, before and after | 51 | 51 | 0 | 0 | 0 | 2.1 s | 77 |
| Omega, the original's, before | 72 | 71 | 0 | 1 | 0 | 3.0 s | 154 |
| Omega, the original's, after | 72 | 71 | 0 | 0 | 1 | 4.6 s | 154 |

Two of HD's 72 races end on another state hash and none of Omega's.

No driver reads a Missile's life. Ours raises a Shield at an incoming shot for as long as it flies (`threat_to`), so a
Missile that misses stays a threat longer; the counts here and below hardly move.

## Wired: 2048

`MissileEndings::VITA_2048`. Altima, Tower and Park, flown the same way:

| Opponents | Launched | On a craft | Of age | On a wall | Longest | Shields raised |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ours, before | 166 | 163 | 3 | 0 | 3.0 s | 61 |
| ours, after | 164 | 163 | 0 | 1 | 4.9 s | 63 |
| the original's, before | 246 | 232 | 12 | 1 | 3.0 s | 144 |
| the original's, after | 251 | 236 | 9 | 4 | 5.0 s | 144 |

No race there ended one on a laid charge.

## Wired: Pulse and Pure

`MissileEndings::PULSE` and `::PURE`. Pulse on Talon's Junction, `03_Track` and `05_Track`, Pure on its default circuit,
Blue Ridge and Sebenco Climb, flown the same way; the PS2 on its default circuit alone (24 races):

| Title, opponents | Launched | On a craft | On a charge | Of age | On a wall | Flown in all | Shields |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Pulse, ours, before and after | 51 | 51 | 0 | 0 | 0 | 27.2 s | 83 |
| Pulse, the original's, before | 70 | 66 | 0 | 3 | 1 | 66.1 s | 131 |
| Pulse, the original's, after | 70 | 66 | 0 | 3 | 1 | 65.9 s | 131 |
| PS2, ours, before and after | 29 | 29 | 0 | 0 | 0 | 20.0 s | 40 |
| PS2, the original's, before | 34 | 32 | 0 | 0 | 2 | 29.8 s | 45 |
| PS2, the original's, after | 34 | 31 | 1 | 0 | 2 | 28.4 s | 45 |
| Pure, ours, before and after | 63 | 63 | 0 | 0 | 0 | 46.6 s | 75 |
| Pure, the original's, before | 82 | 74 | 0 | 4 | 4 | 91.4 s | 138 |
| Pure, the original's, after | 81 | 71 | 0 | 3 | 7 | 88.4 s | 142 |

Every race that changed held a Missile on its fifth glance before: one of Pulse's 72 (its end state is the same), six of
Pure's 72 (four end on another state hash) and two of the PS2's 24 (both do). The 72 each of HD, Omega and 2048 are
unchanged.
