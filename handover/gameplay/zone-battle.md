---
status: ready-to-wire
titles: [hd, 2048, omega]
updated: 2026-12-21
summary: "Zone Battle (HD mode 13, NitroBattle cells): every race rule read to an address with confidence; wire Mode::ZoneBattle next"
size: XL (30)
difficulty: hard (40)
---

# Zone Battle: rules read, no Mode yet

Naming: the originals call this mode `NitroBattle` and `NitroElim*`. In prose it is Zone Battle.

The rules lane (2026-12-21, `zone-battle-rules-re`) read every rule a race needs to
its reader. The law table, the tuning-block map, the 2048 and Omega checks and the
evidence are on [zone-battle-rules.md](../../docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md)
(2048's functions: [zone-battle-rules.md](../../docs/ghidra/functions/vita-2048-eu-v104/zone-battle-rules.md)).
The tuning is data: parse `Data\XML\DuelStats.xml` (HD `DATA00.PSARC`
`/data/xml/duelstats.xml`, byte-identical on 2048), never transcribe it.

## Open

**For lane 1c (wire), the rules in one list** (HD confidence; all but the
damage rows match 2048):

1. Zone gain: 0.1 zone every `SecondsPerZone * 0.1` s while thrust > 10 (85).
2. Bar fill: `Score * cos((zone/target) * (1 - IncreaseAttackBarScale) * pi/2) * m` for
   a passively crossed whole zone (perfect zone: voided if the craft boosted or took
   any damage in that zone), perfect lap, barrel roll, zone pad; clamp 3500 (82). Which craft events set the three flag bits (`craft+0x6a64`
   `0x200000`, `0x800000`, `0x4000000`) is not on that page: map them to our
   existing perfect-lap, barrel-roll and pad events, and check each before trusting it.
3. BOOST: any fill at or above `ZoneTriggerPercent` adds `frac^2 * MaxZoneIncrease`
   and empties the bar; also drops a barrier when `frac >= LightBarrierTriggerPercent`
   and steps the palette stage (85, barrier 80).
4. ABSORB: energy `+frac * max`, shield for `ShieldTime` s, bar emptied (80).
5. Barriers: a 16-entry swap-remove pool, `BarriersPerShip[ships]` per owner (oldest
   consumed), no age limit; a sphere of `trigger_radius` 5 (Fury's race weapon table)
   around the barrier; the first ship inside consumes it (owner immune for 0.5 s),
   takes `slowdown_time` 1.0 s, `EnergyDamageBarrier` energy, `BarrierNitroBarDecrease`
   bar, `LightBarrierPenalty[place]` zones; a shielded ship passes and the barrier stays.
   AI drops and is hit as a human is (78-82).
6. Damage replacement in this mode: wall 0.15, ship 0.1, barrier 40 (78).
7. Death: `zone -= DeathPenalty[place]` floored at 0, bar emptied (82). Respawn energy
   `RespawnInitialShield[place] * max` (80).
8. Target count-down: after `target * SecondsPerZoneCountDown` s of racing, the
   target drops by 1 every 5.0 s, floor 1 (85). Win: first racer whose zone reaches
   the live target ends the race; standings by zone, ties by perfect zones (85).
   This explains race 2's winner at 29.0 (70: race 2's GO clock is not pinned).

**Checked live 2026-12-21** (`zone-battle-capture-2`, `rpcs3-capture.md`, "A second
look, with the state read from memory"): absorb, partial boost (`frac^2 * 8`), barrier
hit (-40 energy, -1020 bar, 1.0 s slow on held throttle), count-down (240 s then 1 per 5.0
s), win on the live target (tie-break not exercised) and death all match the law. For the wire: a fresh barrier sits about 5.2
units behind the craft and **follows it for 0.5 s**, then stays put; a consumed one holds
its pool slot about 1 s.

**Still unread.**

- A shielded craft passing a barrier (the law says it stays): not seen live.
- The global `0x009389b4` that gates the human barrier-hit bar loss (`0x0001c978`).

- `craft+0x6960`: turns a wall hit into a barrier-sized hit.
- The barrier's model and draw (`LightBarrierManager` names no model; Omega's
  `lightbarrier_new.vex` pool of 16 is the lead), its size and its collision.
- The `NitroElim*` triple (20/15/12 on a `NitroBattle` cell): not read by the rule
  readers here; likely the cell's target. Read the cell-to-`g_GameState+0xee` path
  before wiring it as the target.
- On 2048: death, barrier hit, respawn, damage replacement and the drop function
  were not re-read (the readers that were match HD field for field). On Omega: strings
  and parser only.
- The AI's bar use (`AttackPercentage`, `AbsorbPercentage`, `UseBarMinPercentage`,
  HD's separate `aiduelstats.xml`): its own lane. Entry points are listed on the
  evidence page, "Entry points for the AI lane".
- `Zone_UpdateCraftClass` (`0x0006c600`) is Zone Battle's spend function; rename it
  together with the comment in `crates/title/src/race/announcer.rs` and the five
  docs that cite it.

**What our engine has.** `oag_race::Mode` has no Zone Battle variant;
`Mode::Other("NitroBattle")` is refused in `race_mode_for_cell`
(`crates/game/src/campaign.rs`). `RaceStage::campaign_tier` needs a value arm for it
(the medal is the place, `cell-medal-award.md`, confidence 70). The gantry boards
are listed for Omega and 2048, not HD ([hd-gantry-zone-battle-detonator-boards-are-not-wired.md](../rendering/hd-gantry-zone-battle-detonator-boards-are-not-wired.md)).
The hover rig's mask `0x206040` in `crates/hd/src/race.rs` already includes 13.

## Next Steps

1. **Lane 1c, wire (opus).** `oag_race::Mode::ZoneBattle` with the rules above, the
   tuning parsed from `DuelStats.xml` into `oag-tables`, the Racebox RACE TYPE row
   and the 13 campaign cells per title. Bound by determinism (`oag-race`,
   `oag-gameplay`). Acceptance: one HD Racebox race and one campaign cell to the
   end, with tests that fail if the boost square, the count-down or the death
   penalty is dropped.
2. **AI bar lane (opus)**, after or beside 1c.
3. **Capture (cheap).** A shielded pass through a barrier (absorb, then drive into
   one within 5 s).

## Shortest path per title

1. **HD / Fury (origin).** The Racebox RACE TYPE row offers Zone Battle in the
   original with no unlock (`rpcs3-capture.md`, "Zone Battle: the walk").
2. **2048 (Fury pack, 13 cells).** Same 13 `NitroBattle` cells and the same law;
   the stage wrap differs (to 1, not 0).
3. **Omega.** Follows 2048's wiring (the 2026-12-14 ruling).

Lane 2 comparison shots still need a craft pose per frame (none recorded in
`data/reference/hd-zone-battle/`).
