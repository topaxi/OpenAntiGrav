# The sound sequencer's master tick

**Binary:** `pure-psp-usa` `BOOT.BIN` (`UCUS-98612`), image base `0x08804000`. Decompiled and
measured live 2026-12-29 (PPSSPP 1.20.4, audio written to a file, no device).

**Pure's tick is 258.4 Hz, Pulse PSP's** ([sound.md](../psp-pulse-usa/sound.md#the-master-tick-and-the-delay-word-2026-09-29)),
and the delay word, the step and the stop work the same way. Confidence **90**.

## The chain

| Address | Name | Confidence | What it does |
| --- | --- | --- | --- |
| `0x08833ccc` | `Audio_OutputThread` | 85 | Fills two 768-frame buffers a loop pass, three 256-frame mixes each, and calls the tick nine times: four in the first buffer, five in the second (nine `jal` to `0x08838a90`) |
| `0x08838a90` | `Scream_MasterTick` | 88 | Increments the tick counter `0x08a8d090` once a pending tick, runs the handler walk, and every fourth tick a slower update |
| `0x08837b94` | `Scream_TickHandlers` | 82 | Walks the live handler list; a type-5 handler (a playing cue) whose `+0x16` bit `2` is clear goes to the next row |
| `0x0883c314` | `Scream_TickCommandList` | 88 | `handler+0x48 -= 1`, then steps while the delay is below 1 |
| `0x0883d694` | `Scream_StepCommandList` | 88 | Runs the command at `pc`, advances, and stores the next command's second word plus the handler's result as the delay |

The rate from the code: `44100 * 9 / 1536 = 258.398` ticks a second.

## Measured

`0x08a8d090` against the debugger's CPU cycle counter (222 MHz), at the game's menus, two boots,
three windows of 6 s of emulated time each:

| Boot | Window 1 | Window 2 | Window 3 |
| --- | --- | --- | --- |
| 1 | 1548 ticks, 257.74/s | 1557, 258.52/s | 1552, 258.41/s |
| 2 | 1553, 258.57/s | 1557, 258.52/s | 1552, 258.41/s |

A reading of four ticks a buffer would have given 229.7/s.

## What a command list needs, and what runs on it here

The `~AUTOPILOT` cue (`hud.bnk` cue 0) is the same four command words on Pure USA, Pure EU and
Pulse PSP USA: key-on, key-on at 60 ticks, `0x2b`, key-on. So it runs through the same list walk
([autopilot-sound-end.md](../psp-pulse-usa/autopilot-sound-end.md)), and it does.

Ours reads the tick for the Autopilot alone (`SoundBanks::autopilot_list_tick`). Every other Pure
cue still plays the flat pick with `SequenceTick::Unknown`: moving the Zone and countdown ticks to
this value changes every Pure sound and is not wired. Not measured: the EU pressing's tick and
the phase of the tick against the game's frame.
