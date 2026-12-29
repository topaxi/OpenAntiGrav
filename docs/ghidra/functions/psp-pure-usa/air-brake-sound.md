# The air brake's sound, `~AIRBRAKE_MONO`

**Binary:** `pure-psp-usa` `BOOT.BIN`, image base `0x08804000`. Decompiled 2026-12-29, no live run.
Compared with Pulse's [air-brake-sound.md](../psp-pulse-usa/air-brake-sound.md): **the law is the
same, the cue's list differs.** The string ships in Pure EU's executable too.

## The law

`FUN_08922c28` is Pure's player input update. Confidence **90** for the rows below.

| | Pulse | Pure |
| --- | --- | --- |
| String | `0x08a7b668` | `0x08a7a36c` |
| Read at, left and right | `0x0883cd84`, `0x0883cde4` | `0x08923250`, `0x089232ac` |
| Brakes, left and right | `+0x4c`, `+0x50` | `+0x50`, `+0x54` |
| Handles | `+0x3c`, `+0x40` | `+0x40`, `+0x44` |
| Play | `FUN_0883e9b0` | `FUN_089249e0` |
| Stop | `FUN_08991d94` | `FUN_08835ea0` |
| Volume, angles | `0x400`, `0x168 - spread` and `spread` | the same |
| Spread by view | 45, 30, 15, 45 | the same, off `+0x40` of the player status |
| Local craft | `+0x368 == 0` | `+0x488 == 0` |
| Race running | race manager `+0x7c8 == 2` | race manager `+0x1e4c == 2` |
| Not the demo | mode not 2, or the debug override | the same |

The buttons are the same actions 5 and 6, and 4 on the Novice layout with the steer picking the
side at 10; on Pure action 7 held with it brakes both sides.

## The cue

Cue 8 of `hud.bnk`, volume byte `0x32`, on the EU and USA discs: **one command**, a looping key-on
at volume `0x6e`, 19994 Hz, 0.86 s. No bend, no press sound and nothing on the release, so the stop
is the key-off alone. Confidence **92** (this project's bank reader, both discs).

Ours holds that one loop a side by the same law. Test:
`crates/raceplay/tests/air_brake_sound_ground_truth.rs`.
