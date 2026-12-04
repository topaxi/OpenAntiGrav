# The BLOOM setting

GRAPHICS > ADVANCED > BLOOM (`graphics.bloom`, per title, `--bloom` on the command line) is
`original` (the default on every device), `reduced` or `off`. It is ours: no original offers a
bloom option, so `original` is the only faithful value, and the others are a player's choice
about their hardware. It is read live: the race on screen draws the new value from its next
frame. A saved value with no form on a title draws the original's and says so in the load
report. Front-end screens (HD's Fury backdrop) always draw the original's.

**No value touches an exposure.** A chain that also meters the scene does so in all three; only
the passes that make the glow change (`oag_post::Glow`).

## Which titles have a reduced form

| Title | Chain | `reduced` | `off` |
| --- | --- | --- | --- |
| Wipeout HD / Fury | `post::hd_bloom` | gate and blurs at an eighth of the frame, straight from the scene | no copies, gate or blurs |
| Omega Collection | `post::omega_tonemap::bloom` | all four levels at half size, tap spacing halved in texels | no bright pass or levels; the composite reads zero |
| Wipeout 2048 | `post::wo_composite` | not offered | no blurs; the gate still runs, the exposure reads it |
| Pulse PSP, Pure | `post::bloom` | not offered | nothing prepared, composited or stamped (the HUD's boost glow too) |
| Pulse PS2 | `post::ps2_bloom` | not offered | nothing prepared or composited |

Why not on the others. Pulse, Pure and the PS2 run **fixed** buffers (240x136 and 320x224)
whose taps are literal texels of that size, already small; halving them changes what the blur
is, and what is left to pay is the composite at full size. 2048's gate is also what the exposure
reads, so only its two blurs could shrink, which saves pixels and no pass.

`reduced` and the `off`-only choices are **chosen, not measured**: the originals have one size.

## HD: what each value runs

The chain is two jobs in one: metering (the luminance ladder, the adaptation, the resolve) and
glow (half copy, quarter copy, gate, two blurs).

- `original`: all of it, as before. A frame is byte-identical to the one before the row existed.
- `reduced`: `fs_gate_reduced` draws an eighth-size buffer from the scene itself. Each texel
  takes sixteen bilinear taps, four to a quarter-size texel, gates each of the four quarter
  values as `fs_gate` does and averages them, so the result is the original's gate boxed down.
  The blurs run at that size with the original's tap spacing on screen. Three passes
  (the two copies and the zoom history) are not encoded.
- `off`: the same three passes are skipped, with the gate and both blurs. The resolve reads a
  buffer nothing has written, which is zero.

Outside `original` the two copies and the zoom-streak ring's history still run on a Zone race
(the resolve's feedback term reads the quarter-size scene) and while a boost or damage pulse is
on (the ring samples it). The ring's history then starts at the pulse's first frame instead of
carrying the frames before it, so its first frame differs slightly from `original`'s.

## Cost on the Galaxy S21

## Reproducing
