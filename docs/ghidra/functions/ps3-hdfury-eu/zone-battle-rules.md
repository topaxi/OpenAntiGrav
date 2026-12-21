# Zone Battle rules: `DuelStats` to the race manager's readers

2026-12-21, `zone-battle-rules-re`. Program `/hdfury/EBOOT-ps3-hdfury-eu.elf`
(TOC `r2 = 0x008ad4d8` for every function below `0x32d5e0`), cross-read on
`/2048/eboot-vita-2048-eu-v104.elf` and Omega's v1.07 image. What is wired:
"What this engine runs".

Naming: the originals call this mode `NitroBattle` (`SPNitro`, `MPNitro`,
`NitroElim*`). In this engine it is **Zone Battle**; the original identifiers are
quoted only as evidence. HD mode id `0xd` (13) is single-player Zone Battle
(`GetMode()==13`, [rpcs3-capture.md](../../../reverse-engineering/rpcs3-capture.md),
"Zone Battle: the walk, the buttons and what a race shows"); `0x15` (21) takes
the same code with the multiplayer offsets.

Captured numbers quoted below come from that page's one-boot frame set
(Talon's Junction, AI Novice, target 30). Clocks are its `world_clock_s`.

## The rule table

Offsets are relative to the **Zone Battle state** `S` (below): `S = rm + 0x2dd8`
on `SPNitro`, `S = rm + 0x34f8` on `MPNitro`. The tuning block is `T = S + 0x154`.
Racer index `i = craft+0x6284`; place index `p` = the racer's slot in the
standings array `S+0xb4..+0xd0` (0 = first).

| Rule | Law | Reader | HD conf. | 2048 |
| --- | --- | --- | ---: | --- |
| Tuning | `Data\XML\DuelStats.xml`, `GamePlayStats/Values` and four tables, parsed into `T` (field map below) | `DuelStats_ParseGamePlayStats` `0x000be530` | 88 | same file, byte-identical (sha256 `99388ccc...de65f184`), same offsets |
| Passive gain | While `*(craft+0x6944)+0x4c4 > 10.0` (the body field [physics.md](physics.md) reads as engine thrust, 85, and [magstrip-wake.md](magstrip-wake.md) as speed; 2048 gates on the body's `+0x428` against the same 10.0), a per-racer timer `S+0x74+i*4` runs; every `S+0x10 = SecondsPerZone * 0.1` = **2.0 s** the zone `S+0xd4+i*0xc` gains `timer / SecondsPerZone` = **0.1** | `ZoneBattle_UpdateCraftScore` `0x0006d0d0`, gate in `ZoneBattle_UpdateRacing` `0x0006dabc` | 85 | match (`0x81181ba6`, gate `< 10.0` in `0x81182bd4`) |
| Bar fill | Bar `S+0x54+i*4` (u32, clamped to `MaxZoneAttackBarLevel` 3500) gains `round(Score * cos((zone/target) * (1 - IncreaseAttackBarScale) * pi/2) * m)` for: crossing a whole zone by passive gain (`ScorePerfectZone` 550, and the racer's u16 `S+0xd8+i*0xc` counts it: the standings' `PERFECT` column). Craft bit `0x1000000` voids the award and is cleared at every whole-zone crossing; it is set by a boost (`0x0006c854`), by **any damage above 0** in modes whose bit is in mask `0x206040` (13 and 21 among them; `Ship_ApplyDamage` writes `+0x6a64 \|= 0x1400020`), and by `FUN_000d6eb0` (`0x000d7240`, unread). So a zone in which the craft boosted or took any hit, a 0.15 wall scrape included, scores nothing, craft bit `0x200000` (`ScorePerfectLap` 700), `0x800000` (`ScoreBarrelRoll` 450), `0x4000000` (`ScoreSpeedPad` 325). `m` is 1 for a human, `AttackBarMultiplier` for the AI's skill. `IncreaseAttackBarScale` is 1.00, so the cosine is `cos(0) = 1` | `0x0006d0d0` | 82 | match |
| Bar loss on damage | `bar -= min(bar, damage * AttackBarReductionMultiplier)` when craft bit `0x400000`; the multiplier is 0 in the file, so inert | `0x0006d0d0` | 80 | match |
| Spend threshold | Either spend needs `frac = bar / 3500 >= ZoneTriggerPercent` (0.1) | `Zone_UpdateCraftClass` `0x0006c600` | 85 | match |
| BOOST | Slot bit `0x40000` set: `zone += frac^2 * MaxZoneIncrease` (8), bar to 0; for a human, cues `ZONEBAR_TRANS` and `ZONEADVANCE` and steps the per-viewport stage counter `S+0x24+v*4` (`rm+0x2dfc` on SPNitro) by one, wrapping past 14 to 0. Not "full bar only": any fill past 0.1 spends | `0x0006c600` | 85 | match, except the stage wraps to **1**, not 0 (`0x81181872`) |
| Barrier drop | On a boost with `frac >= LightBarrierTriggerPercent` (0.1): slot bit `0x80000`; `WeaponManager_DispatchFire` then calls `LightBarrier_Drop`, which spawns one barrier at the craft from the 16-slot pool, and if the owner already has `BarriersPerShip[ships]` (2 for 8 ships) alive, marks its oldest retired (`+0x40 \|= 0x80`). No drop while all 16 are in use; the manager's update frees slots ("The barrier", below) | `0x0006c600`, `0x0012b7dc`, `LightBarrier_Drop` `0x00119a70` | 80 | flag and offsets match (`0x81181872` sets `+500 \|= 0x80000`); drop function not read |
| ABSORB | Absorb button and `frac >= 0.1`: energy `+= frac * maxEnergy` (clamped), slot `+0x204 = 5` and fired (the shield), shield timer `slot+0x21c = ShieldTime` (5 s), bar to 0, craft `+0x5f40 = 1` | `0x0006c600` -> `ZoneBattle_ApplyAbsorb` `0x000d9cf8` -> `Ship_AddEnergy` `0x000d9b18` | 80 | match (`+0x210 = ShieldTime`) |
| Energy damage | In modes 0xd/0x15 the damage amount is replaced: ship contact (kind 1) `EnergyDamageShip` 0.1, weapon (kind 2, which is only the barrier here) `EnergyDamageBarrier` 40, wall (kind 0) `EnergyDamageWall` 0.15, or 40 when `craft+0x6960 > 0` (unread flag). The energy is written first; then `craft+0x7d20 = damage * cos((zone/target) * (1 - DecreaseDamageScale) * pi/2)`, so `DecreaseDamageScale` scales only the bar-reduction input (inert at 1.00 twice over) | `Ship_ApplyDamage` `0x000e7760` (`0x000e79f0`..`0x000e7a48`, tail `0x000e7e78`) | 78 | not read on 2048 |
| Barrier contact | A ship inside a barrier's sphere (radius `trigger_radius` 5, "The barrier", below) consumes it, queues `damage` 15 and `slowdown_time` 1.0 s on its slot, tags it source 10 and credits the owner (`LightBarrier_TestHits`); damage source 10 then runs `ZoneBattle_ApplyBarrierHit`: `bar -= min(bar, BarrierNitroBarDecrease)` (1020), `zone -= LightBarrierPenalty[p]` (0.0) floored at 0, passive timer reset. The human path runs only when `0x0001c978` is true: phase 2 (`rm+0x1970 == 2`) and the global word `0x009389b4` (TOC `0x008a5968`, 47 readers, unnamed) non-zero; the same gate wraps stat counters in `Ship_SetState` and `Ship_AddEnergy`, so it reads as "a counted race", not read further | `0x00118120`, `0x000e8af4` (human, jump-table case 10), `0x000e890c` (AI), `0x0006cbb0` | 75 | not read on 2048 |
| Death | Energy at or below 0 sets ship state 4; `Ship_SetState`'s cold path compares the mode (`r30`, loaded at `0x000e1ec4`) with 0xd at `0x000e2170` and calls `ZoneBattle_ApplyDeathPenalty`: `zone -= DeathPenalty[p]` (5.0) floored at 0, bar to 0, timer reset. Mode 0x15 goes through `0x0003f548` | `0x000e2844`..`0x000e2858`, `0x0006c4d8` | 82 | not read on 2048 |
| Respawn | Energy after reset `= min(maxEnergy, RespawnInitialShield[p] * maxEnergy)` (1.0, so full), guarded by mode 0xd/0x15 at `0x000e30c0` | `Ship_UpdateResetting` `0x000e3500`..`0x000e3548` | 80 | not read on 2048 |
| Target count-down | Race time `S+0x8 += dt` in phase 2; once it reaches `S+0xc = target * SecondsPerZoneCountDown` (30 * 8 = **240 s**), a second timer `S+0x14` steps the live target `g_GameState+0xee` down by 1 every **5.0 s** (TOC `-0x65c0`), never below 1, with announcer cue `ZONEREDUCED` | `ZoneBattle_UpdateRacing` `0x0006d958` (`0x0006da1c`..`0x0006da90`) | 85 | match (`0x81182bd4`, literal `5.0`, `ZONEREDUCED`) |
| Win | In phase 2 sub-state 1 (`rm+0x1974 == 1`), the first racer (in craft-array order) whose zone `>= g_GameState+0xee` (the live target) ends the race: `RaceManager_SetPhase(rm, 3)`, standings copied. Standings sort: zone descending, ties by perfect-zone count `S+0xd8+i*0xc` descending | `0x0006d958` | 85 | match (`+0x11d54 == 1`) |
| Target in range | Announcer `TARGETINRANGE` (once, latched `rm+0x31ca`) when the local player's `target - (frac >= 0.1 ? frac^2 * 8 : 0) <= zone` | `0x0006d958` | 80 | match |
| Barrier warning | The nearest barrier within 500.0 ahead raises HUD warning 8 and cue `LBARWARNING` once per barrier | `ZoneBattle_UpdateBarrierWarning` `0x0006c0b8` | 65 | match (`0x81182bd4` head, literal `"LBARWARNING"`) |

### What the captured numbers say

- **Passive 20 s per zone**: 0.1 per 2.0 s while thrusting is 20.0 s per zone; captured 20.3 and 19.8.
- **BOOST labels at partial bars**: `frac^2 * 8` with `frac` = the ABSORB label / 100: 0.186 -> 0.28, 0.529 -> 2.24, 0.894 -> 6.39; the HUD read +0.3, +2.2, +6.4. A full bar reads +8.0, and two full boosts moved the zone by +7.9/+8.0 shown (3.1 to 11.2, 13.0 to 21.2), the extra tenth being passive gain during the climb.
- **ABSORB**: energy 57 + 89.4 clamps to 100, as frame 12 shows; the shield timer read 4.1, 3.5, 0.4 against `ShieldTime` 5.
- **Death**: 7.6 -> 2.6 and 23.4 -> 18.4 are `DeathPenalty` 5.0. Race 1's unfilmed 0.9 -> 0.5 fits a death floored at 0 followed by 0.5 of passive gain (10 s); not filmed.
- **Barrier contact**: race 3's energy badge 50 at clock 874.6 and 9 at 880.5 with a barrier in view is a loss of 41 against `EnergyDamageBarrier` 40 (plus wall scrapes at 0.15 each). Consistent, not exact.
- **Race 2 ended with the winner at 29.0** (confidence 70): the win compares against the *live* target, which the count-down lowers to 29 at 245 s of racing. Race 1's GO is at clock 90.5 (lap clock 2.27 at 92.79) and its end photo at 339.2, so it finished within 248.7 s, before or at the first step (the winner read 30.0). Race 2's GO is not in the frame set; its whole span, end-race menu (438.7) to final standings (723.8), is 285 s, so a race of at least 245 s fits but is not pinned. Settling read: `g_GameState+0xee` (`*0x008a6e90 + 0xee`, u16) in a live race past 245 s, or the race-2 GO clock.

## The structure

**`ZoneBattleState_Construct` (`0x0006ce58`)** builds the state both managers
inherit as a secondary base: `SPNitro`'s constructors call it on `rm+0x2dd8`
(`0x0006e79c`), `MPNitro`'s on `rm+0x34f8` (`0x000405b8`). Its vtable is the
manager's own vtable `+0x50` (offset-to-top `-0x2dd8`), holding only the two
destructor thunks. `0x0006e4c0` is the byte-identical twin with no callers (the
other constructor of the pair, as in [race-manager.md](race-manager.md)).

| `S+` | Field | Init |
| --- | --- | --- |
| `0x8` | race time in phase 2 | 0 |
| `0xc` | count-down start, `target * SecondsPerZoneCountDown` | |
| `0x10` | passive tick, `SecondsPerZone * 0.1` | |
| `0x14` | count-down step timer | 0 |
| `0x1a` | u16 target at construction (`g_GameState+0xee`) | |
| `0x20` | HUD bar object (`+0x530`/`+0x53c`) | |
| `0x24 + v*4` | per-viewport stage counter (`rm+0x2dfc` on SPNitro): the writer `rm+0x2dfc` lacked in [zone-effectsettings-loader.md](zone-effectsettings-loader.md) | 1 |
| `0x2c..0x4c + v*4` | per-viewport HUD bar spring | 0 |
| `0x54 + i*4` | bar points (u32) | 0 |
| `0x74 + i*4` | passive timer | 0 |
| `0x94 + i*4` | last whole zone | 0 |
| `0xb4 + p*4` | standings order (racer ids) | `i` |
| `0xd4 + i*0xc` | zone (f32), then u16 perfect zones, laps, perfect laps, speed pads | 0 |
| `0x134 + i*4` | the racer's weapon slot | |
| `0x154` | the tuning block `T` | `DuelStats_Construct` |
| `0x3e4` | the `WeaponManager` (`0x0012cce8`, `0x14a0` bytes), whose mode-0xd/0x15 member is `LightBarrierManager` ([weapons.md](weapons.md)) | |
| `0x3e8`, `0x3ec` | barrier-warning latch, last lap | -1, 0 |

**`DuelStats_Construct` (`0x000bf3c0`)** fills `T` with defaults, then calls
**`DuelStats_Load` (`0x000bf100`)** on `Data\XML\DuelStats.xml` (TOC `-0x5010`
-> `0x00781048`). `DuelStats_Load` walks `<DuelStats>`; `NoviceStats`,
`SkilledStats`, `EliteStats` go to `DuelStats_ParseSkillStats` (`0x000bedf0`,
skill index 0/1/2), `GamePlayStats` to `DuelStats_ParseGamePlayStats`. Every
attribute name was read off the TOC (`-0x50c4`..`-0x5014`):

| `T+` | Attribute | Type | Default | File |
| --- | --- | --- | --- | --- |
| `0x1c8` | `MaxZoneAttackBarLevel` | int | 0 | 3500 |
| `0x1cc` | `AttackBarReductionMultiplier` | float | 0 | 0 |
| `0x1d0` | `ScoreSpeedPad` | int | 0 | 325 |
| `0x1d4` | `ScoreBarrelRoll` | int | 0 | 450 |
| `0x1d8` | `ScorePerfectLap` | int | 0 | 700 |
| `0x1dc` | `ScorePerfectZone` | int | 0 | 550 |
| `0x1e0` | `ZoneTriggerPercent` | float | 0.2 | 0.1 |
| `0x1e4` | `MaxZoneIncrease` | float | 10 | 8 |
| `0x1e8` | `LightBarrierTriggerPercent` | float | 1.0 | 0.1 |
| `0x1e8 + Pos*4` | `DeathPenalty Pos/ZoneDecrease` (Pos 1..8) | float | 10 | 5.0 |
| `0x208 + Pos*4` | `LightBarrierPenalty Pos/ZoneDecrease` | float | 5 | 0.0 |
| `0x228 + Pos*4` | `RespawnInitialShield Pos/Shield` | float | 0.5 | 1.0 |
| `0x24c` | `SecondsPerZone` | float | 10 | 20 |
| `0x250` | `SecondsPerZoneCountDown` | float | 7 | 8 |
| `0x254` | `IncreaseAttackBarScale` | float | 0.15 | 1.00 |
| `0x258` | `DecreaseDamageScale` | float | 0.15 | 1.00 |
| `0x25c` | `EnergyDamageWall` | float | 1 | 0.15 |
| `0x260` | `EnergyDamageShip` | float | 1 | 0.1 |
| `0x264` | `EnergyDamageBarrier` | float | 1 | 40 |
| `0x268` | `BarrierNitroBarDecrease` | float | 0 | 1020 |
| `0x26c` | `ShieldTime` | float | 5 | 5 |
| `0x26c + Ships*4` | `BarriersPerShip Ships/Barriers` | int | 2 | 2, 8, 5, 4, 3, 2, 2, 2 |
| `0x160 + s*0x20 + 8..0x14` | `TurnOffSplineClampSecs`, `...Percentage`, `...Duration`, `UseBarMinPercentage` | | "For the wire" | "The AI's bar law" |
| `0x170 + s*0x20 + 8..0x14` | `AttackPercentage`, `AbsorbPercentage`, `AttackBarMultiplier`, `UseBarWaitTime` | | "For the wire" | "The AI's bar law" |

`Pos` is 1-based in the file and the readers index with place `p` 0-based, so
`DeathPenalty Pos="1"` lands at `T+0x1ec` and is what place 0 (first) reads. The
same holds for the other three tables.

**HD's file.** `/data/xml/duelstats.xml` in HD's `DATA00.PSARC` (7327 bytes,
sha256 `99388ccce2d0354267c8536adc563d540ff2468b7a593cdd97a9f034de65f184`) is
byte-identical to 2048's `data/xml/DuelStats.xml`. Reproduce with
`python3 scripts/psarc.py cat <HD USRDIR>/DATA00.PSARC /data/xml/duelstats.xml`.
HD also ships `/data/xml/aiduelstats.xml` in `DATA05.PSARC` (2811 bytes,
`<AIDuelStats>`, different skill rows: Novice `AttackBarMultiplier` 1.0, Skilled
1.3, Elite 1.8). The EBOOT names only `Data\XML\DuelStats.xml`; who reads
`aiduelstats.xml`: nothing ("`aiduelstats.xml`: shipped, no reader found", below).

## Function notes

- **`SPZoneBattle_Update` (`0x0006e220`)**, `SPNitro`'s vtable slot 3
  (`0x00862af0 + 0xc`): `RaceManager_Update`, then a five-way jump on the phase
  `rm+0x1970` (table `0x0006e2b4`): 0 -> `0x0005e2d8`, 1 -> `RaceManager_UpdateCountdown`,
  2 -> `ZoneBattle_UpdateRacing`, 3 -> `0x0006b770`, 4 -> `0x0006b5f8`.
- **`ZoneBattle_UpdateRacing` (`0x0006d958`)**: `ZoneBattle_UpdateBarrierWarning`,
  `Zone_UpdateCraftClass` per racer, the count-down, `ZoneBattle_UpdateCraftScore`
  per racer above the thrust gate (TOC `-0x65cc` = 10.0), the in-range cue, the
  win, the standings bubble sort.
- **`Zone_UpdateCraftClass` (`0x0006c600`)** is the spend function: both its
  callers are Zone Battle managers (`0x0006d958` SP, `0x0003f6d8` MP), its
  thresholds are `T+0x1e0`/`+0x1e8` and its increment `T+0x1e4`. The name and
  [zone-advance.md](zone-advance.md)'s Zone-mode reading predate this page; the
  rename is left for a pass that also updates the code comment citing it.
- **`ZoneBattle_ApplyAbsorb` (`0x000d9cf8`)**: `Ship_AddEnergy(frac * maxEnergy)`,
  `Ship_PlayAbsorbFeedback`, slot `+0x204 = 5`, `Weapon_FireFromSlot`.
- **`Ship_AddEnergy` (`0x000d9b18`)**: energy `craft+0x5fa0 = min(energy + x,
  maxEnergy)` (`maxEnergy` from the craft's speed-class table `+0x90`), plus the
  HUD energy readout for a human. Confidence 72.
- **`Math_ComputeCos` (`0x00676fe8`)**: a stub to `_FSin` (`0x0042fbf0`) with
  `r4 = 1` (the quadrant offset), so cosine; every call site in `0x0006d0d0`
  loads `li r4,0x1` (`0x0006d3d8`, `0x0006d4a4`, `0x0006d574`, `0x0006d844`).
  The argument scale is TOC `-0x6608` = `0x3fc90fdb` = pi/2. Confidence 88.
- **`LightBarrier_Drop` (`0x00119a70`)**: clears slot bit `0x80000`, returns
  if the pool count `+0xa4` is 16, counts the owner's barriers and finds its
  oldest (`+0xc8`), reads the cap at `rm + ships*4 + 0x3198` (mode 0xd) or
  `+0x38b8` (0x15), marks the oldest `+0x40 |= 0x80` past the cap, then places
  the next pool entry at the craft (`craft+0x7840`) with owner `+0x44`.
- **`LightBarrier_ApplyHit` (`0x00118120`)**, a `LightBarrierManager` vtable
  method: finds a barrier by its network id (`0x00126b78` compares owner `+0x44`
  and serial `+0x48`), marks it hit (`+0x40 |= 0x80`), and for an owned barrier
  sets the victim's slot `+0x138 = 10`, `+0x13c` = owner. It is the message-side
  mirror of `LightBarrier_TestHits` (same writes), not the local hit test.
  Confidence 70.
- **`ZoneBattle_ApplyDeathPenaltyMP` (`0x0003f548`) and
  `ZoneBattle_ApplyBarrierHitMP` (`0x0003f490`)**: the same two penalties on
  `rm+0x34f8`, then a network post. Called only from code Ghidra had not
  disassembled (`0x000e2a00`, `0x000e87e8`), found by a raw `bl` scan of the
  text segment.

**Not disassembled by Ghidra.** `Ship_SetState`'s recorded body stops at
`0x000e1fcf` but its code runs to `0x000e2ec8`, and `Ship_ApplyDamage`'s tail
past `0x000e88d4` is likewise not code in the database. The death and barrier
calls above were read with a pseudo-disassembler; the database was not changed.

## 2048 and Omega

- **2048: ported structure, checked per rule above.** `FUN_81182bd4`
  (`ZoneBattle_UpdateRacing`), `FUN_81181872` (the spend, `Zone_UpdateCraftClass`'s
  counterpart) and `FUN_81181ba6` (`ZoneBattle_UpdateCraftScore`) use the same
  state offsets (`+0x31c`, `+0x334`, `+0x338`, `+0x33c`, `+0x3a0`, `+0x3a8`,
  `+0x3c0`, `+0x2d4`) and the same constants (5.0, 10.0, 500.0, pi/2). One
  difference: the boost stage counter wraps past 14 to **1** on 2048, to 0 on HD.
  2048 also posts a `POINTS_%d` cue on each lap. The 2048 constructors
  `SPNitroRaceManager_Construct`/`MPNitroRaceManager_Construct` were not re-read.
  Outcome: **ported** ("What this engine runs"). Names in
  [../vita-2048-eu-v104/zone-battle-rules.md](../vita-2048-eu-v104/zone-battle-rules.md).
- **Omega: ported** ("What this engine runs"). `NitroRaceManager_ConstructTuning`
  (base `0x012ac060`) is v1.07's `FUN_012c2090`
  ([../ps4-omega-eu/patch-v107-addresses.md](../ps4-omega-eu/patch-v107-addresses.md)),
  and in the v1.07 image (`eboot-ps4-omega-eu-v107.bin`) that function names
  `Data\XML\DuelStats.xml` and the same attribute names: it is HD's
  `DuelStats_Construct`/`DuelStats_Load`/`DuelStats_ParseGamePlayStats` inlined.
  `ZONEREDUCED` is used by `FUN_012bfce0` and `FUN_0128d6f0` (SP and MP updates by
  shape). The rule table's laws were not re-read on Omega; its `DuelStats.xml` is HD's byte for
  byte ("The AI's bar law", "2048 and Omega").

## The engine target

A Zone Battle craft's engine runs the Zone modes' auto-speed branch, `start + increment * n`
(`<Zone start="34" increment="4.4">`, the same block a Zone race reads), with **`n` the racer's
whole zones**: `ZoneBattle_UpdateCraftScore` loads the racer's zone `S+0xd4+i*0xc`
(`0x0006d354`), converts it with `fctidz` (truncation toward zero) and stores the integer with
`stw` to `craft(+0x5fac)+0x2d0` at `0x0006d364`, the field `Craft_UpdateThrottle`'s Zone branch
reads as the zone count ([detonator-speed.md](detonator-speed.md) lists `0x0006d364` among the
`+0x2d0` writers). Read with `llvm-objdump` on the EU `EBOOT.elf` (2026-12-21). Confidence 75:
the store is direct, but the throttle's read of `+0x2d0` in mode 13 was taken from the Zone
reading, not re-traced for this mode. The captured frames agree: the class name follows the
zone (`23.4 PHANTOM` to `18.4 SUB-PHANTOM` after a death).

Mode 13 reads `Data\Ships\Zone Battle\handlingstats.xml` before the Zone mask
([detonator-hull.md](detonator-hull.md), `Team_LoadHandlingStats`, 82).

## The HUD files

`Duel_HUD.xml` (`/data/xml/duel_hud/duel_hud.xml`, `0x0077b4a0`) is the Zone Battle layout:
`Duel_HUD_Damage.xml` (the zone counter in the energy hexagon: `Score`, `ShieldZoneTarget`,
`SpeedClass`, `ShieldBarText`), `Duel_HUD_AttackBar.xml` (`NitroBarLeft`/`Right`, the
`AttackBar*` halves, `DuelZoneAttackIncrease`/`DuelShieldAbsorbIncrease`) and
`Duel_HUD_positions.xml` (`ZoneTarget`, eight `PosTag`/`ZoneString`/`PlaceString`/`ZoneBar`
rows, `HighlightBar`). `scripts/ps3-toc.py attrib` puts its literal in two MP functions
(`0x00040560`, `0x000409e8`); the SPNitro constructor (`0x0006e738`) names only the four
`Duel_SplitScreen_HUD` files. Which function loads `Duel_HUD.xml` for a single-screen SP race is
not traced (confidence 70 that it is this file: it is the only single-screen layout with these
widgets, and the captured frames match it widget for widget). 2048 names
`Data\XML\2048_hud\ZoneBattle_HUD_HD.xml` (in `patch-v104`); Omega ships HD's
`Data/xml/duel_hud/duel_hud.xml`.

## What this engine runs (2026-12-21)

`oag_race::Mode::ZoneBattle`: the laws are `oag_race::zone_battle`, the tuning is
`oag_tables::duel_stats` parsed from the disc's `DuelStats.xml`, the barriers are
`oag_weapons::light_barrier`, the race wiring is `oag_raceplay::zone_battle`, the HUD is
`oag_hud::zone_battle` over the layouts above, and the barrier and shockwave models are drawn
from `lightbarrier_new.vex`/`_shockwave.vex`. Tests:
[zone_battle_ground_truth.rs](../../../../crates/raceplay/tests/zone_battle_ground_truth.rs)
(one check per rule row, the captured numbers) and the crates' unit tests.

The barrier stands 5.2 units behind its craft along the craft's forward and follows it for
0.5 s, then stands (`Pool::drop_behind`, `Pool::follow`; measured on RPCS3, 90:
[rpcs3-capture.md](../../../reverse-engineering/rpcs3-capture.md), Zone Battle, "Fresh
barrier"). Chosen, not measured (each named where it is coded): damage is seen as a drop in energy over a
tick; the perfect lap is a completed lap with no damage; the barrel-roll award pays on the
roll's arm; a campaign cell's target is its `NitroElim*` number for the rung (the HD cell screen
heads a `NitroBattle` cell `TARGET 15 (SKILLED)`); the BOOST/ABSORB bar's halves grow out from
the middle and the board's per-row bars are the zone over the target.

**The AI's bar (2026-12-21):** "The AI's bar law" below runs as written on HD, 2048 and Omega
(`oag_race::zone_battle::ai::AiBar::decide`, called per slot by
`RaceSim::advance_zone_battle`), through the boost and absorb a person's press takes, on the
race's one skill row: a campaign cell's rung, else the difficulty's. It draws from the world's
generator and its state is in the state hash. Only AI craft are decided for or take
`AttackBarMultiplier`: a remote person's craft is a person's, and so is one whose person is away
(ours: the original has no such seat). Three things differ from the original's barrier test, none of
them a number: the gap is between two positions projected onto our ring's segments
(`Course::progress_between`), where the original subtracts its own two track positions; on a
detour off the ring a position is read to the nearest sample only, so the straight-line term can
go either way within a sample's spacing there; and a track with no closed lap sees no barrier.
On Talon's Junction a barrier half a second ahead on a craft's own path is seen at 21 of 58 points:
on a straight the sideways offset makes the straight line the longer of the two, as "The barrier
test" says. Checked by `check_ai_spends`, `check_bar_multiplier` and `check_barrier_ahead`, and on
2048 and Omega by `check_loads_elsewhere`.

**The rail switch and the `Input` rows (2026-12-21)** run for opponents the original's driver flies
(`oag_ai::original::Field::set_zone_battle`, `RailSwitch`), on all three titles; this project's own
driver has no rail. `check_rail_switch`.

What it did to a race: Talon's Junction, Venom, eight AI craft, target 30, the original's driver,
the mean of seeds 1 to 3. Before, an AI boosted on a full bar only, never absorbed and earned at 1.

| Skill | | Boosts | Absorbs | Barriers hit | Deaths | Race, s | Winner's zone | Mean zone |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Novice | before | 14.0 | 0 | 12.3 | 2.3 | 122 | 30.1 | 18.4 |
| | now | 14.7 | 8.3 | 13.7 | 3.7 | 250 | 27.2 | 19.0 |
| Skilled | before | 15.3 | 0 | 11.7 | 3.7 | 123 | 32.8 | 19.4 |
| | now | 20.3 | 15.3 | 16.0 | 5.0 | 175 | 31.4 | 18.0 |
| Elite | before | 15.3 | 0 | 11.7 | 3.7 | 123 | 32.8 | 19.4 |
| | now | 21.3 | 12.3 | 13.7 | 4.7 | 121 | 32.4 | 16.2 |

`OAG_SWEEP=1 cargo nextest run -p oag-raceplay --run-ignored all --no-capture -E
'test(zone_battle_bar_sweep)'` prints each race, and the same on this project's own driver.
Skilled and Elite were one race before because both fly the original's driver at level 1
(`oag_ai::Difficulty::level`); the bar's row follows the other mapping, Elite on 2.

**The Zone look (2026-12-21):** the race loads Zone's grade and stage art
(`load/environment.rs::zone_grade`, `Mode::Zone | Mode::ZoneBattle`) and steps the stage off the
player's boost counter (`ZoneGrade::follow_boosts`, from `ZoneBattle::stage` and the boost's
tick): [zone-palette-select.md](zone-palette-select.md), section 2, and
[zone-effectsettings-loader.md](zone-effectsettings-loader.md), "a tenth pass". Checked by
`check_zone_look` (stage 1 at the start, stage 2 blending in after a full-bar boost). Against
2048: its fallback loader picks Zone's file for every mode but `0xe`
([zone-environment-fallback.md](../vita-2048-eu-v104/zone-environment-fallback.md)), so mode 13
takes Zone's there too: **checked, applies**, and the same wiring runs on the 2048 and Omega
loads, which have a Zone grade, with 2048's wrap to 1. Omega's own stage source for mode 13 is
not read: **not checkable** here without its `Environment_UpdateStageBlend`, named open on the
Zone Battle thread.

**The `ZONE TARGET` row (2026-12-21):** the steps of the Racebox's `NitroTarget` slider
(`racebox_definition.xml`, 15 to 55 by 5), opening on 30 (HD authors no `default`, Omega
`default="30"`); `oag_title::zone_battle::ZoneBattle::target_slider`. **Ported** to Omega (its
own file, `the_target_row_offers_the_steps_of_omegas_own_eliminations_slider`); 2048 has no
Racebox for the mode (its Zone Battle is a campaign cell): **checked, differs**.

**2048 and Omega:** both resolve every file the mode loads (`DuelStats.xml`, the Zone Battle
handling file, the two barrier models, the race table's `LightBarrier` block) and load a race
(`a_2048_zone_battle_loads_the_fury_packs_files`, `an_omega_zone_battle_loads_its_own_files`):
**ported**, on HD's laws, with 2048's stage wrap to 1. Their 13 `NitroBattle` cells launch.

## Entry points for the AI lane (not read here)

Read 2026-12-21: the next section.

`DuelStats_ParseSkillStats` (`0x000bedf0`) and its block `T+0x160 + s*0x20`;
the `AttackBarMultiplier` read in `0x0006d0d0` (`S+0x2d4 + skill*0x20`);
`AI_UpdateCraft` (`0x00102d70`, uses `rm+0x2dd8` at `0x0010319c`; the `Input`
rows in mode 0xd, [ai-stats.md](ai-stats.md)); `WeaponAi_Update` (`0x000fb928`,
`rm+0x2dd8` at `0x000fbbbc`, calls the barrier lookup `0x0006bee8`); who sets
the slot's boost bit `0x40000` and the absorb button `+0x84` `+0x1b` for an AI;
and `aiduelstats.xml`.

## The AI's bar law (2026-12-21, `zone-battle-ai-re`)

Static: Ghidra's decompile of `0x000fb928`, every branch re-read in `llvm-objdump`, and
the same function read on 2048 and Omega v1.07 (below). Nothing here was watched running.
`T` is the tuning block (`rm+0x2f2c` on SPNitro), `s = g_GameState+0xdc` the race's skill
level (0 Novice, 1 Skilled, 2 Elite, the rung every other AI table reads), one per race
and not per craft (`lwz r0,0xdc(r30)` at `0x000fbbe8`).

**The law is the mode-`0xd` branch at the top of `WeaponAi_Update`** (`0x000fb928`), taken
when the byte at `0x009384e1` is 0 and the mode is 13 (`0x000fb968`..`0x000fb984`). It runs
once per world step for each weapon AI ([weapon-ai-fire.md](weapon-ai-fire.md), "How it is
called"). Mode 21 (multiplayer) does not take it.

State per AI craft, in its `WeaponAi`: `timer` `+0x44` (seconds since the last try),
`threshold` `+0x3c` (the fill it wants; `-1` = not drawn yet), `last_bar` `+0x40`. The
constructor sets `timer = 0`, `threshold = -1` (`0x000fa580`..`0x000fa5b0`, the copy
`AIManager` calls; `0x000fa390`..`0x000fa3c0` the other).

```c
timer += dt;  button.boost = 0;  button.absorb = 0;            // 0x000fbb98..0x000fbbac, every step
bar = points / MaxZoneAttackBarLevel;                          // 0x0006b3e0, 0..1
if (!(bar > ZoneTriggerPercent)) return;                       // 0x000fbbdc, strict, 0.1
if (!(timer > UseBarWaitTime[s])) return;                      // 0x000fbc0c, strict, 2.0 s

if (threshold == -1.0) {                                       // 0x000fbc2c
    last_bar  = bar;                                           // 0x000fc230
    threshold = min(1.0, UseBarMinPercentage[s] + rand01());   // 0x000fc234..0x000fc274
} else if (last_bar > bar) {                                   // 0x000fbc38: the bar was knocked down
    threshold = max(UseBarMinPercentage[s], threshold * 0.6);  // 0x000fbc40..0x000fbc64
    last_bar  = bar;                                           // 0x000fbc58
}

if (energy <= 20.0 || barrier_ahead(craft, 100.0) >= 0) {      // 0x000fbc6c, 0x000fbc80..0x000fbc8c
    if (rand01() <= AbsorbPercentage[s]) {                     // 0x000fbc90..0x000fbcc8
        button.absorb = 1;  threshold = -1.0;                  // 0x000fbccc..0x000fbce0
    }
    timer = 0;                                                 // 0x000fbce4, pass or fail
}
if (!button.absorb && threshold <= bar) {                      // 0x000fbcf0..0x000fbd04
    if (rand01() <= AttackPercentage[s]) {                     // 0x000fbd08..0x000fbd40
        button.boost = 1;  threshold = -1.0;                   // 0x000fbd44..0x000fbd54
    }
    timer = 0;                                                 // 0x000fbd58, pass or fail
}
```

`rand01()` is `Libc_Rand() * 2^-30` (TOC `-0x40a0`), so `[0, 1)`. `-1.0`, `0.6`, `20.0`,
`100.0` and the `1.0` cap are TOC `-0x4038`, `-0x4050`, `-0x4084`, `-0x40fc`, `-0x4094`.

What it means, where a quick reading goes wrong:

- **Neither chance is per second.** A roll happens only once the wait has run out and its
  condition holds, and any roll restarts the wait. A condition that never holds rolls nothing
  and leaves the timer running, so the law is then evaluated every step.
- **The threshold is random, not the bar's use.** With the file's `UseBarMinPercentage` 0.3 it
  is uniform on 0.3 to 1.0 with the last 30 % of draws capped at a full bar. The file's
  `AttackPercentage` is 1.0 on all three skills, so an AI boosts on the first step its bar
  reaches the threshold with the wait over.
- **A knock is seen only against the bar at the last draw or knock.** `last_bar` does not follow
  a rising bar: drawn at 0.3, risen to 0.8 and hit down to 0.5 is not a knock.
- **A failed absorb roll does not end the step.** The boost check runs in the same step and may
  spend the bar.
- **Absorb needs no threshold**, only `bar > 0.1`: at 20 energy or less, or with a barrier in
  the way, 0.4 a try, one try per 2.0 s. The energy is absolute (`craft+0x5fa0`, read by
  `Ship_Shield` `0x000d1940`), not a fraction of the maximum.
- Position, place, the target, the player and any craft behind are not read. Low energy and a
  barrier ahead are the only race facts in the law.
- **The three skills differ only in `AttackBarMultiplier`** (0.5, 1.0, 1.5) in the shipped file.
  It multiplies all four bar awards of an AI craft (`0x0006d6a8`..`0x0006d6d4`, same `s`), so it
  sets how often the AI has a bar to spend.

| Branch or field | Unit, compare | Conf. |
| --- | --- | ---: |
| `ZoneTriggerPercent` gate | fraction, `bar >` | 88 |
| `UseBarWaitTime` | seconds, `timer >` | 88 |
| `UseBarMinPercentage` draw and cap | fraction, uniform added, capped at 1 | 88 |
| Knock: `* 0.6`, floored at `UseBarMinPercentage` | `last_bar > bar` | 86 |
| Low energy | `energy <= 20.0`, absolute | 86 |
| Barrier ahead | below | 82 |
| `AbsorbPercentage` | chance per try, `rand01 <=` | 88 |
| `AttackPercentage` | chance per try, `threshold <= bar`, `rand01 <=` | 88 |
| `AttackBarMultiplier` | factor on each award | 84 |
| `s` = `g_GameState+0xdc` | race-wide | 85 |

These rest on three executables compiled for three instruction sets that agree term for term.
They stay under 90 because none was watched.

**The barrier test, `ZoneBattle_FindBarrierAhead` (`0x0006bee8`, `(range, S, craft)`).** It
walks the live barriers in pool order and returns the first index that passes, else -1:
not consumed (flag `0x80`, `0x00117b60`); track gap `d` from the craft to the barrier
(`Ship_ComputeTrackGap`, `0x000d2a30`: the two track positions subtracted, folded into half a
lap either way, positive ahead) with `0 <= d <= range` (`0x0006bfec`..`0x0006bffc`); and
straight-line distance `<= d` (`0x0006c04c`). The last term drops a barrier off to the side:
on a straight a sideways offset makes the straight line longer than the gap. The
owner is not looked at. The same function with 500.0 drives the player's barrier warning.

**From button to spend.** For every craft whose role is 0 (person) or 2 (AI),
`Ship_UpdateEntity` in modes 13 and 21 (`0x000ebe24`..`0x000ebe34`, then `0x000ec164`..`0x000ec1b8`,
role 2 through `0x000eccec`) turns controller byte `+0x19` into slot weapon id 14 and calls
`Weapon_FireFromSlot`, whose case 14 (`0x0012dc28`) sets slot bit **`0x40000`**.
`Zone_UpdateCraftClass` reads the absorb byte `+0x1b` directly off the same controller record.
So an AI spends through the person's path, with the same `frac^2 * 8`, barrier drop and shield.
Confidence 84. The order of the AI, ship and race-manager updates inside one step was not
read; it can shift a spend by at most one step.

### The rail switch: `TurnOffSplineClamp*`

These three are the driver's, not the bar's. In `AI_UpdateCraft` (`0x00103110`..`0x00103234`,
`0x00104668`..`0x001046a4`), mode 13 with the `0x009384e1` byte clear, `craft+0x5ed8` set
(written by `Ship_Construct`, meaning unread) and the craft not finished (`craft+0x7002`):

```c
// driver+0x2c = wait (0 at construction), driver+0x30 = off_for (-1.0 at construction, 0x000ff1f8)
if (off_for < 0.0) wait += dt;                                 // 0x0010314c, 0x0010464c
if (wait >= (float)TurnOffSplineClampSecs[s]) {                // 0x00103210; an int in the block; 7
    wait = 0;
    if (rand01() <= TurnOffSplineClampPercentage[s])           // 0x00104694; 0.5
        off_for = TurnOffSplineClampDuration[s];               // 0x0010469c; 15 s
}
snap = true;
if (off_for > 0.0) { off_for -= dt; snap = false; }            // 0x00103220..0x00103230
...
if (snap) Ai_SnapToLane(driver, dt);                           // 0x00103ab8..0x001042c0
```

So on the shipped numbers an AI flies off the rail for 15 s with even odds every 7 s of being
on it, steering as usual but without the pull that puts it back on the line. The rail's own
blend state is not touched while it is off. `off_for` normally ends just below 0, which starts
the wait again. Confidence 85 (HD's page [ai-controls.md](ai-controls.md), "The Duel gap", read
the same at 70; the constructor's `-1.0` and the two other builds are what is new).

**What else mode 13 changes in the driver:** only the `Input` rows. `LookAheadSecs` and `SteerMul`
start as the class record's; then, for up to ten rows in file order, a row whose `Zone` is not 0
and is at or below the craft's fractional zone replaces both, and the walk stops at the first
row that fails (`0x00103234` on). `WeaponAi_Update` uses the race manager's state only for the bar and
the barrier test. **No mode-13 code steers an AI round a barrier**: the barrier pool's
position and liveness accessors (`0x00117b60`, `0x00117c70`) are called only by
`ZoneBattle_FindBarrierAhead` and the warning, and that result reaches only the absorb roll.
Confidence 78 (a `bl` scan of the text segment; an access that bypasses the accessors would be
missed).

### `aiduelstats.xml`: shipped, no reader found

`/data/xml/aiduelstats.xml` (`DATA05.PSARC`) has no reader in HD/Fury, confidence 90:

- No executable holds the text `aiduelstats` in any case: the HD/Fury disc, its 2.51 patch, 2048 1.04,
  Omega 1.07. Each holds `DuelStats` twice, the tag and `Data\XML\DuelStats.xml`.
- No executable holds a hash of the name: MD5 (what a PSARC entry is keyed by), CRC-32, its
  complement, FNV-1, FNV-1a, djb2 and sdbm, in both byte orders, over 24 path spellings.
- No other file names it: all 11,533 entries up to 4 MiB in HD's seven archives were decompressed and
  searched. Only `DATA05`'s own manifest lists it.
- The loader could not read it if pointed at it: `DuelStats_Load` walks a `DuelStats` element and
  this file's root is `AIDuelStats`.

It also lacks `UseBarWaitTime`, which the reader needs, and its comments are an earlier wording of
`duelstats.xml`'s: it reads as a superseded draft. Omega ships the same bytes (sha256
`ea10dfa0...17dfdf1`) in `data00.psarc`, with no reader either. Do not wire it.

### 2048 and Omega

Both ship HD's `duelstats.xml` byte for byte (Omega's `data00.psarc` copy has the same sha256,
checked 2026-12-21).

- **2048: ported.** `WeaponAi_Update` (`0x811d664a`) opens with the same
  branch: same three fields at the same offsets, same constants, same compares, `rand` scaled by
  `2^-31`. Its helpers are `0x81181532` (bar) and `0x81181644` (barrier ahead, 100.0, same three
  tests); the boost bit comes from `0x811c20b8`..`0x811c20d2` (weapon id 14) and `Weapon_FireFromSlot`
  (`0x8120f7f8`, `0x8120f898`). `AI_UpdateCraft` (`0x8119dda4`) has the rail switch and the `Input`
  walk. Confidence 85.
- **Omega: ported.** v1.07 `WeaponAi_Update` (`0x0134a720`) and `AI_UpdateCraft`
  (`0x012d9190`) carry both laws unchanged, with the barrier lookup at `0x012c3450`. How Omega turns
  the button into the spend was not traced. Confidence 84.

| Address | Name | Confidence |
| --- | --- | ---: |
| `0x0006b3e0` | `ZoneBattle_ComputeBarFraction` | 88 |
| `0x0006bee8` | `ZoneBattle_FindBarrierAhead` | 84 |
| `0x000d2a30` | `Ship_ComputeTrackGap` | 78 |

### For the wire

- Every number is authored; only `-1`, `0.6`, `20.0`, `100.0` and the cap of 1 are code constants.
- Defaults when an attribute is missing (`DuelStats_Construct`, `0x000bf3c0`): wait 1.0 s,
  minimum 0.1, attack 0.5, absorb 0.0, multiplier 1.0; clamp 10 s, 0.5, 10.0 s; each `Input` row
  `Zone` 0, `LookAheadSecs` 0.3, `TurnMul` 1.0.

## The barrier (second pass, 2026-12-21)

**Pool.** `LightBarrierManager` (`0x00118dc0`) owns 16 barrier entities
(`+0x64`..`+0xa0`) built up front by `LightBarrier_Construct` (`0x0013f988`) and a
live count `+0xa4`. `LightBarrier_Drop` places entry `[count]` and increments the
count; it refuses at 16. `LightBarrierManager_Update` (`0x00119918`, vtable slot 3)
walks the live entries: a barrier that is alive (`+0x40 & 1`) and not consumed
(`& 0x80`) runs `LightBarrier_TestHits`; every entry runs `LightBarrier_Update`; an
entry with flag 4 is cleared (`+0x4c = 0xff`, `&= ~8`), the count drops by one and
the last live entry is swapped into its place. So the pool is a swap-remove list,
reused as barriers finish. Confidence 82.

**Live, 2026-12-21** (three cold boots, [rpcs3-capture.md](../../../reverse-engineering/rpcs3-capture.md),
"A second look, with the state read from memory"): the player's barrier sits 5.15 to 5.19 units
behind the craft and follows it until its age reaches 0.5 s, then stays; a hit took exactly 40
energy, 1020 bar and no zone, with a 1.0 s slow on held throttle. Boost, absorb (seen once),
count-down, the win's live-target condition and death read as the table above. A shielded pass was
seen later the same day ("A third look" there): the barrier stays and nothing is charged; its `0x20` flag
was not observed, and slot `+0x21c` stays 5.0 while the HUD timer runs down. Confidence 90.

**Placement** (`LightBarrier_Place`, `0x0013e450`): serial `+0x70` from a global
counter, owner `+0x4c`, age `+0xc8 = 0`, flags `|= 9` (alive and armed), position
`+0xb0` from the weapon slot's drop point (`*(slot+4) + 0x30`, the slot pointer
`Zone_UpdateCraftClass` set to `slot+0xa0`), basis from the craft (`craft+0x7840`,
the negated `craft+0x7850` row); starts cue `LBARRIER_LAUN` on its own emitter
`+0x50`. Confidence 78.

**Hit test** (`LightBarrier_TestHits`, `0x00119458`, read with a
pseudo-disassembler: Ghidra stops at two AltiVec loads). `R =
table[*(0x009389a4+0xc)] + 0x1d4`, the mode's weapon table, whose `LightBarrier`
block `WeaponStats_ParseLightBarrier` (`0x0002ba28`) fills: `damage` -> `+0x1cc`,
`slowdown_time` -> `+0x1d0`, `trigger_radius` -> `+0x1d4`. Fury's
`weaponstats_race.xml` (`DATA00`) authors `damage="15" slowdown_time="1.0"
trigger_radius="5"`; base HD's copy has no block. Which table mode 0xd selects (the index at
`0x009389a4+0xc`) is unread; Fury's race table is the one that authors the block
([weapon-stats.md](../../../formats/weapon-stats.md)), so radius 5 assumes it. For every ship whose slot's
craft is local (`+0x628c` 0, human) or AI (2), remote ships skipped:
`d = ship(slot+0x90) - barrier(+0xb0)`, hit when `|dx|, |dy|, |dz| < R` and
`|d| < R` (a sphere of radius 5). The owner is skipped while the barrier's age is
under 0.5 s (`LightBarrier_IsOwnerImmune`, `0x0013e288`, `0x008aaae4` = 0.5), then
it can hit its own barrier. Confidence 80.

**A hit**, slot not shielded: the barrier is consumed (`+0x40 |= 0x80`, one ship
per barrier), and the victim's slot gets `+0x138 = 10`, `+0x13c` = owner,
`+0x120 += damage` (pending damage), `+0x130 += slowdown_time` (the slowdown timer
[plasma.md](plasma.md) and [detonator-mine.md](detonator-mine.md) also add to);
`+0x124 = 1` when the owner is the local player. `Ship_ApplyPendingDamage_q`
(`0x000e8de0`) then calls `Ship_ApplyDamage`, which in mode 0xd replaces the
amount with `EnergyDamageBarrier` 40 and runs `ZoneBattle_ApplyBarrierHit`.
**Shielded** (`slot+0x200 & 0x10`, the shield bit [shield.md](shield.md) reads
live): the barrier is only flagged `0x20` and survives; for a local human a
pass-through counter on the race manager can award trophy `0x2a`. That is the
card's "whilst shielded you can pass through Zone Barriers unhindered".
Confidence 80 (shield bit 85).

**Lifetime** (`LightBarrier_Update`, `0x0013ed48`; Ghidra's body stops at 84
bytes, the rest read with a pseudo-disassembler): age `+0xc8 += dt` every frame;
under 0.5 s a spawn-in path (`0x0013f290`, unread). A consumed barrier plays its
explosion (`0x0013e8f0`, the image names `WO_LIGHTBARRIER_EXPLO.POB`), runs its
shockwave model until `+0xec` reaches 0.95 s, then sets flag 4 once its emitter
is gone (`0x0013f4e8`). `0x00126c38` sets flag 4 when the owner craft no longer
exists (or, in modes 16 and up, has left). No age limit was found: an unhit
barrier stays until its owner drops one past `BarriersPerShip` (oldest consumed),
or the owner leaves. Confidence 72 for "no expiry" (the update is read except the
spawn-in path and the shield-pass branch `0x0013f0d0`).

**Models.** `LightBarrier_Construct` loads `Data\Weapons\lightbarrier_new.vex`
(`.rcsmodel`) and `lightbarrier_new_shockwave.vex`, binding material parameters
`Speed`, `Brightness`, `Distortion` and `Shockwave_scalar`. Cues in the image:
`LBARRIER_LAUN`, `LBARRIER_HIT`, `LBARRIER_HIT_PC`, `~LBARRIER_RADAR`.

**AI.** The drop needs only slot bit `0x80000`, which `Zone_UpdateCraftClass`
sets for any racer that boosts at `frac >= 0.1`, and `WeaponManager_DispatchFire`
walks every ship's slot. AI ships are hit-tested like humans. So an AI drops and
meets barriers as a human does; when it boosts is "The AI's bar law". Confidence 78.

**2048's constructors** (brief step 4). `SPNitroRaceManager_Construct`
(`0x81182148`) and `MPNitroRaceManager_Construct` (`0x81161c74`) build the state at
`rm+0x2b1f0` / `rm+0x2bb1c` through one function, `ZoneBattleState_Construct`
(`0x811813bc`; the MP call goes through the thunk `0x8118152a`), which loads
DuelStats through `DuelStats_Load` (`0x811a6e50`), as on HD. Differences from HD:
both load `Data\XML\2048_hud\ZoneBattle_HUD_HD.xml` (one HUD file; HD's SPNitro
picks between per-split HUD definitions), MP adds `MPTag_HUD.xml` as HD does, and
both build a `FatEffectManager` where HD's SPNitro builds `RibbonEffects`. The
single-player grid (racers `0`..`n-2` AI, the human last) and the player's
`0x2000` flag match. Confidence 80.

## Open

- The barrier's spawn-in for its first 0.5 s (`0x0013f290`: it re-reads the owner craft and the weapon table) and the slot drop point `slot+0xd0` relative to the craft.
- What `craft+0x6960` is (it turns a wall hit into a barrier-sized hit).
- Race 2's GO clock, to pin the 29.0 reading (above).
- Which code loads the barrier's model: `LightBarrierManager_Construct` loads no
  model by name here (its TOC strings are `WEAPON SYSTEM %d` and `AI track data`).
  This engine draws `lightbarrier_new.vex` and `_shockwave.vex`, the models every title
  ships under that name.
- The speed-class name and palette steps are the stage counter `S+0x24` read by
  `Hud_UpdateZoneSpeedClass` and the environment; that half is
  [zone-effectsettings-loader.md](zone-effectsettings-loader.md)'s.

## Names

| Address | Name | Confidence |
| --- | --- | ---: |
| `0x000bf3c0` | `DuelStats_Construct` | 85 |
| `0x000bf100` | `DuelStats_Load` | 85 |
| `0x000be530` | `DuelStats_ParseGamePlayStats` | 88 |
| `0x000bedf0` | `DuelStats_ParseSkillStats` | 80 |
| `0x0006ce58` | `ZoneBattleState_Construct` | 82 |
| `0x0006e220` | `SPZoneBattle_Update` | 82 |
| `0x0006d958` | `ZoneBattle_UpdateRacing` | 84 |
| `0x0006d0d0` | `ZoneBattle_UpdateCraftScore` | 82 |
| `0x0006c4d8` | `ZoneBattle_ApplyDeathPenalty` | 82 |
| `0x0006cbb0` | `ZoneBattle_ApplyBarrierHit` | 80 |
| `0x0006c0b8` | `ZoneBattle_UpdateBarrierWarning` | 65 |
| `0x000d9cf8` | `ZoneBattle_ApplyAbsorb` | 78 |
| `0x000d9b18` | `Ship_AddEnergy` | 72 |
| `0x0003f548` | `ZoneBattle_ApplyDeathPenaltyMP` | 72 |
| `0x0003f490` | `ZoneBattle_ApplyBarrierHitMP` | 72 |
| `0x00119a70` | `LightBarrier_Drop` | 80 |
| `0x00118120` | `LightBarrier_ApplyHit` | 70 |
| `0x00676fe8` | `Math_ComputeCos` | 88 |
| `0x00119918` | `LightBarrierManager_Update` | 82 |
| `0x00119458` | `LightBarrier_TestHits` | 80 |
| `0x0013ed48` | `LightBarrier_Update` | 72 |
| `0x0013e450` | `LightBarrier_Place` | 78 |
| `0x0013f988` | `LightBarrier_Construct` | 82 |
| `0x0013e288` | `LightBarrier_IsOwnerImmune` | 78 |
| `0x0002ba28` | `WeaponStats_ParseLightBarrier` | 88 |

Why not higher: no line here is runtime-verified; the frame arithmetic agrees
with five laws (passive rate, three partial boosts, absorb clamp, death 5.0,
barrier 40), which supports the reading but is one boot. 2048 agreeing on the
same offsets is a second binary for the law's shape, not a trace. A watch on
`S+0xd4` and `T+0x1e4` during a boost would move the boost and gain rows past 90.
