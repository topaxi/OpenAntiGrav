---
status: re-first
titles: [hd, 2048, omega]
updated: 2026-12-21
summary: "Zone Battle (HD mode 13, the NitroBattle campaign cells): rules half-read from DuelStats; no Mode, no RE of its manager; 13 cells refused per title"
size: XL (30)
difficulty: hard (30)
---

# Zone Battle has authored rules, no Mode, and an unread manager

Naming: the originals call this mode `NitroBattle` and `NitroElim*`. In prose it is Zone Battle.

Scout read and capture, 2026-12-21. No code changed. No build run. Disc data read from
`data/extracted` only where stated.

## Open

**What the mode is (evidence, not a finished law).**

- **Mode id.** HD's `GetMode()` is 13 for Zone Battle, 14 Detonator, 6 Zone, 8 Eliminator. Read from a live `TTY.log` in a menu walk: [rpcs3-capture.md](../../docs/reverse-engineering/rpcs3-capture.md), "Single Player" (lines 1488-1491). Confidence 85. Id 21 (0x15) also exists on HD, not only on Omega: its ModeManager is `MPArcade`'s and its weapon manager is `LightBarrierManager` alone ([mode-manager.md](../../docs/ghidra/functions/ps3-hdfury-eu/mode-manager.md), [weapons.md](../../docs/ghidra/functions/ps3-hdfury-eu/weapons.md)). The PS4 gantry branch also maps 13 and 21 to the Zone Battle board (`crates/omega/src/loading.rs`, line 159). Reading: 21 is likely a multiplayer Zone Battle. Unread.
- **Race manager.** The HD name is `SPNitro` (single player, `0x0006e738`/`0x0006ee38`) and `MPNitro` (multiplayer, `0x00040560`/`0x000409e8`), both in [race-manager.md](../../docs/ghidra/functions/ps3-hdfury-eu/race-manager.md). `MPNitro` loads `MPTag_HUD.xml` ([race-hud.md](../../docs/ghidra/functions/ps3-hdfury-eu/race-hud.md), line 135). Their `Update` functions are unread.
- **Campaign shape.** `mode="NitroBattle"`, `AICount="7"`, `Weapons="off"`, `damage="on"`, `laps="0"` on the 2048 Fury-pack copy of `plugins/grids/grid_08.xml` (2048's Vita archives; `grid8` is Fury-only). The `AICount` and `laps` values are also held to the HD disc by `crates/hd/tests/campaign_grids_ground_truth.rs`. So it is a single-player race with AI. Whether `MPNitro` is the multiplayer half or the same race is open.
- **Medal.** A `NitroBattle` cell's medal is the finishing place, `<=` with no flip. Confidence 70 ([cell-medal-award.md](../../docs/ghidra/functions/ps3-hdfury-eu/cell-medal-award.md)). Only the medal side is read.

**Rules: DuelStats (read as a file, not as law).**

- `DuelStats.xml` is named on the HD disc (`Data\XML\DuelStats.xml`, string `0x00781048`, in DATA00 or DATA05; [ai-stats.md](../../docs/ghidra/functions/ps3-hdfury-eu/ai-stats.md), line 53).
- `AI_UpdateCraft` applies its `Input` rows only in mode `0xd` ([ai-stats.md](../../docs/ghidra/functions/ps3-hdfury-eu/ai-stats.md), "The Duel override", line 117). This ties the file to Zone Battle. Confidence 70.
- **Which copy I read.** Only 2048's copy was read: `data/xml/DuelStats.xml`, from 2048's own archive, pulled out by an earlier 2048 extraction. HD's copy is not extracted (`data/extracted/ps3/hdfury-eu/PS3_GAME/USRDIR/` holds only the compressed `DATA00`..`DATA06.PSARC`). So HD's copy is not diffed. Every value below is 2048's copy. Treat them as HD's only after a diff. Extract HD's with `just unpack --help` (it builds `oag-unpack`; run it under the gate lock, then diff `DuelStats.xml` against 2048's).
- **Authored content** (XML comments and attributes, confidence 60 as law):
  - A nitro bar (`MaxZoneAttackBarLevel` 3500). It fills from speed pads (`ScoreSpeedPad` 325), barrel rolls (450), perfect laps (700) and perfect zones (550).
  - It spends at `ZoneTriggerPercent` 0.1. At the top it adds `MaxZoneIncrease` 8 zones, and at the trigger it drops a light barrier (`LightBarrierTriggerPercent` 0.1).
  - Barriers per ship depend on the field size (2 per ship alone, 8 for two ships, then down to 2).
  - A death costs `ZoneDecrease` 5.0 at every place. A light-barrier hit costs 0.0. A respawn gives shield 1.0.
  - `SecondsPerZone` 20 and `SecondsPerZoneCountDown` 8.
- **Per-skill AI rows** (`NoviceStats`, `SkilledStats`, `EliteStats`): `AttackPercentage` 1.0 for all three, `AttackBarMultiplier` 0.5, 1.0 and 1.5. These are an AI behaviour lane, not a rules lane.
- **Points table** (`Rankings.xml`, 2048 copy): "Multiplayer Nitro Battle" gives 16/14/12/10/8/6/4/2 for 5 to 8 players and 10/8/6/4 for 2 to 4. Read, not wired.

**The NitroElim triple.** On a `NitroBattle` cell, `NitroElimElite`/`Skilled`/`Novice` are 20/15/12 (HD `grid8`, `campaign_grids_ground_truth.rs`). On `Elimination` they are 200. What they count is unread. Zones is the likely reading, unverified; the value is recorded as the score the race ends on. Do not wire it as zones until read.

**Corrections to the brief.**

- The NitroBattle refusal is **13 cells on each title**, not 25 on Omega. Detonator has launched since 2026-11-22 (`race-campaign.md`, "Detonator cells launch"), so the 25 is stale. The same 13 are refused on HD, Omega ([omega-status.md](../../docs/formats/omega-status.md), line 881) and 2048's Fury pack ([2048-dlc.md](../../docs/formats/2048-dlc.md), census table).
- `NitroTarget` (15 to 55) is Zone's online target, not Zone Battle's ([online-lobby.md](../../docs/networking/online-lobby.md), line 78). Not part of this thread.

**What our engine has.**

- `oag_race::Mode` has no Zone Battle variant. `Mode::Other("NitroBattle")` is refused in `race_mode_for_cell` (`crates/game/src/campaign.rs`, around line 1203).
- The nearest relatives are `Mode::Zone` (a zone count with no target; `opponent_count` 0, `crates/race/src/mode.rs` around line 562) and `Mode::Eliminator` (a full grid, kill-count end).
- `oag_title::adverts::GantryMode::ZoneBattle` exists. Its board `321Go_HD_Zone_Battle.vex` is listed for Omega (`crates/omega/src/lib.rs:596`) and 2048 (`crates/2048/src/lib.rs:640`). `rg ZoneBattle crates/hd` finds nothing, so HD does not list it (checked 2026-12-21). Those boards are not wired ([hd-gantry-zone-battle-detonator-boards-are-not-wired.md](../rendering/hd-gantry-zone-battle-detonator-boards-are-not-wired.md)).
- `hd/src/race.rs:1135`: the hover rig's mask `0x206040` already includes 13.

**What is unread.**

1. HD's own `DuelStats.xml` (diff against the 2048 copy).
2. The `SPNitro` and `MPNitro` `Update` functions, and the stage counter `rm+0x2dfc`, which has no recorded writer.
3. Any reader of the bar, barriers, zone decrement or light-barrier drop. These are the rules themselves.
4. What the `NitroElim*` triple counts, and the mode-13 end-of-race branch in `0x0005ac00`.
5. Whether `MPNitro` is two-player.
6. `zonebattle_shield` (the shield material, [omega-2048-shield-shell-and-palette.md](../rendering/omega-2048-shield-shell-and-palette.md)), `ZONEBAR_TRANS` (the cue) and the `zone_battle_hud_*` models.
7. The light barrier as a player-dropped object. `LightBarrierManager` is in weapons.md as "not a weapon", but DuelStats names a barrier the player spends the bar on. Omega's pool of 16 `lightbarrier_new.vex` items is in [omega weapons](../../docs/ghidra/functions/ps4-omega-eu/weapons.md) (`0x0134aae0`, confidence 87).

**Lineage check (CLAUDE.md, "A 2048 finding is checked against Omega").**

- 2048 (Vita): the `Duel_HUD` files, the Nitro Battle rankings and `DuelStats` exist, so the rules are not HD-only. Not diffed.
- Omega: the `0x15` mode, the `LightBarrierManager` pool and the board are present. The rules are not read there.
- Result for this scout: **checked, applies, not wired** for the DuelStats copy on 2048. Not checked for HD. Not checkable yet for Omega (rules unread).

**Stale docs (fix in a docs lane, not here).** [mode-manager.md](../../docs/ghidra/functions/ps3-hdfury-eu/mode-manager.md) and [weapons.md](../../docs/ghidra/functions/ps3-hdfury-eu/weapons.md) still say Zone Battle is unassigned. `rpcs3-capture.md` lines 1488-1491 already give 13 as Zone Battle.

## Next Steps

1. **Lane 1, RE (opus, XL: split it).** Start from the HD EBOOT (`program=/hdfury/EBOOT-ps3-hdfury-eu.elf`).
   - The string `Data\XML\DuelStats.xml` at `0x00781048`. Its xrefs lead to the `GamePlayStats` parser. Each attribute is written to a RaceManager offset. Their readers are the law.
   - Then the `SPNitro` vtable at `0x0006e738`/`0x0006ee38`, for its `Update`.
   - Then the writer of `rm+0x2dfc` (the recipe in [detonator-races-its-stages-without-mines-emp-or-auto-speed.md](detonator-races-its-stages-without-mines-emp-or-auto-speed.md), "Zone Battle").
   - Cross-read 2048's `SPNitroRaceManager_Construct` `0x81182148` and `MPNitroRaceManager_Construct` `0x81161c74` (both named at 90 in `vita-2048-eu-v104/names.tsv`). Omega's `NitroRaceManager_ConstructTuning` is the third.
   - Confidence on the first split: 60.
2. **Lane 2, wire (after lane 1).** Add `oag_race::Mode::ZoneBattle`, then the chooser and `campaign_tier` arm. Bound by determinism: `oag-race` and `oag-gameplay` are simulation crates (`docs/architecture/determinism.md`). Any change to order or arithmetic is a sim change, not a tweak.
3. ~~**Lane 3, capture.**~~ Done 2026-12-21: frames in `data/reference/hd-zone-battle/`, method and findings in [rpcs3-capture.md](../../docs/reverse-engineering/rpcs3-capture.md), "Zone Battle: the walk, the buttons and what a race shows".
4. **Acceptance for lane 1:** each rule row (bar fill, spend, barrier drop, death, respawn) cites an address and a reader, with confidence on each row.
5. **Acceptance for lane 2:** one race of `Mode::ZoneBattle` on HD in the front end, and the medal cell read as a place.

Keep the AI bar behaviour (`AttackPercentage` and friends) as a separate opus lane.

**For lane 1 to explain** (one boot of HD, [rpcs3-capture.md](../../docs/reverse-engineering/rpcs3-capture.md), "Zone Battle: the walk..."; 2048's `DuelStats.xml` values in brackets, not yet tied by a reader):

- BOOST (Triangle) at a full bar reads +8.0 and jumps the count by it (`MaxZoneIncrease` 8). ABSORB (Circle) reads +100.0 and gives a timed shield.
- The count rises on its own, about 20 s per zone (`SecondsPerZone` 20).
- A death costs 5.0 zones (`ZoneDecrease`) and the energy badge reads 0.
- A hex barrier stands on the track (light barrier?). Its owner, trigger and damage are unread.
- The winner ended at 30.0 in one race and at 29.0 in the next with target 30: the end condition needs reading.
- BOOST reads +0.3, +2.2 and +6.4 at partial bars; whether a partial-bar boost spends what its label shows is unread.
- The speed-class name and track palette climb with the count; standings carry a `PERFECT` column and loyalty.

Lane 2 comparison shots: ours at the same track position still needs a craft pose per frame (none recorded).

## Shortest path per title

1. **HD / Fury (origin).** The Racebox RACE TYPE row already offers Zone Battle in the original (`rpcs3-capture.md`, lines 1488-1491), so the mode is reached from the Racebox. Ours needs `Mode::ZoneBattle` (lane 2) before it can race at all. The 13 campaign cells come after that.
2. **2048 (Fury pack, 13 cells).** Same 13 `NitroBattle` cells, same `Mode` as HD. Whether 2048's own menu offers Zone Battle outside the campaign is unread.
3. **Omega.** The same 13 cells. No lane of its own (the 2026-12-14 ruling: Omega work only when 2048 work wires into it too): it follows 2048's wiring.

Corrections to the brief: 13 cells per title, not 25 on Omega, since 12 Detonator cells launched on 2026-11-22.

**Next:** lane 1 RE. Opus, XL, split it (rules read first, then the AI). Runnable now with Ghidra up on `/hdfury/EBOOT-ps3-hdfury-eu.elf`. Estimate: a day or more for the rules read.
