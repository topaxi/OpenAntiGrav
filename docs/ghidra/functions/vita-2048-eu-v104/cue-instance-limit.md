# A cue's instance limit

How many copies of one sound-bank cue may sound at once, and which copy gives way to one more.
`/2048/eboot-vita-2048-eu-v104.elf`, read statically (disassembly and decompile), 2026-12-16, and
checked against the same routine in four other executables. Nothing here was captured live.

| Address | Name | Reading | Confidence |
| --- | --- | --- | --- |
| `0x8134d0fe` | `Scream_FindCopyToCut` | `(cue, count_children, &victim)`: 1 when a copy may start, with the copy to end first in `victim`; 0 refuses the start | 88 |
| `0x8134d778` | `Scream_StartCue` | Starts a cue record: asks the limit, ends the victim, allocates the handler, runs its list | 80 |

## The record

A cue is 12 bytes. Two fields make the limit:

| Offset | Field |
| --- | --- |
| `+0x05` | i8, how many copies may sound |
| `+0x06` | u16 flags: `0x08` the cue is limited, `0x10` cut the quietest, `0x20` cut the oldest |

`0x02` in the same flags ends the cue's own earlier copies before a start.

**The banks agree with the reading.** On every bank of every title that has them (Pulse PSP and PS2,
Pure, HD/Fury, 2048) `+0x05` is non-zero exactly where `0x08` is set, no cue names a victim without
`0x08`, and none sets `0x10` and `0x20` together
(`crates/formats/tests/sblk_child_ground_truth.rs`, `sblk_v5_hashed_names_ground_truth.rs`).

## The law

`Scream_StartCue` tests the gate at `0x8134d9d8` (`ands r0,#0x8`) and calls the routine at `0x8134d9e4`.
In the routine:

1. `0x8134d11c` `ands r0,r0,#0x38` / `0x8134d122` `ldrsb.w r0,[r4,#0x5]`: no limit flag or a limit of 0 refuses.
2. The walk goes over the one global handler list (next at `+0x200`). It counts a handler of type 5
   (`ubfx #0x18,#0x5` equals 5) whose record is this one, at `+0x220` (only when `count_children` is
   set) or `+0x54`, and whose `+0x04` has bit `0x80` clear (not stopping already).
3. While counting it keeps a victim: with `0x10` the smallest `+0x120 * +0x128 * +0x1e0`
   (`0x8134d192` to `0x8134d1c2`, strictly smaller, so the first of two equals stays), with `0x20`
   the smallest start stamp `+0x0c` (`0x8134d1ca` to `0x8134d1d4`).
4. `0x8134d1da` `cmp r0,r1; bge`: under the limit the copy starts. At it the victim is handed back
   and the copy starts; with no victim flag the start is refused.

So the count is **per cue and over the whole game**, not per craft or per emitter: eight craft
firing share one count. The new copy's own volume is never compared.

The victim is ended by `0x81353e10` with `(victim, 1, 0, 1)` at `0x8134d9f8`: it is marked stopping (and so
leaves the count at once), jumps to its list's `0x2b` release tail where it authors one
(`FUN_8134dc94`), and its voices are keyed off. The banks' envelopes release instantly, so a cut is a cut.

A copy is one handler. It counts until its list has ended, its child cues have ended and its voices
have ended (`FUN_8134db76`).

### Child cues

Opcode `0x05` starts its child through the same start (`FUN_813511d4`), so a child is a copy of **its own**
cue with its own limit, and ends with its parent. Opcode `0x08` replaces the list inside the same
handler and is no new copy; it asks the limit with `count_children` 0 (`0x8135061c`).

Example: `.COLLISIONS_1` has no limit, but the take it starts (`Collide_L_1`, `Collide_M_1`, `Collide_S_1`)
allows 1 copy, cutting the quietest.

## 2048's values

| Cue | Copies | Gives way |
| --- | --- | --- |
| `NGP_Cannonfire`, `NGP_CannonHeavy`, `NGP_MissileFire`, `~NGP_MissileTravel`, `QUAKELAUNCH` | 2 | oldest |
| `CANNONEXPLWALL`, `CANNONEXPLSHIP` | 2 | oldest |
| `ROCKET` | 2 | quietest |
| `ROCKEXPLWALL`, `ROCKEXPLSHIP` | 1 | oldest |
| `~NGP_MissileLock` | 1 | none: the start is refused |
| Most others (`NGP_Turbo`, `NGP_Plasma`, `~ROCKETTVL`, `MINELAUNCH`, `REPULSOR`, ...) | 3 | oldest |
| Engine bands and `Ship_Gear_up` | 8 | quietest |
| `xpress`, `xpress_low`, `xrelease`, `flaps_l`, `flaps_r` | none | |

## In the port

A play whose first voice belongs to a child (`ROCKEXPLSHIP`, `ROCKEXPLWALL`) counts as a copy of its own cue
before any voice has joined it. `oag_audio::Mixer::admit_copy` is the law; `oag_sound::sfx`'s `copies.rs` reads a play's limits and puts
its voices into copies. Two approximations: a child's limit is asked when the play starts, not when
the parent's list reaches the child, and a cut copy fades over the mixer's 256 frames (5 ms).

Copies sounding at once in a 25 s race with the weapon given again on every press, without and with the limit
(`--dump-audio`, counted every 100 ms; same seed, same craft pose at the end):

| Weapon | Cue | Without | With |
| --- | --- | --- | --- |
| Rocket | `ROCKET` | 46 | 2 |
| Rocket | `~ROCKETTVL` | 49 | 3 |
| Rocket | `ROCKEXPLWALL` | 29 | 1 |
| Cannon | `NGP_Cannonfire` | 11 | 2 |
| Missile | `NGP_MissileFire` | 43 | 2 |
| Plasma | `NGP_Plasma` | 70 | 3 |

That is a stress script, not play: one press every other tick with the slot refilled. The voice pool
(128) ran full without the limit on three of the four, so other sounds were dropped too.

### Held cues

A loop the original has cut is not started again while its emitter goes on: the request that held
it is finished. The port keeps the same latch for travel loops (until the projectile is gone, or
leaves hearing range and comes back), for the Leach loop and for a running list. Without it, four
rockets on a limit of three would cut each other's loops every tick.

A loop out of range is stopped and leaves the count, as the original's emitter edge stops it
(below); an unlimited one is still held at zero gain.

### The engine

- **The band voices never outlast their state.** `ShipTeam_UpdateEngineCrossfade` (`0x812cd154`) stops all
  four (`0x81261c3e`) before it starts the next pair, and the port does it on the same tick: in a scripted run the
  4.48 s pair ended on the tick of the release, the press and the box dropping out.
- **Letting go of the throttle starts a pair of its own.** The Dec pair is 4.52 s long and the box walks down
  the gears while the craft coasts ([gearbox.md](gearbox.md), "The state machine"), so the engine goes on
  after a release in the original too. In the scripted run it sounded for 2.02 s, until the next press cut it.
- **What is heard after a release, a press or a gear change is a one-shot**, which the bank leaves
  unlimited or allows 8 copies, so the original rings it out too: `xrelease` 1.09 s and `Ship_Gear`
  0.49 s after a release, `xpress_low` 2.67 s after a press, `Ship_Gear_up` 1.25 to 1.46 s after an
  up-shift.
- **The end of a boost has no sound of its own.** `NGP_Turbo` is one 4.46 s shot, started at
  `0x81272bd4` and `0x81272ee8`, whose handle is not kept for a stop. `INT_boostrecover` (2.47 s) is in the
  bank; no string in the executable contains `recover`, so no start by name was found.
- The crossfade's ordinary looping layers allow 8 copies, a full grid, so their limit never binds
  (`crates/raceplay/tests/cue_copies_2048_ground_truth.rs`). The Zone layers and the Zone pair allow 2
  and bind with a third Zone craft; see [crossfader.md](crossfader.md) and
  [gearbox.md](gearbox.md#the-zone-pair).
- `~Ignition_<team>` (`0x812cea76`, stopped above a speed of 5) and `~Postrace_<team>` (`0x812cec3e`) are not
  played by the port.

## A second bound on length

The original also ends a one-shot when its emitter leaves hearing range, and levels it every frame from where the
emitter is then. The port does the same: [emitter-range.md](emitter-range.md). The quietest copy is therefore judged on
its level now, as the original's victim search reads the volumes the game refreshes.

## The other titles

| Title | Routine | Difference |
| --- | --- | --- |
| Pulse PSP | `0x0898f6a4`, [sound.md](../psp-pulse-usa/sound.md#the-instance-limit) | yes |
| Pulse PS2 | `SCREAM.IRX` `.text` `0xa7f8`, asked by `0xa91c` | yes; also not asked when the caller passes no child flag |
| Pure | `0x08837124` (USA) | yes; copies that are stopping still count |
| HD / Fury | `0x00623a50`, [sound.md](../ps3-hdfury-eu/sound.md#the-instance-limit) | yes |
| Omega | none: Wwise | Wwise keeps a limit per object in the bank, which the port's reader does not decode |

**The difference on the four older builds:** the quietest copy is cut only when the new copy's volume
is **greater** than its. Two equally loud plays, such as a player's own burst, refuse the newcomer, unless the cue
may cut the oldest. The volume is the one the caller passed (0x400 is full), which the game refreshes as the
emitter moves.

- **Pulse PSP and PS2, Pure, HD: checked, applies, not wired.** The banks carry real limits and each
  executable reads them, with the rule above.
- **Omega: checked, differs.** No `SBlk` bank and no SCREAM library.

A 25 s race with Rockets, and one with the Leach Beam or the Missile, sounds byte for byte the same with and
without the port's limit on all five.

## What would raise this

A breakpoint on the cut at `0x8134d9f8` during a Cannon burst in Vita3K, or on `0x0898f7d0` returning 0 in
PPSSPP while a player fires Rockets.
