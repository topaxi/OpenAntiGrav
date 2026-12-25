# `/pure/BOOT-psp-pure-eu.BIN` - the race load screen

What Pure draws while a race loads: frame art with two ship drawings, the FX300 mark, the word
for "loading" and ten activity bars. No file authors it; the executable lays it out.
Image base `0x08804000`.

## Functions

| Address | Name | Confidence | What it does |
| --- | --- | --- | --- |
| `0x08881a7c` | `Loading_Show` | 85 | Loads `Data\Defaults\loading_%s.mip` for the chosen language, reads the `FEGlobals` colours, starts the "Load screen" thread. Argument: 0 boot, 1 transition, 3 race load. Race loads come from `0x0880c168`, `0x0880c4c8` and `0x0880d330`, all with 3 |
| `0x08881ce4` | `Loading_Finish` | 85 | Sets the finish flag and blocks until the thread exits |
| `0x08881dac` | `Loading_DrawBars` | 85 | The activity bars |
| `0x088820bc` | `Loading_RampAlpha` | 85 | `clamp((x - a) * 255 / (b - a), 0, 255)` |
| `0x088820fc` | `Loading_RunThread` | 85 | Draws one frame each two vblanks until the load is done and 32 more frames have run |

The addresses the decompiler prints as immediates are the real ones minus the image base, as on
[title-screen.md](title-screen.md).

## The race load (mode 3)

Time `t` is in 60 Hz ticks: `t = (int)(n * 2.0)` with `n` the elapsed time in 30 Hz frames.
The frame is cleared to `BackgroundColor`. Confidence 90: read off the code, checked against GE
frame dumps and against a PPSSPP software-renderer frame.

| Draw | Where (480x272) | Alpha ramp over `t` | Colour global |
| --- | --- | --- | --- |
| frame art, 512x256 picture, left 480 columns | (0, 8), 480x256 | 30 to 60 | `DesignColor` |
| FX300 mark, 128x32 picture | (89, 182) | 0 to 30 | `InternalLineColor` |
| loading word, 128x16 | (12, 27) | 20 to 80 | `TitleColor` |
| ten bars | x = 12, first top 47, 2 apart, heights 5 3 3 2 4 3 5 3 2 3 (`0x08a9ea9c`) | from `t = 70` | `TextInfoBoxColor` |

The alpha multiplier that could fade the screen out is a function-local static computed once, on
the first draw, as 255: there is no fade out.

**Bars.** At 30 Hz, once `t > 70`: each bar with probability 1/8 takes a new target in
`[0, 416)`, is drawn at its current width, then `width = width * 0.7 + target * 0.3`. While the
screen is finishing every target is 0. The original draws from the C library's `rand`, so the
exact widths of a frame are not reproducible; this engine draws from its own seeded `Rng`.

**After the load.** The thread keeps drawing until its finishing counter passes 32 frames (about
1.07 s), with the bars shrinking. This engine does not hold the screen: it would be load time the
player waits for nothing.

## Where the pictures are

The word is a `Data.wad` entry per language (`english`, `spanish`, `french`, `german`,
`italian`). The frame art and the mark are in **no archive**: they are `.mip` blobs inside the
plaintext `PSP_GAME/SYSDIR/BOOT.BIN`, each found once by its header's first eight bytes on both
pressings.

| Picture | Header | EU file offset | USA file offset |
| --- | --- | --- | --- |
| frame art, 512x256, 4 bpp | `00 02 00 01 04 00 01 03` | `0x28aa70` | `0x291270` |
| FX300 mark, 128x32, 4 bpp | `80 00 20 00 04 00 01 03` | `0x28a220` | `0x290a20` |

## On a window of another shape

The screen has one shape, the PSP's 480x272. The frame art, the mark, the word and the bars are
drawn as one picture of that shape, scaled to the window's height or width and centred; only the
white ground grows (the layout's `keep_shape`). Growing the draws that span the grid, as a menu's
chrome does, widens the frame art alone: the league mark turns into an ellipse and leaves its
lettering.

## Timing on a short load

Decision (2026-12-25): the original's timing is kept and no hold is added. The fades and bars run on
the screen's own clock, so a load shorter than the build-up shows only its start: after half a second
the ground, the league mark and a faint word, with no frame art and no bars yet.

## Not read here

Mode 0 (the boot) draws two other embedded pictures, at (16, 104) 512x64 and (112, 230) 256x32,
and mode 1 is a transition; neither is wired. No circuit name and no progress bar is drawn in
mode 3, and the screen takes no circuit argument, so it is the same for every circuit.

The engine's screen is `assets/fallback/Data/XML/LoadingScreen_Pure.toml`.
