# An emitter's hearing range

How loud a placed sound is at a distance, when it follows its source, and when it ends because the source
left. `/2048/eboot-vita-2048-eu-v104.elf`, read statically (disassembly and decompile), 2026-12-16, and
compared with the same routine in four other executables. **Nothing here was captured live.**

| Address | Name | Reading | Confidence |
| --- | --- | --- | --- |
| `0x81263432` | `SoundManager_Update` | The per-frame walk over every emitter | 85 |
| `0x812610f8` | `SoundEmitter_Update` | Position, distance, closing speed, the in-range latch and its two edges | 88 |
| `0x81260fd4` | `SoundEmitter_ServiceRequests` | Ends, silences, restarts or refreshes each request | 88 |
| `0x81260bc4` | `SoundEmitter_ComputeVolumeAndAngle` | The level curve and the pan angle | 86 |
| `0x81261e9c` | `SoundInstance_UpdateSpatial` | Hands one request's level, angle, pitch and filter to SCREAM | 82 |
| `0x81261c3e` | `SoundInstance_Stop` | Stops a request's cue at once | 85 |
| `0x81260b22` | `SoundEmitter_Release` | `(emitter, mode)`: 0 leaves the requests ringing, 1 silences and frees | 84 |
| `0x81260820` | `SoundEmitter_StopAll` | Silences every request of one emitter | 80 |
| `0x81260924` | `SoundEmitter_Init` | Defaults: outer 200, inner 0 | 88 |
| `0x8126571a` | `AudioConfig_Load` | Reads `GlobalAudioConfig.xml`, the ranges among it | 85 |
| `0x812653f4` | `AudioConfig_InnerRange` | Row index to inner distance | 88 |
| `0x81265406` | `AudioConfig_OuterRange` | Row index to outer distance | 88 |

## One frame of an emitter

The emitter holds the range; a request (one posted cue) has none of its own.

| Offset | Field |
| --- | --- |
| `+0x00` | its requests |
| `+0x08` | position, copied each frame from the scene node at `+0x74` (matrix translation `+0x30`) when it has one |
| `+0x38`, `+0x3c` | distance to the listener, closing distance |
| `+0x40`, `+0x44` | outer and inner distance |
| `+0x7c` | flags: 1 out of range, 2 free it, 4 free it once it has no request |
| `+0x88`, `+0x89` | this frame's edges: came into range, left it |

`SoundManager_Update` calls `SoundEmitter_Update`, then `SoundEmitter_ServiceRequests`, for every emitter
(loop from `0x81263b1e`). So, every frame:

1. The distance is taken from where the emitter is **now**. In range and `distance >= outer` sets the latch
   and the left edge; out of range and `distance < outer` clears it and sets the entered edge.
2. On the left edge a **one-shot is stopped at once and removed** (`0x8134bdb8(handle, 0)`). Nothing is kept,
   so it cannot come back. A held cue (`~`) is silenced, kept, and started again **from its beginning** on the
   entered edge.
3. In range, a request whose cue has ended is removed, and any other gets its level, pan angle, doppler pitch,
   low-pass, send and cue variables again (`0x8134bde4`).

A one-shot posted while its emitter is out of range never starts
(`Sound_PostCue`, `0x812609a4`, [weapon-cue-sites.md](weapon-cue-sites.md)).

There is no fade of the game's own on leaving: at `outer` the level is already 0.

**This is state per frame, not a rate.** No step here multiplies by the frame time except the doppler and
low-pass glides, so the original's 30 frames a second only say how often the question is asked. The port asks it
on each of its 60 ticks: the level moves in steps half as large, and an ending lands up to one 30 Hz frame
(33 ms) earlier.

## The level

`SoundEmitter_ComputeVolumeAndAngle`:

```
a     = 1 - clamp((distance - inner) / (outer - inner), 0, 1)
level = table[(int)(clamp(volume * a, 0, 1) * 255)]
table[i] = (i / 255) ^ (1 / gamma)
```

The shipped `<Gamma>` is 1.0 for both the global table and the ships' own one (the compiled default is 1.7), so
the table is the identity and the fall is a straight line. The manager is constructed (`0x810040b8`) after the
file was read (`0x81003fce`), so the file's value is the one in force. The voice stage (`0x81356c4c`,
`0x8135ad0e`) applies the level linearly.

## Where the ranges come from

`GlobalAudioConfig.xml`, `<EmitterRadii>`, 34 rows of `inner` and `outer` by name. `AudioConfig_Load` writes them
over a compiled table at `0x81521af8` that holds 30/300 in every row. The port reads the file
(`oag_tables::audio_config::emitter_radii`).

The v1.04 package's file adds `ShipExplode2048PC` and moves `ShipExplodePC` from 300/600 to 75/400; the base
game's other rows are the same.

## Who uses which range

The call site writes the pair on the emitter, then posts. Confidence 85 where a row names its site.

| Cue | Emitter | Row (inner/outer) | Site |
| --- | --- | --- | --- |
| `ROCKET`, `~ROCKETTVL` | the rocket's own | `RocketFire` 25/300 | `0x81203e52` |
| `ROCKEXPLWALL`, `ROCKEXPLSHIP` | the same, where it ended | `RocketHit` 150/800 | `0x81206f6e` |
| `NGP_MissileFire`, `~NGP_MissileTravel` | the missile's own | `MissileFire` 25/300 | `0x811f5992` |
| the missile's explosion, `ROCKEXPLSHIP` and `ROCKEXPLWALL` | the same | `MissileHit` 150/900 | `0x811f9be6`, `0x811f9b4c`, `0x811f9c78`, wired ([destroyed-sound.md](destroyed-sound.md)) |
| `NGP_Plasma` (charge) | the bolt's own | the default, 0/200 | `0x811fcb40` |
| the bolt released | the same | `PlasmaFire` 25/300 | `0x811fcda6` |
| the bolt's wall hit, whose cue name no bank holds | the same | `PlasmaHit` 100/800 | `0x811fca44`, `0x811fd212` |
| `NGP_PlasmaHitShip` | the same | still `PlasmaFire`: the site writes no range | `0x811fe9b8` |
| the Cannon's wall and ship hits | one of their own | `CannonHit` 70/700 | `0x811e0b56` |
| `~QUAKETRAVEL` | the wave's | `QuakeTravel` 75/500 | `0x812929f4` |
| `~NGP_LEACHATTACH` | the beam's | `LeachFire` 25/300 | `0x811e955a` |
| `NGP_LEACHENERGY` | the beam's | `LeachLeaching` 50/600 | `0x811e9984` |
| `~SHURIKENTRAVEL`, `~REPULSORTRAVEL` | their own | `GenericLarge` 30/450 | `0x8120923a`, `0x8120308e` |
| `~MINERADAR` | the mine's | `MineProximity` 35/350 | `0x811f35d6` |
| `MINEEXPL` | the mine's, its radar silenced first | `MineHit` 800/800 | `0x811f37d4` |
| `BOMBLAUNCH` | the bomb's | the default, 0/200; `BombProximity` 120/280 follows | `0x811fb0be` |
| `LBARRIER_LAUN` | the barrier's | the default; `LightBarrierProximity` 55/400 follows | `0x811f08ca` |
| a rival's `EXPLBIG` | its own, on the hull | `ShipExplodeNPC` 300/700 | `0x811bc2bc`, wired ([destroyed-sound.md](destroyed-sound.md)) |

**On the craft's own emitter**, `ship+0x5580`, which takes `ShipEngine` (35/125) **every frame** at
`0x812cb4da`: the Cannon's fire (`0x811dda50`), `LEACH` and `LEACHFAIL` (`0x811e955a`, `0x811e97aa`), `REPULSOR`
(`0x8120308e`), `SHURIKEN` (`0x8120923a`), the magnetic pulse (`0x811e841c`), `QUAKELAUNCH`, `QUAKEHIT`,
`MINELAUNCH` (`0x811f3754`), `WEAPONPICKUP` (`0x811ccdf4`), `~SHIELD` (`0x811c6ca8`), `~SHIP_ONFIRE`
(`0x811c711e`), a rival's `.COLLISIONS` and `TURBO`. A rival's launch is therefore silent past **125 units**,
not 300. The gearbox's bands and shots are on a second emitter, `ship+0x7634`, with the same row.

**Eleven rows are authored and never asked for:** `QuakeLaunch`, `CannonFire`, `PlasmaCharge`, `BombLaunch`,
`DetBombProximity`, `LightBarrierLaunch`, `MineLaunch`, `Turbo`, `Shield`, `GenericSmall` and `GenericMedium`. Every
`bl` to `AudioConfig_OuterRange` in the executable was listed with the constant in `r0`: 36 calls, 23 rows
(confidence 85; a call through a pointer would not show). That agrees with those launches posting on the craft's
emitter or on one still at its default.

### Cues without an emitter

Posted straight to the manager (`0x81263db8`), so full level and centred: the local player's own contact cues
(`0x811c5c3a`, when `ship+0x58dc` is 0), the player's `TURBO`, speed-pad, flap and airbrake cues (`0x811b58cc`),
`ABSORB` (`0x811b59cc`, the local player's only), the player's own explosion (`0x811bc2bc`), the lock-on tone, the
HUD's wrong-way warning (`0x81156bd6`), the front end and the announcer.

### The player's own contacts (2026-12-17)

`FUN_811c5c3a` (confidence 85): every local-player branch (`ship+0x58dc == 0`) posts through `0x81263db8`,
`.COLLISIONS`, `.COLLISIONS_1`, `.COLLSHIELD`, `.GRIND` and `.GRINDSHIELD` alike. A rival's branch posts
`.COLLISIONS` (or `_1`) alone with `Sound_PostCue` on `ship+0x5580`, and a rival never grinds.

The player's post passes a fourth argument that is **not zero on every hit** (`0x811c5c74` to `0x811c5d0a`):
the contact vector at `ship+0x5f60` is turned into the listener's frame, and when its first component is
the largest of the three compared (elements 0, 1 and 3 of the result), `angle = (u32)(-90 * x)`, times
`0.35` unless the byte `ship+0x55e7` is set. `vcvt.u32` saturates a negative value to 0, so a hit on one
side turns the voice by up to 31 degrees (90 with the byte set) and a hit on the other leaves it centred.
`Sound_PlayByName` writes it beside the volume with flags `0xc` (confidence 75 that the word is the
angle: it sits where `SoundInstance_UpdateSpatial` writes its angle). **Not ported**: which way the
listener frame's first axis and the stored vector point is unread, so a turn could land on the wrong
side. The port plays every player contact centred.

**The player's hit volume reads as a whole number, and the port does not do this** (confidence 60: one
site, static, and a surprising reading). On the player's `.COLLISIONS` branch alone, `0x811c5e1a` is
`vcvt.u32.f32 s18,s18` (bytes `bc ee c9 9a`, the integer form, which truncates) and `0x811c5e20` converts it
back, before `s18` is passed as the volume at `0x811c5f0e` and `0x811c5f34`. The value there is
`min(impulse * 0.0357 + 0.2, 1)`, so as read it is `0` below an impulse of 22.4 and `1` from it: most of the
player's wall hits would be silent and the rest at full volume. A rival's post (`0x811c5f90`) and the grind
posts keep the fraction. Settling it needs a live read: a Vita3K breakpoint at `0x811c5f34` on a light wall
hit, reading `s0`. The port plays the fraction.

## When the emitter's owner is gone

- **Rocket, Missile, Plasma, Cannon hit:** the travel loop is stopped, the hit cue is posted, and the emitter is
  released with mode 0. Its requests, the launch shot among them, ring on from the last position and are still
  levelled and ended by the range.
- **Mine:** every request is silenced (`SoundEmitter_StopAll`) before `MINEEXPL`.
- **The craft's engine emitter** `+0x7634`: mode 1 in the destructors (`0x812c8294`, `0x812c838a`), silent at once.
- **The craft's main emitter** `+0x5580`: **unread.**

## In the port

The race load reads the disc's file; in `oag_sound::sfx`, `ranges.rs` takes the rows from its text and `shots.rs` follows each ringing one-shot per tick, moves it
and ends it. Which cue takes which row is title data (`oag_title::EmitterRanges`,
`crates/2048/src/race/emitter_ranges.rs`). 2048 and HD/Fury have it.

**The player's contacts are posted as the manager posts them** (`CueEmitter::CraftUnlessPlayer`,
2026-12-17): full level and centred; a rival's stay on its emitter. In
`the_players_own_contacts_are_centred_and_a_rivals_are_placed` (one medium wall hit at request volume 0.5)
the player's went from placed on the craft to equal in both channels and 1.42 times (+3.0 dB) a placed
one dead ahead inside the inner range. A 60 s 2048 race holding thrust (91 contact cues), offline mix:
RMS 0.1740 to 0.1781, limited frames 39,573 to 51,514, deepest limiter gain 0.642 both, nothing
clamped. The same script's Pulse PSP and HD mixes are byte-identical before and after.

A launch shot rides its projectile and stays where that ended. The one-shots keep following while the race is paused.

Level of one play every 100 ms from the disc's own banks (`crates/raceplay/tests/emitter_ranges_ground_truth.rs`):

| Play | Length before | Length after |
| --- | --- | --- |
| `ROCKET` and `~ROCKETTVL`, flying off at 140 units a second | 4223 ms | 2068 ms |
| The same at 1,000 units a second, so that the launch is what would ring on | 1733 ms | 309 ms |
| A rival's `QUAKELAUNCH`, driving off at 100 units a second | 1754 ms | 1053 ms |
| A rival's Cannon shot, driving off | 948 ms | 946 ms, quieter along the way |
| The last two with the rival staying 20 units away | 1754 and 948 ms | the same |

In the first row the length is the travel loop's: it was heard to 600 units, against the authored 300.

Not ported, each with the original's behaviour read:

- **Doppler, the low-pass and the send** that follow the distance.
- **Restart from the beginning** of a held loop or an engine band that comes back into range: the port holds it at
  level 0 and lets it run on.
- **The player's own contact angle** ("The player's own contacts" above).
- **The crossfade engine layers** keep the fitted line from HD ([audio-mix.md](../ps3-hdfury-eu/audio-mix.md)).
- The plasma's launch shot staying under `PlasmaFire` after a ship hit (the port
  moves it to `PlasmaHit` at either end).

## The other titles

Every SCREAM title has the same service routine: the in-range latch, a one-shot removed on the left edge, a held
cue silenced and kept.

| Title | Service routine | Ranges | State |
| --- | --- | --- | --- |
| Pulse PSP | `0x089394dc`, [positional-audio.md](../psp-pulse-usa/positional-audio.md) | one radius per call site, [emitter-range.md](../psp-pulse-usa/emitter-range.md) | **ported** |
| Pulse PS2 | `0x001fa868` (constructor `0x001fa4a0`, default outer 200; frame `0x001fb850`) | unread; the port gives it the PSP's | **ported**, ranges inherited |
| Pure | `0x08832014` (USA), called by `0x08830424` | one radius per call site, [emitter-range.md](../psp-pure-usa/emitter-range.md) | **ported** |
| HD / Fury | `0x002fcd70` | its own `<EmitterRadii>`, filed under a short name list, and two gammas: [../ps3-hdfury-eu/emitter-range.md](../ps3-hdfury-eu/emitter-range.md) | **ported** |
| Omega | unread: its sound goes through Wwise and the update was not traced | the same file and the same values as 2048 (`RocketFire`, `RocketHit`, `ShipEngine`, `ShipExplode*`, `Generic*`, gamma 1.0), read by `0x01738090` | data: checked, applies, not wired; update routine: not checkable here, its program was not open in Ghidra |

Confidence 85 for the four routines (decompiled, same field order and same branches). HD/Fury is ported since;
Pulse and Pure are ported; Omega is not.

## What would raise this

A breakpoint on `0x81261c3e` in Vita3K while a rocket flies off, with the emitter's `+0x38` and `+0x40` read there.
