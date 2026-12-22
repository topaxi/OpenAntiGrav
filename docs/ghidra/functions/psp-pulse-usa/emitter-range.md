# How far a race cue is heard, and what becomes of it

`/pulse/BOOT-psp-pulse-usa.BIN`. The level law and the emitter record are on
[positional-audio.md](positional-audio.md); this page is what each race cue is posted on, how
far that emitter reaches, and what a playing sound does when it leaves.

## A playing sound follows its emitter and ends out of range

`SoundManager_Update` (`0x0893a2b0`) runs `SoundEmitter_Update` (`0x08939720`) on every emitter,
which re-reads the emitter's position and latches "out of range" with its two edges, then
`SoundEmitter_ServiceRequests` (`0x089394dc`). For each request of the emitter (confidence 90,
disassembly):

| Emitter this frame | One-shot | Held (`~`) |
| --- | --- | --- |
| came into range (`+0x68`) | marked to start | started again |
| left range (`+0x69`) | stopped, request freed | handle stopped, request kept |
| out of range since earlier | skipped | skipped |
| in range, still playing | level and pan refreshed | level and pan refreshed |
| in range, finished | request freed | restarted |

So a one-shot is refreshed every frame while it plays and ends for good the frame its source is
out of range. `Sound_Play` (`0x089392b0`) refuses to start one on an emitter already latched
unless its force argument is set.

## The radius of each call site

A site writes the outer distance to the emitter's `+0x38`; `SoundEmitter_Init` (`0x089391c4`)
leaves 200. The level is full within a fifth of it
([positional-audio.md](positional-audio.md), "The level law"). No file authors any of it.

**The craft's own emitter** is `craft+0x50`, built in `Craft_Construct_q` (`0x08840c74`); no
write to its radius was found among the `+0x38` stores, so it stays 200 (confidence 75).

| Cue | Posted on | Radius | Site | Confidence |
| --- | --- | --- | --- | --- |
| `MISSILE` | craft | 200 | `Missile_Init` | 85 |
| `MINELAUNCH` | craft | 200 | `Mine_Init` | 85 |
| `BOMBLAUNCH` | craft | 200 | `0x08863188` | 80 |
| `CANNON` | craft | 200 | `Cannon_Init` | 85 |
| `QUAKELAUNCH`, `ROCKET` | craft | 200 | `Ship_FireHeldWeapon` (`0x08844ae8`), the player's craft only (`craft+0x368 == 0`) | 80 |
| `PLASMA` | the firing craft | 200 | `Plasma_Init` | 80 |
| `LEACH`, `LEACHFAIL` | craft | 200 | `LeachBeam_InitLocked`, `_InitUnlocked` | 80 |
| `SHURIKEN` | craft | 200 | `Shuriken_Init` | 80 |
| `REPULSOR` | craft | 200 | `0x08875210` | 75 |
| `~SHIELD`, `ABSORB` | craft | 200 | `Shield_Activate`, `Ship_PlayAbsorbFeedback` | 85 |
| `QUAKEHIT` | craft | 200 | `0x088418e0` | 75 |
| `EXPLBIG` | craft, a rival's (the player posts `EXPLBIG_PC` to the manager) | 200 | `0x088407b0` | 75 |
| `EXPLSMALL` | craft, a rival's (the player's goes to the manager) | 200 | `0x0883e064` | 75 |
| `SPEEDUPPAD`, `TURBO` | a rival's craft; the player's goes to the manager (`Sound_PlayNamedInSlot`, `0x0893a768`) | 200 | `0x08904f74`, `0x08904fd4`, `0x08905090` | 85 |
| `.COLLISIONS` | craft, the player's too | 200 | `ShipCollisionFx_Trigger` (`0x089246b4`) | 90 |
| `~ROCKETTVL`, `ROCKEXPLWALL`, `ROCKEXPLSHIP` | the rocket's own | 600 | `Rocket_Init`, `RocketPool_Update` | 85 |
| `~MISSILETVL`, `MISSILEEXPWALL`, `MISSILEEXPSHIP`, `SHURIKENEXPL` | the missile's own | 600 | `Missile_Init`, `MissilePool_Update` | 85 |
| `~PLASMATVL`, `PLASMAHITSHIP`, `PLASMAHITWALL` | the bolt's own | 600 | `Plasma_Launch`, `Plasma_SweepCraftHit`, `Plasmas_Update` | 85 |
| `CANNONEXPLSHIP`, `CANNONEXPLWALL` | the round's own | 300 | `CannonPool_Update` | 80 |
| `~MINERADAR`, `MINEEXPL` | the mine's own | 300 | `Mine_Init`, `Mine_SpawnExplosion` | 80 |
| `~BOMBRADAR` | the bomb's own | 150 | `0x08863188` | 75 |
| `BOMBEXPL` | the bomb's own | 600 | `Bomb_Detonate` | 80 |
| `REPULSORHIT` | its own | 300 | `0x0886d254` | 70 |
| `~REPULSORTRAVEL` | its own | 600 | `0x08875210` | 70 |
| `~LEACHATTACH` | the beam's own | 600 | `LeachBeam_InitLocked` | 85 |
| `LEACHENERGY` | its own | 300 | `LeachBeam_Advance` | 85 |
| `~SHURIKENTRAVEL`, `SHURIKENHIT` | the blade's own | 300 | `Shuriken_Init`, `Shuriken_Bounce` | 85 |
| `~QUAKETRAVEL` | the wave's own | 600 | `Quake_Update` | 85 |
| `~ENGINE` | the flare's own | 50 | `ExhaustFlare_Init` | 85 |

**Unsettled: `WEAPONPICKUP`.** No `Sound_Play` site was found for it; it keeps the port's radius.

## The destroyed craft's cues

`Ship_SpawnExplosionSmall` (`0x0883e064`, state 5) and `Ship_SpawnExplosionBig` (`0x088407b0`, state 6, 1.5 s
later) both split on `craft+0x368`. Decompiled 2026-12-22, confidence 85:

| Craft | State 5 | State 6 |
| --- | --- | --- |
| a rival (`+0x368 != 0`) | `Sound_Play(1.0, craft+0x50, ship bank, "EXPLSMALL")` | the same with `"EXPLBIG"` |
| the player (`== 0`) | `Sound_PlayNamedInSlot(.., ship bank, "EXPLSMALL_PC", 0x400)`, dry | `"EXPLBIG_PC"`, dry; in Zone (`g_game_mode == 6`, no debug override) also `"SHIP_DEST"` out of `speech_results.bnk` (`DAT_08ac1e00`, [menu-sounds.md](menu-sounds.md)) |

The bank slot `DAT_08ac1df4` is `ship.bnk`, which carries all four names, or `ship_zone.bnk` in Zone, which
carries `EXPLSMALL` and `EXPLBIG` but **no `_PC` name**, so the player's blasts are silent there and only
`SHIP_DEST` is heard (confidence 80: the bank census is read, that the original's lookup fails in silence is not
watched).

**A rival's two cues do start** (live, 2026-12-22, PPSSPP 1.20.4, Pulse USA, two runs on
`race-talons-venom-alongside`, confidence 90). `Ship_SetState(rival, 4)` injected at a `Ship_UpdateCraft` stop
(as `scripts/psp-wreck-capture.py` does), then the rival's emitter (`entity+0x50`) and its request list (`+0x58`,
next at `+0x2c`) read at every stop: `EXPLSMALL` from stop 30 and `EXPLBIG` from stop 120, each with request
flags `0` (the pending-start bit cleared) and a non-zero handle at `+0x14`, the emitter in range (`+0x5c` = 0,
`+0x4d` = 0, distance 40 to 115). An earlier breakpoint run saw neither start
([zone-rest.md](zone-rest.md)); its cause is not established.

## In the port

`crates/pulse/src/emitter_ranges.rs` is the table, read through `oag_title::EmitterRanges` with
no config file and the manager's gamma, 1.7. The PS2 edition takes the same (the port shares one
Title; its frame routine is `0x001fb850`, ranges unread). Kept as the port had them:

- `REPULSORHIT` rides the struck craft: the port raises it with no point of its own.
- `ROCKET` and `QUAKELAUNCH` are posted for every craft, where the original posts them for the
  player's alone.
- `~BOMBRADAR`, `~MINERADAR`, `~REPULSORTRAVEL` and `BOMBLAUNCH` are not cues here.
- `EXPLBIG`, `EXPLSMALL` and the player's `_PC` names load out of the ship bank; see below.

A held loop takes these radii too: it stops out of range and starts again on the way back, and that
restart is subject to its copy limit. No Pulse or Pure test covers it. No new function names came out of
this reading; the sites named above are in `names.tsv` and the rest are cited by address.

`crates/raceplay/tests/emitter_ranges_ground_truth.rs` holds the one-shot law on the disc's banks.
