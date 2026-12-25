# The camera shake of a weapon hit on 2048

2026-12-25. Static, `eboot-vita-2048-eu-v104.elf`; nothing was watched live.

## A weapon hit

`Ship_ApplyDamage` (`0x811c4414`, [bomb-and-hit-effects.md](bomb-and-hit-effects.md)) arms the shake for a person (`ship+0x58dc == 0`) on damage source `2` (a weapon), outside race mode `0xc`,
and for every weapon kind but `7` (LeachBeam). Magnitude and seconds are `0.6` and `0.6` (`0x3f19999a`), except where `GameMode_IsHdLineage` is false (a 2048 mode): there they are the
struck kind's `screen_shake_amount` and `screen_shake_time` out of the race's table `(&0x81577748)[*0x8157775c]`, at Omega's own offsets ([weapon-tables.md](../ps4-omega-eu/weapon-tables.md),
"The screen shake"). Confidence 90.

## Which table

`0x8157775c` (`0x81577748 + 0x14`) is the index into the five tables, loaded in the order their names sit in the program: `WeaponStats_Race`, `_Elimination`, `_Detonator`,
`_Race_2048`, `_Elimination_2048` (`0x8141c8e0`..`0x8141c970`). Confidence 85 for the order (read off the strings and Omega's matching loader, not this loader's code).

| Writes | By | Confidence |
| --- | --- | --- |
| `0` | `SpArcadeRaceManager_Construct` (`0x8117b1be`) | 90 |
| `1` | `SPEliminationRaceManager_Construct` (`0x8117fda0`) | 90 |
| `3` | the 2048 modes' shared set-up (`0x812af46c`) | 90 |
| `4` | the 2048 Eliminator, over the `3` (`0x812bf4a8`) | 90 |

So the program picks HD's unsuffixed pair on HD's managers and the `_2048` pair on 2048's modes.

**Ours, open:** 2048's HD and Fury add-on events still read the `_2048` pair. Their shake is right all the same, because the HD-lineage branch of `Ship_ApplyDamage` reads no table
for it: they arm `0.6`, `0.6` and no LeachBeam. A race outside an event runs 2048's modes, pack circuit or not (**chosen, not measured**: the original has no such race).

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
