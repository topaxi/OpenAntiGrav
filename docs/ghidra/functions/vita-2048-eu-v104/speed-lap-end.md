# How a 2048 speed lap ends

A campaign speed lap has no lap total and no objectives: it runs until the pause menu's END SESSION ends the
race. Read statically in `eboot-vita-2048-eu-v104.elf`; no live run.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x812c05d8` | `GameModeSpeedLap_Update` | 80 |
| `0x812c0a6e` | `GameModeSpeedLap_UpdateRacing` | 80 |
| `0x812c03fc` | `GameModeSpeedLap_CommitBestLap` | 75 |
| `0x81174766` | `RaceManager_EndRace` | 75 |

The class is `GameMode_SpeedLapRace` (vtable `0x815163f0`, which also runs time trials); its constructor is
`0x812bfe14`.

## The lap total

`GameModeBase_Apply` (`0x812b0d52`) stores the event's `m_numOfLaps` at `mode+0x18c`, which is
`DAT_8153fc4c` (`0x8100095e` is the store). A speed lap authors `0` (90).

## The end

- `GameModeSpeedLap_Update` (vtable `+0x38`) runs each tick. While the race state is below `3` and the
  pause action is `End Session 2048`, it calls `RaceManager_EndRace` (80).
- `RaceManager_EndRace` sets every ship to state `2`, the race to state `3`, and builds the results (75).
- `GameModeSpeedLap_UpdateRacing` (vtable `+0x44`), with a lap total of `0` or less, leaves the racing state
  only on the player's craft being in state `2` (`0x811bb4c6`). No lap count ends it (80).
- The finished state (`0x812c0c8a`, [race-voices.md](race-voices.md)) posts `RACE_Race_complete` once and
  runs `OnRaceEnd`, so the end pages follow.
- `Restart 2048` with a lap total below `1` runs `GameModeSpeedLap_CommitBestLap` before restarting: a
  restarted session keeps its best lap (70). Ours records a run when it is paused, ahead of any restart.

## The graded lap

`GameModeSpeedLap_CommitBestLap` formats the best lap held at `mode+0x448`, or the string `ER_NO_TIME` when
no lap was completed (75). Its caller at the end (vtable `+0x30`, `0x812c0f0c`) then runs
`GameModeBase_GradeRaceResult`, which awards progress only where the event carries a pass or elite block
(`mode+0x1b0`, `+0x1c8`). **None of the 40 speed lap events in `SP.xml` authors either** (`M_PASSOBJECTIVE`
and `M_ELITEOBJECTIVE` empty, `M_NUMOFLAPS` `0`; a census of the file, 95). The best lap is recorded and
shown; no medal is graded.

## No final-lap line, no place XP

The final-lap test in `RaceManager_Update` (`0x81171d12` to `0x81171e68`) posts only when `DAT_8153fc4c` is
non-zero (`cmp r3, #0` ahead of the post), so a speed lap never says `RACE_Final_lap` (85). The Eliminator
is the same: its constructor (`0x812be628`) zeroes the total and its events author `M_NUMOFLAPS` empty
or `0` (85).

The finishing-place XP award (`Profile_AwardXP(place + 0x17)`, `0x812bbdba`) is called from the arcade
race's finished state alone, not from the speed lap's (80). The class also runs time trials, which ours
still pays by place.

## Omega

Checked, applies, not wired. `eboot-ps4-omega-eu-v107.bin` has the same handler at `0x015e04b0`: `End
Session 2048` or `End Session` calls `0x012b1630(race, 0)`, and `Restart 2048` with a lap total below `1`
runs `0x015e38e0`, which writes `ER_NO_TIME` the same way (80). Ours gives Omega HD's pause screen, whose
END SESSION still leaves the race.
