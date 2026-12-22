# Zone Battle rules on 2048

2026-12-21, `zone-battle-rules-re`. Program `/2048/eboot-vita-2048-eu-v104.elf`.
The law, the tuning map and the evidence are on HD's page,
[../ps3-hdfury-eu/zone-battle-rules.md](../ps3-hdfury-eu/zone-battle-rules.md);
this page records the 2048 functions that carry it, read against HD rule by rule.

2048 ships the same `data/xml/DuelStats.xml` (byte-identical to HD's, sha256
`99388ccce2d0354267c8536adc563d540ff2468b7a593cdd97a9f034de65f184`), and its
parser holds the same attribute strings (`ZoneTriggerPercent` `0x8148ddd8`,
`Data\XML\DuelStats.xml` `0x8148dfec`, read by `FUN_811a67c4`/`FUN_811a6e50`).

## The three readers

- **`ZoneBattle_UpdateRacing` (`0x81182bd4`)**, the single-player racing update.
  The race-time accumulator `+0x2b1f8` against `+0x2b1fc`, then a 5.0 s step
  (literal `5.0 <= fVar20`) that lowers the live target `DAT_8153fd30` by 1, not
  below 1, posting `"ZONEREDUCED"` (string `0x81485acc`). Per racer, the spend
  `0x81181872`, then the score update `0x81181ba6` only when the body's
  `+0x428` is above 10.0. The in-range cue `"TARGETINRANGE"` uses
  `frac^2 * (+0x2b528)` gated on `frac >= (+0x2b524)`. The win: with
  `+0x11d54 == 1`, a racer whose zone `+0x2b2c4 + i*0xc` is not below the live
  target calls `FUN_811743e4(rm, 3)` (the phase set). Standings sort by zone, ties
  by the u16 after it. At the head, the barrier warning at 500.0
  (`0x43fa0000`) with `"LBARWARNING"`. Confidence 80.
- **`ZoneBattle_UpdateCraftSpend` (`0x81181872`)**, HD's `Zone_UpdateCraftClass`:
  `frac = bar(+0x54) / (+0x31c)`; slot bit `0x40000` clear and the absorb button
  -> `FUN_811c5a74(frac * maxEnergy)`, slot `+0x210 = (+0x3c0)`; bit set ->
  `zone += frac^2 * (+0x338)`, `ZONEBAR_TRANS`, `ZONEADVANCE`, stage counter
  `+0x24 + v*4` plus one, **wrapping past 14 to 1** (HD wraps to 0), and slot
  `+500 |= 0x80000` when `frac >= (+0x33c)`. Confidence 80.
- **`ZoneBattle_UpdateCraftScore` (`0x81181ba6`)**, HD's `0x0006d0d0`: the
  passive tick `(+0x10)`, `zone += timer / (+0x3a0)`, the four bar awards scaled
  by `cos((zone/target) * pi/2 * (1 - (+0x3a8)))` (libm call with argument 1)
  and the AI multiplier `+0x2d4 + skill*0x20`, the damage reduction `(+800)`,
  the clamp to `(+0x31c)`. On each lap it also posts `POINTS_%d`, which HD's
  reader does not. Confidence 80.

Not read on 2048: the death and barrier-hit penalties, the respawn energy, the
damage replacement and the barrier drop. The two race-manager constructors are read below.

## Names

| Address | Name | Confidence |
| --- | --- | ---: |
| `0x81182bd4` | `ZoneBattle_UpdateRacing` | 80 |
| `0x81181872` | `ZoneBattle_UpdateCraftSpend` | 80 |
| `0x81181ba6` | `ZoneBattle_UpdateCraftScore` | 80 |

Why 80: every offset and constant agrees with HD's reading, a second binary
for the shape; nothing on 2048 was traced.

## The absorb's feedback (2026-12-22)

`ZoneBattle_ApplyAbsorb` (`0x811c5a74`, confidence 80, one caller: `ZoneBattle_UpdateCraftSpend`)
is HD's `0x000d9cf8` body for body: `Ship_SetShield(energy + amount)`, `FUN_811b59cc(craft)` where
HD calls `Ship_PlayAbsorbFeedback`, `slot+0x1f8 = 5`, then `Weapon_FireFromSlot` (`0x8120f7f8`).
**Ported**: this engine plays the title's absorb feedback on it.

## The constructors (second pass, 2026-12-21)

`SPNitroRaceManager_Construct` (`0x81182148`) and `MPNitroRaceManager_Construct`
(`0x81161c74`) both build the Zone Battle state through
`ZoneBattleState_Construct` (`0x811813bc`; MP through the thunk `0x8118152a`), at
`rm+0x2b1f0` and `rm+0x2bb1c`; it loads the tuning through `DuelStats_Load`
(`0x811a6e50`, which names `Data\XML\DuelStats.xml`). What differs from HD is on
[the HD page](../ps3-hdfury-eu/zone-battle-rules.md), "The barrier (second pass)":
one HUD file `Data\XML\2048_hud\ZoneBattle_HUD_HD.xml` for both, `MPTag_HUD.xml`
added in MP, and a `FatEffectManager` where HD builds `RibbonEffects`.

| Address | Name | Confidence |
| --- | --- | ---: |
| `0x811813bc` | `ZoneBattleState_Construct` | 80 |
| `0x811a6e50` | `DuelStats_Load` | 78 |

## The AI's bar law (2026-12-21, `zone-battle-ai-re`)

`WeaponAi_Update` (`0x811d664a`) opens with a mode-`0xd` branch that is HD's, term for term: the
law, its state and the confidences are on
[the HD page](../ps3-hdfury-eu/zone-battle-rules.md), "The AI's bar law". The per-skill block is
read at `rm + 0x2b4b8 + s*0x20` (`UseBarMinPercentage`, `AttackPercentage`, `AbsorbPercentage`,
`AttackBarMultiplier`, `UseBarWaitTime`), `s = g_skill_level`; the buttons are controller bytes
`+0x1d` (boost) and `+0x1f` (absorb); `rand` is scaled by `2^-31`. `0x811c20b8`..`0x811c20d2` turns
the boost byte into weapon id 14 for `Weapon_FireFromSlot`, which sets slot bit `0x40000`
(`0x8120f898`). `AI_UpdateCraft` (`0x8119dda4`) carries HD's `TurnOffSplineClamp*` switch round
`Ai_SnapToLane`, with the same compares. Outcome: **ported**: both run on 2048's Zone Battle
(HD's page, "What this engine runs"). Confidence 85; read statically.

| Address | Name | Confidence |
| --- | --- | ---: |
| `0x81181532` | `ZoneBattle_ComputeBarFraction` | 85 |
| `0x81181644` | `ZoneBattle_FindBarrierAhead` | 82 |
| `0x8120f7f8` | `Weapon_FireFromSlot` | 82 |
