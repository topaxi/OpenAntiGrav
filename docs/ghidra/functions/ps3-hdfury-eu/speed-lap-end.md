# Wipeout HD/Fury: how a Speed Lap ends

Read statically from `EBOOT.elf` (HD/Fury EU, PS3) on 2026-12-22. No live run of a Speed Lap end
beyond the one [pause-menu.md](pause-menu.md) records (END SESSION on a Time Trial or Speed Lap
goes to `Race End Photo`, then `EndRace Results` and `EndRace Menu`, 90). The race manager for
Time Trial (mode 5) and Speed Lap (mode 10) is one class, vtable `0x862b90`.

## Summary

The original ends a Speed Lap from the pause menu. The code also reads as ending it at a lap total and on a
first gold lap, but **play contradicts both** (2026-12-22, see "What a player sees"), so neither is wired. Each
path read:

| way | condition | confidence |
| --- | --- | --- |
| pause menu END SESSION | the menu's chosen string is `End Session` | 85 |
| lap total | the craft completes the race's lap count, `GameState+0xc` | 35, contradicted by play |
| gold lap | a new best lap inside the gold target of a cell whose saved medal is not gold | 35, contradicted by play |

## END SESSION

| address | name | confidence | role |
| --- | --- | --- | --- |
| `0x00070770` | `SPTimeTrial_Update` | 80 | with byte `+0x2da8` set and the chosen string equal to `End Session` (`0x77de88`), calls `0x0005dbc0` |
| `0x0005dbc0` | `RaceManager_EndRace` | 80 | ends the race for every craft |

`RaceManager_EndRace` sets every craft whose `+0x628c` is 0 or 2 to state 2, sets the race phase
to 3, zeroes `+0x1974`, writes `0xffffffff` over a best lap (`craft+0x7028`, centiseconds) that
is still 0, and calls the end-of-race builder `0x0005ac00(rm, 1)` (forced, so it records).
`SPTournament`'s update (`0x000730e8`) has the same `End Session` check (`0x77e098`).

The `SPTimeTrial` state (`+0x1970`) then runs the finished handler (`0x0006ff88`): it waits,
pushes `Race End Photo`, then on confirm `EndRace Results`.

## The lap total

`Craft_UpdateLapProgress` (`0x000e4a30`, `0xe5088`-`0xe50a4`): where `GameState+0xc` is not 0 and
the crossing count (`craft+0x7810`) equals it plus 1, `0xe5ae0` sets `craft+0x7002`. The block
does not branch on the mode. `RaceManager_Update` plays `SESS_COMPLETE` for modes 5, 6, 10 and
13, the craft update (`0x000eb778`) calls `Ship_SetState(craft, 2)`, and `SPTimeTrial`'s racing
state (`0x00070178`, `SPTimeTrial_UpdateRacing`, 75) moves to phase 3 on state 2.

**Condition**: `GameState+0xc != 0` and `craft+0x7810 == GameState+0xc + 1`. Not gated on mode or on
a campaign cell, so it covers a Racebox run too, whose total reads 99.

All 42 Speed Lap cells of the HD campaign author `laps="7"` (census of the disc's grids). A
Racebox Speed Lap on the running original reads `LAP 1 of 99`
(`data/reference/hd-retro-hud/2097_speedlap.png`). The writer of `GameState+0xc` was not found,
so that a campaign cell's `laps` reaches it is inferred, and is what holds this at 75.

## A gold lap

In the Speed Lap medal block of `Craft_UpdateLapProgress` (`0x000e553c`, mode 10 cells,
[hud-message-triggers.md](hud-message-triggers.md)): the lap that equals the craft's new best is
compared with the cell's targets for the difficulty. Where it is inside gold (`0x000e58a4`), the
HUD raises the gold line and `0x000e58d4` calls `PI_Cell_EvaluateSavedMedal(cell)`. A nonzero
answer (the saved medal is not gold) sets `craft+0x7002` at `0x000e58f0`, the same flag the lap
total sets. A saved gold only plays `gold_med_shrt` again (`0x000e6004`).

**Condition**: the lap is the craft's new best, the run has a campaign cell of mode 10
(`cell+0x110`), the lap is inside that cell's gold target for `GameState+0xdc` (`lap <= gold`), and
**gold was not already held**: `PI_Cell_EvaluateSavedMedal` compares the saved record's best value,
written only by the end-of-race builder, with the current rung's targets. A Racebox run has no cell,
so no gold ends it.

## What a player sees, and the live check

Read alone, the two sections above say a campaign Speed Lap stops by itself on the first gold lap on that
event, and otherwise after the seventh lap. **It does not, by the account of a player of the original
(2026-12-22): the run goes on until END SESSION.** So a condition on that path is misread or never holds; the
writer of the lap total was not found, and `craft+0x7002`'s effect in this mode is the first thing to recheck.

Live check to close it (RPCS3, not run): the campaign's `grid0_3_2`, Venom Speed Lap on Anulpha Pass,
on a save that has no gold there. Easy gold is 40.50 s (Skilled 38.50, Elite 37.00): finish one
lap under it and see whether the run ends on the line.

## What is recorded with no lap

`Profile_RecordCampaignResult` (`0x0001f430`, mode 10 at `0x0001f890`) hands the best lap to
`PI_Cell_EvaluateMedalForValue` (`0x001e1028`), which answers no medal (`0xff`) for 0 and for
`0xffffffff` (88). The end pages open either way.

## The results table

`EndRaceResults_LayoutGrid` (`0x0022c068`), mode 10, then
`EndRaceResults_FillSpeedLapRows` (`0x00227b30`, 85). Positions are the grid `Item`'s own.

| part | law |
| --- | --- |
| headers | `GridHead1` `IG_HUD_LAP` at `x=0`, width 190; `GridHead2` `IG_HUD_TIME` at 198, width 270; `GridHead3` `MSC_SPEED_PADS` at 476, width 315; `GridHead4` hidden |
| rows | up to 7, row `r` at `y = 94 + 41 r`: lap number at `x=40`, time at 238, speed pads at 516 |
| highlight | the fastest lap's row, `y = 92 + 41 r` (`EndRaceResults_HighlightRow`), only with the flag `+0x1357` set |
| no lap | no rows: headers and frame only |
| frame | `GridTopBar` and `GridBottomBlock` hidden, side bars at `y = 44`, 347 tall, bottom bar at `y = 391` |

[endrace-results-grid.md](endrace-results-grid.md) calls the file's frame, visible `GridBottomBlock`
included, the mode-5 and mode-10 layout; the mode-10 branch clears that block's visible bit
(`0x0022c068`, 80), and seven rows only fit with it cleared.

## Time Trial's table

`EndRaceResults_LayoutGrid`'s mode-5 branch and `EndRaceResults_FillTimeTrialRows` (`0x002239a8`,
85; read again 2026-12-24 with its strings). Same headers and side bars as the Speed Lap table.

| part | law |
| --- | --- |
| rows | row `r` at `y = 96 + 51 r`: lap number at `x = 40`, time at 240, speed pads at 516 (`0x44010000`) |
| how many | the lap count (`+0x1330`) capped at 7, but only five rows are given a place |
| perfect lap | `Gridp.r` `ER_PERFECT` at `x = 350`, `y = 103 + 51 r`, on a lap whose flag (`+0x16`, 8 bytes a lap) is set |
| total row | at `y = 360`: `Grid0.h` `IG_HUD_TOTAL` at 40, `Grid1.h` the run's time (`+0x133c`) at 240, `Grid2.h` its speed pads (`+0x1338`) at 516 |
| highlight | none: the reset hides it and this filler shows none |
| frame | `GridTopBar` hidden, **`GridBottomBlock` shown**: the total row stands on it |

The `Grid{n}.h` widgets are therefore the total row's text. Zone's filler (`0x002261b0`, mode 6) and
Detonator's write to them too.

## Zone's table

`EndRaceResults_FillZoneRows` (`0x002261b0`, mode 6, 82, read 2026-12-24), under `Line1`
`ER_ZONE_COM`. Row `r` stands at `y = 37 + 40 r`, label at `x = 40`, value at 590 (`0x008b05e4`), and
the score line at `y = 360`; the headers are hidden and the frame is Detonator's
([detonator-endrace.md](detonator-endrace.md)).

| row | label | value | record |
| --- | --- | --- | --- |
| 0 | `ER_ZONE_CLEAR` | `%d` | `+0x1308` |
| 1 | `ER_PERF_ZONE` | `%d` | `+0x130c` |
| 2 | `ER_LAPSC` | `%d` | `+0x1330` |
| 3 | `ER_PERFECT_LAPS` | `%d` | `+0x1334` |
| 4 | `ER_TOP_SPEED` | `%d` and `RC_KMH` | `+0x1340 * 3600 / 100000` |
| 5 | `PRO_BOOSTS` | `%d` | `+0x1338`, the speed pads of Time Trial's total row |
| 6 | `ER_TOTAL_TIME` | time | `+0x133c` |
| 7 | `ER_DISTANCE_TRAVELLED` | `%.3f` and `FE_KM` | the craft's progress (`+0x7818`) times 0.001 |
| `h` | `ER_ZONE_SCORE` | `%d` | `+0x1310` |

## Zone's record notice

Read 2026-12-24 (confidence 85; not seen on a frame of the original). The mode-6 branch of the
results fill (`0x0005ac00`, at `0x0005c3c8`) walks Zone's own five-entry table (entries of `0x24`
bytes, score at `+0xc`) against the run's score (`+0xc` of the run record, the number
`rec+0x1310` prints). It sets `rec+0x1357` only when the first entry below the score is index 0,
so the score must be strictly above the best; `rec+0x1358` is then the score, else the best
(`0x0005c518`, `0x0005c408`). This is Detonator's rule
([detonator-endrace.md](detonator-endrace.md#the-record-notice)).

The mode-6 branch of `EndRaceResults_LayoutGrid` (`0x0022c068`) shows `RecordNotifyBlock` with
`RecLogoZ` and hides `RecLogoD`, `RecLogoSL` and `RecLogoTT` (TOC indices `0xcee` to `0xcf1`
resolved with `ps3-toc.py`), and the shared tail `0x0022bdb8` writes `ER_NSR` or `ER_SR` and the
number. `RecLogoZ` is authored by the served copy of the screen file (`zone_BW.gtf`).

Ours judges the run with Detonator's store (the best score of the title, circuit and Zone mode,
over every class). **Chosen**: the original's table key is not read, and its other four entries
are not kept. Omega: checked, not wired (it draws no end pages here).

## Ours

HD's pause row ends the run (`PauseAction::EndSession`) and the results page draws the table above
(`crates/ui-screens/src/endrace/hd/lap_table.rs`, which draws Time Trial's too; Zone's is
`figures.rs`, beside Detonator's, with its record notice). Guarded by `speed_lap_hd_ground_truth` and
`pause_menu_ground_truth::hd_screens`. A run here can fly more laps than the table has rows, and what the
original's table shows then is unread, so the rule past seven is ours: the latest seven laps, the
fastest taking the first row where it is older than those (`run_stats`). A run here ends only from the pause
menu. Also open:

- The perfect-lap column (`Gridp`) is not drawn, on either table.
- A Time Trial past five laps lists the first five and totals them all. **Chosen**: the original places
  no sixth row.
- A replay holds inputs only: it is written before the run ends, and watching it flies on.

## Omega

**Not wired; checked in part.** Omega's end screen handler `0x015e04b0` takes `End Session` and
`End Session 2048` alike ([speed-lap-end.md](../vita-2048-eu-v104/speed-lap-end.md)), and this
build draws no end pages for Omega, so its row still leaves the race. Its lap total, gold end
and results table were not read.
