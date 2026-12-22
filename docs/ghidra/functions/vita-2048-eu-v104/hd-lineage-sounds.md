# What a HD-lineage race plays in 2048

2026-12-22. `/2048/eboot-vita-2048-eu-v104.elf` and the game's own banks. A race of the HD or Fury
campaign is an **HD-lineage race** (`GameMode_IsHdLineage`, `0x81000930`: mode id below `0x17`;
[race-voices.md](race-voices.md), "HD-lineage races").

## No `GameMode` object

`GameMode_SetCurrent(0)` is called by the three functions that enter a campaign map (the 2048 map
`0x81124414`, the HD map at `0x8112461c`, the Fury map at `0x81124746`; call sites `0x8112453c`,
`0x8112467e`, `0x811247a8`), and the HD event launch (`0x810f8b90`) does not set one. `g_CurrentGameMode`
(`0x81965b58`) has no other writer. So a campaign race runs with a null `GameMode_Current`, and every post
that tests it takes the null arm (85, static; not read live).

## Banks

`SpeechManager`'s loader (`0x8121bce2`), null arm, by mode id:

| Mode | Ship bank | Weapons bank | Speech slot |
| --- | --- | --- | --- |
| Elimination (`8`, `0x14`) | `ShipHD.bnk` | `weapons.bnk` | `DLC1/speech_elim.bnk` |
| Zone Battle (`0xd`, `0x15`) | `ShipHD.bnk` | `DLC1/weapons_nitro.bnk` | `DLC1/speech_zbattle.bnk` |
| Detonator (`0xe`) | `ShipHD.bnk` | `DLC1/weapons_det.bnk` | `DLC1/speech_det.bnk` |
| Zone family | **`Ship_NGP_Zone.bnk`** | `weapons.bnk` | `DLC1/speech_zone.bnk` |
| any other | `ShipHD.bnk` | `weapons.bnk` | `speech.bnk` |

`speech_results.bnk` is loaded once for every race (`0x81262c5a`). The `DLC1` banks and
`speech_PreRaceChatter.bnk` are block version 4, so the version number does not say how the names are
stored: `speech_det.bnk` spells them, the others of this table hash them (`sblk::Bank::table_hashed`), and
a spelled read of a hashed one finds nothing.

## Announcer

| Port cue | The original posts | Bank | Conf | Port |
| --- | --- | --- | --- | --- |
| `PickupVoice(*)` | `NGP_PICKUP_*`, no lineage fork (`WeaponPickup_DrawPerson`, `0x8120d732`); no lineage speech bank holds one | speech slot | 85 | silent |
| `PassVoice`, `ElitePassVoice` | the 2048 summary (`0x810cf5fe`) needs a `GameMode`; HD's banks hold neither line | - | 80 | silent |
| `RaceVoice(Place1..8)` | the lineage results screen (`0x8111e31a`) posts a place only with no HD campaign node, and no speech bank of the mode holds a place line | - | 80 | silent |
| `RaceVoice(Complete)` | `RaceManager_Update` (`0x8117174a`, single-player arm): `RACE_COMPLETE` for Arcade, Free Play and Multiplayer Race, plus `TOURN_COMPLETE` on a tournament's last round; `SESS_COMPLETE` for Time Trial, Zone, Speed Lap, Elimination, Zone Battle and Detonator | `speech_results.bnk` | 85 | wired; `TOURN_COMPLETE` raised with the results, chosen |
| `PerfectLap`, `NewLapRecord`, `RaceVoice(FinalLap)` | `PERFECT_LAP`, `NEW_LAP_REC`, `FINAL_LAP` ([race-voices.md](race-voices.md)) | speech slot, `speech_results.bnk` | 80 | wired |
| `Ready`, `Go`, `StartBeat` | `ready`, `go`, `HBEAT`; never the 2048 event's `321_NGP`/`Go_NGP` ([countdown-voice.md](countdown-voice.md)) | speech slot | 80 | wired |
| `ShieldActive` | `shieldactive` for the local player (`0x811c6ca8`) | speech slot | 80 | wired |
| `Engaging` | `autopilot_eng` (`0x811ca19c`) | speech slot | 80 | wired |
| `Disengaging` | `disengaging`, gated on `GameMode_IsHdLineage` (`0x8120ed3e`) | speech slot | 80 | wired |
| `ContElim` | `cont_elim`, gated on lineage (`Hud_UpdateMessages`, `0x81150730`) | speech slot | 75 | wired |
| `EmpReady`, `EmpFull` | `EMPREADY`, `EMPFULL` (`FUN_8117e9c2`) | `DLC1/speech_det.bnk` | 80 | wired |
| Zone ladder | `zone_5` to `zone_100` off the table at `0x8151f980`, posted one zone late (`0x81186862`) | `DLC1/speech_zone.bnk` | 80 | wired |
| Zone class line | `MR_*` off the same table, at zones 1, 2, 3, 5, 7, 12, 16, 20, 27, 35, 42, 50, 60, 75, before the ladder's line | `DLC1/speech_zone.bnk` | 70 | wired by zone; 2048's `Z_*` class line is silent there, its tone kept |
| Medal line | `gold_med`, `silver_med`, `bronze_med` on the HD campaign's end-race photo screen (`0x8111bb6c`, gated on an HD campaign node) | `speech_results.bnk` | 75 | wired with the results page, chosen moment; not yet heard in a run |

Every lineage line goes through the speech manager, as the posts do (`SpeechManager_Post`,
[speech-queue.md](speech-queue.md)): the medal and `PERFECT_LAP` at priority 0, the rest at 1, the
countdown at 2.

## Weapons

`Sound_PostCue` sites fork on the lineage and post the legacy spelling into the weapons bank of the mode
([weapon-cue-sites.md](weapon-cue-sites.md)). Confidence 80 unless the row says otherwise.

| Port cue | The original posts | Port |
| --- | --- | --- |
| `Turbo` | `TURBO`, checked before the Zone arm, so a lineage Zone Turbo is `TURBO` too ([pad-sounds.md](pad-sounds.md), "Zone's Turbo posts") | wired |
| `Absorb`, `Shield`, `LockOn` | `ABSORB` (`0x811b59cc`), `~SHIELD`, `~ROCKLOCK` (`0x81151730`) | wired |
| `Autopilot` | `~AUTOPILOT` (`0x811ca5fe`) | wired |
| `Message` | `MESSAGE` (`0x81150730`), ungated | wired (75) |
| Rocket, missile, plasma, cannon, quake, leech, mine, repulsor and shuriken cues | their own names, `MISSILE`, `PLASMAHITWALL` and `MISSILEEXPWALL` included | wired |
| `CannonHeavy` | `CANNON`: the `NGP_CannonHeavy` spelling is the event arm | wired (75) |
| `MissileHitShip`, `MissileExpire` | the ungated missile endings post `ROCKEXPLSHIP` and `ROCKEXPLWALL` (`0x811f981a`) | wired |
| `ShurikenHit`, `RepulsorHit` | nothing | silent |
| `ShipDestroyed`, `ShipOnFire`, `ShipExplosion*` | `~SHIP_DESTROYED` (`0x811bc2bc`), `~SHIP_ONFIRE`, `EXPLBIG`, `EXPLBIG_PC` ([destroyed-sound.md](destroyed-sound.md)) | wired (75) |
| `MineExplosion`, `BombExplosion` | `MINEEXPL`, `BOMBEXPL` | `BOMBEXPL` wired (75); `MINEEXPL` open |
| `PadRefused` | `NGP_DenyWeapon`, ungated, into a bank without it (`0x811963c6`) | silent (85) |
| `SpeedupPad` | `SPEEDUPPAD`; in the Zone family `ZONE_Pads` out of the ship bank (`0x8127296a`) | wired |
| `SpeedupPadTeam`, `SpeedupPadProto` | nothing: the team layer is the 2048 arm | silent |
| `WeaponPadActivate` | `WEAPONPICKUP` alone (`WeaponPads_TestCraft`, `0x8121f860`) | wired |
| `WeaponPadOffensive`, `WeaponPadDefensive` | nothing | silent |
| `WeaponPickup` (Detonator speed pad) | `WEAPONPICKUP` (`0x8120e9bc`) | wired (75) |

## Ship

| Port cue | The original plays | Bank | Conf | Port |
| --- | --- | --- | --- | --- |
| Engine layers (`xfship_<team>.xfx`) | `Ship_UpdateEngineCrossfade` (`0x811cb9ac`), HD's four-channel law | `ShipHD.bnk`; Zone `Ship_NGP_Zone.bnk` | 85 | wired |
| `FlapLeft`, `FlapRight` | `flaps_l`, `flaps_r` (same function) | `ShipHD.bnk` | 80 | wired |
| `Collision`, `Grind` and shield pair | the dotted cues (`0x811c5c3a`) | ship bank | 85 | wired |
| `Magstrip` | `~magstrip01` (`Ship_StartMagstripSound`, `0x811a8064`) | ship bank | 75 | wired |

Before this, the port resolved an HD craft's layers in `Ship_NGP.bnk`: every `xfship_<team>.xfx` of the
HD teams found none of its cues there, so those craft had **no engine sound**. All twelve resolve in
`shipHD.bnk`.

## An HD craft outside the campaigns

A Racebox or network race on 2048 may hold HD craft beside 2048 ones. The original starts no such race,
so the rule is **chosen**: each craft's engine layers come out of its own family's ship bank, the
`xfship_<team>.xfx` of an HD craft resolved in `shipHD.bnk` and a 2048 craft's in `Ship_NGP.bnk`
(`oag_title::Crossfade::hd_ship`). Everything else of such a race stays 2048's. The HD bank is read only
when the grid holds an HD craft, and a Zone race needs none, `Ship_NGP_Zone.bnk` resolving both. Before,
an HD craft's layers found 0 cues and it had no engine sound.

**Omega: checked, differs.** No craft of either family has an engine sound there: Omega's engine cues are
a Wwise set that is not read (`~ENGINE` is `Unplayed` in `oag_omega::race::WWISE_CUES`).

## Open

- `gold_med_shrt` and its pair on a speed lap (`0x811c2ad6`, gated on an HD campaign node): the port
  raises none of them on 2048, whose HUD gets no campaign lap targets.
- `ZONE_Wave`/`ZONE_Pulse` in a lineage Zone race (kept as 2048's).
- `MINEEXPL`: cue of `weapons.bnk` whose list runs only opcodes `0x1b` and `0x05`, which the reader does
  not play, so a mine's blast stays silent (as it was).

## Omega

**Checked, differs.** v1.07 spells none of `PERFECT_LAP`, `NEW_LAP_REC` or `FINAL_LAP`, its speech and
effects are Wwise, and its weapon sites post the `NGP_` spelling in every mode
([weapon-cue-sites.md](weapon-cue-sites.md)). Nothing here is wired for Omega.
