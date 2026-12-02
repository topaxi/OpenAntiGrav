---
status: measure
titles: [pulse]
updated: 2026-12-02
summary: "Pulse end-of-race leftovers: boost column on lap 1, Eliminator DNF word, loyalty branches, Default face, still trophy"
categories: [frontend]
---

# Pulse's EndRace screens are read, not drawn

2026-09-14. A campaign race in the original ends on three authored screens
this project had never opened before this pass: `EndRace Results` (the
per-lap table), `EndRace Rewards` (the medal glyph and the loyalty ticker)
and `EndRace Menu` (`RETURN TO GRID`/`RACE AGAIN`/.../`NEW GHOST RECORD`).
This project's own build draws its own results table instead
(`crates/game/src/scoreboard.rs`) - not touched by this thread, which is a
reading-only pass. This is the implementation brief for whoever picks the
drawing side up.

Read, in this order:

- [`docs/formats/endrace-screens.md`](../../docs/formats/endrace-screens.md) -
  every widget, per screen, with its authored position and its runtime
  source.
- [`docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`](../../docs/ghidra/functions/psp-pulse-usa/endrace-screens.md) -
  the decompiled functions behind them, confidences, and what remains open.
- [`docs/ui/campaign-screens.md`](../../docs/ui/campaign-screens.md)'s "After
  a campaign race, measured" section - the one live capture (PPSSPP,
  `grid0_3_2`, Time Trial, no medal) both pages above are checked against:
  `results-01.png`/`results-02.png`/`results-03.png` under
  `data/reference/psp-campaign-screens/` (gitignored, not committed).

## What is now established

**All three screens are fully authored** in
`Data\Plugins\PI001\GUI\EndRace_Definition.xml` (`Data.wad`), previously
listed but never opened (`fe-menu-definitions.md`'s own 17-file census). Ten
`<Screen>` blocks total; seven are plain `Dialog`/`MemoryStick` support
screens needing no code binding (`EndRaceAutoSaveDisabled`/`Failed`,
`EndRaceSaveGhost`, `EndRaceDeleteGhost`, `TournySaveWarning`,
`Kill Game Transition`), and the three with real content are read down to
every widget and its runtime source. Headline findings, all in the two docs
pages above:

- **`EndRace Results`**: `RESULTS` header, a mode-driven headline
  (`race complete!` -> `TIME TRIAL COMPLETE!` for our one capture), and a
  9-row per-lap table (`Lap`/`Time`/a still-unidentified third numeric
  column, plus a totals row and per-lap "perfect lap" icons).
- **`EndRace Rewards`**: `REWARDS` header, a medal-award phrase
  (`No medal awarded` etc.) and - the interesting mechanism - **the medal
  colour is which of three separate 3D trophy models gets unpaused, not a
  re-sourced 2D icon**. A scrolling ticker shows this race's own loyalty
  award (`"90 Points"`) and then cycles through a fixed vocabulary of "why"
  reason strings, before showing the team's own persistent running total
  (`"Total loyalty: <n>"`) and a fill bar. **2026-09-14: the award's own
  law is now decompiled and confirmed on two live races** -
  `laps*30 + perfectLaps*50` for Time Trial/Speed Lap (`laps*15+perfectLaps*25`
  for the Race family, `laps*10+perfectLaps*20` otherwise), plus a per-kill
  term, a Race-family-only difficulty multiplier, and a doubling for a
  suggested-ship race. See `docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`.
- **`EndRace Menu`**: the option list (`RETURN TO GRID`/`RACE AGAIN`/
  `VIEW RESULTS AGAIN`/`SAVE GHOST`/`DELETE DATA`) is built conditionally per
  mode, and `NEW GHOST RECORD` reads this run's own best lap, separate from
  the existing on-disk ghost `NO GHOST TIME FOUND` reports on.

## What maps onto this project's existing pieces, and what doesn't yet

**`crates/game/src/scoreboard.rs`** draws this project's own results table
today - the natural target for `EndRace Results`'s per-lap grid. The `Lap`
and `Time` columns map directly (this project already has per-lap times in
whatever `RaceStage`/`Observation` already tracks for the scoreboard); the
third column does not map onto anything yet, since its own meaning is
unresolved (see Open below) - **do not invent a value for it**, per this
project's own rule against drawing a plausible-looking stand-in. Leaving it
blank, or omitting the column, is the honest choice until it is read.

**`crates/game/src/records.rs`'s `[[campaign]]` table and
`Observation::campaign_medal`** (`docs/architecture/persistence.md`) already
carry the medal a campaign cell earns - `EndRace Rewards`'s medal-award
phrase and trophy selection is a direct draw off that same value, once
resolved to the same `0 = gold, 1 = silver, 2 = bronze, none` ordinal this
project's own `Cell::evaluate_medal` (`oag_tables::race_campaign`) already
produces. **The loyalty award and the "Total loyalty" running total have no
home in this project's schema at all yet** - `records.toml` has no loyalty
field, and nothing in `crates/tables::race_campaign` models a per-team
persistent counter the way the original's `DAT_08b31774` store does. A
drawing pass either needs that schema extended first, or has to draw
`EndRace Rewards` without the loyalty half (again: absence, not invention,
per this project's own rule) until the award computation itself is
understood - see Open.

**`NEW GHOST RECORD`/existing-ghost comparison** has no home either - this
project's own ghost/replay system (if any exists by the time this is
picked up; check `docs/overview/roadmap.md` for what milestone that is)
would need to expose "this run's own best lap" and "does a saved ghost exist
for this track/class" the way `EndRaceMenu_PopulateExistingGhost`/
`EndRaceMenu_PopulateOptions` do.

## Open

The screens draw ([endrace-screens.md](../../docs/ui/endrace-screens.md)).

- Lap 1 of the lap table's boost column reads `6` against `9`-`10` on later laps in both captures,
  unexplained (how `craft+0xac8` moves at the start line is not pinned), and our per-lap counts have not
  been compared with the original's on the same circuit.
- ~~Zone's `Laps cleared` and `Perfect laps`~~ read and wired 2026-12-02
  ([zone-mode.md](../../docs/ghidra/functions/psp-pulse-usa/zone-mode.md), "Laps cleared and perfect
  laps"). Still open: who writes the `+0x140` word that would print `DNF` on the Eliminator table; a Zone
  live frame of the original (Zone is greyed on a fresh profile and a forced `g_game_mode = 6` hangs the
  loader, so the original's table is decompile only).
- The confirm-swallow on a locked tile: the gate is upstream of `ConfirmButton_Update` (`0x088c8e88`),
  in input consumption; owned by
  [the race campaign thread](the-race-campaign-is-authored-shape-not-content.md).
- The Race-family, Zone and Elimination loyalty branches are decompiled only. "Perfect lap" and
  "perfect zone" counts are `0` outside Zone (Zone pays its own since 2026-12-02), and the campaign's
  difficulty multiplier is unapplied.
- The tournament tables and the Rewards loyalty row draw upper-case where the original draws the
  mixed-case `Default` face (`endrace-screens.md`, `tournament.md`).
- A PPSSPP poke of the team loyalty total to `50000` to pin the bar's slope past the near-zero point;
  the original hides the bar and `loyaltynum` until the ticker finishes (ours draws from frame one).
- The trophy is held at its first frame where the original's spins (about a 6 s period);
  `Enabletransition="2.0"` is not applied.
- `Screens::collect_widgets` places a colour-only `<Image OffsetY=...>` wrapper without its own
  `OffsetY`; routed around, not fixed.
