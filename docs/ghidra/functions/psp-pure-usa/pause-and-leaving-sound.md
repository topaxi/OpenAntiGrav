# The held air brake and Autopilot sounds at a pause, an end screen and on leaving

**Binary:** `pure-psp-usa` `BOOT.BIN`, image base `0x08804000`. Run 2026-12-29: PPSSPP, software
renderer, audio written to a file by SDL's disk driver, the game's own music volume at 0, single
races on Vineta K with Feisar, two boots. Sound is judged on the dumped waveform (rms) and on the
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
| Finish, brake held over the line | both handles live on the end screen for as long as the buttons are down (18 s of race timer); letting go stops them from the input update (`ra 0x0892326c`) | 85 | the same: the pads are noted under the panels; where our world stands still under the end screens it is let go with its release (chosen) |
| Finish, brake pressed afterwards | brake values reach 100, both handles stay 0: nothing opens | 85 | no new press once finished |
| Finish, Autopilot running | the handle lives on the end screen and the timer runs (771 to 747 s); with the timer then written down to 6 s, at expiry `Autopilot_Update` stops it (`ra 0x0884c828`) and the entry goes to its release (flags `0x04`) | 85 | follows the timer while the world runs on, then releases; where our world stands still under the end screens it is released at once (chosen) |
| Restart, Autopilot running and brakes held | all three handles dead, no `FUN_08835ea0` call on the Autopilot's: no release | 80 | stopped with the race's sound, no release |
| Quit, Autopilot running and brakes held | the same | 80 | the same |

The pause rows come from the first boot, the finish, restart and quit rows from the second. Finish
and quit ran once each, restart twice with the handles dead both times; the breakpoint that shows no
`FUN_08835ea0` call was in place before the press only on the second restart. These rows were judged
on the handler table, not on the waveform.

## The finish, from the code

`FUN_089249e0`, the brake sound's play call, opens a handle only when the craft is local
(`craft+0x488 == 0`), the race is running (`race manager+0x1e4c == 2`) and it is not the demo. A
brake pressed after the finish therefore opens nothing. During a race the only stop read is
`FUN_08835ea0` from the input update `0x08922c28`, on the brake value falling below 100, so a brake held through the line
keeps its handle until it is let go. Confidence **85** for the gate.

`0x08922c28` returns at once, before it looks at the brakes, when bit 2 of the word at
`[0x08a8e364]+0x2c` is set. The live run shows that it still reads the brakes after a finished
single race; what sets the bit is not read.

## Flying the Autopilot for a capture

Wait until the countdown is over and leave the craft untouched. Break on `Ship_UpdateWeapons`
(`0x0892935c`, `a0` the ship, player when `ship+0x488 == 0`); with `holder = *(ship+0xD0)` write
`holder+0x1d8 = 7` and `*(*(ship+200)+0x48)+0x15 = 1`, then set the timer `holder+0x15c` to 900.
The running byte is `holder+0x154`, the Autopilot's handle `*(ship+0xDC)`. Writing the running byte
directly does not steer.

## Open

- In one run the Autopilot's handle was gone about 20 s of race time after it was armed, with the
  Autopilot still running; in the next it lived through the whole race. Cause not read (a voice
  stolen for another sound is a guess).
- The release at expiry was seen on the handler entry, not heard apart from the race's other sound.
