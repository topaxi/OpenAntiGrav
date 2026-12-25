# The wrong-way warning on Pulse and Pure

**Binary:** `pulse-psp` `BOOT.BIN` (USA, `UCUS98712`). Read 2026-12-24 in Ghidra, static, not
watched running. What it means and the other titles:
[wrong-way.md](../../../gameplay/wrong-way.md).

| Address | Name | Kind | Confidence |
| --- | --- | --- | --- |
| `0x0881b230` | `Hud_UpdateWrongWay` | function | 90 |

## `Hud_UpdateWrongWay` (`0x0881b230`)

Args: `(float dt, hud)`. Called by `Hud_Update` (`0x0881bf50`).

- `*(*(hud+0x40)+0x44)` is the raw flag, the byte `PlayerStatus_Update` writes at status `+0x8c`.
- `hud+0x84` is the flag shown, `hud+0x88` the seconds the two have differed, `hud+0x8c` the
  seconds since the shown one changed.
- Equal zeroes `+0x88`. Different adds `dt`, and past `0.5` copies the flag and zeroes `+0x88`
  and `+0x8c`. Then `+0x8c += dt`.
- The text is the phrase while `+0x84` is set and `(int)(hud+0x8c * 1.5) & 1`, else `""`.
- The latch `DAT_08ae4cd4` holds the voice: zero while the text is up plays
  `Sound_PlayNamedInSlot(..., "WRONGWAY", 0x400, ...)` and keeps its handle; the text going
  off zeroes it. One cue per light.

The name is HD's twin's ([hud-message-triggers.md](../ps3-hdfury-eu/hud-message-triggers.md)).
`WRONGWAY` is cue 5 of `Data\Sound\hud.bnk` on Pulse (0.46 s) and Pure (0.32 s).

## The raw flag

`PlayerStatus_Update` (`0x0883b3b8`): `status+0x8c = dot(body forward, craft+0xb00) < -0.4`.
In Zone (`g_game_mode == 6`) `status+0x140` counts the seconds it holds, and past `5.0` each
frame calls `Ship_Damage(dt * 15.0, craft, 0, 0, 0)`.

## Pure

`0x0881f1dc` in `pure-psp` `BOOT.BIN` (USA) is the same function field for field: shown
`hud+0x7c`, held `+0x80`, age `+0x84`, `0.5`, `1.5`, the latch at `0x3ab4` relative, `0x400`.
Its `PlayerStatus_Update` (`0x0892195c`) writes the raw flag at status `+0x8c` against the same
`-0.4`, with the same `5.0` and `15.0`.
