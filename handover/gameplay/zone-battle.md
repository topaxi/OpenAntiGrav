---
status: ready-to-wire
titles: [hd, 2048, omega]
updated: 2026-12-21
summary: "Zone Battle races on HD, Omega and 2048; open: the AI bar law (read, ready to wire), effect colours, which shield shell"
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
- the AI's spends: boost on a full bar, never absorb, bar multiplier 1 (the law is read, Next Steps 1);
- a cell's target is its `NitroElim*` per rung (cell to `g_GameState+0xee` unread);
- the BOOST/ABSORB bar's fill shape and the board's per-row bars.

**Not drawn or not wired, seen against `data/reference/hd-zone-battle/`:**
- The HUD effects' material law (`nitrogauge_new`: `Colour`, `time`): the BOOST effect is cyan
  and the ABSORB effect green in the frames, ours white; the full bar is flatter than frame 06
  ([hd-hud.md](../../docs/formats/hd-hud.md#zone-battle)).
- Which shell mode 13 raises. Ours raises the team's `shipshield` (`hexagonalshield_rich`),
  teal and hexed as frame 11. `Data\Ships\Zone\shipshield` (`zonebattle_shield`, textures
  under `ships/zone/zonebattletextures/`) has no located loader: the executable names only
  `%s\%sshield.vex`, and which directory the craft carries in mode 13 is unread. The purple
  arcs round the craft (frames 04 and 11) are not traced either.
- The end board's team badges.
- Whether the original feeds `HUD_time_diff.xml` in this mode: ours draws it at a lap line.
- 2048's Zone pad and Turbo posts (`ZONE_Pads`, `ZONE_Land`) are gated on `Mode::Zone` in
  `load/audio.rs`; whether mode 13 posts them on 2048 is unread.
- The HD gantry board for Zone Battle (measured: three chevrons, side triangles, stays after GO; ready to wire):
  `hd-gantry-mode-boards-picture-checks.md`.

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

1. **Wire the AI's bar law (ready to wire; no Ghidra needed).** The law, pseudocode and
   confidences: [zone-battle-rules.md](../../docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md),
   "The AI's bar law". HD, 2048 and Omega run the same law on the same file, so wire it for all
   three. `aiduelstats.xml` has no reader: do not load it.

   1. **Parse** (`oag_tables::duel_stats`): add `Skill { use_bar_min, attack, absorb,
      bar_multiplier, use_bar_wait, clamp_off_after, clamp_off_chance, clamp_off_for, input }`
      from `<NoviceStats>`, `<SkilledStats>`, `<EliteStats>`. The first eight are attributes of
      the block's `<Values>`: `UseBarMinPercentage`, `AttackPercentage`, `AbsorbPercentage`,
      `AttackBarMultiplier`, `UseBarWaitTime`, `TurnOffSplineClampSecs` (an integer),
      `TurnOffSplineClampPercentage`, `TurnOffSplineClampDuration`. `input` is up to ten
      `<Input Zone LookAheadSecs turnMul>` rows. Missing attributes keep the constructor's
      defaults ("For the wire" on the page). `parse` returns `GamePlay` today, so give it a
      whole-file type or add a second function. Carry the race's one row in
      `zone_battle::Setup`, picked by `finished_thrust::rung(difficulty)` (Easy 0, Medium 1,
      Hard 2; a campaign cell's own rung where it has one).
   2. **State**: per slot `{ timer: f32 = 0.0, threshold: f32 = -1.0, last_bar: f32 = 0.0 }` in
      `oag_gameplay::ZoneBattleField`, written by `hash.rs::write_zone_battle`. `Default` gives
      a threshold of 0, which would boost at once: set `-1.0` where `start.rs` builds the field.
   3. **Decide** in `RaceSim::advance_zone_battle`, in place of the full-bar loop, in slot order,
      once per tick for each craft that is active, racing and not `person_flown`. Put the law in
      `oag_race::zone_battle` as a pure function of (state, bar, energy, barrier ahead, skill row,
      `ZoneTriggerPercent`, dt, rng) that returns boost, absorb or nothing. Keep the compares as
      written (`>` on the two gates, `<=` on energy and the rolls). Draw from `world.rng`
      (`next_f32`, `[0, 1)`) in the page's order, threshold, absorb, attack, and **only when the
      branch is reached**. Energy is `ship.physics.shield`, absolute.
   4. **Barrier ahead**: over `field.barriers.live()`, skipping consumed ones, the along-track
      gap from craft to barrier (fold as `field/fire_law.rs::fold`) in `0..=100`, and the
      straight-line distance no longer than that gap. The craft's own barriers count.
   5. **Multiplier**: pass `bar_multiplier` for an AI slot, 1.0 for a person, at all four awards
      (`award` for the pad, the roll and the perfect lap; `passive` for the perfect zone).
   6. **Tests.** Unit, on the pure function: no spend at bar 0.1 exactly or at `timer == wait`;
      a threshold drawn at `rand 0.9` caps at 1.0; a knock multiplies it by 0.6 and floors at the
      minimum, and a bar that rose since the draw is not knocked by a fall that stays above
      `last_bar`; energy 20.0 rolls absorb and 20.1 does not; a failed absorb roll still boosts
      in the same step; a failed roll restarts the wait. Parse: extend
      `hd_duel_stats_parse_to_the_read_numbers` (`crates/tables/tests/hd_weapons_ground_truth.rs`)
      with the three multipliers 0.5 / 1.0 / 1.5. Disc
      (`zone_battle_ground_truth.rs`, one more check over the loaded race): an AI at half a bar with threshold 0.4 boosts, where
      the old rule waits for a full one; an AI at 15 energy absorbs within a few tries. Update the
      module docs and `race-modes.md`, which call the spends chosen.

   Separate and smaller, **only for a race the original's driver flies**
   (`RaceSim::original_ai_active`): the `TurnOffSplineClamp*` switch skips the `driver.rail.snap`
   call (state `wait = 0.0`, `off_for = -1.0`), and the `Input` rows replace the controller's
   `look_ahead_secs` and `SteerMul` by the craft's zone. Page: "The rail switch". This project's
   own driver has no rail, so neither applies to it.
2. **Effect colour lane (opus).** `nitrogauge_new.rcsmaterial` fragment blocks
   (`scripts/ps3-microcode.py fp-file`): #2 and #5 take `Colour` (`0x02ab9f07`), `time`
   (`0x906b67ba`) and `0x0bccf172`/`0xe09f52a1`, take `RCP` of each `Colour` channel, and write
   output alpha from the unit-0 mask's **first channel** (#1 and #2: `TEX H0.x/H1.x` then
   `MOV H0.w`). Unread: which block the effect draws, the full law, and the CPU that binds
   `Colour` and `time`. Check our draw uses that channel as alpha.
3. **Gantry board (ready to wire).** See the HD gantry thread. A shielded pass was measured
   2026-12-21 (`rpcs3-capture.md`, "A third look"): the law holds, the barrier stays, nothing charged.
