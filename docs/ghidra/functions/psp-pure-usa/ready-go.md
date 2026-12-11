# Pure's start countdown: `Ready...`, three rings, `GO!`

**Binary:** `pure-psp-usa` `BOOT.BIN`, image base `0x08804000`. Read 2026-12-11 off the
disassembly (capstone over the PRX, the relocation applied by hand) and checked against the frames
and GE dumps of
[start-gantry.md](../../../rendering/start-gantry.md#wipeout-pure-ready-three-rings-go-measured-2026-12-11).
Not run under a debugger.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x08821348` | `Hud_UpdateReadyGo` | 85 |

## Binding

The HUD's widget binder resolves `"HUD->ReadyText"` (`hud+0x1a8`), `"HUD->GoText"` (`+0x1ac`) and
`"HUD->ReadyGo"` (`+0x1b0`) by name. The HUD's constructor looks up the strings `HUD_Ready...` and
`HUD_GO!` and keeps them at `+0xa0` and `+0xa4`.

## The update

`Hud_UpdateReadyGo(hud, dt)` reads two bytes of `*(hud+0x40)`, `+0x58` (counting) and `+0x59`
(released), which are Pulse's pair
([countdown-widgets.md](../psp-pulse-usa/countdown-widgets.md)). It keeps two clocks: `t` at
`hud+0x114`, from the first counting update, and `g` at `hud+0x118`, from the release. With neither
byte set it hides all three widgets and zeroes both clocks.

**Counting** (`+0x58`):

- ring alpha `min(t * 512, 255)`, colour `0xce7200` (BGR: red 0, green 114, blue 206);
- ring depth, written to the model's `z` at `+0xa8`: `-70 - 10 t`;
- `ReadyText`: shown, the `Ready...` string, alpha 255 up to `t = 0.8` and then `(1.8 - t) * 255`,
  scale `1.2 (1 + 0.1 t)` on both axes (`+0x1dc`, `+0x1e0`, over the layout's 1.5);
- on the first update (`t == 0`) the widget's glyph-by-glyph reveal is started (`0x088d2310`,
  `+0x238`, `+0x9d`). The reveal itself is unread: the frames give one glyph an update.

**Released** (`+0x59`):

- `x = 2 (g - 0.2)`, alpha `(1 - x^3) * 255`, clamped; the ring is hidden where it is zero
  (`g = 0.7`);
- ring colour `0x60f000` (red 0, green 240, blue 96), depth `-70 - 10 t + 110 g`;
- `GoText`: shown, the `GO!` string, the same alpha, scale `1.35 (1 + g)`;
- `ReadyText` hidden.

Both clocks then advance by `dt`.

## Against the frames

With `t` from tick 92 and `g` from the release (272), and the pass's projection (vertical fov
65 degrees), the depth gives the outer ring `3670 / |z|` px: 36.7 at the release (36 measured), 42
at tick 280 (42), 50 at 288 (49), 79 at 304 (74). The two green dumps' depths (`-79.64`, `-52.97`)
lie on the same line. The ring is hidden from `g = 0.7`, tick 314, where the frames lose it. Before
the release the radius **shrinks** from 51 px to 36: the "36 px up to the release" of the first
measurement was its late phase.

## What this does not settle

The reveal's rate, the rings' animation zero (the frames show it differs between boots), what
clears `GoText` once its alpha runs negative, and Pure's Zone and other modes.

## Other titles

HD, 2048 and Omega author no live `ReadyGo` widget (HD's is disabled), so there is nothing to port
there. Pulse's updater is a different function with its own law.
