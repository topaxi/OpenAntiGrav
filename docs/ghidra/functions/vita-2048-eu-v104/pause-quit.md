# What a paused 2048 event keeps on QUIT and RESTART

A campaign event files its result only when the race reaches its finished state. A pause's QUIT or RESTART
never takes it there, so a pass or elite condition already met leaves nothing behind, except a speed lap's
RESTART, which keeps the best lap. Read statically in `eboot-vita-2048-eu-v104.elf`; no live run.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x811743e4` | `RaceManager_SetState` | 75 |
| `0x812af334` | `RaceManager2048_OnRaceFinished` | 80 |

## The one path that files

- The medal is the event's progress (`+0x2d8`: `3` pass, `4` elite). Only `GameModeBase_SetProgress`
  (`0x812b3f90`) writes it during play, and `3`/`4` come only from `GameModeBase_GradeRaceResult`
  (`0x812b0ad2`, event vtable `+0x30`, one variant per mode). The other stores are the constructor, the
  event reset and an online-only restore (80).
- The grade virtual is called only by `RaceManager2048_OnRaceFinished` (`RaceManager2048` vtable `+0x50`),
  which `RaceManager_SetState` runs from its case `3`, race finished (80). State `3` is entered only by the
  end-of-race paths: laps done, elimination score, and END SESSION (`RaceManager_EndRace`).
- XP goes to the event's tally (`+0x1e8`) as it is earned, `Profile_AwardXP` included, and reaches the
  profile (`+0x3257c`) only through `Profile_BankRaceXP` inside `GameModeBase_OnRaceEnd` (`0x812b4872`),
  which only the finished states call. The same function queues the unlock cards and runs
  `Campaign_UnlockEvents` and `ShipModelData_AnnounceUnlocks` (85).
- The speed lap's commit (`0x812c03fc`) has two callers: the grade and the `Restart 2048` handler. The time
  trial and zone records are committed inside their grade variants. The per-lap update only fills the
  in-memory ghost buffers (75).

## Quit

The pause page's tick sends `KillGameVita`, whose redirect defaults to `Unlocks2048`; `UnloadGameVita` then
runs `Auto Save` and kills the race. No mode's per-tick hook grades, commits or banks on that redirect (the
speed lap's only cleans up its leaderboard page), so the card queue is empty and the save holds what it held
(80).

| Kept on QUIT | |
| --- | --- |
| Pass or elite medal | no (80) |
| XP | none (85) |
| Event, ship unlock and card | none (80) |
| Best time, zone or ghost | no (75) |

## Restart

`Restart 2048` destroys the race and builds it again: `RaceManager2048_Construct` (`0x812ad888`) zeroes the
XP tally and resets the event. Nothing is graded, so the four rows above hold (80, the tally 75). The one
exception: `GameModeSpeedLap_Update` answers `Restart 2048` with a lap total below `1` by running
`GameModeSpeedLap_CommitBestLap` first, so an endless speed lap keeps its best lap and ghost, and still no
medal or XP (75). A speed lap has no QUIT: its pause tile is END SESSION, a real finish
([speed-lap-end.md](speed-lap-end.md)).

## Which events can be passed before the finish

Zone (zone count), Eliminator and combat score, and kill counts can be met mid-race; a finishing place, a
finish and a time cannot. The original evaluates objectives only at grading, so meeting one early has no
effect by itself. No 2048 speed lap authors an objective.

## Ours

`oag_title::Campaign::events_file_at_race_end` (2048): until the race finishes, a pause files no
medal, XP, records row or ghost; lifetime play statistics still count. A speed lap's RESTART files its row
and ghost. Ground truths: `unlock_cards_pause_2048_ground_truth`, `speed_lap_2048_ground_truth`.

Not wired: the HD/Fury DLC cells a 2048 source also offers still file at a pause. Their result writer
(under `FUN_81172882`) is on the finish path as far as read, but was not traced to the save (50).

## Omega

Checked, applies, not wired. `eboot-ps4-omega-eu-v107.bin` has the same speed lap handler at `0x015e04b0`
(END SESSION ends, `Restart 2048` with no lap total commits at `0x015e38e0`, `KillGameVita` cleans up only),
and its `OnRaceEnd` (`0x015c7dc0`, banking the tally and queuing cards) is called from four finished states
alone (80). The grade's own call path was not traced there (75). Ours leaves Omega's flag off because
Omega's Speed Lap END SESSION row leaves the race without finishing it, so a held run would be lost.
