# Stereo 3D in HD/Fury (PS3)

Measured 2026-12-21 for ADR-0123 step 5 (the frame as data). HD/Fury shipped
stereoscopic 3D on PS3; this page records how the original does it so the
engine plays it rather than inventing it. Every claim carries a score from the
[confidence rubric](../reverse-engineering/confidence-rubric.md). Function
evidence and names: [`ps3-hdfury-eu/stereo.md`](../ghidra/functions/ps3-hdfury-eu/stereo.md).

Two builds matter, and they differ:

- **02.00** (the disc, `/hdfury/EBOOT-ps3-hdfury-eu.elf` in Ghidra) carries a
  complete two-eye render path but never asks the system for a 3D video mode.
- **02.51** (the last update, [`hd-updates.md`](../formats/hd-updates.md)) does,
  and is the build that drives a 3D TV. Its two-eye loop matches 02.00's, but
  its eye law is rebuilt around the TV's size and the `3D Power` option
  ([02.51's eye law](#0251s-eye-law-read-2026-12-21)), read in
  `/hdfury/EBOOT-ps3-hdfury-eu-0251` and checked against a live capture.

## Summary for `FramePlan`

| Question | Answer | Confidence | Read from |
| --- | --- | --- | --- |
| Output | 720p frame packing, `CELL_VIDEO_OUT_RESOLUTION_720_3D_FRAME_PACKING` (`0x81`): two 1280x720 eyes in one 1280x1470 buffer | 90 | 02.51, RPCS3 log |
| Switch | Options row `3D Mode` (default off) plus `3D Power` slider, added by update 02.30; needs a 3D display at 720p | 85 | 02.30/02.51 XML; 02.51 RPCS3 log |
| Scene update | once per frame, before both eyes | 74 | 02.00, Ghidra |
| Scene build and draw | per eye: the draw list is rebuilt and flushed twice | 74 | 02.00, Ghidra |
| Second eye | built and flushed with `g_GamePaused` forced to 1, so nothing advances twice | 74 | 02.00, Ghidra |
| Eye law | parallel cameras: view x offset +-A and projection `m02` image shift +-B (asymmetric frustum, not toe-in) | 74 | 02.00, Ghidra (two sites) |
| Defaults (02.00 data) | A = 0.1, B = 0.045, from sliders 10 x 0.01 and 45 x 0.001 | 80 | 02.00 XML and statics |
| Eye values (02.51, race camera) | A = 0.12 x s x min(1, 4p/3), B = (65/900) x 0.5625 x s x min(1, p) = 0.040625 x s x min(1, p); p = `3D Power` / 100, s = min(1, 1950 / screen width in mm) | 84 | 02.51, Ghidra; B agrees with the capture |
| Measured far-field disparity (02.51) | about 51 px of 1280 between the eyes, uncrossed; the law above predicts 52 | 86 | 02.51, RPCS3 grabs |
| HUD and front-end text | zero parallax: same x in both eyes | 85 | 02.51, RPCS3 grabs (OU and SBS) |
| Missile and Leach Beam sights (02.51) | **at the marked craft's depth, not the screen's**: about 49 to 50 px uncrossed, as the race pair (A and B) predicts | 92 | 02.51, RPCS3 grabs and command stream ([below](#sights-the-race-camera-and-the-backdrop-read-live-0251-2026-12-22)) |
| Race camera per eye (02.51, live) | A = 0.12, B = 0.040625, read off each eye's view-projection | 94 | 02.51, RPCS3 command stream ([below](#sights-the-race-camera-and-the-backdrop-read-live-0251-2026-12-22)) |
| Front-end backdrop per eye (02.51, live) | A = 0.01, B = 0.014445; far field 18.1 to 18.5 px | 92 | 02.51, RPCS3 command stream and grabs ([below](#sights-the-race-camera-and-the-backdrop-read-live-0251-2026-12-22)) |
| Shadow maps, sun occlusion maps, stencil volumes, planar reflection, card targets, scene, bloom and post (02.51) | **every one once per eye**; no render pass is shared between the eyes | 92 | 02.51, RPCS3 command stream ([below](#which-passes-run-per-eye-0251-2026-12-22)) |
| 320x180 post history in 3D | each flush blends in the buffer the **other eye** wrote just before | 88 | 02.51, RPCS3 command stream |
| Hull probe blend | no RSX pass in the frame (SPU job); once per frame or per eye unread | 80 (no pass) | 02.51, RPCS3 command stream |
| Per-eye output (02.51) | each eye composited as a 1280x720 rectangle of the packed buffer | 90 | 02.51, Ghidra; RPCS3 log |
| Width throttle in 3D (02.51) | forced off | 80 | 02.51, Ghidra |
| Per-eye scene target (02.51) | 1280x720, as 2D 720p | 88 | 02.51, RPCS3 memory read |
| Flip (02.51) | VSYNC flip mode (`cellGcmSetFlipMode(2)`) set with the `0x81` mode; one display swap per two flip calls, so both eyes run at the game's frame rate | 85 / 88 | 02.51, Ghidra; RPCS3 source and memory read |

## The switch

**02.51 configures a frame-packed 3D video mode at run time (90).** With
RPCS3's `Video: Resolution 1280x720` and `3D Display Enabled`, the 02.51 boot
log shows, in order, on two runs (side-by-side and over-under presentation):

1. `cellVideoOutGetResolutionAvailability(resolutionId=0x2)` from LR `0x004621cc`
   and `cellVideoOutConfigure` from LR `0x00462238`: "Selected video
   configuration: resolutionId=0x2", display buffers 1280x720 (`0x500 x 0x2d0`).
2. `cellVideoOutGetResolutionAvailability(resolutionId=0x81)` from LR `0x0006bdd8`.
3. `cellVideoOutConfigure` from LR `0x000198f4`: "Selected video configuration:
   resolutionId=0x81", display buffers `0x500 x 0x5be` (1280x1470: two 720-line
   eyes plus the 30-line frame-packing gap), then `cellVideoOutGetScreenSize`
   from LR `0x00019e44`.

So the game boots in 2D and switches to 3D after probing the mode. The LRs are
02.51 addresses, read in [02.51's eye law](#0251s-eye-law-read-2026-12-21):
`0x0006bdd4` is the `0x81` probe in the boot function `FUN_0006bb7c`,
`0x000198f0` the configure in `FUN_00018eb0`, `0x00019e40` the screen-size read
in `FUN_00019c18`.

**02.00 never configures a 3D mode (78).** In the disc executable,
`cellVideoOutConfigure` and `cellVideoOutGetResolutionAvailability` are called
only from `Gcm_InitDevice` (`0x005c9194`), whose caller `0x005a57d0` jump-tables
resolution IDs below `0x11`; `0x81` and up never appear. The 02.00 run under the
same RPCS3 settings configured only `0x2`. Its two-eye path is therefore a
development path, with an anaglyph switch (`Debug.Stereoscopic.Enable Stereo
Rendering`, `Debug.Stereoscopic.Enable Anaglyph`, strings at `0x00786850` and
`0x00786880`) and a pause-menu screen `InGame 3D Settings` in the disc's
`ingame_definition.xml` (rows `3D Effect`, `3D Eye Order`, `3D World
Separation` 0..50 default 10, `3D Screen Separation` 0..100 default 45).

**The player-facing switch is 02.30's (85).** From update 02.30 (`data08`) on,
`additional_definition.xml`'s options list has `3D Mode` (default `FE_OFF`,
label idstring `3D`) and `3D Power` (slider 0..100 step 5, default 100%, label
idstring `3D_STRENGTH`), and the in-game 3D screen is gone
([`hd-updates.md`](../formats/hd-updates.md)). 02.51's `PARAM.SFO` raises
`PS3_SYSTEM_VER` to 04.00; the PS3 system's 3D TV output arrived with firmware
3.30. How `3D Power` scales A and B is read in
[02.51's eye law](#0251s-eye-law-read-2026-12-21).

**RPCS3 exposes it (90, read off RPCS3's source and confirmed by the log).**
`Video: 3D Display Enabled: true` and `3D Display Mode` (`Side-by-Side`,
`Over-Under`, `Interlaced`, or one of seven anaglyph modes) are honoured only
when `Video: Resolution` is `1280x720`. RPCS3 then reports `0x81` as available
and presents the second eye from `(height + 30) * pitch` of the packed buffer.
Reproduce with `OAG_RPCS3_EXTRA_EDITS="Video:Resolution=1280x720;Video:3D Display Enabled=true;Video:3D Display Mode=Over-Under"`
on `scripts/rpcs3-drive.py serve`, the 02.51 update installed in the profile.

## Resolution and rate

Each eye is a **1280x720** region of the display buffer (90, the configure
call above). What 02.51 renders into, read 2026-12-21:

- **The width throttle is off in 3D.** 02.51's `Render_FinishFrame` counterpart
  (`FUN_0006abac`) keeps 02.00's controller (`cmplwi r31, 0x3eef` at
  `0x0006acd4`, one level a frame, the 32 targets at render globals `+0x28`, the
  level at `+0xa8`) and resets the level to 0 when the target is under 1080
  lines **or** the 3D byte `0x007a7c24` is set (80). The byte clause only
  matters for a target of 1080 lines or more, so the scene targets need not be
  720 lines in 3D. 2D 1080p keeps the throttle
  ([scene-width-throttle](../ghidra/functions/ps3-hdfury-eu/scene-width-throttle.md)).
- **The scene targets are built after the switch.** The boot function probes and switches to `0x81` at `0x0006bdd4`, then
  at `0x0006bf34` tests the 3D-mode word: in 3D (`0x0006d3d0..0x0006d658`) it
  keeps the two display buffers at render globals `+0x3d0`/`+0x3d4` and creates
  two **1280x720** surfaces (`li r4,0x500; li r5,0x2d0` at `0x0006d510` and
  `0x0006d5b0`) at `+0x3b4`/`+0x3b8`; both paths then build the level-0 target
  (`+0x28`) and its companions from a size block's `+0x1c`/`+0x20`
  (`0x0006bf50..0x0006bfc4`); which block was not read statically.
  **Measured: the level-0 scene target is 1280x720 (88).** RPCS3, 02.51 in
  3D (see "Measured live" below), read at Main Menu: `*(0x007a2da8)` width
  1280, height 720; the throttle ladder's next targets (`+0x2c`, `+0x30`) are
  1260x720 and 1240x720 with the level held at 0; the two surfaces at
  `+0x3b4`/`+0x3b8` are 1280x720 and the display buffers at `+0x3d0`/`+0x3d4`
  are 1280x1470. So each eye's scene is drawn at 1280x720, the same as 2D
  720p; it differs from 2D 1080p, which draws at 1300 to 1920 wide.
- **Each eye is placed as a 1280x720 rectangle.** In 3D video mode
  (`*0x007a7c20 == 1`) the same function hands `FUN_000685a0` the rectangle
  `(0, y, 0x500, 0x2d0)` with `y = 0x2ee` (750, below the first eye and the
  30-line gap) when the eye index (eye state `+0x14`) is 1 or more, else 0;
  outside 3D mode the size comes from the current target (`+0x1c`, `+0x20`).
  `FUN_00069aa8` fills the gap (a 1280x34 draw at y = 718) before the flip.
- **Flip.** The `0x81` configure is followed by `cellGcmSetFlipMode(2)`,
  `CELL_GCM_DISPLAY_VSYNC` in RPCS3's `gcm_enums.h` (85). The flip routine
  (`FUN_003ac704`, 02.00's `Gcm_Flip` with the same 29999-tick on-time test)
  takes a flag: set, it swaps the display buffers (`FUN_00452a18`); clear, it
  only submits the command buffer (`FUN_004527a0`). The flag is the eye-state
  byte `+4`, which `RenderManager_PrepareEye`'s 02.51 counterpart
  (`0x00368484`) stores from its second argument. **Measured: one display
  swap per two flip calls (88).** Both paths store the flip number
  (`Gcm_Flip`'s argument, the old one plus 1) to the GCM device block
  `0x01369838 + 0x98`; the swap path also adds 1 to the 64-bit count at
  `+0xa8` (`0x00452a40..0x00452a8c`). In 3D at Main Menu the flip number rose
  105 and the swap count 52 over 5 s, then 225 and 112 over 10 s, two to one
  in every 1 s sample. With the flag pattern above (first eye 1, second eye 0),
  that is one swap per 3D frame: both eyes reach the display together, each at
  the game's frame rate, and the second eye's flush only submits. Not checked
  in a race (the present loop is the same path).

**Measured live (2026-12-21).** RPCS3 0.0.42-19980, firmware 4.93, the 02.51
update copied into a private `dev_hdd0/game/BCES00664`, `Video: Resolution
1280x720`, `3D Display Enabled`, `3D Display Mode: Over-Under`, Null audio;
memory read through `rpcs3-drive.py serve`'s socket with no pause and no GDB
stub. The same read gave `0x007a7c20` = 1, `0x007a7c24` = 1, the eye state's
screen width 531.31 mm (RPCS3's 24-inch default through
`cellVideoOutGetScreenSize`, as predicted), and the scaled block equal to the
base at the default `3D Power` (0.12, 0.5625, 0.01, 0.2, 0.01, 0.2, 0, 0),
which is p = 1 and s = 1 in the law below.

## The two-eye loop (02.00)

`Game_PresentLoop_q` (`0x00018848`, [engine-trail](../ghidra/functions/ps3-hdfury-eu/engine-trail.md))
branches three ways on the split-screen flag (`0x00938560`) and the stereo gate
byte `g_StereoEnabled` (`0x00c86829`). The stereo branch, decompilation only (74):

1. Set the eye state to (0, 0, -1) and run `FUN_000118f0(ctx)` **once**: the
   shared scene update.
2. Left eye: job fence (`0x005f72f0`); `Render_SetEyeShiftWorld(+A)`,
   `Render_SetEyeShiftScreen(+B)`, `Render_SetEyeIndex(0)`; `FUN_000115b0(ctx)`
   rebuilds the draw list (it resets the RenderManager matrix stacks and calls
   `0x00325430`); `FUN_003e0060` (render-target shuffle with a clear);
   `Capture_SetFramePrefix("l-", 0)`; `RenderManager_PrepareEye_q(rm, 1)`;
   `RenderManager_FlushDrawQueue`.
3. Right eye: `g_GamePaused` saved and forced to 1; fence; (-A, -B, eye 1);
   `FUN_000115b0`; `Capture_SetFramePrefix("r-", 1)`; `PrepareEye(rm, 0)`;
   flush; `g_GamePaused` restored.

A and B come from `g_StereoEyeParams` (`0x008c1430`: `+4` A, `+8` B, statics
0.1 and 0.045). `Capture_SetFramePrefix` only names developer TGA captures
(`Capture_WriteFrameTga`, `"%s%s%s.tga"`); it does not route the image.

**Which passes run per eye** was measured live on 02.51:
[below](#which-passes-run-per-eye-0251-2026-12-22). Static reading of 02.00
found no render pass that branches on the eye. The eye state lives at
`0x008c3520` (`+8` A, `+0xc` B, `+0x10` eye index); every function loading that
struct's TOC slot (operand `-0x5788(r2)`, 22 sites) was scanned: `+0x10` is read
only by `Render_GetEyeIndex` (`0x003de290`), which has no trampoline caller, and
`+8`/`+0xc` are read as floats only by the two getters. In 02.51 that getter has
three callers: the front-end backdrop (`0x000a64bc`) and two front-end widgets
reached through `0x00521bd4` (`FUN_0034c784`, a full-screen menu drawer, and
`FUN_0035ea2c`, a bracket-button item; decompilation only, 75). None is a race
pass.

A count over the GDB stub was attempted first and not obtained (2026-12-21): the
stub died on the first interrupt
(`docs/reverse-engineering/rpcs3-debugger.md`).

## Which passes run per eye (02.51, 2026-12-22)

**Every render pass in the frame runs once per eye.** One eye's flush holds the
whole frame: card targets, eight ship depth maps, planar reflection, scene and
stencil volumes, eight sun occlusion maps, the post chain, then the composite
and HUD into the packed 1280x1470 buffer. The other eye's flush holds the same
list again. Nothing is drawn between the two.

**Method.** RPCS3 0.0.42-19980, firmware 4.93, 02.51 installed in a private
profile, `Resolution 1280x720`, `3D Display Enabled`, `3D Display Mode:
Over-Under`, Null audio, one boot. Single Race on Moa Therma (`03_Track`), the
circuit with planar water. The emulator is stopped with `SIGSTOP` and the IO
window at `0x40000000` is read; the two eyes fill two ring buffers, entered at
IO `0x11000` and `0x12000`, and each ends in a composite whose viewport y is 0
(first eye) or 750 (second eye). Script:
`scripts/rpcs3-hd-stereo-passes.py`, against a live `rpcs3-drive.py serve`:

```sh
OAG_RPCS3_EXTRA_EDITS="Video:Resolution=1280x720;Video:3D Display Enabled=true;Video:3D Display Mode=Over-Under" \
  uv run --with evdev python3 scripts/rpcs3-drive.py --image <hdfury.iso> serve   # 02.51 in the profile
python3 scripts/rpcs3-hd-stereo-passes.py snap A            # 3D
python3 scripts/rpcs3-hd-stereo-passes.py eyes 0            # mono branch
python3 scripts/rpcs3-hd-stereo-passes.py snap B --mono
python3 scripts/rpcs3-hd-stereo-passes.py rate; python3 scripts/rpcs3-hd-stereo-passes.py eyes 1
python3 scripts/rpcs3-hd-stereo-passes.py table A B
```

**Control.** The race was paused, so both sets show the same instant, and the
two-eye byte `0x007a7c24` was cleared for the second. That is the mono branch
inside the 3D video mode (the mode word `0x007a7c20` stays 1), not a 2D boot.
Flip calls per display swap read 1.98 to 2.03 with the byte set and 0.98 to 1.00
with it clear (several 10 s windows each). So a pass present once in each eye's
stream and once in the mono stream runs twice as often in 3D.

Draws per flush, paused (two frames per eye, four mono frames):

| Pass | Target (VRAM offset) | Eye 0 | Eye 1 | Mono | Runs | Confidence |
| --- | --- | --- | --- | --- | --- | --- |
| Ship depth maps | 512, 512, 256, 128, 64, 32, 32, 32 square (`0x2680000`..`0x2860000`), no colour, front faces culled | 33 | 33 | 33 | per eye | 92 |
| Ship sun occlusion maps | 256, 128, 128, 128, 64, 32, 32, 32 square (`0x2700000`..`0x2870000`), blue only, no depth test | 2 | 2 | 2 | per eye | 92 |
| Stencil volume draws | scene target, colour mask 0, stencil test on (`0x1e00000`) | 2 | 2 | 2 | per eye | 90 |
| Planar water reflection | 640x360 R5G6B5 (`0x2580000`) | 98 | 107 | 104 | per eye | 92 |
| Card targets | four 512x256 R5G6B5 (`0x30d0000`..`0x3210000`) | 60 | 60 | 60 | per eye | 92 |
| Scene, other draws | 1280x720 (`0x1680000`) | 541 | 557 | 551 | per eye | 92 |
| Resolve and downsample | 1280x720, 640x360 | 1, 1 | 1, 1 | 1, 1 | per eye | 92 |
| Bloom chain | 320x180 (6 draws), 160x90 (9 draws) | 15 | 15 | 15 | per eye | 92 |
| Composite and HUD | 1280x1470, viewport y 0 or 750 | 57 | 58 to 60 | 59 to 61 | per eye | 92 |

Four unpaused frames at the grid, with all eight craft in view, show the same
list per eye: 165 to 179 depth draws into eight distinct targets, 16 to 20
occlusion draws into eight, 16 stencil draws, 82 to 84 reflection draws.

The two map sizes are `g_ShipMapSizes`' two tables
([ship-sun-occlusion](../ghidra/functions/ps3-hdfury-eu/ship-sun-occlusion.md)),
exactly. The card targets' content is not identified beyond matching the start
gantry's 512x256 5-6-5 card format (65).

**Per eye is not always different.** Comparing vertex constants `c[256..259]`
between the two eyes of the paused sets:

- **Each eye's own camera:** the scene, the planar reflection and the stencil
  volumes. The reflection matrix's first element reads 0.536 (eye 0), 0.502
  (mono) and 0.467 (eye 1), with the y column negated against the scene's: a
  mirrored view under each eye's camera.
- **Identical blocks in both eyes:** the ship depth maps (4 of 4), the sun
  occlusion map (1 of 1) and the card targets (every block). These redraws look
  redundant (80: matrices compared, not target pixels; one craft in view).

**One history read crosses the eyes (88).** The 320x180 bloom step has two
buffers, `0x29f0000` and `0x2a30000`. Each flush writes one and blends the other
over it (`SRC_ALPHA`, `ONE_MINUS_SRC_ALPHA`), so it mixes in the previous
flush's picture. In mono that is the previous frame; in 3D it is the other eye's.
The composite-block draws have the flush's own result bound;
whether their programs sample it is unread. Which eye gets which buffer is not
fixed: an odd number of mono frames swaps it. Seen on every one of the captured
frames; the blend's alpha is unread. No other render target is sampled before
the flush writes it. A CPU
readback (exposure adaptation) would not show in a draw list and is unread.

**Not in the frame.** No draw targets the sky paraboloid (`0x4065380`), in line
with [env-probes](../ghidra/functions/ps3-hdfury-eu/env-probes.md), "What the
producer is not". No draw produces a hull probe map either: the blend is an SPU
job (`0x003c4a70`, reached only through the vtable slot at `0x0088bf08`).
**Unread: whether that job is submitted once per frame or once per eye.** Read
recipe: find the virtual caller of slot `0x0088bf08` and see whether it sits
under the scene update (`0x000118f0`) or the per-eye build (`0x000115b0`).

2048 and Omega have no 3D TV path ([below](#2048-and-omega)), so the lineage
check does not apply.

## Sights, the race camera and the backdrop, read live (02.51, 2026-12-22)

**Method.** RPCS3 0.0.44-20782, 02.51 in a private profile, one boot, one circuit
(Vineta K), Racebox Single Race, Venom, weapons on, Novice, the Feisar hull on
grid slot 8. `Resolution 1280x720`, `3D Display Enabled`, `3D Display Mode:
Over-Under`, `Stretch To Display Area: true`, and the game window resized to
1280x1440 (`xdotool windowsize` on a bare Xvfb), so **each eye is 1280x720
pixels, 1:1**; without the last two the window squeezes each eye to 360 lines.
Grabs and the RSX rings were taken with the emulator stopped (`SIGSTOP`).
`3D Power` was 100 % and the screen 24 inches (the block at `0x007a3388` read
equal to the base block, so p = s = 1). Disparity below is left x minus right x
in pixels of 1280, so negative is uncrossed (behind the screen). HD has no
3D size but this one, so passes that sample antialiased targets are not a
clean reference in these frames
([rpcs3-capture.md](../reverse-engineering/rpcs3-capture.md), "Sampling HD's
antialiased targets").

Reference frames with each eye's matrices and the camera pose:
`data/reference/hd-stereo/` (grid start, missile and leach sights, backdrop).
`oag-game --race --camera-pose` with the grid frame's mono pose lines up with the
original's walls, gantry and the craft ahead (checked by eye on one mono frame,
90).

**Ours against it (2026-12-22).** `--screenshot` of the grid frame's `render_mono`
pose in anaglyph, 1280x720, against the original's two eyes, same boxes, same
correlation measure (disparity in px, original then ours): far city -51.61 and
-51.63, far-left roof -50.20 and -50.21, near road -35.87 and -37.01 (correlation
0.82), near wall -40.59 and -40.58, the lap counter 0.07 and -0.00, the clock
-0.00 and -0.03. The posed capture draws no craft, so the craft is not compared.

**Race camera (94).** `c[256..259]` of the scene draws is each eye's
view-projection (clip rows as columns). With the race paused, both eyes and the
mono branch (two-eye byte cleared) were dumped at one instant:

- the y, z and w columns are identical in all three;
- the mono x column is the exact midpoint of the eyes';
- eye 0 minus eye 1, x column, rotation: (0.08087558, 0.007749144, 0.0008094),
  which is `-2 B w` for B = 0.040625 to the last printed digit;
- translation: -15.2511, which is `2 A sx - 2 B w_t` with A = 0.12,
  `sx` = 0.974309 (`1 / (16/9 tan 30)`) and `w_t` = 190.5844.

Each eye's x column alone also gives `x . w = -+B` = 0.040625 in every dump,
paused or during the countdown. Eye 0 (the top half, viewport y 0) is the one
with `-B` and the camera moved left, as the signs below say. Vertical field of
view 60.0, aspect 1.7778. In the grid frames the far field reads -50.6 and
-51.2 px (law at infinity: -52) and the HUD 0.00 px.

**Sights (92).** A pickup was written into the player's slot after GO
(`*(ship + 0x5edc) + 0x204/+0x208`, state 1 Missile, state 10 Leach Beam; the
craft array is at `0x00c18a10` in 02.51, `ship + 0x7a60` = 0 marking the player)
with the player at rest and the field driving away. The ring was fitted as a
circle in each eye on its own; the prediction is
`640 (2 A sx / w - 2 B)` with `w` the clip depth of the craft the ring surrounds,
from its body position (`*(ship + 0x6944) + 0x200`) and the dumped matrix.

| Sight | Frames | Target depth w | Measured px | Predicted px |
| --- | --- | --- | --- | --- |
| Missile ring | 6 (of which 3 with a matrix) | 56.8 to 61.0 | -49.00 to -49.25 | -49.36 to -49.55 |
| Leach ring, yellow (acquiring) | 4 (1 with a matrix) | 61.0 | -49.00 to -49.25 | -49.55 |
| Leach ring, red (locked) | 5 (4 with a matrix) | 70.3 to 93.6 | -49.50 to -50.25 | -49.87 to -50.40 |

A sight at screen depth would read 0; one carrying B without A would read -52
at every depth; A without B would be crossed, about +3. The measured value grows
toward -52 as the target recedes and stays within 0.6 px of the value predicted
from the craft's depth.

**The marked craft itself reads the same.** Before the sight appears (frames of
the same two runs), a tight box on the craft matches between the eyes at -48.97
to -49.12 px (7 frames, two box sizes agreeing to 0.1, correlation 0.46 to 0.78;
the box also holds some road behind it). Predicted at the depths of the four of
those frames with a matrix (w 52.2 to 56.8): -49.14 to -49.36. The missile ring's centre is within 0.5 px of the craft's projected
position horizontally (mean of the two eyes 639.5 against 639.0). A sixth Leach
frame whose circle fit failed (edge strength 7 against 51 to 57) is left out.

**What that says about the code.** The sights are projected with the race
camera's mode-2 pair, both halves. The mode-3 getters that read zero
([02.51's eye law](#0251s-eye-law-read-2026-12-21)) do not flatten these two
sights; which 02.51 function projects them, and what the zero getters' callers
draw, was not traced.

**Front-end backdrop (92).** At the Main Menu the backdrop's draws take their
view-projection at `c[260..263]`, and the stream holds two sets (108 and 102
draws) that differ only in the x column: B = 0.0144447 and 0.0144446 on two
dumps (law: `65/900 x 0.2` = 0.0144444) and A = 0.009995 and 0.009996 (law 0.01).
Three grabs of the animated backdrop read -18.1 to -18.5 px in every region that
matched (normalised correlation above 0.7) and 0.00 px on the menu's own text
and buttons. The law at infinity is `2 x 0.0144444 x 640` = 18.5 px.

2048 and Omega have no 3D TV path ([below](#2048-and-omega)), so there is nothing
to check against them.

**Ours.** A Missile capture reads -46.08 px on its ring with the HUD at 0.00; the
disparity of both sights equals the law at the target's depth in
`stereo_sight_ground_truth` (-48.84 px at w 47.30). The default menu backdrop (the
Fury point cloud) reads -11.6 to -16.8 px at 1440 wide with the text at 0.0 (far
field by law 20.8, and a point cloud has finite depth). The reference frames show the
HD-style scene backdrop, which this build does not draw on HD (`oag_hd`'s
`menu_scene` is false), so ours is compared with them by law and not by picture. Mode
1 is the pair of `BackgroundAnimFury_Render`'s 02.51 body, so the point cloud takes
the right one.

## The eye law

Read from `Stereo_ApplyEyeOffset` (`0x00182358`, the menu backdrop camera) and
the same instruction pattern in the race camera (`0x000a3c38`), decompilation
on two independent call sites (74):

- **World offset.** The camera's right axis `(m00, m10, m20)` of the view
  rotation is scaled by A and added to the view translation: the eye moves A
  along view-space x. Interaxial = 2A.
- **Screen offset.** B is written by `vsel` into projection column 2, lane 0
  (`m02`). With `w = -z` this shifts every eye's image by a constant B in NDC:
  parallel cameras plus an image shift, which is the asymmetric-frustum method,
  not toe-in.
- **Convergence.** Zero parallax where the two terms cancel: `-z = m00 * A / B`.
  With the 02.00 defaults that is `m00 * 2.22` world units.
- **Eye order** is a setting in 02.00 (`3D Eye Order`, LEFT/RIGHT or
  RIGHT/LEFT).

The default values agree with the disc data (80): the 02.00 sliders' defaults
10 and 45 times 0.01 and 0.001 give the statics 0.1 and 0.045 exactly. The
scale factors are an inference from that agreement, not a read writer: the
writers of `0x008c1434`, `0x008c1438` and `0x00c86829` were not found statically.

**Runtime check (02.51, 85).** In three over-under grabs of the attract demo,
the far scene (sky, mid and upper bands) correlates best at a horizontal shift
of 50-51 px between eyes, the right eye's content to the right (uncrossed:
behind the screen), assuming RPCS3's top image is the left eye. A pure image
shift of B per eye gives `2 * B * 640` px at infinity, so 51 px means an
effective B near 0.040 at `3D Power 100%`, against 57.6 px for 02.00's 0.045.
02.51's law gives B = 0.040625 at 100% on RPCS3's default 24-inch screen
(s = 1), so 52 px: the capture and the static read agree
([02.51's eye law](#0251s-eye-law-read-2026-12-21)).

**HUD depth (85).** "PRESS ANY BUTTON TO START" starts at the same pixel column
(x = 76 of 1280) in both eyes in over-under grabs 1 and 3 (grab 2's bottom eye
read 102, a threshold artefact of the moving background). An independent
side-by-side run agrees: the text starts at the same offset (about 37 px of a
640-px half) in both halves, while the scene shifts 25 px of 640. Flat HUD and
front-end text sit at zero parallax. World-anchored HUD
elements read A through `Render_GetEyeShiftWorld` (`0x003de240`): the
world-to-screen helper `0x00083f48`, `Hud_UpdateMissileSight` and
`Hud_UpdateLeachBeamSight` (74), so target sights follow the object's depth.
02.51's sights were measured at their target's depth
([above](#sights-the-race-camera-and-the-backdrop-read-live-0251-2026-12-22)).

## The law lane 5b implements

Maintainer decision, 2026-12-21: HD/Fury uses **02.51's law**, not 02.00's
B = 0.045, which stays recorded as that build's development value. This
supersedes ADR-0129's earlier "Default B is 0.045" setting (the ADR now says
the same). Per camera kind, each frame:

```text
p  = 3D Power / 100                  ; option 0..100
s  = min(1, 1950 / screen_width_mm)
A  = s * min(1, max(0, 4p/3)) * base_a        ; view x offset, +A left eye
B  = s * min(1, max(0, p)) * (65/900) * base_b ; projection shift, image left for the left eye
```

| Camera | base_a | base_b | A at 100 % | B at 100 % | Confidence |
| --- | --- | --- | --- | --- | --- |
| Race camera and world-to-screen (mode 2) | 0.12 | 0.5625 | 0.12 | 0.040625 | 84 (B checked against the capture, 86) |
| Front-end backdrop (mode 1) | 0.01 | 0.2 | 0.01 | 0.014444 | 80 (mode by call site; values from the static block) |
| Mode 0, `FUN_000f5d54`, caller unidentified | 0.01 | 0.2 | 0.01 | 0.014444 | 72 (values read; which camera it serves unknown) |
| HUD and flat 2D | 0 | 0 | 0 | 0 | 85 |

Evidence: [02.51's eye law](#0251s-eye-law-read-2026-12-21). Signs (74) as
written there.

**Screen width on a desktop (chosen, not measured).** The original asks the
PS3 through `cellVideoOutGetScreenSize` and falls back to 900 mm. A desktop
has no such call. We use the original's own fallback, 900 mm, unless the
player sets a screen size in inches, converted as the original does
(`25.4 * sqrt(inches^2 / (1 + (9/16)^2))`, 16:9). Any width up to 1950 mm
(about 88 inches) gives s = 1, so the default matches every monitor and
almost every TV; the setting matters only on a projector or a very large
screen.

## Wired

What the engine draws today (ADR-0129, lanes 5b and 5c). Off by default.

- **Rows.** The DISPLAY page holds `3D MODE` (off), `3D DEPTH` (0 to 100 in steps
  of 5, default 100), `3D OUTPUT` and `3D EYE ORDER`
  (`settings::Stereo3d`, `[stereo]` in `settings.toml`), offered only where
  `oag_title::Looks::stereo` holds a law (HD/Fury, Pulse, Pure). On HD 02.30 or later the
  first two take the disc's strings `3D` and `3D_STRENGTH` (on EU 02.51 they
  read `3D` and `3D STRENGTH`, checked 2026-12-22 against the installed update);
  before it they keep ours, a departure. The range and defaults of the first two are 02.30's; the
  other two are ours. A change applies on the next frame. The screen width has no
  row: below 1.95 m the law's width factor is 1.
- **Developer switches.** `OAG_STEREO` (`side-by-side`/`sbs`, `top-bottom`/`tb`,
  `frame-packed`, `anaglyph`), `OAG_STEREO_POWER`, `OAG_STEREO_SCREEN_MM`
  (default 900) and `OAG_STEREO_SWAP` each win over their row; `OAG_STEREO`
  turns stereo on by itself. A headless capture reads the switches alone, so a
  saved setting never changes a picture.
- **Which titles.** The race camera's `base_a` and `base_b` are
  `oag_title::Looks::stereo` (`StereoLaw`): HD/Fury (measured), Pulse (PSP and PS2) and
  Pure ([ours](#pulse-and-pure)), and 2048 and Omega ([ours](#2048-and-omega)).
- **The law.** `oag_mesh::stereo::pair` is the 02.51 law above;
  `Eye::view` left-multiplies the view by a translation of `+A` (left eye) and
  `Eye::projection` the projection by a clip-space translation of `-B` (left
  eye), so a point at infinity lands `2 * B * 640` pixels apart at 1280 wide,
  uncrossed (`stereo::tests`).
- **One plan, two eyes.** `plan_stereo` builds one `FramePlan` holding two
  views in eye order, each with its own reflection, behind-glass and scene
  passes; what no camera decides is drawn once and shared by name
  (`FramePlan::shared`, checked by `FramePlan::eyes_keep_apart`; [below](#what-the-eyes-share-and-what-3d-costs)). `Scene::render_stereo` records and submits
  each eye apart, as a split records its views. The view, projection and camera
  position every pass reads see the eye through `RaceView::set_eye`; the craft
  shadow ranking stays once a frame, as it is for a split.
- **Per-eye state.** Each eye has its own camera history (motion blur, jitter
  phase: `motion::RIGHT_EYE_HISTORY`) and its own HD exposure lane
  (`hd_bloom::Chain::run_eye`). The right lane starts as a copy of the left one
  (`Chain::prepare_right_eye`), so two equal eyes are equal from the first
  stereo frame. The simulation steps once per frame (`tests::stereo_eyes`).
- **Per-eye resolve.** The window draws the right eye into its own scene and
  presentation targets (`oag_present::upscale`, `eyes.rs`), so FXAA, SMAA and
  FSR 1 see one eye at a time (`upscale::eyes_tests`), then the HUD and menus
  are drawn into each eye at the same place.
- **Dynamic resolution** is fed both eyes' GPU cost of one frame and moves one
  scale for both ([dynamic-resolution.md](dynamic-resolution.md), "Stereo 3D").
- **FSR 3.1 per eye** ([fsr3.md](fsr3.md), "Stereo 3D: a chain per eye"). With
  `fsr3` chosen and an adapter that runs it, each eye is reconstructed inside
  its own draw (`Scene::render_stereo`'s `after_eye`), from its own depth,
  velocity, jitter and history, before the next eye overwrites the shared depth
  and velocity. The left eye's history also counts the mono frames drawn before
  it (a load's warm-up, the race before 3D was switched on), so before either eye
  draws the right one is brought into step (`History::join`): the jitter phase
  every frame, and the previous-frame matrices when the right eye did not draw
  the frame the left one last drew. Without the second, the left eye's first
  velocities measure the travel since that mono frame and the right's measure
  zero: the motion blur shows it for a frame and FSR 3's history carries it on
  (see "An eye against the mono picture"). The first race frame drawn after 3D
  was switched on or off forgets the upscaler's history; a paused race parked
  under the menus stays spatial, as mono does.
- **Glow.** Pulse's and Pure's bloom composite lands on the HUD pass, after both
  eyes are recorded, so each eye prepares its own (a `Bloom` lane per eye) and
  the draw says which eye it is compositing (`Scene::set_glow_eye`). Order
  against the HUD stays per title.
- **Outputs.** The anaglyph and the packed outputs, [below](#outputs). A screen filter is
  skipped while packed (chosen: its history would mix the eyes).
- **The overlay** (performance panels, pointer, pause line, notices, photo and viewer
  screens) is laid out on the whole canvas and drawn into each half at that half's shape, so it
  is squeezed like the picture and the panels sit in the corners of each eye
  (`drive_ground_truth::stereo_overlay`).
- **Sights.** Each eye's HUD draw names its eye (`RaceView::set_sight_eye`) and
  `Race::drawn_sight` moves the Missile and Leach reticle by how far that eye's camera
  moves the target, so it sits at the marked craft's depth in the window, a parked
  race and a capture. The range test is the mono camera's, so both eyes show it or
  neither. With no target (the brackets opening again) it stays at screen depth.
- **Tags and score popups** sit at their craft's depth ([below](#tags-and-score-popups)).
- **Ship-select craft** is drawn once per eye at depth ([below](#the-ship-select-craft)).
- **Menu backdrop.** `StereoLaw::backdrop` (HD: A 0.01, B (65/900) x 0.2) moves the
  camera of the front end's animated backdrop per eye: the Fury point cloud on HD. The
  scene backdrop takes the same pair, but no title with a law draws it today. The right eye keeps its own Fury trail and exposure lane,
  seeded from the left one, so nothing advances twice. A title with no backdrop pair
  keeps one picture; menu text and buttons are at 0. A frame drawn mono drops the right
  eye's trail and exposure lane, so 3D switched on again seeds them from the left eye's
  (`Renderer::forget_stereo_history`). The second eye takes no movie frame: the decoder
  can land one between the two draws, which left a moving object in Pulse's backdrop
  movie different between the eyes at `3D Power` 0.
- **Loading wave.** Pulse's three lines stand at [depths of their own](#the-loading-wave).
- **Menu movie.** Pulse's looping backdrop is bent into [a tunnel behind the screen](#the-menu-movie),
  behind the menus and behind the front-end screens before them.
- **Menu page change.** Pulse's pages [move through depth](#a-page-change) as they zoom.
- **Every other screen** (pause, results, movies, and the rest of a loading screen) is one
  picture drawn to both halves. The pointer and fingers map back through the
  packing (`Session::to_canvas`; outside both halves they point at nothing).
  Scripted touch steps in `--drive` are canvas coordinates. The title chooser
  belongs to no title, follows the player's mode and has [depths of its own](#the-launcher). A `--race` load screen is
  not packed, since no title is known yet.
- **Capture.** `--screenshot` writes `<shot>-left.png` and `<shot>-right.png`,
  each with the HUD at the same place, and the anaglyph as the shot, whatever
  output is named. A photo mode shot keeps the left eye.
- **Split screen** draws every seat once per eye ([below](#split-screen-in-3d)).
- **Refused.** A race dealt across two or more windows draws mono with a warning;
  a presented or averaged capture too.
- **Checked** (2026-12-22, EU HD disc, pre-02.30).
  `drive_ground_truth::stereo` holds: side-by-side halves equal at `3D Power` 0
  and differing at 100 across menu, race and pause; the menu's backdrop shifted and
  its text unshifted; the Missile ring at depth and the lap counter not, in the
  capture and in the window; a click in either half
  landing on the same tab; the rows switching the output to side-by-side,
  frame-packed and off while the game runs; the chooser packed, and the DISPLAY page opened from HD's pause screen (GAME
  OPTIONS, where the mode can be changed mid-race) ending above the button
  hints. Looked at
  by eye, not held by a test: top-bottom (menu, race, pause, boot movie);
  frame-packed (menu, race, pause); side-by-side loading and results screens.
  Run by hand: with stereo off, pictures of Pulse, Pure, HD/Fury, Omega and
  2048 through the menus, and of a split race through `--presented` capture,
  equal the previous build's; the window's state hash equals the headless one
  with stereo off, side-by-side and anaglyph.
- **Checked, FSR 3** (2026-12-22). `tests::stereo_fsr3`: the eyes equal after
  six frames at `3D Power` 0, also after mono frames (also with the motion blur
  on and the craft moving, `tests::stereo_eyes`); mirroring the pair swaps
  the eyes' pictures byte for byte; switching 3D on or off leaves no history.
  `drive_ground_truth::stereo`: equal eyes through the window at power 0, side
  by side and frame-packed, and both eyes differing from FSR 1 at 100. Looked at
  on HD at `3D Power` 100 and render scale 60, frame-packed, still and moving:
  no ghost of the other eye; frame-to-frame change of each eye within about a
  tenth of mono FSR 3's. Mono and split pictures and `final_state_hash` equal
  the previous build's on HD, Pulse and Pure.
- **Checked, tags, popups and the craft** (2026-12-22, EU discs). Ground truth:
  `stereo_tag_ground_truth` (Pulse, two people), `tests::score_popups::hd_popup_*` (HD
  Eliminator) and `drive_ground_truth::stereo_picker` (HD, Pulse, Pure). Mono pictures
  (race on HD, Pulse, Pure and a two-view Pulse split, and HD's and Pure's ship select)
  equal the previous build's to the pixel, and `final_state_hash` at tick 400 is equal.
  Pulse's ship select differs from one mono run to the next on the previous build too
  (the movie decoder's timing); one run of each build was byte equal.
- **Open.** 3D switched off and on again within one pause
  keeps the history, as no race frame is drawn in between (read, not seen);
  stereo with several windows.

## Split screen in 3D

A local split screen (one window, two to eight seats) draws every seat's view for
both eyes: `Scene::render_stereo` draws the whole split once per eye into that
eye's target, with every seat's camera moved to the eye. A split started from the
menus is stored as a layout of one window (`Race::windowed`), so the refusals
ask `Race::several_windows`. Ours: HD/Fury's own 3D has a split branch in its eye
loop (`FUN_00368b40` on `0x00938560`, "The two-eye loop") which was not
followed.

- **Eye law.** Every seat takes the title's race pair unchanged, **chosen, not
  measured**. `B` is a clip-space shift, so a far object's disparity is the same
  fraction of every view's width: a two-column or four-view split shows half as
  many pixels of it as a single view. Where the eyes agree is `m00 * A / B`
  ahead of the camera, and `m00` follows the view's shape
  (`oag_mesh::camera::fit_vertical_fov`): a two-row split's view is twice as
  wide as the screen's shape and shows a wider field, so its screen depth falls at
  half the distance; two columns and four quadrants keep a single view's (within
  1%).
- **State per seat and eye.** Each seat and eye has its own camera history (motion
  blur, jitter phase, `motion::split_history`), its own exposure lane
  (`SeatLanes`, keyed by both), its own sun flare history, and its own Pulse and
  Pure glow lane (the right eye's lanes follow the left's). The glow of HD's
  chain reaches as far on a packed eye's squeezed axis as in the whole picture.
- **Shared.** Shadow maps, scenery clocks and advert cards are drawn by the left
  eye, as in a single view.
- **Cost** (HD/Fury, 1920x1080, release build, whole-race median, NVIDIA RTX PRO
  2000 Laptop, load 13 to 25): GPU 1.19 ms in 2D and 2.49 ms in 3D with two seats,
  1.97 ms and 3.97 ms with four: twice the 2D split. The GPU figure is the sum
  of the views' scene pass timers, so the glow composite, the HUD and the output
  pass are not in it. The CPU medians moved
  with the load (two seats 7.8 ms in 2D, 7.2 ms in 3D; four seats 12.2 ms and
  16.0 ms). The benchmark draws a split flat under `OAG_STEREO`, so the 3D runs
  used a local patch that drew both eyes.
- **Dynamic resolution** is fed every view's scene pass of both eyes and moves one
  scale for all of them ([dynamic-resolution.md](dynamic-resolution.md), "Split screen").
- **FSR 3.1** resolves each view with a chain per eye.
- **Checked** (EU discs, PSP Pulse, Pure, HD/Fury, 2048 and Omega, two seats).
  `split_screen_ground_truth::*_in_3d`: each seat's eyes differ at 100, and at
  `3D Power` 0 each eye is the 2D split to the byte (frame packed, the 2D split
  drawn with the depth scenery sort 3D forces). `raceplay`'s `split_stereo`
  proves each eye is the split drawn from that eye's camera, per post chain.
  `drive_ground_truth::stereo` drives a two-seat Pulse race from the menus through
  the window. A single race, and a split in 2D, draw the previous build's picture
  (AE 0, equal state hashes, all five titles).

**2048 and Omega:** ported; the same code with their own post chains, each in the
disc tests above.

## The loading wave

Pulse (PSP and PS2) has no 3D, so these depths are **ours, chosen, not measured**
(2026-12-23). The title's wave row holds them (`oag_title::loading::Wave::depth`,
`oag_pulse::loading::WAVE_DEPTH`), one per line, as how far apart the eyes draw it
at `3D DEPTH` 100, a share of the picture's width:

| Line | Depth | At 1280 wide |
| --- | --- | --- |
| Fast oscillator | -1.2 %, in front of the screen | 15 px crossed |
| Slow oscillator | -0.6 %, in front | 8 px crossed |
| Calm blend | +0.4 %, behind | 5 px uncrossed |

All are well inside the race camera's far offset (about 4 %). `3D DEPTH` scales
them by the same share as the race's projection pair
(`Strength::depth_share`). The lines are additive, so their order in depth needs
no sorting.

- **One walk a frame.** The left eye walks the line and the right draws that walk
  (`oag_game`'s `Screen::eye_quads`), so both eyes show the same wave and the
  generator advances once.
- **The edges.** Each line is stretched about the middle by twice its move, the
  same in both eyes, so it still reaches both edges and the eyes differ by twice
  the move everywhere (`oag_render::loading::offset_bands`).
- **Text**, the tip's picture and the counts stay at screen depth: both eyes draw the same
  list, so both show the same tip.
- **The boot's loading screen** is not packed (no title is known yet), so it stays
  one picture.
- **Checked** (2026-12-23, Pulse PSP EU): `drive_ground_truth::stereo_menus`
  (the rows above the wave equal in both halves, the wave differing at 100 and
  equal at 0, through the window); `loading::stereo_tests` (three disparities, one
  walk); the mono loading screen equals the previous build's to the pixel. PS2
  shares the row but has not been looked at.

## The menu movie

Pulse's menus are drawn over a looping movie, a flat quad with no camera to
move. Its streaks run out of one fixed point of the picture, so it is bent into
a tunnel: that point lies farthest behind the screen and the depth falls
linearly to screen depth 0.45 of the picture's width away, which leaves both
side edges on the screen. Each eye reads the picture moved sideways by half of
`0.024 * (1 - r / 0.45)` of its width at `3D DEPTH` 100, `r` measured from the
vanishing point (uncrossed). The quad is not moved or enlarged and no edge is
bared. Both eyes show the same movie frame, menu text stays on the screen, and
the numbers are chosen, not measured, under the race camera's offset at
infinity (about 4 % of the width).

The vanishing point was fitted to the frames with streaks (the point the
brightness gradients are at right angles to): PSP about (0.54, 0.42), PS2 about
(0.51, 0.45). Single frames scatter by about 0.03, far less than the radius.
The craft that fly past grow out of the same point and take no depth of their
own; their hulls show no visible bend.

A movie can also be drawn flat (`MovieShape::Flat`): the whole picture a
distance apart, each eye's quad moved outwards and enlarged by the offset so
that neither shows a bare edge.

The depth is the title's, one row per cut
([`oag_title::MovieDepth`](../../crates/title/src/stereo.rs),
`oag_pulse::movies::DEPTHS`): PSP (both pressings ship one file) and PS2
(`BG640.IPF`). A cut is recognised by FNV-1a 64 over its length and first
64 KiB, taken from the bytes that were opened, so an edited image or a
replacement under the same name is shown flat. Movies are read from the disc
directly today, so no mod can replace this one. A title with no row, and every
boot movie and intro, stays flat.

The front-end screens before the menus that sit on the same loop (`Show Logo`, the
PRESS START screen, and the language picker) are bent by the same law, so the
picture does not jump going into the menus, and their logo and text stay on the
screen. Such a screen is drawn once per eye and only the left one takes a movie
frame. The intro, a boot movie and every title without a depth row draw one
picture. Held by `drive_ground_truth::stereo_menus`.

## The launcher

The title chooser runs before any title is known, so its depth is its own, chosen, not measured
(`oag_ui_screens::shell::launcher::depth`). Each of its draws stands on the screen plane or in
front of it, from 0 to 1; at 1 the two eyes' pictures are 1 % of the visible width apart,
crossed, scaled by `Strength::depth_share` (`3D DEPTH` and the screen width). On a 3840 pixel
wide 55 inch TV that is 38 pixels, about 30 cm in front at 2 m; at 1280x800 it is 13 pixels.

| Look | What stands in front | Depth | How it moves |
| --- | --- | --- | --- |
| Cards | the focused stop's building, picture and label, its station dot, the signal | 1 | with the look's own focus travel (0.34 s) |
| Classic cards | the focused card with frame, badges and caption | 1 | 0.2 s ease |
| List | the focused row's bar and text | 0.5 | 0.2 s ease |

- Heading, footer, buttons, notes and why a disc will not open stay on the screen.
- The route line is level under a stop and stands as deep as the stop. Its step in the gap to the
  next stop slopes, each end of the piece moved for its own depth, so the line comes forward to
  the focused stop and goes back to the screen beside it. Beside the outermost stops it slopes back
  before the edge of the screen can cut it.
- The signal and the station dot overlap the foot of the building they belong to, so they stand
  with it: a flat disc over a card in front would contradict it.
- Nothing stands in front while the add button has the cursor, a `.vpk` is being indexed, a file
  is dragged over the window, or the add screen or the not-found text is up. A picked card's
  picture loses its depth as it grows, or the screen's edges would cut it.
- No look lets the focused card reach a screen edge (12 units of margin against 2.4 of offset on
  the 480 grid), and a nearer card is never covered by a farther one, so draw order is as in mono.
- Pointer and touch go by the mono places. With 3D off nothing differs; at `3D DEPTH` 0 the two
  eyes are one picture.
- The depth is data: `Chooser::draw_layered` returns the mono list and the ranges that stand in
  front, and `depth::shift` moves them to one eye. The desktop draws the chooser once per eye
  (`Session::draw_ui`).

Held by `shell::launcher::depth::tests` and
`drive_ground_truth::stereo::the_title_chooser_has_its_focused_card_in_front`.

## A page change

A menu page change is a zoom and crossfade
([menus-original.md](../ui/menus-original.md#the-transition)), and in 3D it goes
through depth with the zoom: a page half at scale `s` is drawn `0.03 * (1 - s)`
of the screen's width apart at `3D DEPTH` 100. The page being left grows from 1
to 1.5 and comes towards the player (up to 1.5 % of the width, crossed, as it
fades out); the one arriving grows from 0.7 and starts 0.9 % behind the screen,
which is nearer than [the movie](#the-menu-movie) at its vanishing point (2.4 %) but not everywhere: the tunnel is nearer than 0.9 % from about 0.28 of the picture's width out, which holds most of the menu's column, so there the arriving rows start behind the movie (they are drawn over it). Only
the rows move: the title and footer crossfade on the screen, and the pointer
hits the page at rest. The factor is Pulse's title data
(`StereoLaw::page_change`), chosen, not measured.

Every title runs the same change; only Pulse has the row, so HD, Pure, 2048 and
Omega change pages flat, and one value in each title's law would give them depth.
The campaign screens and the ship and track pickers have no page change of this
kind, so there is nothing on them to put at depth.

## Outputs

All four are ours to offer; only frame-packed is the original's.

- **Packed** (side by side, top and bottom, frame-packed): composed by the last pass
  (`oag_display::stereo::Layout`). Each eye is laid out at the full picture's size, so its field
  of view and HUD layout are the mono ones, and drawn with its half's pixels
  ([below](#a-packed-eye-has-its-slots-pixels)). Frame-packed is two 1280x720 eyes with a 30-line
  gap (second eye at line 750), letterboxed into any other window; whether it drives a real
  frame-packed display is untested.
- **Anaglyph** (red left, cyan right): both eyes mixed by Dubois' least-squares projection
  (`oag_post::anaglyph`; chosen, HD 02.00's developer mix is unread).
  This departs from ADR-0129's table, which describes the anaglyph as the two eyes in separate
  colour channels: each channel now takes from both eyes.
- **Row interleave is not built.** A test picture with the eyes on alternate rows was tried on a
  passive 4K panel (2026-12-22) and the rows did not reach the eyes apart; the cause is unread.

### The anaglyph matrix

Source: E. Dubois, "A Projection Method to Generate Anaglyph Stereo Images", ICASSP 2001, as
tabulated in W. Sanders and D. F. McAllister, "Producing Anaglyphs from Synthetic Images",
section 7.1 (the matrix `B`, computed for CRT primaries and REEL3D red/cyan glasses; other
spectra give other numbers). `left` and `right` are each eye's pixel in linear light:

```text
R = ( 0.4561     0.500484   0.176381)  . left + (-0.0434706 -0.0879388 -0.00155529) . right
G = (-0.0400822 -0.0378246 -0.0157589) . left + ( 0.378476   0.73364   -0.0184503 ) . right
B = (-0.0152161 -0.0205971 -0.00546856). left + (-0.0721527 -0.112961   1.2264    ) . right
```

The result is clamped to 0..1 and sRGB encoded. The projection is derived in CIE space, so it is
applied to linear light (the eyes' targets hold encoded values, which the pass decodes first).
Each row's six weights sum to 1, so a grey in both eyes stays that grey.

What the two eyes see of one colour shown to both, with ideal filters (left `0.2126 R`, right
`0.7152 G + 0.0722 B`, linear), before (left eye red, right eye green and blue) and after:

| Colour | Left, before | Left, after | Right, before | Right, after |
| --- | --- | --- | --- | --- |
| Red | 0.213 | 0.088 | 0.000 | 0.241 |
| Green | 0.000 | 0.088 | 0.715 | 0.496 |
| Blue | 0.000 | 0.037 | 0.072 | 0.072 |
| Yellow | 0.213 | 0.175 | 0.715 | 0.715 |
| Cyan | 0.000 | 0.124 | 0.787 | 0.543 |
| Magenta | 0.213 | 0.126 | 0.072 | 0.290 |
| White | 0.213 | 0.213 | 0.787 | 0.787 |
| Grey 128 | 0.046 | 0.046 | 0.170 | 0.170 |

Red, green, blue and cyan reached one eye only and now reach both. Yellow barely moves. The
price is saturation: a pure cyan is shown as (202, 212, 255), so the cyan and blue of a HUD read
as periwinkle and purple (HD and Pulse races, looked at 2026-12-23, without glasses). Held by
`upscale::eyes_tests::a_saturated_colour_is_not_left_to_one_eye`.

## A packed eye has its slot's pixels

Side by side shows half of a picture's columns per eye and top and bottom half of its rows, so
each eye is drawn with those alone (`Layout::eye_size`): the scene, its filters, the glow, the
HUD and the menus. Nothing is scaled down afterwards, the last pass copies one to one.

- **The layout does not know.** The HUD, the menus and the pointer keep the whole canvas's
  coordinates. A pass over the eye's target maps its viewport and scissor last
  (`oag_gpu::fit`); passes into targets of their own do not.
- **The scene is squeezed**, as under the width throttle (`Scene::set_squeeze`): the camera of
  the full picture, fewer columns or rows. `RENDER SCALE` is still judged against the whole
  picture and then takes the slot's share, and so is the resolution controller's floor.
- **What is measured in pixels is told the squeeze**: Pure's flare (its rings are made round, and
  its occlusion grid is spaced, from the viewport's height), HD's, Omega's and 2048's glow reach,
  the 2048-lineage sun flare's occlusion probe, and the dots of HD's menu backdrop, which pick a
  mip by an anisotropic tap so they keep their brightness.
- **The frame a load draws behind its loading screen is squeezed too.** It sets the exposure the
  race opens on; metered through the cropped camera, Omega's race opened about 14 % darker.
- **The menu backdrops draw into targets of their own**, sized to the slot as well.
- **Fixed-size chains stay fixed**: the PSP and PS2 glow targets, the shadow maps, the advert
  cards.
- **Whole pictures**: anaglyph, frame-packed (its slots are whole pictures already), 2D, and
  photo mode, whose shot keeps the left eye at the full size.

**Checked** (2026-12-22, at 3840x2160, EU discs): 2D, anaglyph and frame-packed race and pause
pictures equal the previous build's on all five titles (AE 0), and so do their menus but for
Pulse's, whose movie differs from run to run. A packed eye differs from the previous build's by
at most 0.8 grey levels on average in a race. `drive_ground_truth::stereo_slot` compares an eye
at `3D DEPTH` 0 with the 2D picture (HD, Omega, Pulse), and `stereo_drs` holds the width drawn.

**What it saves**, side by side at 3840x2160, FXAA, `RENDER SCALE` 100, no resolution target,
unlocked, 1,500 ticks of the benchmark race, mean of three interleaved rounds (2026-12-23, a
laptop's two adapters, a private headless compositor; state hashes equal in every pair):

| Title | Discrete, before | after | Integrated, before | after |
| --- | --- | --- | --- | --- |
| Pulse (PSP) | 7.30 ms | 5.29 ms | 11.12 ms | 7.49 ms |
| Pure | 7.39 ms | 5.15 ms | 11.98 ms | 7.79 ms |
| HD | 16.00 ms | 10.50 ms | 29.14 ms | 17.75 ms |
| 2048 | 16.51 ms | 10.41 ms | 31.97 ms | 18.43 ms |
| Omega | 12.79 ms | 8.84 ms | 22.42 ms | 14.99 ms |
| Pulse, motion blur medium | 14.64 ms | 8.11 ms | 21.57 ms | 12.13 ms |
| HD, motion blur medium | 23.49 ms | 14.80 ms | 40.75 ms | 23.33 ms |

The motion blur rows are two rounds. The compositor draws on the discrete adapter in every run,
so its share is in both columns. The passes outside the scene fell with the pixels: on the
integrated adapter FXAA 1.02 to 0.55 ms, the packing blit 1.23 to 0.77, HUD and UI 0.42 to 0.25
on Pulse; the labelled passes together 9.57 to 4.52 ms on 2048. Top and bottom, SMAA and FSR 1
are not measured.

**The glows' reach** (2026-12-23). Omega's levels take their shape from the whole picture's size
(the eye's size over its share of columns and rows), and 2048's gate and blur taps, its scene
blur's included, are spaced by the whole picture's texels, so a glow reaches as far in an eye as
in 2D. One bright spot, half-width of the glow round it in the picture's pixels on a 960 pixel
wide picture, `[across, down]` (`oag-post`, `reach_tests`):

| Chain | 2D | Side by side, before | after | Top and bottom, before | after |
| --- | --- | --- | --- | --- | --- |
| Omega | 16.9, 21.3 | 19.5, 20.0 | 16.6, 21.4 | 14.7, 22.3 | 16.9, 20.9 |
| 2048 | 22.2, 22.2 | 38.6, 22.6 | 23.7, 21.8 | 22.6, 38.6 | 21.8, 23.7 |

2048's eye stays within a texel of the quarter target (4 pixels here), and its halved axis keeps
its own, coarser, texels. On the pause screen of 2048's default circuit (1920x1080, side by side,
`3D DEPTH` 0) the eye's distance from 2D over 48x27 cells fell from 2.0 to 0.7 grey levels.
`oag-raceplay`'s `tests::stereo_glow` holds the scene to telling the chains the share.

**The 2048-lineage sun flare** (2048 and Omega; HD draws none, `sun_flare: None`). The
occlusion probe (2048's disc, Omega's square) is narrowed by the share of columns over that of
rows, so it covers the same part of the picture as in 2D. Before, a column edge 10 pixels short
of the sun covered 0.58 of a side-by-side eye's disc against 0.66 in 2D, and 0.80 in a
top-and-bottom eye (`oag-fx`, `sun_flare::pipeline::tests`). 2048 smooths the value
against the previous one, kept per viewport: both eyes have the same viewport, so with the sun
open to the left eye and covered to the right one the left read 0.3 from the second frame on
instead of 1.0. Each eye now has its own history; the right one starts from the value the left was
smoothed from, and a mono frame drops it. Omega's cone has no smoothing, so it had no such
fault. **Chosen, not measured**: the original's stereo has no 2048-lineage title to compare with.

On a 1920x1080 window at default settings the 2D, anaglyph and frame-packed pictures of all
five titles, and their two-view split pictures, are unchanged (AE 0, race state hashes
equal).

Text loses the oversampling it had: glyphs were drawn at full width and averaged in pairs, and
are now drawn at half width.

## What the eyes share, and what 3D costs

Measured 2026-12-22. HD itself redraws every pass per eye
([above](#which-passes-run-per-eye-0251-2026-12-22)); sharing is an optimisation of ours, and
both eyes' pictures equal the unshared build's (AE 0 in captures of every title at `3D DEPTH`
100, at four ticks on the NVIDIA card and two on the Intel one, and at one with `mapped` shadows).

**Shared: drawn in the left eye's passes, read by both** (`Scene::does_frame_work`): the craft
shadow maps, the sun occlusion and self-shadow maps, the shadow gather, the scenery and craft
animation tables, the hull shine coordinates, the Zone equaliser, the advert cards and the
track's video screens. Work that is culled is culled by both cameras (`Scene::onlookers`), so
what only the right eye sees is current. The cards are the exception: the right eye draws the
cards the left did not see, since its visible set is not known while the left eye draws. A
movie frame is handed out once, so the left eye uploads the screens inside the right eye's
frustum too.

**Per eye, because the camera decides them**: the mirror and the tunnel glass, the scene, every
post chain with its exposure and history, lens and sun flares, 2048's wake.

One race per title, 3,000 ticks, 1920x1080, scene only (no HUD, no upscaler, no eye output
pass), mean of 3 or 4 interleaved rounds on a machine with nothing else running. `GPU` is the
sum of every timed pass. Milliseconds:

| Adapter | Title | Mono frame | 3D frame, unshared | 3D frame, shared | Mono GPU | 3D GPU, unshared | 3D GPU, shared |
| --- | --- | --- | --- | --- | --- | --- | --- |
| NVIDIA RTX PRO 2000 (laptop) | HD | 2.91 | 5.95 | 5.04 | 1.35 | 2.69 | 2.53 |
| | Pulse | 1.68 | 2.63 | 2.62 | 0.24 | 0.50 | 0.49 |
| | Pure | 0.86 | 1.33 | 1.27 | 0.30 | 0.68 | 0.69 |
| | 2048 | 2.64 | 4.59 | 4.20 | 1.00 | 2.04 | 2.00 |
| | Omega | 2.51 | 5.26 | 5.29 | 1.27 | 2.44 | 2.52 |
| Intel Graphics (ARL) | HD | 5.05 | 10.02 | 8.86 | 4.70 | 9.32 | 8.35 |
| | Pulse | 2.21 | 2.78 | 2.71 | 1.20 | 1.90 | 1.88 |
| | Pure | 1.20 | 2.37 | 2.32 | 0.98 | 2.01 | 1.99 |
| | 2048 | 4.54 | 9.14 | 8.64 | 3.86 | 7.83 | 7.47 |
| | Omega | 4.18 | 8.38 | 8.28 | 3.76 | 7.56 | 7.47 |

HD gains about 0.9 ms a frame on the NVIDIA card and 1.2 ms on the Intel one, 2048 0.4 and
0.5 ms. On Pulse, Pure and Omega the frame moves by less than the rounds differ; only the
pass itself shows a saving. Omega's GPU sum on the NVIDIA card is noisy (mono rounds 1.09 to
1.51 ms), so its rise there is not a finding.

The right eye's cost of each shared pass, unshared to shared, in microseconds of GPU:

| Pass | HD, NVIDIA | HD, Intel | 2048, NVIDIA | 2048, Intel | Omega, NVIDIA | Omega, Intel |
| --- | --- | --- | --- | --- | --- | --- |
| Sun occlusion | 110 to 0 | 414 to 0 | 48 to 0 | 83 to 0 | not timed | not timed |
| Self shadow | 33 to 0 | 176 to 0 | 8 to 0 | 51 to 0 | not timed | not timed |
| Craft shadow maps | 26 to 0 | 147 to 0 | 27 to 0 | 229 to 0 | not timed | not timed |
| Advert cards | 98 to 10 | 253 to 32 | 3 to 0 | 8 to 0 | 31 to 0 | 90 to 0 |

On the CPU, recording the shadow and occlusion maps falls from about 98 to 0 us in the right
eye on HD and from 79 to 1 on 2048. `bench-render` measures all of it (`--views 3d --passes`,
[render-bench.md](../tools/render-bench.md)).

**Unshared 3D against mono at other sizes**: twice the mono frame within about a tenth on HD,
2048 and Omega at 1280x800 and 3840x2160 on both adapters (Omega 2.3 times at 1280x800 on the
NVIDIA card, 2048 2.25 times at 3840x2160 on the Intel one); Pulse and Pure 1.5 to 1.7 times
at 1280x800 and 2.0 to 2.1 at 3840x2160. The shared build was measured at 1920x1080 only.

## Tags and score popups

The player tag (`oag_hud::player_tags`) and the floating `+N` (`oag_hud::score_popup`) are
drawn by the HUD from a projected world point, so each eye's HUD projects it through that
eye's camera (`RaceView::set_hud_eye`, `RaceView::hud_point`), as the sights are. The mono
camera decides whether it shows, how opaque it is and which way a popup rises, and an eye
moves only along the view's x, so both eyes show it or neither: behind the camera in neither,
past the screen's edge in both, clipped there.

The original's world-to-screen reads A (74, [above](#the-eye-law); HUD depth). That its
score popups go through that helper is read at 55
([`detonator-hud.md`](../ghidra/functions/ps3-hdfury-eu/detonator-hud.md), "The floating
score"), and no 3D frame of a popup was captured. Its tags are a Pulse feature with no 3D
build, so theirs is ours. HD shows no tags (`multiplayer_tags` false); popups are shown by
HD and Pulse among the titles with a law, and by 2048 and Omega, whose law is
[ours](#2048-and-omega): their popups and sights go through the same eye's HUD (the Missile ring looked at on both,
a popup on neither).

Where a player meets them in 3D: a race dealt across several windows draws mono
(`oag_game::stereo::for_race`); a tag shows in 3D in a split screen and in network play.
No running-game 3D still of a popup was taken; the
ground truth projects through the same call each eye's HUD makes
(`RaceStage::draw_hud` in the window and `race_capture`'s shot loop, both after the eye is set).

Measured in ours: an HD popup 3 units right and 30 ahead moves between the eyes exactly as
the victim's craft does under the drawn camera; a Pulse tag moves within 0.5 grid units of
its craft (its anchor is raised along the world's Y, so its depth differs a little).

## The ship-select craft

Ship Select's craft mesh is drawn through each eye: the view moves by A and the projection
by B, on the screen's own camera (at the origin looking down -Z). Everything else on the
screen, and the track model on Track Select, is at screen depth. The pair is
`StereoLaw::craft`.

- **HD: the front end backdrop's pair** (A 0.01, B (65/900) x 0.2), measured for the
  backdrop (92) but **not** for the picker's model widget, which is unread. Ours measures
  17.8 px of 1280 uncrossed (the backdrop law's far field is 18.5 px); A moves the craft
  almost nothing at its distance, so it reads as a flat picture just behind the screen.
- **Pulse: ours, chosen.** HD's backdrop `b` = 0.2, so the far field is HD's front end, and
  `a` = 0.0668, which puts zero parallax at 0.32 of the craft's authored distance (PSP
  `<Mode3D>` z -15, `m00` 1.037), as the race pair does (Pulse and Pure, below): `a` = 0.32
  x B x w / `m00`. Ours measures 12.4 px of 1280 uncrossed at its centre.
- **Pure: none.** Its selection screens show stills, so no craft has a depth, and its eyes
  are equal at any `3D Power`.
- **Omega: HD's front-end pair, ours** (A 0.01, B (65/900) x 0.2), as is its scene
  backdrop's. **2048: none**, its front end draws no craft picker and no 3D backdrop (the
  race box's team is a row).

A craft in the Fury backdrop's scene and one drawn over the page take the same camera. The
orbit camera a screen without a `<Mode3D>` or ship widget would use is not offset; no title
with a law reaches it.

## An eye against the mono picture

At `3D Power` 0 an eye is the mono picture, byte for byte, on HD, Pulse PSP and
Pure under FSR 1 and FSR 3 (`drive_ground_truth::stereo_mono`, frame-packed, 3
frames; 2026-12-22, Intel ARL, debug build; bloom on). A comparison that does not hold the
following equal reads a difference that is not the eyes':

- **HD: a frame drawn before the race loads.** `--drive` draws only what a
  screenshot asks for, so the load's warm-up frame is drawn at the window's size,
  1280x1470 under frame packing, instead of the eye's 1280x720. HD's exposure takes
  its first value from that frame and adapts on from it, which moved about 600,000
  pixels by up to 39 levels. Both switches remove it: one menu screenshot before
  the launch, or pinning HD's adapted luma to one value in both runs (a temporary
  edit of `hd_bloom`, FSR off, 1 and 3 all 0 pixels). Bloom off removes it too. A
  window is not affected: `--race` in a frame-packed window of 1280x1470 (Xvfb,
  lavapipe, the chain's first runs logged) draws from 1280x720 on.
- **Pulse: the scenery sort.** 3D draws Pulse and Pure sorted by depth and mono
  does not by default; on Pulse the two orders differ by about 1,000 to 8,000
  pixels of blended surfaces (with its glow; none on Pure here). With `scenery_sort = "depth"`
  in the mono profile the difference is 0.

With the bloom off, 2D and an eye draw the same first race frame: a glow the load's
warm-up prepared before the bloom was switched off is not composited
(`Scene::composite_bloom`; `bloom_switch.rs`,
`a_glow_prepared_before_the_bloom_was_switched_off_is_not_added`).

The HD eyes under FSR 3 also differed from each other by 1 to 4 pixels a frame on
this build's predecessor (4 frames of 40 side by side, the same four in 6 of 6
runs; 37 of 40 frame-packed), from the right eye's missing previous matrices above. After
`History::join`: 0 pixels in 10 side-by-side and 10 frame-packed runs of 40 frames.

**2048 and Omega** draw two eyes with a law of ours ([below](#2048-and-omega)).

### Known fault: a wrong block of 2 x 2 pixels on AMD (kept, 2026-12-23)

In 3D on an RX 7800 XT (RADV, Mesa 26.3.2) one frame in some runs holds one block of at
most 2 x 2 pixels off by up to 20 of 255, in either eye, at a new place each time; the next
frame is clean. Counted on 2048 (FSR 1, 3D depth 0, fixed scale 100, 40 frames a run):

| Colour compression (DCC) | Runs with a wrong block |
| --- | --- |
| on (default, or `RADV_DEBUG` `nohiz`, `syncshaders`, `nofastclears`) | 7 of 80 |
| off (`RADV_DEBUG=nodcc`, alone or with `nofastclears`) | 0 of 60 |
| on, in 2D | 0 of 21 |

RDNA 2 did not show it: the same race on RADV VANGOGH (Mesa 26.2.0-devel) had 0 of 40 runs
with compression on and 0 of 40 with it off (2026-12-23). At the rate above, 40 clean runs
happen by chance in 3 of 100 tries. The chip and the Mesa version differ at once, so this does
not say which of the two matters. NVIDIA and Intel have not shown it. The cause is unknown (hypothesis: a compressed colour target that
both eyes write in turn within a frame; no fault of ours found in a partial read). **It
stays**: a player does not notice it, and a second linear scene for the right eye, the
largest candidate, costs about 127 MiB at 3840x2160 (computed). The comparison tests allow
for the block at the size it is shown: 2 x 2 where the picture is drawn at that size, 3 where
one bilinear tap shrinks it. One picture on that card had a block 3 wide although it was very
likely drawn at the shown size, which this does not explain (sharpening or anti-aliasing
after the block is a candidate, unchecked), and another run a block of 4 x 2 off by 1 at most,
clean on the repeat (2048, FSR 1, right eye); the allowance is not widened for either. To take it up again,
give the right eye its own allocation of one shared target at a time (velocity, linear
scene, wake copy, glass, 2048's quarter targets) and count 40 interleaved runs of each
against the unchanged code.

**FSR 3 carries the block on** (2026-12-28): its history takes the wrong pixels into the
frames after, so one block shows as a patch of up to about 10 x 15 shown pixels in up to 39 of
40 pictures, by at most 37 of 255 and fading to 1 or 2. Counted on 2048 with FSR 3, dynamic
resolution and 3D depth 0, 30 runs each, interleaved: 4 of 60 runs with compression on (two
builds, 1 and 3 of 30), 0 of 30 with `RADV_DEBUG=nodcc`. `stereo_drs` therefore runs its races
with `RADV_DEBUG=nodcc`: it asks whether both eyes are drawn at one extent, which compression
does not touch.

`stereo_mono` and `stereo_drs` allow for it narrowly (`drive_ground_truth::stereo_block`): on
RADV, a run whose only difference is one such block in one picture is made once more, and the
second answer stands. The end of the test run shows a line starting with `REPEATED` with the
frame, the place and the step. The box is measured in shown pixels: where dynamic resolution
draws an eye larger than it is shown, one bilinear tap a pixel can spread the block over 3 of
them (drawn 1008, shown 720; seen on 2048 with FSR 1, 6 pixels in 3 x 2 by 6 of 255), and the
allowance follows the extents of the run. Anything larger, a second frame or another driver fails at once.

## Pulse and Pure

Neither title ships stereo 3D, so their law is **ours**: chosen, not measured
(2026-12-22). `StereoLaw` carries `Origin::Chosen`.

- **The camera law is for the race alone** (`backdrop: None`: no pair for an animated
  backdrop's camera). Pulse's looping movie has its own depth from the movie table
  ([The menu movie](#the-menu-movie)).
- **`b` = 0.5625**, HD's. The image shift is in screen space, so far disparity is
  HD's on every title: `2 * B * 640` = 52 px of 1280 at 100 % (measured 51 px in
  captures of all three).
- **`a` = 0.1536** = 0.12 x (11.493 / 8.977): HD's `a` scaled by the chase
  camera's distance to the craft it follows. The three discs' cameras hold the
  craft 11.49 units ahead against HD's 8.98, all at the same 60 degree vertical
  field (`m00` 0.9743), so zero parallax lands at the same fraction of that
  distance: 0.32, about 3.7 units, and the craft sits about 35 px behind the
  screen, as HD's does. Held by
  `stereo_law_ground_truth::each_title_without_3d_converges_where_hds_does_and_no_wider`.
- **SCENERY SORT is `depth` while 3D draws two eyes**, whatever the setting says:
  `original` orders a whole tree mesh by one key, which can contradict the depth
  the two eyes show (not measured). The stored setting is untouched; the row is
  greyed, reads `depth` and says `3D SORTS SCENERY BY DEPTH`. A race that starts
  in 3D builds the foliage pipelines at load; switching 3D on in the pause menu
  starts the same build the SCENERY SORT row starts. A race dealt across several
  windows draws mono and keeps the player's choice. HD, Omega and 2048
  keep their own order. On Pulse PS2 the picture moves little, because its trees
  already write depth ([draw-order.md](draw-order.md), "SCENERY SORT").
- **Checked** (2026-12-22, EU discs of Pulse PSP, Pulse PS2 and Pure): at
  `3D Power` 0 the two eyes are equal (AE 0); at 100 they differ, far disparity
  51 px, and the HUD starts at the same column in both (+-1 px on Pure, against a
  bright background). Mono pictures and `final_state_hash` at tick 400 equal the
  previous build's on all five titles and on a two-view split.

## 02.51's eye law (read 2026-12-21)

Read in `/hdfury/EBOOT-ps3-hdfury-eu-0251` (TOC `0x00727408`; a second TOC at
`0x0073732c` is reached through trampolines at `0x00521bd4`..`0x00522030`).
Function evidence: [`ps3-hdfury-eu/stereo.md`](../ghidra/functions/ps3-hdfury-eu/stereo.md),
"02.51". 02.51 keeps 02.00's present-loop shape (one scene update, two eye
builds and flushes, the second with the game paused) but replaces the two
values A and B with three pairs, one per camera kind, and scales them by the
TV's size and the `3D Power` option.

**The per-frame computation (84).** Each frame in 3D (`*0x007a7c20` non-zero),
the present loop `FUN_000160b0` (`0x000165dc..0x000166a0`) does:

```text
p  = 3D Power * 0.01                 ; option read as an integer, fcfid, fmuls by 0.01
                                     ; (settings screen: FUN_00088d08("3D Power");
                                     ;  elsewhere: strtol of the saved option string)
if p < 0: skip                       ; values keep their last state
w  = eye_state.screen_width_mm       ; +0x18, default 900.0
s  = 1
if w / 30 >= 65: s = 65 / (w / 30)   ; 0.0333 and 65.0 are TOC constants
c  = min(1, max(0, p))               ; fsel pair
c4 = min(1, max(0, 4p/3))            ; 1.3333 constant
pairs[k].a = s * c4 * base[k].a      ; k = 0, 1, 2
pairs[k].b = s * c  * base[k].b
extra      = s * p  * (base[3].a, base[3].b)
```

`base` is a static block at `0x0075f10c`, set once by a static initialiser
(`0x00016cbc`):

| k | Used by | base a | base b |
| --- | --- | --- | --- |
| 2 | race camera and world-to-screen (mode 2) | 0.12 | 0.5625 |
| 0 | mode 0, `FUN_000f5d54` (caller unidentified) | 0.01 | 0.2 |
| 1 | front-end backdrop (mode 1, `BackgroundAnimFury_Render`'s 02.51 body) | 0.01 | 0.2 |
| 3 | the 02.00-style getters `+0x20`/`+0x24` (HUD sights, one 2D item) | 0 | 0 |

The result block (`0x007a3388`) is copied into the eye values at render
globals `+8..+0x24` before the eye builds (`FUN_00064da8`); in 2D the copy
comes from an all-zero block at `0x0075f130`.

**How a camera uses a pair (80).** Two matrix helpers take a camera mode
(0, 1, 2) and the eye sign `e` (eye state `+0x10`: +1 for eye index 0 or
below, -1 above; times the eye-order sign `+8`, forced to +1 by the present
loop):

- `FUN_0006503c` (view): multiplies by a translation `(e * |a|, 0, 0)`: the
  world offset, 02.00's A.
- `FUN_00065c98` (projection): multiplies by a translation
  `(-e * (65 / 900) * |b|, 0, 0)`, `65 / 900` read as `S+0xc` (65.0) times a
  TOC constant 0.0011111: the image shift, 02.00's B.

The race path (`FUN_0029633c`) calls both with mode 2; world-to-screen
(`FUN_001ae784`) and two more view-only sites (`0x001bb8ac`, `0x001bd198`)
use mode 2 for the view; the backdrop helper `FUN_00066320` is called with
mode 1. The race-camera identity of `FUN_0029633c` is by mode and size (70);
the backdrop's is by the vtable pair recorded in
[`update-0251.md`](../ghidra/functions/ps3-hdfury-eu/update-0251.md).

So in a race at `3D Power` 100% on a screen up to 1950 mm wide (about 88
inches at 16:9): **A = 0.12** (02.00: 0.1) and **B = 0.040625** (02.00:
0.045). Lower power shrinks B linearly and A only below 75%
(`4p/3` saturates). A screen wider than 1950 mm scales both by
`1950 / width`, so the on-screen far parallax never exceeds 65 mm, the
interocular distance the constant encodes.

**Signs (74).** The `vmaddfp` chain is M x T with rows or T x M with columns;
either way the translation `(value, 0, 0, 1)` applies after the view or the
projection. Eye index 0 has e = +1 and is placed at y = 0, the top of the
frame-packed buffer, which is the left eye under HDMI 1.4a frame packing (RPCS3
presents the second eye from `(height + 30) * pitch`). So the left eye gets
view x + |a| (the world moves right, the camera left) and clip x - |b| w (its
image moves left): parallel cameras with an uncrossed far field, as the
capture shows.

**The check against the capture (86).** RPCS3 reports its `Screen size in
inches` setting (default 24) through `cellVideoOutGetScreenSize` when 3D is
enabled (`cellAvconfExt.cpp`). At 24 inches and 16:9, w = 531 mm, s = 1, so B =
0.040625 and the far-field disparity is `2 * 0.040625 * 640` = 52 px. The
three over-under grabs measured 50-51 px.

**Screen width (84).** `FUN_00019c18`, after the `0x81` configure, calls
`cellVideoOutGetScreenSize`; on success it computes
`w = 25.4 * sqrt(size^2 / k)` with `k = 1 + (9/16)^2` (0.316406 + 1) or, when
the display word `+0x11c` is 0, `k = 1 + (3/4)^2` (1.5625), prints
`screenWidth is being reported as %f millimeters`, and stores `w` with
`FUN_00064d98` (eye state `+0x18`). On failure the default 900 mm stays.

**What decides 3D (84).** At boot (`FUN_0006bb7c`, `0x0006bdc4`)
`cellVideoOutGetResolutionAvailability(0, 0x81, 0, 0)`; if available and the
byte `0x007a7c24` is still 0, `FUN_00019c18(0)` configures `0x81` (1280x1470,
`FUN_00018eb0`), sets the 3D-mode word `0x007a7c20` and the byte `0x007a7c24`
to 1, and reads the screen size. On the options and `InGame 3D Settings`
screens the present loop sets `0x007a7c24` from `3D Mode == "FE_ON"`. The word
`0x007a7c20` selects frame-packed output; the byte selects the two-eye branch
and turns off the width throttle. The string `3D display detected, Switch to
3D mode?` (`0x006126d8`) was not traced to its dialog.

## 2048 and Omega

Neither ships a 3D TV path, so their law is **ours**: chosen, not measured (2026-12-22).

- **2048 (Vita): checked, differs.** The executable keeps the front-end item
  class (`Frontend/Items/Mode3D_Item.cpp`, `Mode3D`, at `0x81441558` in
  `/2048/eboot-vita-2048-eu-v104.elf`) but has no stereo string, and the Vita
  has no stereo display output. A leftover class, not a stereo path.
- **Omega (PS4): checked, differs, not traced.** `/omega/eboot-ps4-omega-eu.bin`
  keeps `Mode3D_Item.cpp` (`0x0181d37c`) and imports `libSceHmd` (the PS VR
  head-mounted display library). An HMD path renders per-eye views for a
  headset, not a 3D TV, so HD's law would not carry over unread. Whether Omega
  uses `libSceHmd` for more than a presence query is open: read recipe, the
  callers of its `sceHmd*` imports.

**The race pair.** `b` = 0.5625, HD's. `a` is HD's 0.12 scaled by the chase camera's
distance to the craft it follows, as [Pulse and Pure](#pulse-and-pure): the craft is 8.64
units ahead on 2048 and 8.62 on Omega against HD's 8.97, all at `m00` 0.9743, giving
**0.1156** (2048) and **0.1154** (Omega). Held by
`stereo_law_ground_truth::each_title_without_3d_converges_where_hds_does_and_no_wider`.
Far disparity measures 50 to 52 px of 1280 at 100 % on the circuits looked at.

**Front end.** Omega's scene backdrop and ship-select craft take HD's front-end pair
(A 0.01, B (65/900) x 0.2). 2048 has neither.

**Exposure per eye.** Omega's tone map and 2048's composite each held one adaptation state,
which two eyes stepped twice a frame; checked on both, the same fault. Each now keeps a
right-eye state (`omega_tonemap::Chain::run_eye`, `wo_composite::Chain::run_eye`), copied from
the left at the first stereo frame and dropped by a mono run. On 2048 the shared state put the
eyes about 0.2 of 255 apart in mean brightness at `3D Power` 0.

**Checked** (2026-12-22, 2048 EU v104 and Omega EU). At `3D Power` 0 the eyes are equal
(AE 0) in headless captures at three ticks, race and Zone, on both titles; a capture primes the
exposure, so it does not show an exposure fault. In the window both titles' are equal, and
each eye is the mono picture (`drive_ground_truth::stereo_mono`); Omega's also pause, menu
and ship select, and under FSR 3 and FSR 1 at one dynamic-resolution extent
(`drive_ground_truth::stereo_modern`, `stereo_drs`). At 100 the race and the Omega front end
differ and the HUD stays in place. Looked at by eye: Omega's HD, Fury, 2048 and Zone circuits
and 2048's native and Zone circuits, the Missile ring at its target's depth, FSR 3 side by side, and top-bottom and frame-packed.
Water and track glass were in none of those frames: not looked at. Mono pictures and `final_state_hash` at
tick 400 equal main's on 2048, Omega and HD.
