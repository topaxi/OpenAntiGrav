# The held air brake and Autopilot sounds at a pause, an end screen and on leaving

**Binary:** `pure-psp-usa` `BOOT.BIN`, image base `0x08804000`. Run 2026-12-29: PPSSPP, software
renderer, audio written to a file by SDL's disk driver, the game's own music volume at 0, one
boot, single race on Vineta K with Feisar. Sound is judged on the dumped waveform (rms) and on the
live handler table.

## Method

Pure's live SCREAM handler table is at `0x08B1A3E8` (static `0x003163e8`), 64 entries of `0x134`
bytes, each starting with its own handle (`0x85xxxxxx`, byte 2 the index); a handle is live while
its entry still holds it. The brake handles are at `craft+0x40` (left) and `craft+0x44`, the brake
values at `+0x50` and `+0x54`, read on a breakpoint in the player input update `0x08922c28`.

## What the original does

| Ending | Original | Confidence | Ours |
| --- | --- | --- | --- |
| Pause, brake held or not | silent within about a second (rms about 1 against about 3000 running), sound back on resume; three pauses, one with the brake let go during it | 85 | the handles' voices are held, silent, and run on |
| Resume, brake still held | the same two handles, so the loop is not restarted | 80 | the same handles are given back |
| Resume, brake let go in the pause | the input update does not run in the pause; on the resume it stops both | 80 | released on the first tick after the resume |
| Pause, Autopilot running | silent; its record stays running with the timer frozen (12.53 to 12.27 across 6 s); sound back on resume | 75 | held, so `autopilot_eng` does not play again and the list runs on |
| Autopilot list not restarted on resume | by analogy with the brake handles; its handle was not read | 70 | the same |
| Quit, brake held | both handles dead; the menu's audio afterwards matches a quit that never braked | 85 | stopped with the race's sound |
| Restart, brake held | both handles dead, not through `FUN_08835ea0` (seen once) | 80 | stopped with the race's sound |
| Finish, brake held | read only, below | 60 | held until the pad lets go; where our world stands still under the end screens it is let go with its release (chosen) |
| Finish, Autopilot running | **open**, not read and not run | - | follows the timer while the world runs on; where our world stands still under the end screens it is released, so the list's tail plays (chosen) |

## The finish, from the code

`FUN_089249e0`, the brake sound's play call, opens a handle only when the craft is local
(`craft+0x488 == 0`), the race is running (`race manager+0x1e4c == 2`) and it is not the demo. A
brake pressed after the finish therefore opens nothing. During a race the only stop read is
`FUN_08835ea0` from the input update `0x08922c28`, on the brake value falling below 100, so a brake held through the line
keeps its handle until it is let go. Confidence **85** for the gate.

`0x08922c28` returns at once, before it looks at the brakes, when bit 2 of the word at
`[0x08a8e364]+0x2c` is set. What sets that bit, and whether it is set after the finish, is not
read: if it is, a held handle stays open until the race's teardown. **Open.**

All live rows come from one boot, so none is scored above 85.

## Open

- **The end screen, live.** The Autopilot forced on by writing its record does not steer a craft
  against a wall, so no run reached the finish. Recipe: from the grid arm the Autopilot
  (`record+0x154 = 1`, `record+0x15c` large, the record from a breakpoint at `0x0884d0d4` with
  `a2 == 0`) before the craft moves, or drive a lap by hand, then hold both brakes through the line
  and read the two handles against the table every second.
- **The Autopilot's handle at quit and restart** was not read. Ours stops it with no release.
