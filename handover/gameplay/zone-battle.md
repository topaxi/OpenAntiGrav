---
status: ready-to-wire
titles: [hd, 2048, omega]
updated: 2026-12-21
summary: "Zone Battle races on HD, Omega and 2048 (rules, HUD, barriers, cells, Zone stage render, ZONE TARGET row); open: AI spends, full-bar glow, hull look, end board"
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
- the barrier's drop point (the craft's position) and its first 0.5 s;
- the AI's spends: boost on a full bar, never absorb, bar multiplier 1;
- a cell's target is its `NitroElim*` per rung (cell to `g_GameState+0xee` unread);
- the BOOST/ABSORB bar's fill shape and the board's per-row bars.

**Not drawn or not wired, seen against `data/reference/hd-zone-battle/`:**
- The full bar's white glow (frame 06): `Duel_HUD_AttackBar.xml`'s `AttackBarFullEffect`
  (`zone_battle_hud_bars_full.vex`, a flat strip 2.3 by 0.18 units at `ModelZ -0.297`, one
  alpha-over batch, black vertex colours) and its `AttackBarFullEffectRays` child, with
  `BlendMode="add"` and a white `Colour`. Tried 2026-12-21 through the HUD's model drawer
  (`hud_medal.rs`, which the Detonator medals use) under both the medal's orbit camera and a
  fixed one-radian camera: nothing visible, because the HD model path lights the strip and the
  black vertex colour leaves it black. Needs an unlit additive path for a HUD `<ImageModel>`
  (the widget's `Colour` times the texture, `BlendMode` honoured) in `oag-mesh-render`; then
  the drawer shows it while `ZoneBattle::bar >= 1.0` (the readout's bar). The rays child is
  nested in the widget and was not parsed as a model of its own.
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
- The HD gantry boards for Zone Battle: `hd-gantry-zone-battle-detonator-boards-are-not-wired.md`.

**Still unread:**
- Omega's stage source for mode 13 in its own `Environment_UpdateStageBlend`: ours steps the
  stage off the boost counter there as on HD and 2048.
- `craft+0x6960`, which turns a wall hit into a barrier-sized hit.
- The global `0x009389b4` that gates the human barrier-hit bar loss.
- `Zone_UpdateCraftClass` (`0x0006c600`) is Zone Battle's spend function. Rename it together
  with `crates/title/src/race/announcer.rs` and the five docs that cite it.

## Next Steps

1. **AI bar lane (opus).** The original's `AttackPercentage`/`AbsorbPercentage`/
   `UseBarMinPercentage` and HD's `aiduelstats.xml` replace the full-bar rule in
   `RaceSim::advance_zone_battle` (entry points on the evidence page).
2. **Look lane.** The unlit additive HUD `<ImageModel>` path in `oag-mesh-render`, then the
   full-bar glow and the other HUD models; then the hull and the shield material.
3. **End board.** ZONE and PERFECT columns off `ZoneBattle::racers`.
