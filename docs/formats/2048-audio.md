# 2048's circuit sound banks and trackside ambience

Wipeout 2048 (Vita) keeps its sound banks as `SBlk` **version 5**
([2048-xfx.md](2048-xfx.md) has the container and the FNV-1 name rule). This
page is what a circuit's authored `sound` nodes need to find a cue in one, and
what the disc ships for them. The location rule is read off the executable's own
loader ([`TrackStartup_Read`](../ghidra/functions/vita-2048-eu-v104/track-startup-sound-bank.md),
confidence 85); the rest is a census of
`data/extracted/vita/PCSF00007/base/PSP2/data.psarc` and the ground truths named
below.

## Where a circuit's banks are

| Claim | Evidence |
| --- | --- |
| A circuit's own bank is `data/audio/sound/<LoadSoundBank filename>`, or, when that file does not exist, `data/audio/DLC1/<filename>`. **Never beside the track.** | `TrackStartup_Read` formats those two paths and has no other (confidence 85, the existence test inferred). `env_altima.bnk` reads under `sound`; the twelve downloadable circuits' beside-the-track copies are dead data. |
| Four downloadable circuits (`Vineta_K`, `Anulpha_Pass`, `Chenghou_Project`, `Moa_Therma`) name a bank that also ships under `sound`, so the base copy wins; the other eight read `DLC1`. | `the_downloadable_circuits_read_sound_first_then_dlc1_never_beside_the_track`. |
| Two shared banks hold the other labels a node spells: `crowd_NGP.bnk` (label `crowd`) and `generaltrack.bnk` (`gentrak`, **0 cues on 2048**). | The executable names both literals; Altima's `crowd~crowd` nodes resolve in the first. |
| HD keeps resolving beside the track. | [hd-audio.md](hd-audio.md): every HD circuit. |

This is `oag_title::TrackBanks` (`shared`, `circuit`, `origin`) on
`oag_title::SoundBanks::track`; `circuit` is `CircuitBanks::BesideTrack`
(Pulse, Pure, HD) or `CircuitBanks::Directories` (2048:
`Data\audio\sound`, `Data\audio\DLC1`; Omega: `Data\audio\sound`). Pulse and
Pure carry `generaltrack.bnk` as a one-element list, HD five banks, Omega none.

## The name rule, proven on every bank that parses

A node spells its cue (`~neoon_small`, `~startline`) and a v5 bank keys its
table by `name_hash`. The name block carries 16-byte records from `+0x10`
(`{u32 name offset, u32 hash, u16 bucket, u16 next, u16 cue, u16}`) and a string pool
at the offset `+0x0c` gives, so a bank **spells** most of its names beside the
hashes: `Bank::hashed_names`. Across **33 hashed banks of the base `data.psarc` (the DLC and patch archives were not censused) and 1,603 spelled
names every name hashes to its own record's hash**
(`sblk_v5_hashed_names_ground_truth`), which takes the rule from "32 names" to
exhaustive. Confidence 98.

**Correction, 2026-11-02 (lane `countdown-voice`, confidence 90).** The u16 after the hash is the
hash **bucket** (`hash % cue_count`), not the cue; the cue is the u16 at record `+0xc`, which is what the
original's lookup returns (`FUN_813529f2`, [countdown-voice.md](../ghidra/functions/vita-2048-eu-v104/countdown-voice.md)).
The "every name hashes to its own record's hash" check above is true and says nothing about the cue; the
reader returned the bucket until this date, so every hashed lookup (the crossfade engine, the circuits'
emitters, the countdown) landed on a wrong cue for nearly every name. In `speech.bnk` the thirty names take
thirty distinct `+0xc` cues (pinned by `a_name_resolves_to_its_own_cue_not_its_hash_bucket`).

Consumers checked: the only readers of the record are `Bank::cue_by_hash` and `Bank::hashed_names`
(`cue_named_or_hashed`: the crossfade engine, `layers::timelines`, `load_track_cue`, the circuit emitters);
all moved with the fix. Ground truth that moved: `track_audio_2048_ground_truth::the_downloadable_circuits_read_sound_first_then_dlc1_never_beside_the_track`
re-pinned (emitters playing a sound, e.g. Metropia 4 of 13 to 13 of 13, Sebenco_Climb 9 to 37, Anulpha_Pass 18 to 45), because
the new value is the original's `+0xc` cue; no golden hash changed. HD and Omega: *checked, differs* - their `SBlk`
banks are version 3 (`is_hashed` false, spelled names) and Omega's are Wwise, so neither reads this record.

The track path alone uses the hashed lookup (`load_track_cue`,
`Bank::cue_named_or_hashed`); the race's own cues keep `Bank::cue_named`, whose
2048 triggers are unchecked (the 2026-10-05 trap: a hashed lookup everywhere
played a perfect-lap announcement mid-lap).

## `env_altima.bnk` and the others: a stale size field, not a section

`sblk::Bank::parse` refused eight `env_*` banks ("the section table does not
span the blob exactly"): `env_altima`, `env_arena`, `env_bridge`,
`env_cathedral`, `env_sol`, `env_square`, `env_subway`, `env_tower`. The
section table's waveform size and the descriptor's `+0x28`/`+0x2c` **agree with
each other and exceed the bytes behind them** (Altima: `0x26c020` declared,
`0x172860` shipped). It is a size field and not a missing section: every
waveform each bank binds ends inside what is shipped, **the last at the file's
end**, in all eight, and the six that share a template (`env_altima`,
`env_arena`, `env_bridge`, `env_cathedral`, `env_subway`, `env_tower`) carry the
same waveform bytes as `env_park.bnk`, which parses (121 bytes differ, all in
the descriptor). `Bank::parse` now reads the section as the file holds it and
keeps the claim in `Bank::declared_waveform_len`; a short file whose
waveforms reach past its end is still refused. Confidence 90.

## Version 4 banks with a hashed name table

2048's `data/audio/DLC1/speech_zone.bnk` and `speech_elim.bnk` carry block version `4`, not the `5`
[`Bank::is_hashed`](../../crates/formats/src/sblk/cue.rs) reads, and the same hashed name table: every
spelled name hashes to its own record's hash, 43 of 43 and 31 of 31 (90). Read as version 3 spelled
tables they give no name at all. A loader that knows a bank is one sets `Bank::table_hashed`; only the
campaign lap lines do ([race-voices.md](../ghidra/functions/vita-2048-eu-v104/race-voices.md),
"HD-lineage races"). The other version-4 banks of the package, the circuits' `DLC1` banks among them,
were not censused and keep the spelled reading (open).

## `speech_*_NGP`: a pool of stream names, not ADPCM

`Speech_NGP.bnk`, `speech_fe_NGP.bnk` and `speech_zone_NGP.bnk` declare a
waveform length (1,566, 915 and 1,242,097 bytes) that is no multiple of a
16-byte block, and **it is not a framing variant**: the waveform area holds a
pool of NUL-terminated ATRAC9 stream file names (`WOVO_FE_01.at9`, 61 of them in
`speech_fe_NGP`, 83 in `Speech_NGP`, 52 in `speech_zone_NGP`) after a zero
prefix. The speech is streamed from
`data/audio/sound/streams/atrac/<language>/<name>.at9`, and `WOVO_FE_01.at9`
exists there (24,676 bytes). `speech_zone_NGP` also carries 1.2 MB of 16-bit
PCM after its names: the waveforms of its own `ready`, `go` and `HBEAT`, keyed
by the ordinary key-on (`0x01`) with the descriptor's `0x80` flag, beside the
`0x2d` stream key-ons. So `Bank::parse` refuses
them with `Error::StreamNames { size, names }` instead of
`PartialAdpcmBlock`, naming the cause, and no ADPCM decoder is ever pointed at a
name pool (that would play noise). Pinned by
`sblk_v5_hashed_names_ground_truth::a_speech_bank_refuses_as_a_pool_of_stream_names`.

## Streamed speech (2026-12-18)

`Bank::parse_streams` reads these banks: their lines key on opcode `0x2d` (`sblk::STREAM_KEY_ON`), whose
descriptor's `+0x10` is the offset of the file's name in the pool (every key-on of the three banks), and the
files decode with `oag_music::at9`. The pickup announcer plays from them, in the player's team voice and language:
[pickup-voice.md](../ghidra/functions/vita-2048-eu-v104/pickup-voice.md), which also lists the lines not wired
(pass and elite on the race summary, the unlock lines no code names).

## How many of a circuit's emitters resolve

`track_audio_2048_ground_truth` (`#[ignore]`d, `just test-data`) pins every
base-package circuit:

| Circuit | Emitters | Resolve | Unresolved |
| --- | --- | --- | --- |
| altima | 41 | 40 | `env_alt~boat` |
| arena | 3 | 3 | |
| bridge | 4 | 4 | |
| cathedral | 12 | 12 | |
| mall | 5 | 3 | `env_mal~startline` x2 |
| park | 2 | 2 | |
| sol | 57 | 57 | |
| square | 45 | 0 | `env_squ~neoon_small` x44, `crowd~crowdf` |
| subway | 9 | 9 | |
| tower | 48 | 44 | `env_tow~NGP_Tannoy_1`, `_3` (x2), `_4` |

Every unresolved reference is the disc's own dangling one, found by listing the
named bank's spelled names rather than by a failed lookup: Altima's bank holds
exactly `~advert_fem_l01 ~advert_mle_r01 ~startline ~Heli_2 ~Heli_1
~neoon_small ~CITY ~neon_big ~INTERNAL ~wind_high`, no boat. `mall`'s manifest
loads `env_tower.bnk` (label `env_tow`) while its nodes spell `env_mal`, a bank
that ships nowhere. The Tannoy cues exist, in `Speech_NGP_Grid.bnk`, but the
nodes name `env_tow`; resolving them there would be inventing a join. All are reported once per circuit as one WARN summary line, "N cue(s) the circuit names and its banks do not author", and per cue at debug.

## The twelve downloadable circuits

Read the way the executable does (`sound` first, then `DLC1`, never beside the
track), the twelve resolve **212 of 468** emitters, where the beside-the-track
v3 copies gave 49 (those parse as v3 banks with no name table). Pinned by
`the_downloadable_circuits_read_sound_first_then_dlc1_never_beside_the_track`:

| Circuit | Emitters | Resolve | Bank read from |
| --- | --- | --- | --- |
| Metropia | 13 | 4 | `DLC1` |
| Sebenco_Climb | 37 | 9 | `DLC1` |
| Sol_2 | 20 | 10 | `DLC1` |
| Ubermall | 131 | 29 | `DLC1` (101 `voppler~voppler` dangle: 2048 has no `voppler.bnk`) |
| amphiseum | 25 | 23 | `DLC1` |
| modesto_heights | 23 | 19 | `DLC1` |
| talons_junction | 57 | 54 | `DLC1` |
| tech_de_ra | 32 | 29 | `DLC1` |
| Vineta_K | 7 | 7 | `sound` (the `.vex` of `dlc1.psarc`; see below) |
| Anulpha_Pass | 52 | 18 | `sound` |
| Chenghou_Project | 13 | 12 | `sound` |
| Moa_Therma | 17 | 5 | `sound` |

The emitters of the four circuits the base also ships come from the package's `.vex`
([archive-mount.md](../ghidra/functions/vita-2048-eu-v104/archive-mount.md), "A DLC pack's circuits shadow the
base"). Vineta K's base copy holds 48 that spell the Pulse-era `VINETTA` and `GENTRAK` and resolve none. The
other rows' resolved counts and the total were counted before the hashed lookup returned the record's cue; the
test holds the current ones.

Most of the gap to 100% is cues with **no command at all**: six of the 63 cues in
each `DLC1` 63-cue bank (`~neoon_small`, `~eleccarrier`, `~ind_factory_1`, ...)
author nothing: the raw cue record of every one is the same, `first_command` `0x1fffffff` (the no-command sentinel, `raw` `0xfffffff8`), `commands` 0, `flags` 0, volume 120, where Altima's playing `~neoon_small` is `first_command` 21, `commands` 2, `flags` 9. So `~neoon_small` is silent on Metropia, Sebenco and Sol 2 where
Altima's own `~neoon_small` plays. They are reported as an *empty cue* at debug,
alongside the no-op and register-write control cues, and are not counted
dangling. Cues with opcodes `0x05 0x15 0x1a 0x16` (`~advert_fem_r01`) bind no
waveform and stay at WARN: a genuine decode gap, not by design.

Heard, not only resolved: a 40 s Altima autopilot lap rendered to WAV through
the real mixer, once with its emitters and once with them dropped
(`altima-ambience.wav`, scratch). The 861 ticks with no emitter in range or in
the ten before it are byte-identical in both, and 1,506 of the 1,539 ticks near
one differ, up to the mix's full peak; the mix clips 0 samples with or without the emitters.

## Weapon cues: `Weapons_NGP.bnk`, by its own names

The race's weapon cues play from `data/audio/sound/Weapons_NGP.bnk` (`SBlk` version 5, 100 cues, every
name spelled in the bank and found by hash), not from HD's `weapons.bnk` (which the original loads only for a named mode, a path its own front end never starts), which this archive also
carries and which earlier builds of this port read as a stand-in. The table is
`oag_2048::race::SOUND_BANKS.hashed_cues` (`oag_title::HashedCues`, one row per cue of this port: the
bank's name, or a named silence); a weapon cue the table does not list is silent, never read from
another bank.

| Cue (Pulse's spelling) | 2048's name in the bank |
| --- | --- |
| `PLASMA`, `~PLASMATVL`, `PLASMAHITSHIP` | `NGP_Plasma`, `~NGP_Plasmatvl`, `NGP_PlasmaHitShip` |
| `MISSILE`, `~MISSILETVL`, `~ROCKLOCK` | `NGP_MissileFire`, `~NGP_MissileTravel`, `~NGP_MissileLock` |
| `CANNON`, the gift Cannon | `NGP_Cannonfire`, `NGP_CannonHeavy` |
| `LEACH`, `LEACHFAIL`, `~LEACHATTACH`, `LEACHENERGY` | `NGP_LEACH`, `NGP_LEACHFAIL`, `~NGP_LEACHATTACH`, `NGP_LEACHENERGY` |
| `ABSORB`, `TURBO`, `NGP_DenyWeapon` | `NGP_Absorb`, `NGP_Turbo`, `NGP_DenyWeapon` |
| `ROCKET`, `~ROCKETTVL`, `ROCKEXPLWALL`, `ROCKEXPLSHIP`, `CANNONEXPLWALL`, `CANNONEXPLSHIP`, `QUAKE*`, `SHURIKEN`, `~SHURIKENTRAVEL`, `REPULSOR`, `MINELAUNCH`, `~SHIELD` | the same spelling, kept in the NGP bank |

In Zone `TURBO` posts `ZONE_Pads` and `ZONE_Land` out of `Ship_NGP_Zone.bnk` in place of `NGP_Turbo`
([pad-sounds.md](../ghidra/functions/vita-2048-eu-v104/pad-sounds.md), "Zone's Turbo posts").

Silent, each with its reason in the load report (`sfx: <cue> not played: ...`): `PLASMAHITWALL` (the
executable's literal is `NGP_PlasmaHitWall ` **with a trailing space**, which hashes to no cue of the
bank; whether its call site is reached is unread, so the wall hit is silent rather than spelled right
for the original), `MISSILEEXPWALL` (the executable names it, the bank has no such cue),
`MISSILEEXPSHIP` (in neither), `SHURIKENEXPL`, `SHURIKENHIT`, `REPULSORHIT` (Omega's executable never
posts them). Before this change none of the weapon cues loaded on 2048 (each read spelled names from
a bank that hashed lookups never reach); now 29 do and 6 are named silent, measured by
`sfx_2048_weapon_cues_ground_truth.rs`.

**Evidence level.** Each name is a cue of the bank and a string of the 2048 executable's pool, in the
weapon's own block (`Backend/Weapons/Plasma.cpp` is followed by `~PLASMATVL`, `PLASMAHITWALL`, `PLASMA`,
`~NGP_Plasmatvl`, `NGP_PlasmaHitWall `, `NGP_Plasma`). 2048's own call sites are now read
([weapon-cue-sites.md](../ghidra/functions/vita-2048-eu-v104/weapon-cue-sites.md), 2026-12-12, 80-85):
every weapon site posts the `NGP_` spelling for a CRC-id event (the race's bank `Weapons_NGP.bnk`) and the
legacy spelling for a named mode (mode id below `0x17`), and the names are hashed raw. So for an event the
the silences are right (and the Missile's craft hit and fuse play `ROCKEXPLSHIP` and `ROCKEXPLWALL` since 2026-12-16, [destroyed-sound.md](../ghidra/functions/vita-2048-eu-v104/destroyed-sound.md)): the plasma wall hit posts `NGP_PlasmaHitWall ` **with the space**, which no cue
has, `MISSILEEXPWALL` posts but the bank has no such cue, and `MISSILEEXPSHIP`, `SHURIKENEXPL`,
`SHURIKENHIT` and `REPULSORHIT` are posted by no code. **A named mode (mode id below `0x17`) posts the legacy names instead, off `weapons.bnk` or `Weapons_NGP.bnk`**, which the table does not model. 2048 ships no race box and no named-mode card (`2048-frontend.md`, "Two tiles the disc does not author"), so no race its own front end starts is a named mode: the table is exact for every race the original can start. The race box is this port's own and uses the event path (inherited, not measured). A cue whose list keys several voices plays them all ("Weapon cues' voices", below); the eight whose walk is incomplete play one waveform. `NGP_CannonHeavy` is the gift Cannon's shot (`gift-cannon.md`, "Presentation"): a
gifted craft raises `Cue::CannonHeavy`, and a title that loads none plays `Cue::Cannon`'s sound.

Not moved: `ship` stays at `shipHD.bnk` (`Ship_NGP.bnk` holds no `.COLLISIONS`; the contact cues play from `shipHD.bnk`, "Contact cues"), `speech` stays at `speech.bnk` (`Speech_NGP.bnk` does not parse), and the HUD-bank cues
`MESSAGE`, `~BLOWUP`, `~AUTOPILOT` and the mine and bomb explosions stay
unwired (their triggers are unread). The speed pad plays `Pad_General` and the player's `Pad_<team>`
(`ZONE_Pads` in Zone), and a weapon pad `ActivateWPad` with `WPickup_1` or `WPickup_2`, for the
player's craft alone since 2026-12-18 ([pad-sounds.md](../ghidra/functions/vita-2048-eu-v104/pad-sounds.md)). The craft's destruction is wired since 2026-12-16 (`EXPLBIG_PC`, `EXPLBIG`,
`~SHIP_ONFIRE`; `~NGP_ShipDeath` is in no bank), [destroyed-sound.md](../ghidra/functions/vita-2048-eu-v104/destroyed-sound.md); `~BLOWUP` is named by no code.

**Checked against Omega: ported for the names, differs in three rows.** Omega posts the same strings
(`NGP_Plasma`, `NGP_MissileFire`, `NGP_Cannonfire`, `NGP_LEACH*`, `NGP_Absorb`, `NGP_Turbo`, `ROCKET`,
`ROCKEXPL*`, `QUAKE*`, `REPULSOR`, `SHURIKEN`) and this table is its table with the bank's own names.
It differs for `NGP_PlasmaHitWall` (Omega's literal is clean; 2048's has the space), for
`MISSILEEXPWALL` (Omega posts it as an event; 2048's bank has no such cue) and for `~BLOWUP` (Omega
posts `_NGP_ShipDeath`, which the 2048 bank lacks). `NGP_CannonHeavy` is **ported** on
Omega: this loader reads no sound from its every-emitter event and does from the player's `_PC`
event (`gift-cannon.md`, "The HUD", Omega paragraph).

## 16-bit PCM waveforms are little-endian (2026-12-13)

A descriptor whose `mode` sets `0x80` binds 16-bit PCM behind a 16-byte header, not PS-ADPCM
([psp-audio.md](psp-audio.md), HD's second codec, which is big-endian). **2048's banks hold the samples
in the bank's own order, little-endian.** Confidence 95: the header word at bytes 4..8 reads as the
sample count only little-endian (`a0 90 02 00` = 168,096, the frame count of `~NGP_MissileTravel`), and
every span decodes to white noise big-endian and to a recorded sound little-endian. Levels (RMS of
32,768; uniform noise is 18,919):

| Bank | Cues | Big-endian (the fault) | Little-endian |
| --- | --- | --- | --- |
| `Weapons_NGP.bnk` | `~NGP_MissileTravel` (2 spans) | 18,953 / 18,903, 259 / 260 full-scale samples | 3,935 / 3,797, none |
| `Weapons_NGP.bnk` | `NGP_MissileFire` (2 spans) | 18,814 / 18,843, 157 / 185 | 6,977 / 7,017, 252 / 263 (the disc's own) |
| `Weapons_NGP.bnk` | `NGP_EarRing` (2 spans) | 18,886 | 8,252 |
| `speech.bnk` | `go`, `NEW_LAP_REC`, `HBEAT` | 16,176 to 18,937 | 2,437 to 8,737 |
| `shipHD.bnk` | `RESET`, `FLIP`, `~n9`, `~n10` | 18,786 to 18,932 | 5,971 to 10,158 |

`sfx_2048_weapon_cues_ground_truth::every_16_bit_waveform_of_the_race_banks_decodes_to_a_sound_not_noise`
pins it. HD's banks are big-endian and unchanged (`hd_sound_ground_truth`); no PSP or PS2 waveform sets
the flag. **Omega: checked, differs**: its banks are Wwise (`.wem`), which this decoder never reads.

## The Missile's two voices and the lock tone (2026-12-13)

`NGP_MissileFire` and `~NGP_MissileTravel` are one list each: `0x22` guards on cue variable 2 (the low
operand byte, Pulse's layout) jump to one of three markers, and branch 0 keys two voices together at 90
and 270 degrees (hard right and left of a centred emitter; the pair turns with it, the whole-circle pan
law), branch 2 one. Variables are zero unless a caller supplies them and
no Vita call site was seen to (confidence 60; HD's Missile reads `[0, 0, 0, 0]` live,
[cue-variables.md](../ghidra/functions/ps3-hdfury-eu/cue-variables.md)), so both cues play branch 0.
Before, one of the five waveforms was picked at random.

`~NGP_MissileLock` is a held loop: `0x15`, a guard on variable 0 (seeking `0`, locked `1`), `0x1c` bend
`0` after 50 ticks or `0x1c` bend `6` after 15, the pair of looping voices at 150 and 210 degrees,
`0x29` (key off) 30 ticks later, `0x16`. At 240 Hz that is a 125 ms beep every 80 ticks (0.33 s) while
seeking and every 45 (0.19 s) once locked. The port runs it (handlers:
[countdown-voice.md](../ghidra/functions/vita-2048-eu-v104/countdown-voice.md), "The held lock tone").

The rest of the table's lists are censused in "Weapon cues' voices".

**The mix, before and after** (headless 2048 race, `--give Missile --give-once --press square`, 25 s,
`--dump-audio`'s own report; the output peaks at the limiter's 0.95 ceiling either way and no sample is
hard-clamped): pre-limiter peak 2.66 to 1.78, deepest limiter gain 0.357 to 0.534, frames below 0.5 gain
25,618 to 0. With the Missile held instead of fired (`--autopilot`), 2.77 to 1.95. Without any Missile
given, 2.68 to 1.88: the other 16-bit sounds above account for that part.

The lock tone's fallback, for a title whose list does not run, played a looping waveform and dropped the
handle, so each lock gained or changed left one more loop playing: on 2048 this stacked, with the Missile
held, until the race ended (10 forward changes in a 25 s autopilot race, one leaked loop each; Pure's two waveforms do not
loop, so its blips are unchanged). It holds one voice now (`sfx::tests::a_looping_lock_tone_without_a_list_never_holds_more_than_one_voice`).

## Weapon cues' voices (2026-12-15)

`Bank::cue_timelines_modelled` under `WalkModel::vita` over every row of `Weapons_NGP.bnk` that
`ngp_cues::WEAPON_CUES` plays. A `0x22` guard on variable 2 is the **listener's perspective**
(HD's meaning, [cue-variables.md](../ghidra/functions/ps3-hdfury-eu/cue-variables.md); on the Vita an emitter's four
variables are copied into each voice and the craft emitter's per-frame word is 0 cockpit, 1 chase, 2 others,
[gearbox.md](../ghidra/functions/vita-2048-eu-v104/gearbox.md), confidence 88). Walked at variable 2 = 0, 1, 2:

| Voices at perspective 0 / 1 / 2 | Cues |
| --- | --- |
| the same at all three | `NGP_Plasma` (pair 90/270), `~NGP_Plasmatvl` (two loops, 0), `ROCKEXPLSHIP` (6), `CANNONEXPLWALL` (2), `QUAKELAUNCH` (3 at 0), `~QUAKETRAVEL` (loops 90, 270; the first 63 ms late), `NGP_LEACHFAIL` (4), `NGP_LEACHENERGY` (7), `REPULSOR` (8, over 0.88 s) |
| a pair at 90/270 at perspective 0, a pair at 30/330 at 1, centred voices at 2 | `NGP_DenyWeapon`, `NGP_Turbo`, `ROCKET`, `NGP_Cannonfire`, `NGP_CannonHeavy`, `NGP_MissileFire`, `~NGP_MissileTravel`, `MINELAUNCH` (8 voices at 230/130/150/210 degrees and others, then 60/300, then all 0), and `~SHIELD` (loops 90/270/330, 0/300/60, two at 0), `NGP_Absorb` |

`SHURIKEN` is the exception: the 30/330 pair at perspective 0, one centred voice at 1 and at 2.

A list's perspective 3 authors silence for the guarded ones; nothing posts it.

**Which perspective a cue is played at is its emitter's** (2026-12-17, read on the Vita:
[weapon-cue-sites.md](../ghidra/functions/vita-2048-eu-v104/weapon-cue-sites.md), "Which emitter"). The craft's own
emitter holds 0 from the cockpit, 1 from outside for the player and 2 for another craft; a projectile's, an
explosion's and a post with no emitter hold 0. So the player's Cannon (and the heavy shot) is the 30/330 pair
from the chase camera, the 90/270 pair from the cockpit and one centred voice on a rival; `SHURIKEN` is one
centred voice from the chase camera and the 30/330 pair from the cockpit, which is what its list says at 1 and
at 0; `NGP_Turbo` and `NGP_DenyWeapon` are the 90/270 pair for the player from either camera; the Rocket,
Missile and Plasma are on emitters of their own and sound the same from every seat. `~SHIELD` holds one of three
loop sets. Before this the port used HD's table, which gives the same answer from every outside camera and
knows no cockpit. Tests: `a_weapon_cue_reads_the_perspective_of_the_emitter_it_is_posted_on`,
`the_cockpit_hears_its_own_crafts_cues_as_the_craft_emitter_holds_them`. The offline mix of a 60 s race holding
thrust and a 25 s autopilot race is byte-identical before and after (chase camera).

Walked and played now (a test per cue names the voices: `a_weapon_cue_whose_list_keys_several_voices_plays_all_of_them`): `NGP_DenyWeapon`,
`NGP_Turbo`, `NGP_Plasma`, `~NGP_Plasmatvl`, `ROCKET`, `ROCKEXPLSHIP`, `NGP_Cannonfire`, `NGP_CannonHeavy`, `CANNONEXPLWALL`,
`QUAKELAUNCH`, `~QUAKETRAVEL`, `NGP_LEACHFAIL`, `NGP_LEACHENERGY`, `MINELAUNCH`, `REPULSOR` and the Missile's two. `SHURIKEN` walks to one voice per
listener (a pick of two); `~SHURIKENTRAVEL` runs as its list (a looping blade and a tick: `0x15`/`0x16`, the runner the lock tone uses); a held cue with several voices
holds them all (`~NGP_Plasmatvl`, `~QUAKETRAVEL`, `~NGP_MissileTravel`).

### The eight that stopped at `0x1b` or `0x04` (2026-12-16)

No weapon cue falls back to one drawn waveform any more (`every_weapon_cues_list_is_played_to_its_end`). `0x1b` re-pitches the
voices its handler has keyed and `0x04` moves the handler's level, pan or pitch with a wave; laws, addresses and the
executed values are on [handler-modulators.md](../ghidra/functions/vita-2048-eu-v104/handler-modulators.md). One cue alone,
dry, in a fresh mixer with its limiter, no title trim, the first draw; before is the one waveform drawn:

| Cue | Voices | Length, s | Peak | RMS | What moves |
| --- | --- | --- | --- | --- | --- |
| `NGP_Absorb` | 1 to 4 | 1.62 to 1.64 | 0.77 to 0.85 | 0.177 to 0.222 | nothing: every voice's bend range is 0 |
| `NGP_PlasmaHitShip` | 1 to 6 | 2.15 or 3.20 to 3.20 | 0.95 to 0.85 | 0.260 to 0.226 | the centred voice, 3 semitones either way |
| `ROCKEXPLWALL` | 1 to 6 | 0.26 to 2.67 | 0.90 to 0.85 | 0.221 to 0.167 | the centred voice, 3 down to 1 up |
| `CANNONEXPLSHIP` | 1 to 2 | 0.69 to 0.77 | 0.95 to 0.85 | 0.185 to 0.147 | nothing: bend range 0 |
| `QUAKEHIT` | 1 to 1 | 1.133 to 1.07..1.20 | 0.95 | 0.305 | its pitch, 1 semitone either way |
| `~SHIELD`, the player's | 1 to 3, held | held | 0.27 to 0.78 | 0.069 to 0.152 | the three go once round in 0.83 s, rest 0.83 s: the left ear's share of a quarter second runs 0.37 to 0.68, 0.50 before |
| `~SHIELD`, another craft's | silent to 2, held | held | to 0.67 | to 0.223 | nothing: no modulator in its block |
| `NGP_LEACH` | 1 to 7 | 0.60 to 1.09 | 0.76 to 0.85 | 0.156 to 0.199 | from 0.31 s the pitch falls 25 semitones in 0.2 s |
| `~NGP_LEACHATTACH` | 1 to 4, held (6 keyed) | held | 0.56 to 0.95 | 0.195 to 0.173 | the four turn once a second: left share 0.44 to 0.69 under the squared law; straight, the pair at 90 and 270 outweighs them and the turn shows mostly in the first 0.7 s |

`SHURIKENEXPL` plays `ROCKEXPLWALL`'s list and changed with it, and the air brakes' `flaps_l` and `flaps_r` now play their pan
modulator. Every other race cue of 2048, and every race cue of Pulse PSP and PS2, Pure, HD and Omega, renders the same samples as
before.

**The mix, before and after** (headless race, seed 1, the weapon given and fired on every press; no shot of the runs with a
LeachBeam or a Quake hit or locked, so those two mixes are unchanged):

| Run | Pre-limiter peak | Deepest gain | Frames under 0.5 |
| --- | --- | --- | --- |
| Rocket, 10 s, a wall hit several times a second | 2.57 to 2.95 | 0.369 to 0.323 | 49,071 to 92,462 |
| Shield, 20 s, the Autopilot flying | 1.90 to 1.78 | 0.499 to 0.533 | 1,211 to 0 |

The Rocket's wall hit is the cost: 2.67 s of six voices where one of 0.26 s played, one copy at a time.

A held list's voices are not limited as a group, so `~NGP_LEACHATTACH`'s four reach the master limiter (pre-limiter peak over
0.95 dry at full level; in a race its emitter and the -4 dB trim are between).

The levels in the next table predate two changes: 2048's master trim is now 0 dB (`master_trim_db`)
and each cue now plays under its authored volume group
([group-volumes.md](../ghidra/functions/vita-2048-eu-v104/group-volumes.md), weapons `user3` 0.66),
so a voice reaches the group limiter lower.

**Levels, before and after** (`--dump-audio`'s mixer, through 2048's trim of -4 dB, one cue alone in a fresh mixer, the
loudest of 48 draws and both listeners; peak is before the master limiter, gain the deepest the master limiter went; cues
whose voices did not change are left out). "Ungrouped" is these voices summed with nothing between them and the mix, as the
first version of this change shipped them; "grouped" is what ships:

| Cue | Voices | Before the lane (peak / RMS / gain) | Voices summed ungrouped | Grouped (shipped) |
| --- | --- | --- | --- | --- |
| `Turbo` | 1 to 2 | 0.62 / 0.185 / 1.000 | 0.62 / 0.183 / 1.000 | 0.62 / 0.183 / 1.000 |
| `MineLaunch` | 1 to 8 | 0.46 / 0.045 / 1.000 | 1.27 / 0.090 / 0.746 | 0.85 / 0.085 / 1.000 |
| `Plasma` | 1 to 2 | 1.10 / 0.300 / 0.863 | 1.10 / 0.295 / 0.863 | 0.85 / 0.275 / 1.000 |
| `PlasmaTravel` | 1 to 2 | 0.91 / 0.243 / 1.000 | 1.76 / 0.358 / 0.540 | 0.85 / 0.324 / 1.000 |
| `Rocket` | 1 to 2 | 0.83 / 0.153 / 1.000 | 0.83 / 0.147 / 1.000 | 0.83 / 0.147 / 1.000 |
| `RocketHitShip` | 1 to 6 | 0.55 / 0.241 / 1.000 | 1.32 / 0.266 / 0.718 | 0.85 / 0.257 / 1.000 |
| `MissileTravel` | 2 to 2 | 0.51 / 0.114 / 1.000 | 0.51 / 0.114 / 1.000 | 0.51 / 0.114 / 1.000 |
| `Cannon` | 1 to 2 | 0.52 / 0.045 / 1.000 | 0.57 / 0.045 / 1.000 | 0.57 / 0.045 / 1.000 |
| `CannonHitWall` | 1 to 2 | 0.94 / 0.084 / 1.000 | 1.63 / 0.092 / 0.582 | 0.85 / 0.084 / 1.000 |
| `QuakeLaunch` | 1 to 3 | 1.10 / 0.327 / 0.863 | 2.60 / 0.314 / 0.365 | 0.85 / 0.287 / 1.000 |
| `QuakeTravel` | 1 to 2 | 0.87 / 0.287 / 1.000 | 0.88 / 0.285 / 1.000 | 0.85 / 0.284 / 1.000 |
| `LeachFail` | 1 to 4 | 0.81 / 0.103 / 1.000 | 0.80 / 0.121 / 1.000 | 0.80 / 0.121 / 1.000 |
| `LeachEnergy` | 1 to 7 | 0.54 / 0.093 / 1.000 | 0.74 / 0.111 / 1.000 | 0.74 / 0.111 / 1.000 |
| `Repulsor` | 1 to 8 | 1.21 / 0.218 / 0.784 | 1.85 / 0.299 / 0.514 | 0.85 / 0.271 / 1.000 |
| `PadRefused` | 1 to 2 | 0.80 / 0.084 / 1.000 | 0.80 / 0.084 / 1.000 | 0.80 / 0.084 / 1.000 |
| `CannonHeavy` | 1 to 2 | 0.84 / 0.172 / 1.000 | 1.09 / 0.197 / 0.869 | 0.85 / 0.181 / 1.000 |

The voices are authored hot (a single voice of `QuakeLaunch` peaks 1.09 after the trim), and summed they stack to the sum
of their own peaks, no higher (`a_walked_weapon_cue_is_no_hotter_than_its_voices_sum`; nothing reaches the hard clamp). Left
alone, `QuakeLaunch` reached peak 2.60 and gain 0.365, and held the master limiter under 0.7 gain for 873 ms (under 0.5 for
148 ms), pulling the engine and music down at least 3.1 dB for that time.

**The group limiter.** A cue's voices that the Vita walk keys together (`Sound::with_group_limit`, set only for the walked
2048 weapon cues) are summed apart and limited as one group (`Mixer::group`, the master's own `Limiter` code, one instance per
group out of a pool of eight made at `Mixer::new`) to `GROUP_CEILING`, **0.85, chosen, not measured**: the lowest ceiling at which
every walked cue's RMS stays within 1 dB of its ungrouped sum (worst -0.87 dB, `PlasmaTravel`; a ceiling of 0.7 lost up to 2.4 dB, one
of 1.0 left the race's Quake at gain 0.396). It limits peaks and leaves the body, so the cue keeps every authored voice, and the
master limiter then sees a sum no hotter than one flat voice did. A group's limiter looks 2 ms ahead (95 frames at 48 kHz), so a grouped cue sounds 2 ms late, and its slot is given back only once no voice holds it and the delay line has drained (a stopped held loop frees it after its release fade). Eight is a size picked for the few cues sounding at once (a launch, a travel loop or two); a group that finds the pool full plays ungrouped, every voice still sounding (a test starts ten); a
voice with no mark never enters one, so the other titles' mix is the code path it was.
Cost: nothing per tick for a mixer with no group open (a pass over eight flags); per open group one 96-frame delay line and a
sum buffer, both made when the group first opens, no allocation after. Mixer time per 800-frame block, 24 looping voices, release build, under a
loaded machine (three runs each): before 290 to 505 us, after 342 to 380 us, inside the noise.

In a race (headless, `--autopilot --give <weapon> --give-once --press square`, 25 s, the mix report; the Quake launches twice):

| Weapon given | Pre-limiter peak | Deepest gain | Frames under 0.7 / under 0.5 |
| --- | --- | --- | --- |
| none | 1.86 | 0.511 | 10,492 / 0 |
| Quake, before the lane | 1.86 | 0.511 | 17,865 / 0 |
| Quake, ungrouped | 2.70 | 0.351 | 60,328 / 27,802 |
| Quake, grouped | 2.15 | 0.442 | 50,469 / 3,213 |
| Repulser, before / ungrouped / grouped | 1.86 / 1.90 / 1.86 | 0.511 / 0.499 / 0.511 | 10,492 / 66k / 13,821 under 0.7; 0 / 1,213 / 0 under 0.5 |
| Plasma, ungrouped to grouped | 1.86 to 1.86 | 0.511 to 0.511 | limited frames 161,814 to 117,066 (before the lane 85,843) |

Per Quake launch the master limiter spends about 77 ms under 0.7 before the lane, 519 ms ungrouped and 416 ms grouped. That is
not back to the old figure: the old flat pick played one waveform of three, usually a quieter one than the loudest this table
takes, while the three authored voices sum to the ceiling every time. Cue alone in a fresh mixer the master limiter does not act at all. A lower ceiling would
close the rest of the gap at the cost of the cue's body (RMS), which the 1 dB bar rules out.

**HD, Pulse and Pure do not move**: the walk is gated on `SequenceTick::vita_handlers` and the walked table's `list_tick`, and only a sound the walk marks enters a group; `no_other_title_limits_a_cues_voices_as_a_group` loads each title's weapon cues and finds no marked voice.
**Omega: checked, differs.** Its cues are Wwise events (one voice set per post), a perspective is a separate authored
event, and none of these lists is read.

## The level law (2026-12-16)

2048's cue and waveform volume bytes multiply straight into the mix
([handler-modulators.md](../ghidra/functions/vita-2048-eu-v104/handler-modulators.md), "The level chain"), where the
port had used Pulse's `2 * cue^2 * waveform^2`. The tables above were measured under the squared law. The bytes
of 2048's race banks are high (mean product 0.81 over the loaded waveforms, 95 % above 0.5), so most race cues
are authored a little quieter than before and the quiet ones (the menu highlight) much louder.

One cue alone, dry, seed 1. "Before" is the squared law and a -4 dB trim, "after" the product and no trim:

| Cue | `cue x waveform` | Peak before / after | RMS before / after |
| --- | --- | --- | --- |
| `NGP_Click` | 0.27 | 0.096 / 0.281 | 0.0019 / 0.0059 |
| `ROCKEXPLSHIP` | 0.56 | 0.850 / 0.850 | 0.189 / 0.212 |
| `NGP_Turbo` | 0.71 | 0.623 / 0.697 | 0.173 / 0.194 |
| `NGP_Plasma` | 0.95 | 0.850 / 0.850 | 0.238 / 0.217 |

A 30 s race (`--autopilot --give <weapon> --press square`, the weapon topped up and fired on every press):

| Given | Pre-limiter peak before / after | Frames under 0.5 gain before / after |
| --- | --- | --- |
| none | 1.67 / 1.48 | 0 / 0 |
| Rocket | 3.54 / 4.11 | 789,810 / 811,849 |
| Quake | 3.13 / 3.23 | 281,542 / 253,793 |
| Missile | 2.71 / 3.13 | 347,387 / 409,584 |
| Plasma | 4.56 / 4.45 | 1,113,988 / 1,004,008 |

With the trim kept at -4 dB the same runs peak at 0.94, 2.60, 2.14, 2.09 and 3.01: the limiter's load is set by
the trim, not the law. The group limiter's ceiling (0.85) is unchanged: it was chosen against each cue's own
RMS, not to take off the squaring.

The music is under the same trim, so dropping it raised the music 4 dB; see
[audio-levels.md](../ghidra/functions/psp-pulse-usa/audio-levels.md), "Master trim".

**Omega: checked, differs** (Wwise events, no SCREAM level chain). **HD: not changed**: its own law is the
squared one (`oag_sound::hd_mix`). Composed lines (`compose_sequence`) take the same law and do not play on 2048
today: its Zone speech bank cues streamed ATRAC9.

## A cue's instance limit

A cue record's `+0x05` is how many copies of it may sound at once, over the whole race and not per craft,
and its flags say which copy is cut for one more. The port obeys it for every cue it plays from a
version 5 bank: weapons, contacts, gearbox. A Cannon burst keeps 2 shots sounding instead of 11.
Law, values and the measured before and after:
[cue-instance-limit.md](../ghidra/functions/vita-2048-eu-v104/cue-instance-limit.md).

## A one-shot's hearing range

`GlobalAudioConfig.xml` authors an inner and an outer distance per kind of sound (`<EmitterRadii>`). A cue is
levelled every frame between the two from where its source is then, and a one-shot whose source passes the outer
distance ends. The port reads the rows off the disc: a rocket flying off, travel loop included, is heard for 2.1 s instead of 4.2 s.
Law, the row each cue uses and the open ends:
[emitter-range.md](../ghidra/functions/vita-2048-eu-v104/emitter-range.md).

## Checked against Omega

**Missile sounds (2026-12-13).** Omega resolves `NGP_MissileFire` and `_NGP_MissileTravel` to Wwise
events (one voice set per post), and `_NGP_MissileLock` does not load (switch value unread), so it had no
lock loop to stack. A headless Omega race with `--give Missile` gives byte-identical audio before and
after this change.

**Checked, differs (format), agrees (directory).** Omega's `.bnk` are Wwise
(`BKHD`), not `SBlk`: none of `sblk::Bank::parse`, the hashed lookup or the
stale-size reading applies, and a node's `bank~cue` pair is not yet mapped to a
Wwise event. Omega keeps its circuits' banks under `Data\audio\sound\` too, so
`oag_omega::race::SOUND_BANKS` carries `CircuitBanks::Directories` for it (**ported**,
location only): its load report now names the real cause, `env12_techdera.bnk is
not a sound bank: unsupported bank version 1145588546` (`BKHD`), as one WARN
line instead of a missing-file one. Nothing resolves on Omega. 2048's three shared labels (`crowd`, `gentrak`) exist on
Omega as `crowd.bnk`, `crowd_NGP.bnk` and `generaltrack.bnk`.

## Contact cues (2026-12-15)

`.COLLISIONS`, `.COLLISIONS_1`, `.COLLSHIELD`, `.GRIND` and `.GRINDSHIELD` are cues of `shipHD.bnk`
(`SBlk` version 5, found by hash: `oag_2048::race::contact_cues::SHIP_CONTACT_CUES`). The race
asked for them by spelled name until this date and played none. `FUN_811c5c3a` hands the cue
`[severity, other == 0, perspective, 0]`
([collision-cues.md](../ghidra/functions/ps3-hdfury-eu/collision-cues.md), "Lineage"). What the Vita
walk needed, each proven on the disc (`a_2048_contact_plays_the_child_its_severity_and_surface_select`,
`sfx_2048_weapon_cues_ground_truth.rs`):

| Fact | Evidence |
| --- | --- |
| A version 5 child record (`0x05`, `0x08`) names its child by hash: `+0x0c` is `0xffffffff`, `+0x10` the FNV-1 hash, `+0x14` the spelled name (12 bytes, so `c_CShipShip_1` is cut) | the records of `.COLLISIONS` (`c_CShipShip` `0x71fdb761`, `c_CShipWall` `0x474d708b`) |
| A guard on a non-negative variable reads the handler's parameter byte, which for a posted cue is the caller's variable | the walk at `[severity, surface, 1, 0]` reaches `Collide_S_1`, `_M_1`, `_L_1` and `c_CShipWallS/M/L`, never another |
| `0x30` is the alternate group: `FUN_8134f1b4`, record `[count, stride, mode, history]` at the operand's parameter offset | the walk completes with it and does not without |

The tree reader follows hashed children only for these cues (`Bank::cue_tree_sounds_by_hash`); `Bank::cue_tree_sounds` keeps ignoring them. The gearbox's `Ship_Gear` (seven hashed children, cues 66 to 72 of `Ship_NGP.bnk`) is walked the same way, at the variables its emitter holds ([gearbox.md](../ghidra/functions/vita-2048-eu-v104/gearbox.md)).

Which sound the event cue picks: small for severity 0, medium for 1, a ship's large is the medium and
a wall's the large (`Collide_L_1`). Perspective 1 and 2 pick the same child. Omega: checked,
applies, not wired (its events are Wwise switches set once per race).

**Where the player's are heard from** (2026-12-17): posted to the manager with no emitter, so centred;
a rival's ride its emitter in the authored range
([emitter-range.md](../ghidra/functions/vita-2048-eu-v104/emitter-range.md), "The player's own contacts",
which also records the one-sided angle the port does not play). Omega: **checked, differs**: the player's
contacts are their own `_`-prefixed Wwise events on slot 0 (`_COLLISIONS_1`, `_GRIND`,
[wwise-cues.md](../ghidra/functions/ps4-omega-eu/wwise-cues.md)), so where they are heard from is the
event's to author; this port places no Omega cue from an emitter table.
