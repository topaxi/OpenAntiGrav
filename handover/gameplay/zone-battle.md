---
status: ready-to-wire
titles: [hd, 2048, omega]
updated: 2026-12-21
summary: "Zone Battle races on HD, Omega and 2048 with Zone's stage render and ZONE TARGET row; open: AI spends, glow gain, hull look, end board"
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
and replay carriage of the cell target. Test: `zone_battle_ground_truth.rs`. Its second round
landed Zone's stage render stepped by the player's boost counter (`ZoneGrade::follow_boosts`)
and the Racebox `ZONE TARGET` row.

## Open

**Chosen, not measured (each named in code):**
- the AI's spends: boost on a full bar, never absorb, bar multiplier 1;
- a cell's target is its `NitroElim*` per rung (cell to `g_GameState+0xee` unread);
- the BOOST/ABSORB bar's fill shape and the board's per-row bars.

**Not drawn or not wired, seen against `data/reference/hd-zone-battle/`:**
- The full bar's glow (frame 06) is drawn (`AttackBarFullEffect`, `docs/formats/hd-hud.md`,
  Zone Battle) but blue and dimmer than the original's overbright white: the gain (an HDR
  scale, a bloom on the HUD, or the `AttackBarFullEffectRays` child, nested in the widget and
  not parsed) is unread.
- The Zone Battle hull look: the emissive outline craft of frames 04 to 09
  (`nitro_emissive_outlines`, unread). Ours flies the team's ordinary hull.
- ABSORB's hex shield material (`zonebattle_shield`, frame 11): ours shows the ordinary shield.
- The HUD's four `<ImageModel>` effects (`zone_battle_hud_*.vex`: the trigger hex, the
  full-bar rays) and the `AttackBar*End` caps.
- The end-of-race board's ZONE and PERFECT columns (frame 19): the board takes the zone
  standings' places, but its columns are the ordinary race's.
- Touch controls carry no BOOST or ABSORB button.
- 2048's Zone pad and Turbo posts (`ZONE_Pads`, `ZONE_Land`) are gated on `Mode::Zone` in
  `load/audio.rs`; whether mode 13 posts them on 2048 is unread.
- The HD gantry board for Zone Battle (measured: three chevrons, side triangles, stays after GO; ready to wire):
  `hd-gantry-zone-battle-detonator-boards-are-not-wired.md`.

**Checked live 2026-12-21** (`zone-battle-capture-2`, `rpcs3-capture.md`, "A second
look, with the state read from memory"): absorb, partial boost (`frac^2 * 8`), barrier
hit (-40 energy, -1020 bar, 1.0 s slow on held throttle), count-down (240 s then 1 per 5.0
s), win on the live target (tie-break not exercised) and death all match the law. For the wire: a fresh barrier sits about 5.2
units behind the craft and **follows it for 0.5 s**, then stays put; a consumed one holds
its pool slot about 1 s.

**Still unread:**
- Omega's stage source for mode 13 in its own `Environment_UpdateStageBlend`: ours steps the
  stage off the boost counter there as on HD and 2048.
- `craft+0x6960`, which turns a wall hit into a barrier-sized hit.
- The global `0x009389b4` that gates the human barrier-hit bar loss.
- The `0x20` flag a shielded pass should set on a barrier: not seen live (2026-12-21, sampled at about 30 ms).
- `Zone_UpdateCraftClass` (`0x0006c600`) is Zone Battle's spend function. Rename it together
  with `crates/title/src/race/announcer.rs` and the five docs that cite it.

## Next Steps

1. **AI bar lane (opus).** The original's `AttackPercentage`/`AbsorbPercentage`/
   `UseBarMinPercentage` and HD's `aiduelstats.xml` replace the full-bar rule in
   `RaceSim::advance_zone_battle` (entry points on the evidence page).
2. **Look lane.** The glow's gain and the other HUD `<ImageModel>`s (rays, trigger hex, boost
   icon) on the same drawer; then the hull and the shield material.
3. **End board.** ZONE and PERFECT columns off `ZoneBattle::racers`.
4. **Gantry board (ready to wire).** See the HD gantry thread. A shielded pass was measured
   2026-12-21 (`rpcs3-capture.md`, "A third look"): the law holds, the barrier stays, nothing charged.
