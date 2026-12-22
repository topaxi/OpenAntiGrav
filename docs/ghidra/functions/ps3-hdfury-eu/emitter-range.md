# An HD emitter's hearing range

How far a placed sound is heard in HD/Fury, how its level falls and which row of the range file each emitter
takes. `/hdfury/EBOOT-ps3-hdfury-eu.elf`, read statically (2026-12-22). **Nothing here was captured live.**
The per-frame service (in-range latch, a one-shot removed on leaving, a held cue silenced and kept) is the one
2048 has: [../vita-2048-eu-v104/emitter-range.md](../vita-2048-eu-v104/emitter-range.md).

| Address | Reading | Confidence |
| --- | --- | --- |
| `0x002fcd70` | `SoundEmitter_Update`: one frame of an emitter | 85 |
| `0x002fc5f0` | the distance and the linear share `a = 1 - clamp((d - inner) / (outer - inner), 0, 1)`, kept at emitter `+0xa4` | 82 |
| `0x002fc940` | `SoundEmitter_Init`: outer (`+0x38`) 200, inner (`+0x3c`) 0 | 88 |
| `0x0030d0b0` | `AudioConfig_Load`: files each `<EmitterRadius>` in the slot whose stored name hash matches, the pair from `<Stereo>` or `<Surround>` by the output layout | 85 |
| `0x0030be10` | the constructor that hashes the slot names (slots at `+0x1324`) | 85 |
| `0x00304780`, `0x00304798` | slot index to inner and to outer distance | 90 |
| `0x002ff160` | level of a `<Global>`-gamma emitter: a 256-entry table at `clamp(volume * a) * 255` | 82 |
| `0x002fc360` | hands an emitter the ships' own table (manager `+0x5bc`) | 85 |
| `0x003008c8` | rebuilds the ships' table from the craft audible each frame | 80 |

## Which row a call site reads

The loader fills the range table from the file **by name**: the constructor stores the hashes of 28 names in the
first 28 of 33 slots and zeroes the last five. The names, in slot order: `RocketFire`, `RocketHit`,
`MissileFire`, `MissileHit`, `QuakeLaunch`, `QuakeTravel`, `CannonFire`, `CannonHit`, `PlasmaCharge`,
`PlasmaFire`, `PlasmaHit`, `BombLaunch`, `BombProximity`, `BombHit`, `LightBarrierLaunch`,
`LightBarrierProximity`, `LightBarrierHit`, `MineLaunch`, `MineProximity`, `MineHit`, `LeachFire`,
`LeachLeaching`, `Turbo`, `Shield`, `ShipEngine`, `GenericSmall`, `GenericMedium`, `GenericLarge`.

The call sites index 33 slots, and what they index for only reads as intended with five more names inserted
where the file has them: `DetBombProximity` and `DetBombHit` after `BombHit`, `DetonatorMineHit` after
`MineHit`, `ShipExplodePC` and `ShipExplodeNPC` after `ShipEngine`. Under that order slot 15 is what
`DetonatorBomb_Detonate` reads, 18 `LBARRIER_HIT`, 21 `MINEEXPL`, 22 `DetonatorMine_Explode`, 24 the leech's
energy, 27 the craft, 28 and 29 the two explosions and 32 `SHURIKENEXPL`. None of the five strings is in the
executable. So the file's `ShipEngine` pair lands in slot 24 and the craft, reading slot 27, gets
`GenericLarge`'s. Confidence 90, static: both sides are read at instruction level and 2048 has the same
enumeration with the names present (below). A live read of the 33 pairs would settle it.

**The loader's side.** The constructor stores the hash of name `n` of the list at `+0x1324 + 4n` (`stw` at
`0x0030c130` for `RocketFire` to `0x0030c368` for `GenericLarge`, the string pointers at TOC `+0x78f4` to
`+0x7960`), then five zeroes (`0x0030c36c` to `0x0030c37c`). `AudioConfig_Load` walks the 33 slots for the row's
hash, keeping the index, and the store address is that index times eight into the table: no slot number is
stored beside a name.

```
0030db90 addi r11,r26,0x1324        ; the slots
0030dbb0 addi r10,r10,0x1           ; index
0030dbb4 lwz r0,0x0(r9) / cmpw cr7,r0,r30 / bne
0030e144 rlwinm r5,r31,0x3,0x0,0x1c ; index * 8
0030e14c add r5,r5,r14              ; + table (TOC +0x7afc)
0030e158 bl 0x00676968              ; parse the inner distance into it (outer at +4, 0x0030e12c)
```

**The readers' side.** `li r3,<slot>` before the two getters: 1 at `0x0014c6a0` (Rocket's hit), 10 at
`0x0011ec04` (Plasma's wall), `0x15` = 21 at `0x00140878` (the mine's blast), `0x1b` = 27 at `0x000df404` (the
craft's emitter, `stw r26,0x5ee0(r30)` beside it). Below slot 14 the index and the list agree; past it, the
craft reading 27 would otherwise be asking for `GenericLarge` and the mine's blast 21 for `LeachLeaching`.

**2048 has the names.** Its constructor (`0x81266378`) stores, at byte offset four times the slot, the same 33
names plus `ShipExplode2048PC` after `ShipExplodePC`: `DetBombProximity` at `+0x38` (14), `DetBombHit` `+0x3c`,
`DetonatorMineHit` `+0x58` (22), `ShipEngine` `+0x6c` (27), `ShipExplodePC` `+0x70`, `ShipExplodeNPC` `+0x78`,
`GenericLarge` at the end. HD's call-site slots are exactly that order without the 2048 name, so HD's list is
short by the five names its sites count: the shift is the original's.

Slots 28 to 32 keep what the executable compiled in: 15/150, 30/300, 60/600, 0/0, 0/0. Every other compiled
slot is 30/300 except 25 (5/300).

| Slot | Call site | What the slot holds (file `<Stereo>`) | Site |
| --- | --- | --- | --- |
| 1 | Rocket's hit | `RocketHit` 150/800 | `0x0014c6a4` |
| 3 | the Missile pool's three endings | `MissileHit` 150/800 | `0x00143b20` |
| 5 | the Quake's wave | `QuakeTravel` 75/400 | `0x002d3680` |
| 7 | Cannon hits | `CannonHit` 40/200 | `0x001117ac` |
| 10 | Plasma's wall hit | `PlasmaHit` 100/800 | `0x0011ec08` |
| 12 | `DetonatorBomb_Place` | `BombProximity` 120/250 | `0x00133ce0` |
| 13 | `NormalBomb_Detonate` | `BombHit` 200/800 | `0x00144088` |
| 15 | `DetonatorBomb_Detonate` | `LightBarrierProximity` 55/400 | `0x00134594` |
| 18 | Light barrier hit | `MineProximity` 50/350 | `0x0013e938` |
| 21 | Mine explosion | `LeachLeaching`, no row: 30/300 | `0x0014087c` |
| 22 | `DetonatorMine_Explode` | `Turbo` 5/200 | `0x001391b0` |
| 24 | the leech's energy | `ShipEngine` 25/150 | `0x0015385c` |
| 27 | the craft's emitter `ship+0x5ee0`, at construction and every update | `GenericLarge` 30/450 | `0x000df410`, `0x000eaf60` |
| 28, 29 | the player's and a rival's explosion (emitter `ship+0x5ef8`) | compiled 15/150, 30/300 | `0x000d97b4`, `0x000d99f0` |
| 32 | `SHURIKENEXPL` | compiled 0/0 (HD hands out no Shuriken) | `0x0014f74c` |

No site passes slot 0, 2 or 4, and no range is written on a Rocket's, a Missile's or a Plasma's emitter at
launch: in flight it has `SoundEmitter_Init`'s 0/200 (confidence 70, the launch functions were not all read).

## The level

The volume times `a` goes through a 256-entry table `(i / 255) ^ (1 / gamma)`. The file authors
`<Gamma><Global>` 1.5, and `<Ship>` `<Stereo min="1.2" max="0.8">` for the ships' own table. The craft's emitter
and the explosion's take the second (`0x000df444`, `0x000d973c`). `0x003008c8` sums every craft's `a`, takes one
off, clamps to 0 to 7 and draws the gamma that share of the way from `min` to `max`: 1.2 with only one craft
audible, 0.8 with all eight on top of the listener.

In split screen the distance is the nearer of the two listeners' (`0x002fc5f0`, the half-step branch).

## In the port

`crates/hd/src/emitter_ranges.rs` names, per slot a cue reads, the row the loader puts there and the row the
slot means (switching to the named rows is that table's data); `oag_sound::sfx` reads the pairs and both
gammas from the file. One-shots follow their emitter per tick, the craft's held cues are levelled the same way,
and `ship_gamma` bends the craft's curve. Measured on the disc's banks
(`crates/raceplay/tests/emitter_ranges_ground_truth.rs`), level per 100 ms of a rival's `QUAKELAUNCH` driving off
at 500 units a second:

| ms | 0 | 200 | 400 | 600 | 700 | 800 | 900 | 1700 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| following | 0.366 | 0.303 | 0.318 | 0.205 | 0.124 | 0.030 | 0 | 0 |
| before | 0.370 | 0.316 | 0.352 | 0.379 | 0.378 | 0.362 | 0.434 | 0.005 |

It ends at 873 ms (450 units at 860 ms) and played 1,753 ms before; a rival that stays 20 units away is heard
as before.

### On a race: the mix is louder

A 60 s single race (seed 7, autopilot, `oag-game --race --mode single_race --ticks 3600 --dump-audio`), the same
state hash in all three, measured 2026-12-22:

| | before the ranges | ranges | ranges and `SPEEDUPPAD`'s limit |
| --- | --- | --- | --- |
| pre-limiter peak | 1.31 | 1.88 | 1.88 |
| frames limited | 26,644 | 57,660 | 57,660 |
| deepest limiter gain | 0.725 | 0.504 | 0.504 |
| rivals' `SPEEDUPPAD` starts heard | 22 | 47 | 47 |
| player's own `SPEEDUPPAD`, gain after the limiter, mean of 8 (worst instant) | 0.999 (0.968) | 0.997 (0.913) | 0.997 (0.913) |
| player's own `.COLLISIONS`, one | 0.849 | 0.849 | 0.849 |

The two player rows are the cue's posted gain times the limiter's, over the half second from its start. So the
ranges leave the player's own cues where they were, all but one instant; what moved is the depth at moments
elsewhere in the race.

Almost all of the rise is rivals' `SPEEDUPPAD`: without its row the race reads 1.41, 43,218 and 0.673, and
dropping every cue carried on a craft reads 1.34, 28,830 and 0.707. A rival's pad is posted on its craft
emitter ([cue-variables.md](cue-variables.md)), so it is heard to 450 units where the port stopped at 200, and
higher up the curve (0.72 against 0.61 at 130 units, 0.58 against 0.20 at 189). The craft emitter with
`ShipEngine`'s 25/150 instead reads 1.88 and 52,132, and the global gamma in place of the ships' 1.88 and
58,302.

### The speed pad's copy limit

HD's start routine (`0x00623be8`) asks `Scream_FindCopyToCut` (`0x00623a50`) for any cue record whose flags
have `0x8`, whatever its bank. `SPEEDUPPAD` allows **3 copies, cutting the oldest**, read off the disc's
`weapons.bnk`; the count is over the whole game, the player's included. Confidence 90.

The port applies it (`oag_title::CopyLaw::also_limited`). **Chosen**: the player's own pad is neither counted
nor cut, where the original would cut it as the oldest of four. Only the first seat is the player here: in
split screen a second seat's pad counts and can be cut like a rival's. The limit binds rarely in the race above (the
samples differ, the figures do not), so it does not bring the depth back.

### What the original does with its output level

Not applied by the port to these cues, rivals' or the player's: the state's group volumes, squared
(`RaceNormal` Stereo `user6` 0.8 for `SPEEDUPPAD` and `TURBO`, group 5 0.8 for `CANNON`, group 8 0.8 for
`.COLLISIONS`), and `<MasterCompressor>` (ratio 0.2, threshold -6 dB)
([audio-mix.md](audio-mix.md), "Not done"). The port plays them on the effects bus at group 1.0 (**chosen**)
and limits the sum. With every HD voice routed to its bank group instead, the same race reads peak 1.48, 64,218
limited frames and a deepest gain of 0.640; not adopted, since which cue the original files in which group is
read off the bank byte alone and it lowers the player's cues too.

Not ported:

- **The engine**: HD's crossfade layers keep the radius 50 the port gave them; which range the original's
  engine emitter holds is not read.
- **Split screen**: this port judges every cue from the first view's camera, not the nearer of two.
- **The emitter's occlusion factor** (`+0x70`, `0x002fc5f0`) and doppler and low-pass over the distance.
- **The player's explosion** stays as it was (full, unranged); the original's 15/150 emitter would add nothing
  at the camera's distance.
- **`PLASMAHITSHIP`, `QUAKEHIT`, `~SHIP_DESTROYED`, `~SHIP_ONFIRE`, `REPULSOR`, the Light barrier's hit**:
  their sites' emitters were not read.
- **The player's own contacts** are posted dry here (the original's are on the craft's emitter).

The PSN download's executable is not read; it takes the same table (inherited by lineage).

## 2048 and Omega

- **2048: checked, differs.** Its name list is whole (above), and its 36 call sites read rows that agree by
  name with their cue (the table on its page). Its `<Ship>` pair is 1.0 to 1.0, the global curve.
- **Omega: checked, applies, not wired.** It ships 2048's file; its cue-to-row mapping is in Wwise's update,
  unread.
