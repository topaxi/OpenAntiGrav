# The air brake's sound, `~AIRBRAKE_MONO`

**Binary:** `pulse-psp` (USA) `BOOT.BIN`, image base `0x08804000`. Decompiled and disassembled
2026-12-29; no live run. The same block was read separately in two other executables, Pure's
([air-brake-sound.md](../psp-pure-usa/air-brake-sound.md)) and the PS2's
([air-brake-sound.md](../ps2-pulse-eu/air-brake-sound.md)), and agrees in every number, which is
what stands in for a watchpoint here.

**The law:** each air brake of the player's craft holds a sound of its own for as long as its
button is down in a running race. It is played from `hud.bnk` through the dry path,
turned towards its side by an angle the camera view picks.

## Who plays it

The string is at `0x08a7b668`, its pointer at `0x08a7b678`, and the only readers are two
instructions of `PlayerInput_Update` (`0x0883c870`): `0x0883cd84` and `0x0883cde4`. Each call of
that function first writes the two brakes of its record, `+0x4c` left and `+0x50` right, as 0 or
100: actions 5 (`OPT_CTRL_LAB`) and 6 (`OPT_CTRL_RAB`), or on the Novice layout action 4 with the
steer (`< -10` left, `> 10` right, else both). Then, per side:

| Side | Brake | Handle | Starts | Angle | Stops |
| --- | --- | --- | --- | --- | --- |
| left | `+0x4c` | `+0x3c` | brake `>= 100`, handle 0: `FUN_0883e9b0` at `0x0883cd8c` | `0x168 - spread` | brake `< 100`, handle set: `FUN_08991d94` at `0x0883cda4`, handle = 0 |
| right | `+0x50` | `+0x40` | the same at `0x0883cdec` | `spread` | the same at `0x0883ce04` |

The arguments are the player craft, the bank `DAT_08ac1dec` (`hud.bnk`), the name, `0x400` (unity
volume) and the angle in degrees. Confidence **90**.

- **Two handles**, so both brakes held play the cue twice, once a side.
- **Speed, ground contact and the autopilot are not tested**, nor is the thrust.
- `PlayerInput_Construct` (`0x0883c74c`) zeroes both handles.
- The function returns early, both handles untouched, while `*(0x08ab10b8)+0x2c & 2` is set. What
  sets that bit is unread (a debug or free camera is a guess, confidence 30).

### The spread

Read off the view in `g_player_status` (`0x08ab0ba0`) `+0x3c`, which `Camera_UpdatePlayerView`
(`0x0883c0cc`) and `PlayerStatus_Update` (`0x0883b3b8`) set. Confidence **88**.

| View | Spread |
| --- | --- |
| 0, internal | 45 |
| 1, external close | 30 |
| 2, external far | 15 |
| 3, look back | 45 |
| any other | 0 |

It is read only where a play starts: a change of view in the middle of a hold moves nothing.

The angle reaches every voice. `Scream_PlaySoundByName` (`0x08991b20`) hands it to
`Scream_StartSound` (`0x0898f864`), which stores it at handler `+0x12` and `+0x3e`;
`Scream_OpKeyOn` (`0x0898fc78`) wraps it into `0..0x168` and gives it to `Scream_PanVolumePair`
(`0x08995a9c`) beside the descriptor's own angle, which is 0 in all of this cue's waveforms.

## When it is refused

`FUN_0883e9b0` returns 0, and so leaves the handle at 0, unless all three hold. Confidence **90**.

1. craft `+0x368 == 0`: the local player's craft;
2. `g_race_manager + 0x7c8 == 2`: the race is running;
3. `g_debug_mode_override != 0` or `g_game_mode != 2`: not the attract demo.

A refused start is tried again on every call while the button stays down. **So a brake held through
the countdown starts to sound when the race starts, and after the finish none starts, while one
that sounds already goes on until it is let go.**

## The list

Cue 8 of `hud.bnk`, volume byte `0x3b`, commands 25 to 29, the same on the PSP EU, PSP USA and PS2
EU discs (read with this project's bank reader). Confidence **92**.

| Opcode | Operand | Delay | Plays |
| --- | --- | --- | --- |
| `0x1b` | `0x46` | 0 | a random bend, 70 percent of the descriptors' one semitone |
| key-on | volume `0x5a`, one-shot | 0 | the press |
| key-on | volume `0x7f`, looping | 0 | the hold |
| `0x2b` | | 0 | end of the list |
| key-on | volume `0x46`, one-shot | 100 | the release, only on the stop |

## What stops it

`FUN_08991d94` finds the handler behind the handle and calls `FUN_08993944(handler, 1, 0, 0)`,
which for a cue goes to `FUN_0898dc4c(handler, 0, 0)`. That one asks `FUN_0898de14` for the first
`0x2b` of the list, which answers -1 when there is none or when it is the last command.
Confidence **85**.

- **With commands behind the `0x2b`**: every voice of the handler is keyed off
  (`FUN_089949d0`), and the commands behind it run at once through `Scream_StepCommandList`
  (`0x0898efd8`). The first one's own delay word is not waited for.
- **Without**: only the key-off.

So `0x2b` is the end marker of the running list **and** the start of its release. HD's stop
(`0x00626350`) works the same way. `~AUTOPILOT` has the same shape, so the waveform of its fourth
command is its release sound too ([autopilot-sound-end.md](autopilot-sound-end.md)).

## What ours does

`oag_raceplay`'s `air_brake_sound` follows the two sides each tick and `oag_sound::sfx`'s
`air_brake` holds the handles. It is an output: no `World` field, no state hash. Where it goes
beyond the reading:

- **Any pull of an analogue trigger counts as down** (chosen, not measured): the original's is a
  button.
- **A second person at the same machine has a pair of their own**, as on the PS2. Their view is
  always the far camera, or the look back.
- **When the world stands still under the end screens the handle is let go, so the release
  plays** (chosen, not measured):
  no tick is left there to see the button go up. Our own endings that stop the world are the
  only ones; the original's keeps ticking ([below](#pause-and-end-screens)).

## Pause and end screens

Measured 2026-12-29, PPSSPP v1.20.4, Pulse USA, Time Trial, one boot, one run each.

| Ending | Original | Confidence | Ours, Pulse |
| --- | --- | --- | --- |
| Pause | the handler is paused and its voices muted; no release, no new press on resume; a release or press made in the pause takes effect after it ([pause-menu.md](../../../ui/pause-menu.md), "Sound") | 90 | the same |
| Crossing the line, `Race End Photo` | the handle lives on while the button is down; letting go plays the release | 80 | the same: the pads are noted under the panels (`Race::note_brakes_under_the_end_screens`) |
| `EndRace Results` / `Rewards` | a held handle was not tested; a new press opens none (`race_manager+0x7c8` reads 4, the play needs 2) | 70 | no new press once finished |
| Restart, quit | every handler is gone at once, output at the floor, no release (`FUN_0893a8d4` / `FUN_08992ea0`, from `InGame_Destruct` and `Race_CreateModeObject`) | 85 | the same: stopped with no release |

Tests: `crates/raceplay/src/tests/air_brake_sound.rs` (when and from where),
`crates/raceplay/tests/air_brake_sound_ground_truth.rs` (which voices, off the discs).

2048's `flaps_l`/`flaps_r` are other cues with another law and are not this one.
