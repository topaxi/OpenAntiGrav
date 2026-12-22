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

The Time Trial filler (`0x002239a8`, `EndRaceResults_FillTimeTrialRows`, 78) has five rows at
`y = 96 + 51 r` and a total row; it is read here and not wired.

## Ours

HD's pause row ends the run (`PauseAction::EndSession`) and the results page draws the table above
(`crates/ui-screens/src/endrace/hd/speed_lap.rs`). Guarded by `speed_lap_hd_ground_truth` and
`pause_menu_ground_truth::hd_screens`. A run here can fly more laps than the table has rows, and what the
original's table shows then is unread, so the rule past seven is ours: the latest seven laps, the
fastest taking the first row where it is older than those (`run_stats`). A run here ends only from the pause
menu. Also open:

- The perfect-lap column (`Gridp`) is not drawn.
- A replay holds inputs only: it is written before the run ends, and watching it flies on.

## Omega

**Not wired; checked in part.** Omega's end screen handler `0x015e04b0` takes `End Session` and
`End Session 2048` alike ([speed-lap-end.md](../vita-2048-eu-v104/speed-lap-end.md)), and this
build draws no end pages for Omega, so its row still leaves the race. Its lap total, gold end
and results table were not read.
