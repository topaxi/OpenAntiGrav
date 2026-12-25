# The camera shake of a weapon hit on 2048

2026-12-25. Static, `eboot-vita-2048-eu-v104.elf`; nothing was watched live.

## A weapon hit

`Ship_ApplyDamage` (`0x811c4414`, [bomb-and-hit-effects.md](bomb-and-hit-effects.md)) arms the shake for a person (`ship+0x58dc == 0`) on damage source `2` (a weapon), outside race mode `0xc`,
and for every weapon kind but `7` (LeachBeam). Magnitude and seconds are `0.6` and `0.6` (`0x3f19999a`), except where `GameMode_IsHdLineage` is false (a 2048 mode): there they are the
struck kind's `screen_shake_amount` and `screen_shake_time` out of the race's table `(&0x81577748)[*0x8157775c]`, at Omega's own offsets ([weapon-tables.md](../ps4-omega-eu/weapon-tables.md),
"The screen shake"). Confidence 90.

## Which table

`0x8157775c` (`0x81577748 + 0x14`) is the index into the five tables. `SystemRoot_Construct` (`0x8122eca2`) passes `0x81577748` to the loader `0x81012980`, which opens the five names in turn and stores
them at `+0x0` to `+0x10`: `0` `WeaponStats_Race`, `1` `_Elimination`, `2` `_Detonator`, `3` `_Race_2048`, `4` `_Elimination_2048`. Read from the loader's instructions, 2026-12-25. Confidence 92.

| Writes | By | Confidence |
| --- | --- | --- |
| `0` | `SpArcade` (`0x8117b1be`, a stack slot set to zero on entry, 80), `SPTimeTrial`, `SPZone`, `SPNitro`, `SPTournament`, `SPFreePlay`, `Demo`, `MPArcade`, `MPTimeTrial`, `MPTournament` | 90 |
| `1` | `SPEliminationRaceManager_Construct` (`0x8117fda0`), `MPElimination` | 90 |
| `2` | `SPDetonatorRaceManager_Construct` (`0x8117c79a`) | 90 |
| `3` | the 2048 modes' set-up (`0x812af46c`) | 90 |
| `4` | the 2048 Eliminator, over the `3` (`0x812bf4a8`, `0x812c35a2`) | 90 |

So an HD or Fury event reads HD's unsuffixed tables, and 2048's modes read the `_2048` pair. The 2048 title's HD and Fury add-on events wire the first
(`oag_title::AddOn::weapon_tables`); Detonator reads `_Detonator` through `oag_title::weapons::Weapons::detonator`. A race outside an event runs 2048's modes, pack circuit or not
(**chosen, not measured**: the original has no such race).

The base package ships all five. The DLC packs ship none, and patch 1.04's `data1.psarc` ships its own `_Detonator` (the `EMP` block's `speed` `2` for `1`), which wins.

### What an HD or Fury event reads differently

Against `_Race_2048`, for a person: a hit slows about twice as long (Rocket `0.8` s for `0.4`, Missile and Bomb `1.0` for `0.5`, Plasma and Quake `1.3` for `0.7`), a LeachBeam repairs `2` for
`30`, a Flash pad gives Turbo at weight `16` for `8`, and there is no `GiftCannon` block, so `qirex2048` craft 4 is handed no heavy Cannon. Against `_Elimination_2048`: a Rocket does `30` for
`20` and there is no `GiftCannon` block.

## The arm: `Camera_ArmShake`

`Camera_ArmShake` (`0x81211592`) multiplies the magnitude by the flown craft's `+0x4bc` (`craft+0x5640 -> +0x80`), starts at `0.25` of the result and is at an eighth at three tenths
of the time. It has seven callers, so the factor scales every shake of that craft. Among them are `Ship_ApplyDamage`, `Missile_Init`, the destroy explosion and the contact dispatcher `0x811bc59c`, which picks the nearest
`Ship Collision Fx` locator and arms mode `1` or `3` by the side the contact is on: the wall hit (read statically, confidence 70, not named). Confidence 90.

`+0x4bc` is `<BespokeStats><Misc camera_shake_multiplier>`: `Handling_InitDefaults` (`0x811ab7e0`) writes `1.0`, `Handling_ReadBespokeMisc` (`0x811ab9aa`) the attribute. Confidence 95.
Of the craft whose `handlingstats.xml` were walked (2048's base archive and Omega's team list; 2048's `dlc1`, `dlc2` and patch archives were not), one authors it: Auricom 2048's fourth craft, `0.2`.

## Ours

A hit that reaches an online player only through a correction does not say what struck, so it keeps `0.6` for `0.6` s, a LeachBeam included (**chosen, not measured**). `oag_raceplay::HitShakeRules` holds the LeachBeam answer (`oag_title::weapons::Weapons::leach_hit_shakes`) and each slot's factor; `oag_render::camera::shake::Shake`
applies the factor in every arm, as the original does. Tests: `hit_shake_ground_truth`.

## Cross-check

- **Omega (PS4): ported.** The same attribute is read into `+0x4bc` (`0x012f8f3f`, inside `0x012f1c50`), its archives ship the same Auricom craft, and its 2048 circuits read the `_2048` pair
  ([weapon-tables.md](../ps4-omega-eu/weapon-tables.md)). `hit_shake_ground_truth` runs both titles.
- **HD (PS3): checked, differs.** No `camera_shake` or `screen_shake` string in its executable; a LeachBeam arms nothing there either (`Ship_ApplyDamage` `0x000e7b44`).
- **Pulse (PSP): checked, differs.** `Ship_Damage` (`0x088439ac`) arms `0.6`, `0.6` for every weapon kind, the LeachBeam's included (confidence 85).
