# What 2048 plays on a speed pad and a weapon pad

2026-12-18. `/2048/eboot-vita-2048-eu-v104.elf`, read statically (decompiles of `0x8127296a`,
`Craft_ApplySpeedPad` `0x811ccdf4` and `WeaponPads_TestCraft` `0x8121f860`); every name checked against
the banks with `Bank::cue_named_or_hashed`. **Nothing was heard on a running original.**

| Address | Name | Confidence |
| --- | --- | --- |
| `0x8127296a` | `ShipSound_PostSpeedPad` | 80 |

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

`Craft_ApplySpeedPad` also posts `FeisarProtoSpeedPad` (`Ship_NGP.bnk`, cue 308) for the player when
the handling's `+0x46c` is above zero, handing a chain count; not wired.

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
replaces both in a Zone race. The emitter table posts all five for the player's craft alone
(`CueEmitter::PlayerManager`). `test_weapon_pads` raises `WeaponPadActivate` and the class cue on the
stamp, before the grant's own gates, as the original does. Pinned by
`sfx_2048_weapon_cues_ground_truth::the_pads_post_the_general_cue_the_teams_layer_and_the_weapon_pad_pair`.

## Omega

**Checked, applies, not wired.** Omega's executable carries every one of these strings (`Pad_General`,
the five `Pad_<team>`, `ZONE_Pads`, `ActivateWPad`, `WPickup_1`, `WPickup_2`, `FeisarProtoSpeedPad`);
its table posts `Pad_General` alone (`oag_omega::race::WWISE_CUES`). The team layer and the weapon-pad
pair need Omega's own call sites and Wwise event names read; open in the Omega SFX handover thread.
