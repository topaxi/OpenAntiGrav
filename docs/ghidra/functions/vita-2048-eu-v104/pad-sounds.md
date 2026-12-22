# What 2048 plays on a speed pad and a weapon pad

2026-12-18. `/2048/eboot-vita-2048-eu-v104.elf`, read statically (decompiles of `0x8127296a`,
`Craft_ApplySpeedPad` `0x811ccdf4` and `WeaponPads_TestCraft` `0x8121f860`); every name checked against
the banks with `Bank::cue_named_or_hashed`. **Nothing was heard on a running original.**

| Address | Name | Confidence |
| --- | --- | --- |
| `0x8127296a` | `ShipSound_PostSpeedPad` | 80 |
| `0x81272bd4` | `ShipSound_PostLaunchTurbo` | 80 |
| `0x81272ee8` | `ShipSound_PostTurbo` | 80 |

## The speed pad (`ShipSound_PostSpeedPad`, `0x8127296a`)

`Craft_ApplySpeedPad`'s new-pad branch calls it with the craft's sound object (`ship+0x5614`), the
same edge that arms the flare. It writes `0.8` to `this+0x130`, then:

| Branch | Posts | Bank |
| --- | --- | --- |
| `GameMode_IsZoneFamily` | `ZONE_Pads` | `DAT_818c4de0`, the ship bank: `Ship_NGP_Zone.bnk` in Zone, cue 123 |
| otherwise, an event race (`GameMode_IsHdLineage` is 0) | `Pad_General`, then `Pad_<team>` | `DAT_818c4df0` (`Weapons_NGP.bnk`, cue 67), then `DAT_818c4de0` (`Ship_NGP.bnk`) |
| otherwise, a named mode | `SPEEDUPPAD` | `DAT_818c4df0`, which holds no such cue: silent |

The non-Zone branches also test `ship+0x58dc == 0` and `this+0x1ac == 0` (unread) themselves, and every post
goes through `FUN_811b58cc`, which posts to the manager with no emitter (full level, centred) only for the local
player (`+0x58dc == 0`), in race phase 1 or 2 and outside the attract mode ([gearbox.md](gearbox.md), "The post"):
the Zone cue is the player's alone too. The phase and attract gates are not modelled: the port's pads chime for
the player whenever its craft crosses one. `<team>` is chosen by comparing the ship's team (`ship+0x5f90`)
against `Feisar2048`, `Qirex2048`, `AG_Systems2048`, `Piranha2048`, `Auricom2048`: `Pad_Feisar`,
`Pad_Qirex`, `Pad_AGsystems`, `Pad_Piranha`, `Pad_Auricom`; any other team posts `BLANKEVENT`.

**`Pad_AGsystems` is in no bank**: `Ship_NGP.bnk` holds `Pad_Qirex` (301), `Pad_Auricom` (302),
`Pad_Feisar` (303) and `Pad_Piranha` (304) and nothing under the AG Systems name (`Weapons_NGP.bnk`
spells three `Pad_*_old` cues, which no code names). An AG Systems craft hears `Pad_General` alone.

Confidence 80: the decompile names every string and branch. Not read: the sixth argument (`0x1e` for
`Pad_General`, `-1` for the rest), the 8-float block whose two entries `FUN_812653ee`/`FUN_812653ea`
index get `0.5` (send levels, as on [gearbox.md](gearbox.md)), and the vtable `+0x7c` call after the pair.

## The prototype's pad (`FeisarProtoSpeedPad`, `0x811ccdf4`)

`Craft_ApplySpeedPad` posts it on every new pad, at the cap included, for the local player (kind `0`)
when the handling's `+0x46c` is above zero: `Sound_PlayByName(1.0, manager, DAT_818c4de0 (the ship
bank), "FeisarProtoSpeedPad", 0, 0, 0, &{p, 0, 0, 0})` with `p = min(pads counted, craft+0x65b8)`.

**The parameter does not reach the cue** (confidence 70, static, not heard). The post writes its first
byte to register `0` (`0x81352dac`, `+0x164 + i` from the parameter block's `+0x24 + i`, mask `0xf000c`),
while cue 308's (`Ship_NGP.bnk`: 62 commands, group 6, volume 100) pitch guards `22 [var=1][mode=1][imm=k]`,
`k = 1..10`, read register `1`, which is zero. So every post keys the default pair: grains at ticks 30 and
38, centre note `-68`, angles 90 and 270, waveforms at bank offsets 28353968 and 28374784. The authored
semitone steps `-67` to `-59` are unreachable. A walk of the real bank gives the same pair for register `0`
at 0, 1, 5, 9 and 10, and `-69 + v` when register `1` is set to `v` instead.

Ours: `Cue::SpeedupPadProto`, pushed on a new pad for a person's craft with a meter, loaded by
`SpeedPadTeam::proto` with the walk's default, the player's alone (`CueEmitter::PlayerManager`).
Pinned by `prototype_laws_ground_truth::the_2048_prototype_pad_cue_plays_from_the_ship_bank`.

## Weapon pads (`WeaponPads_TestCraft`, `0x8121f860`)

When a pad answers the craft (it holds a weapon of the pad's class, `Craft_HasOffensiveWeapon` /
`Craft_HasDefensiveWeapon`) and the pad's refresh stamp is written, and the craft is the local player
(`+0x58dc == 0`), an event race posts to the manager (`Sound_PlayByName`, `0x81263db8`) out of
`Weapons_NGP.bnk`:

| Pad class (`pad+0x1c8`, [weapon-pad-sets.md](weapon-pad-sets.md)) | Posts |
| --- | --- |
| 0, offensive | `ActivateWPad` (cue 55), `WPickup_1` (53) |
| 1, defensive | `ActivateWPad`, `WPickup_2` (54) |
| 2 | nothing |

A named mode posts `WEAPONPICKUP` instead, which `Weapons_NGP.bnk` does not hold. Confidence 80.

## In the port

`oag_2048::race::ngp_cues::WEAPON_CUES` plays `SPEEDUPPAD` as `Pad_General` and the weapon-pad trio;
`oag_2048::race::SPEED_PAD`, on the crossfade's ship banks, names the team layer (`Cue::SpeedupPadTeam`) and the Zone cue, which
replaces both in a Zone race, plus the prototype's own post. The emitter table posts all six for the player's craft alone
(`CueEmitter::PlayerManager`). `test_weapon_pads` raises `WeaponPadActivate` and the class cue on the
stamp, before the grant's own gates, as the original does. Pinned by
`sfx_2048_weapon_cues_ground_truth::the_pads_post_the_general_cue_the_teams_layer_and_the_weapon_pad_pair`.

## Zone's Turbo posts (2026-12-21)

`ShipSound_PostLaunchTurbo` (`0x81272bd4`, called by `Race_UpdateLaunchGrade`, `0x811760b4`: the perfect
start) and `ShipSound_PostTurbo` (`0x81272ee8`, called by `0x811bf7aa`, the barrel roll's payout, and at
`0x8120ebbc` in the weapon slot update `0x8120e608`, the fired Turbo: the pending bit `0x400` of
`slot+0x1f4`) branch the same way for the local player (`+0x58dc == 0`, `this+0x1ac == 0`): an HD-lineage
mode posts `TURBO`; otherwise `GameMode_IsZoneFamily` (`0x8100188e`) posts `ZONE_Pads` at `1.0` and
`ZONE_Land` at `0.7` out of the ship bank, and any other mode posts `NGP_Turbo` out of `Weapons_NGP.bnk`.
Another craft (the `+0x5580` emitter branch) posts `NGP_Turbo` (or `TURBO`) in every mode, Zone
included. Confidence 80, static: nothing was heard on a running original.

`oag_2048::race::ZONE_TURBO` carries the two posts; `Banks::load_zone_turbo` makes the player's Zone
`Cue::Turbo` both, started together, and another craft keeps `NGP_Turbo`. The port gates on
`Mode::Zone`, as its speed-pad post does; the original tests `GameMode_IsZoneFamily`, which is also true on a
circuit named in the Zone list and on the other Zone-family modes, so a new Zone-family mode (Zone Battle)
has to join the gate. Pinned by
`sfx_2048_weapon_cues_ground_truth::a_zone_turbo_posts_zone_pads_and_zone_land_at_seven_tenths`.

## Voices (2026-12-21)

A walk of every cue of `Ship_NGP_Zone.bnk` and the `Pad_*` cues (Vita list, cue variable 2 = 0, 1, 2).
The cues this port posts that key two waveforms, at 90 and 270 degrees:

| Cue | Ticks (240 Hz) | In the port before | Now |
| --- | --- | --- | --- |
| `ZONE_Pads` (speed pad and Turbo in Zone) | 0, 0 | one at random | both |
| `ZONE_Land` (Turbo in Zone) | 0, 0 | not posted | both |
| `Pad_General` (speed pad) | 0, 5; 30/330 at 1, one centred at 2 | one at random | both |
| `Pad_Qirex`, `Pad_Auricom`, `Pad_Feisar`, `Pad_Piranha` | 30, 38 | one at random | both |
| `ZONE_Wave`, `ZONE_Pulse` | 0, 0 | both | both |
| `ZONE_Airbrake` | 0, 3 | both (`sfx::flaps`) | both |

The front-half pan law refuses 90 and 270; `hashed_cues::switches_on_perspective` now lists the speed
pad's cues, which fold them to the two ears. An offline mix of the `ZONE_Pads` post at centre: the pair
reads RMS 0.260 left and 0.256 right, the 90 degree voice alone is right only, the 270 degree voice alone
left only. In two seeded 60 s autopilot races per mode (`--race --autopilot --seed 1 --no-soundtrack
--dump-audio`, with and without this change) the Zone mix differs in 29 of 120 half-second windows, in
bursts from 13.5 s on, and a single race's in 43, from 36 s on; every window before the first burst is
identical.

Listed, not changed: `ZONE_Turbo` (90 and 270; the executable holds no such string, so nothing posts it).
The looping engine layers are on [crossfader.md](crossfader.md), "A layer keys every voice", and
`Ship_Gear_up_PirProto` on [countdown-voice.md](countdown-voice.md), "The gear-up beside Go_NGP".

## Omega

`FeisarProtoSpeedPad`: **checked, differs** (confidence 80). Omega 1.07 posts it for the local player
with a zeroed parameter block (`0x013440f4`), but `Ship_NGP.bnk`'s events
`FeisarProtoSpeedPad__Ship_NGP` and `_PC` have **no action** (a count of zero), so the original is silent.
Ours lists it `Unplayed` (`prototype_laws_ground_truth::the_omega_prototype_pad_event_has_no_action`).

**Checked, applies, not wired.** Omega's executable carries every one of these strings (`Pad_General`,
the five `Pad_<team>`, `ZONE_Pads`, `ActivateWPad`, `WPickup_1`, `WPickup_2`);
its table posts `Pad_General` alone (`oag_omega::race::WWISE_CUES`). The team layer and the weapon-pad
pair need Omega's own call sites and Wwise event names read; open in the Omega SFX handover thread.

**One roll, one post (2026-12-22).** A scripted completed roll on a 2048 race raises `Cue::Turbo` once, on
the landing, and `NGP_Turbo` keys two voices together, at `90` and `270` degrees, `4.457` s each, neither
looping (`sfx_2048_weapon_cues_ground_truth::one_barrel_roll_raises_one_turbo`). The port does not
double it. An HD-lineage race posts `TURBO` instead (above), and a campaign race plays it
([hd-lineage-sounds.md](hd-lineage-sounds.md)). Read with our walk, `weapons.bnk`'s `TURBO` keys six voices for the player (three for another craft),
starting between `0.000` and `0.375` s and lasting `1.13`, `1.13`, `1.25`, `1.25`, `1.84` and `1.84` s:
about `2.2` s in all against `NGP_Turbo`'s `4.46` s.

**A native roll by ear (2026-12-22).** A listening comparison with the original in an emulator found the
Turbo of a native 2048 roll similar or the same as the port's. By ear, with no capture, so it changes no
confidence score above; the port's `NGP_Turbo` stays.

The Zone Turbo posts and the two voices: **checked, applies, not wired.** Omega's launch posting function
(`0x012afea0`, inlined) posts `ZONE_Pads` at `1.0` and `ZONE_Land` at `0.7` on a Zone-family test and
`NGP_Turbo` otherwise and for another craft, as 2048's does (decompile, confidence 70). Its `TURBO` plays the
`NGP_Turbo` event in every mode here. The voice defect is the Vita bank walk's, which Omega's Wwise events
do not use.