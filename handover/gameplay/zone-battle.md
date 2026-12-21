---
status: ready-to-wire
titles: [hd, 2048, omega]
updated: 2026-12-21
summary: "Zone Battle races on HD, Omega and 2048 (rules, HUD, barriers, cells); open: AI spends, palette grade, hull look, end board, ZONE TARGET row"
size: L (60)
difficulty: medium (60)
---

# Zone Battle: wired, the look and the AI law left

Naming: the originals call this mode `NitroBattle` and `NitroElim*`. In prose it is Zone Battle.

Rules and evidence: [zone-battle-rules.md](../../docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md)
(2048: [zone-battle-rules.md](../../docs/ghidra/functions/vita-2048-eu-v104/zone-battle-rules.md)).
What the engine runs: [race-modes.md](../../docs/gameplay/race-modes.md#zone-battle) and the
evidence page's "What this engine runs". The HUD: [hd-hud.md](../../docs/formats/hd-hud.md#zone-battle).

The wire lane (2026-12-21, `zone-battle-wire`) landed `Mode::ZoneBattle`. It covers every rule
row: passive gain, bar fill, BOOST and ABSORB, the barriers, fixed contact damage, death and
respawn, the count-down and the win. It also landed the Racebox mode row, the 13 campaign cells
on HD, Omega and 2048's Fury pack, the `Duel_HUD.xml` HUD, the barrier and shockwave models,
and replay carriage of the cell target. Test: `zone_battle_ground_truth.rs`.

## Open

**Chosen, not measured (each named in code):**
- the barrier's drop point (the craft's position) and its first 0.5 s;
- the AI's spends: boost on a full bar, never absorb, bar multiplier 1;
- a cell's target is its `NitroElim*` per rung (cell to `g_GameState+0xee` unread);
- the BOOST/ABSORB bar's fill shape and the board's per-row bars.

**Not drawn or not wired, seen against `data/reference/hd-zone-battle/`:**
- The palette grade per boost stage: the frames change palette after a boost (09). The stage
  counter is `ZoneBattle::stage`. Ours keeps the circuit's own grade (`load/environment.rs`
  loads the Zone grade for `Mode::Zone` only).
- The Zone Battle hull look: the emissive outline craft of frames 04 to 09
  (`nitro_emissive_outlines`, unread). Ours flies the team's ordinary hull.
- ABSORB's hex shield material (`zonebattle_shield`, frame 11): ours shows the ordinary shield.
- The HUD's four `<ImageModel>` effects (`zone_battle_hud_*.vex`: the trigger hex, the
  full-bar rays) and the `AttackBar*End` caps.
- The end-of-race board's ZONE and PERFECT columns (frame 19): the board takes the zone
  standings' places, but its columns are the ordinary race's.
- The Racebox `ZONE TARGET` row (frame 00, `FE_ZONE_TARGET`, the disc's `NitroTarget` slider
  15 to 55 by 5). The Racebox races at the title's default 30.
- Touch controls carry no BOOST or ABSORB button.
- 2048's Zone pad and Turbo posts (`ZONE_Pads`, `ZONE_Land`) are gated on `Mode::Zone` in
  `load/audio.rs`; whether mode 13 posts them on 2048 is unread.
- The HD gantry boards for Zone Battle: `hd-gantry-zone-battle-detonator-boards-are-not-wired.md`.

**Checked live 2026-12-21** (`zone-battle-capture-2`, `rpcs3-capture.md`, "A second
look, with the state read from memory"): absorb, partial boost (`frac^2 * 8`), barrier
hit (-40 energy, -1020 bar, 1.0 s slow on held throttle), count-down (240 s then 1 per 5.0
s), win on the live target (tie-break not exercised) and death all match the law. For the wire: a fresh barrier sits about 5.2
units behind the craft and **follows it for 0.5 s**, then stays put; a consumed one holds
its pool slot about 1 s.

**Still unread:**
- `craft+0x6960`, which turns a wall hit into a barrier-sized hit.
- The global `0x009389b4` that gates the human barrier-hit bar loss.
- `Zone_UpdateCraftClass` (`0x0006c600`) is Zone Battle's spend function. Rename it together
  with `crates/title/src/race/announcer.rs` and the five docs that cite it.
- A shielded craft passing a barrier (the law says it stays): not seen live.

## Next Steps

1. **AI bar lane (opus).** The original's `AttackPercentage`/`AbsorbPercentage`/
   `UseBarMinPercentage` and HD's `aiduelstats.xml` replace the full-bar rule in
   `RaceSim::advance_zone_battle` (entry points on the evidence page).
2. **Look lane.** Wire the grade per stage first: one Zone-family gate in
   `load/environment.rs`, plus a stage feed. Then the hull and the shield material, then the
   HUD models.
3. **ZONE TARGET row.** Copy the `TARGET` row's plumbing: `score_targets` becomes a second
   slider read off `NitroTarget`, then `Options::zone_battle_target`.
3. **Capture (cheap).** A shielded pass through a barrier (absorb, then drive into
   one within 5 s).
4. **End board.** ZONE and PERFECT columns off `ZoneBattle::racers`.
