# The air brake's sound, `~AIRBRAKE_MONO`

**Binary:** `SCES_547.48`, Pulse PS2 EU. Disassembled 2026-12-29 with a small decoder of this
project's own, not in Ghidra; no live run. **The law of the PSP's
[air-brake-sound.md](../psp-pulse-usa/air-brake-sound.md) holds**, for each player of a split
screen.

The name is not a string in the file: it is packed into register constants, as
[music-list.md](music-list.md) describes, so `strings` finds nothing. Two calls to `0x001590a0`
build it:

| | Left | Right |
| --- | --- | --- |
| Call | `0x00150b6c` | `0x00150c14` |
| Brake, against 100.0 | `+0x4c` | `+0x50` |
| Handle | `+0x3c` | `+0x40` |
| Volume | `0x400` | `0x400` |
| Angle | `0x168 - spread` | `spread` |
| Stop, `0x00254f30` | `0x00150b84` | `0x00150c2c` |

- Spread by view 45, 30, 15, 45, off the player status `+0x3c`. Confidence **85**.
- `0x001590a0` refuses unless craft `+0x3f8 == 0`, the race state is 2 and the mode is not 2.
  Confidence **85**.
- **The craft is found by a player index**, record `+0x90`, so both players of a split screen hold
  a pair of their own. Confidence **80**.

`hud.bnk`'s cue 8 is the PSP's list: the same five commands, volumes, delays and rates.

**Found nearby:** a third constant of the same first letters at `0x001539d0` is `~AUTOPILOT`'s
opener ([autopilot-sound-end.md](../psp-pulse-usa/autopilot-sound-end.md#the-calls)).
