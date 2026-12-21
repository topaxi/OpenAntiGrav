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
  and is the build that drives a 3D TV. It is not yet open in Ghidra, so its
  laws are read off 02.00 plus a live 02.51 capture.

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
| Measured far-field disparity (02.51) | about 51 px of 1280 between the eyes, uncrossed | 85 | 02.51, RPCS3 grabs |
| HUD and front-end text | zero parallax: same x in both eyes | 85 | 02.51, RPCS3 grabs (OU and SBS) |
| Shadows, water reflection, probes, bloom per eye or shared | unread; no pass reads the eye index, so all queued passes likely run per eye | 55 | 02.00, Ghidra; runtime count not obtained |
| Per-eye render resolution and frame rate | unread | - | needs 02.51 in Ghidra |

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
02.51 addresses, unread statically until 02.51 is opened in Ghidra.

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
3.30. How `3D Power` scales A and B is unread (it lives in 02.51).

**RPCS3 exposes it (90, read off RPCS3's source and confirmed by the log).**
`Video: 3D Display Enabled: true` and `3D Display Mode` (`Side-by-Side`,
`Over-Under`, `Interlaced`, or one of seven anaglyph modes) are honoured only
when `Video: Resolution` is `1280x720`. RPCS3 then reports `0x81` as available
and presents the second eye from `(height + 30) * pitch` of the packed buffer.
Reproduce with `OAG_RPCS3_EXTRA_EDITS="Video:Resolution=1280x720;Video:3D Display Enabled=true;Video:3D Display Mode=Over-Under"`
on `scripts/rpcs3-drive.py serve`, the 02.51 update installed in the profile.

## Resolution and rate

Each eye is a **1280x720** display buffer (90, the configure call above). The
lead's hypothesis "720p per eye, frame-packed" holds for the output. What it
does not settle:

- **Scene render resolution per eye is unread.** 2D HD renders up to 1080p with
  a throttled scene width ([scene-width-throttle](../ghidra/functions/ps3-hdfury-eu/scene-width-throttle.md));
  whether 3D renders each eye at 1280x720 or narrower is not measured. Read
  recipe: in 02.51, the surface setup after the `0x81` configure (LR `0x000198f4`
  onwards) and `Render_SetSceneWidthThrottle`'s 02.51 counterpart.
- **Frame rate is unread.** An emulator's fps is not the game's. Read recipe:
  the flip interval in 02.51's `Gcm_FlipOnTime` counterpart, and whether the
  present loop flips once per two eyes.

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

**Which passes run per eye is open.** Everything queued by `FUN_000115b0` and
drawn by the flush runs twice; that includes the main scene. Whether the shadow
map, the planar water reflection, probe blends, bloom and post sit inside that
queue or are gated to eye 0 is not read. Read recipe: walk `0x00325430` and the
RenderManager queue keys for the shadow and reflection passes.

**No pass is shown to branch on the eye (55).** The eye state lives at
`0x008c3520` (`+8` A, `+0xc` B, `+0x10` eye index). Every function that loads
that struct's TOC slot (operand `-0x5788(r2)`, 22 sites) was scanned for
accesses through the loaded register:

- `+0x10` is read only by `Render_GetEyeIndex` (`0x003de290`), which has no
  trampoline caller.
- `+8` and `+0xc` are read as floats only by the two getters.
- `Render_FinishFrame` (`0x003e3268`) reads `+4`, `+0x28` and `+0x2c`;
  `Post_ScreenBlur_q` (`0x003e3e50`) and `0x003e0668` read `+0`. The integer
  `lwz +8` hits in those two and in `0x003e29e0` sit hundreds of bytes after the
  load and are most likely a reused register, not the eye shift.

So bloom and post, the main users of this struct, do not consult the eye.
A pass could still be gated another way (a frame-parity counter, a flag set
only before the first flush); 55 until one 3D frame is captured. Whether the
flip runs once per two eyes is also unread: `Gcm_Flip` (`0x005cb7b8`) is
called from `0x005ccee8` and `0x0063b180`, `Render_FinishFrame` from
`0x003bf310` and trampoline `0x00676298`; neither chain was followed to the
present loop.

**Runtime count attempted, not obtained (2026-12-21).** Plan: 02.00 under
`rpcs3-drive.py --interpreter serve`, the demo race, `g_StereoEnabled` written
to 1 over GDB, and `Z0` breakpoints on the scene update (`0x000118f0`), the
per-eye build (`0x000115b0`) and the three shadow passes
(`Shadow_RenderModelShadowMaps` `0x003ed810`, `Shadow_RenderShipSunOcclusionMaps`
`0x003f0950`, `Shadow_DrawOccluderStencilVolumes` `0x003e6918`; all three run
from job thunks, `Job_RenderShips_Run` among them), counted per scene update
with the eye index read at each stop. On both boots the GDB proxy's first
interrupt timed out after the demo race had loaded with the stub attached, and
the proxy died; this is the stub fragility `docs/reverse-engineering/rpcs3-debugger.md`
records (about one stop per restore). Next recipe: the same breakpoints one at a
time from a save state restored with `--interpreter`, one stop each, reading
the eye index at the stop (a hit with eye 1 proves that pass runs for the
second eye); or an RSX frame capture counting shadow-target surface binds
between two flips.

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
Treat the 0.040 as a derived value (60) until 02.51's writer is read.

**HUD depth (85).** "PRESS ANY BUTTON TO START" starts at the same pixel column
(x = 76 of 1280) in both eyes in over-under grabs 1 and 3 (grab 2's bottom eye
read 102, a threshold artefact of the moving background). An independent
side-by-side run agrees: the text starts at the same offset (about 37 px of a
640-px half) in both halves, while the scene shifts 25 px of 640. Flat HUD and
front-end text sit at zero parallax. World-anchored HUD
elements read A through `Render_GetEyeShiftWorld` (`0x003de240`): the
world-to-screen helper `0x00083f48`, `Hud_UpdateMissileSight` and
`Hud_UpdateLeachBeamSight` (74), so target sights follow the object's depth.

## 2048 and Omega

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
