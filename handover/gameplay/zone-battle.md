---
status: ready-to-wire
titles: [hd, 2048, omega]
updated: 2026-12-22
summary: "Zone Battle races on HD, Omega and 2048; effect colours, shell and strip settled; open: gantry board, end glow, split-seat glow, HUD width"
size: S (70)
difficulty: easy (70)
---

# Zone Battle: wired, the look left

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
and the Racebox `ZONE TARGET` row. The AI's bar law, the rail switch and the `Input` rows landed
2026-12-21 (`zone-battle-ai-wire`) on HD, 2048 and Omega: evidence page, "What this engine runs".

## Open

**Chosen, not measured (each named in code):**
- a cell's target is its `NitroElim*` per rung (cell to `g_GameState+0xee` unread);
- the board's per-row bars.

**Not drawn or not wired, seen against `data/reference/hd-zone-battle/`:**
- The end glow differs from the original. Ours has a bright white panel outline from the first tick
  after the tip arrives (BOOST, 35 to 49 ticks after the press; ABSORB, 28 to 33). Reference frame 30
  shows no glow with the strip almost drained, and frames 39 to 51 of
  `28-boost-partial-b-film.mp4` (counted from 1) show only the dark liquid pattern, no white outline.
  The outline is the rays draw, whose `|N.V|` the original takes in object space. The picture's draw
  binds the eye from its own view (the origin), so next: does the per-node draw (`0x003e9ea0`,
  compiled ops) move it into object space, and if not, where does frame 06's rays' light come from?
  Frame 30's missing glow is unexplained. Do not touch `shade.wesl` before that
  ([zone-battle-hud-effects.md](../../docs/ghidra/functions/ps3-hdfury-eu/zone-battle-hud-effects.md#what-v-is-in-the-original-vertex-block-2)).
- The bar's end-glow models are drawn for the first view only, while the strip steps per seat:
  `Race::hud_models_shown` reads the player's slot (`crates/raceplay/src/camera.rs:402`) and
  `crates/game/src/app/race_stage.rs:924` draws one view, noting a split screen runs neither mode.
  Matters only if split screen ever offers Zone Battle.
- Our HUD is 6.8 % narrower than the Zone Battle reference frames (BOOST to ABSORB text 1050 px
  against 1120 at 1920x1080), cause unknown. Check the Safe Area setting of the capture profile
  behind `data/reference/hd-zone-battle/` against our 90 % default.
- The violet wash the magstrip arcs cast on the floor (frames 04 and 11) is fainter in ours. Those
  arcs are the magstrip's, not this mode's, and ours draws them
  ([magstrip-wake.md](../../docs/ghidra/functions/ps3-hdfury-eu/magstrip-wake.md)).
- The Amphiseum's scenery `lightbarrierframeglow` runs the HUD rays' unlit program with `Colour`
  and `Brightness`, and ours draws it as a plain glow. Not this mode's: pair that chunk against the
  original before giving it the law
  ([zone-battle-hud-effects.md](../../docs/ghidra/functions/ps3-hdfury-eu/zone-battle-hud-effects.md)).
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

1. **Gantry board (ready to wire).** See the HD gantry thread. A shielded pass was measured
   2026-12-21 (`rpcs3-capture.md`, "A third look"): the law holds, the barrier stays, nothing charged.
