---
status: re-first
titles: [pulse]
updated: 2026-12-01
summary: "Tournament and Head2Head are built; open: four unread globals, live checks, HUD leftovers, quit walk for other modes"
---

# Tournament and Head2Head are built; reads and live checks are open

The modes are documented in [race-modes.md](../../docs/gameplay/race-modes.md#tournament) and
[its Head2Head section](../../docs/gameplay/race-modes.md#head2head), with the laws on
[tournament.md](../../docs/ghidra/functions/psp-pulse-usa/tournament.md),
[head2head.md](../../docs/ghidra/functions/psp-pulse-usa/head2head.md) and
[campaign-quit.md](../../docs/ghidra/functions/psp-pulse-usa/campaign-quit.md).

## Open

- **Chosen, not measured**: an opponent wrecked at the tick a leg ends is not zeroed (only a wrecked
  person is, `oag_race::tournament::points_for_place`). The Head2Head opponent's team follows
  `teams_for_slots` (the original flew Qirex on `grid4_5_2` and Goteki 45 on a custom race), and its
  grid slot is extrapolated.
- **No save/resume between legs**: `Tournament_SaveProgress`/`_LoadProgress` are read, not reproduced.
  A resumed original grids a tie by its standings screen instead
  ([grid.md](../../docs/ghidra/functions/psp-pulse-usa/grid.md#a-tournament-keeps-its-field-measured-2026-11-30)).
- **The later-leg grid's tie order** is inferred from one in-session tie, and what sorted the
  original's list before leg 3 is unidentified (same section). A fourth-leg read with a tie would
  settle it.
- **`DAT_08b30fa0`'s write site**: narrowed to the `Team Selection` confirm to `Launch Game` window.
- **`DAT_08b31158+0xdc`'s meaning**: "a live tournament in progress" fits every write seen, unconfirmed.
- **The leg-name hash to `PI_Track` pointer resolution** `Tournament_AdvanceLeg` appears to read from a
  different array than `DAT_08b31158`'s leg hashes.
- **`DAT_08b34320`'s identity** and the reset condition of its `+0x90` between tournaments.
- `param_1+0x98`'s writer (`tournament.md`, "What is not determined"): the leg table's row order depends
  on it and is drawn as finish order on behavioural evidence.
- **The player's tag is not drawn**: in a one-person Head to Head the original prints the profile tag on
  the player's row, ours draws the ordinal alone (`own_team` is `None`,
  `crates/raceplay/src/telemetry.rs`), and the Eliminator kill column carries the team name there
  ([hud.md](../../docs/ui/hud.md), chosen). A stored tag now exists
  ([player-name.md](../../docs/ui/player-name.md)), so this is ready to wire.
- Head2Head HUD: the id at `craft+0x798` was not read at a breakpoint, the player row's throb law is
  unread, and the multiplayer branch is unread.
- A Head2Head cell watched live to its finish and medal (place 1 gold is decompile only).
- `FUN_088099b4`, the test that picks `Show Unlocks`' redirect, and a quit walk of the Time Trial,
  Speed Lap, Zone, Elimination and Tournament cells.
- HD/Fury's quit destination and cursor, and a pause menu with CONTINUE: escape discards a campaign race
  here (chosen).
- Omega launches Head2Head cells with one opponent already; its own rules are unread.

## Next Steps

- Wire the stored tag onto the player's Head to Head row and the kill column.
- Walk a Head2Head cell on PPSSPP to its finish, reading the medal and the field size.
- The four globals are facts about the original that change no behaviour here: take them only with a
  live Ghidra pass already open.
