# Stereo 3D: eye state, eye offset and the capture prefix

2026-12-21, program `/hdfury/EBOOT-ps3-hdfury-eu.elf` (disc 02.00). What the
stereo mode does as a whole, with the 02.51 capture: [stereo](../../../rendering/stereo.md).
Scores follow the [rubric](../../../reverse-engineering/confidence-rubric.md);
decompilation with agreeing call sites caps at 84.

## Functions

| Address | Name | Confidence | Evidence |
| --- | --- | --- | --- |
| `0x00182358` | `Stereo_ApplyEyeOffset` | 74 | Takes (view, projection). Builds the camera right axis from the view rotation's row 0, scales it by `Render_GetEyeShiftWorld()`, adds it to the translation column (w kept by mask `0x00769cd0`, then set to 1), and `vsel`s `Render_GetEyeShiftScreen()` into projection column 2 lane 0. The race camera `0x000a3c38` repeats the same instruction pattern inline: two independent sites. Called by `BackgroundAnimFury_Render` (`0x00183c88`); [menu-backdrop](menu-backdrop.md) left it unnamed at 40 as "shape of a stereo eye offset" |
| `0x003de250` | `Render_SetEyeShiftWorld` | 80 | Stores `f1` to `0x008c3520+8`. Called through trampoline `0x00676598` by `Game_PresentLoop` with 0, +A and -A |
| `0x003de270` | `Render_SetEyeShiftScreen` | 80 | Stores `f1` to `0x008c3520+0xc`. Trampoline `0x006765a8`; present loop passes 0, +B, -B |
| `0x003de280` | `Render_SetEyeIndex` | 76 | Stores `r3` to `0x008c3520+0x10`. Trampoline `0x006765b8`; present loop passes -1, 0, 1 |
| `0x003de240` | `Render_GetEyeShiftWorld` | 80 | Returns `0x008c3520+8`. Callers through trampoline `0x00677388`: `0x00083f48` (world-to-screen), `Hud_UpdateMissileSight`, `Hud_UpdateLeachBeamSight`, the race camera `0x000a3c38`, `Stereo_ApplyEyeOffset` |
| `0x003de260` | `Render_GetEyeShiftScreen` | 80 | Returns `0x008c3520+0xc`. Callers through `0x00677698`: `0x000a3c38`, `Stereo_ApplyEyeOffset` |
| `0x003de290` | `Render_GetEyeIndex` | 62 | Returns `0x008c3520+0x10`. Shape only: no trampoline caller found, so no pass is shown to branch on it |
| `0x005cdc50` | `Capture_SetFramePrefix` | 78 | Two stores: `r3` (name) to `*0x00927514` (TOC `0x1df4`), `r4` (byte) to `*0x008c5018` (TOC `0x1df8`). The present loop passes `"l-"` (`0x00779338`) with 0 and `"r-"` (`0x00779340`) with 1. Read back only by `Capture_WriteFrameTga` and `0x001fa030` |
| `0x005ce3e0` | `Capture_WriteFrameTga` | 72 | When capture is on (`+0x81c`), formats `"%s%s%s.tga"` from a directory, the prefix and a frame number, writes it, advances the frame counter when the byte flag is set, and prints `"Video capture stopped"` at the frame limit |

## Data

| Address | Name | Confidence | Evidence |
| --- | --- | --- | --- |
| `0x008c1430` | `g_StereoEyeParams` | 72 | `{int view; f32 A; f32 B; ...}` with statics -1, 0.1, 0.045. `Game_PresentLoop` (`r28`) reads `+4` and `+8` into the eye setters. The disc's `InGame 3D Settings` sliders default to 10 and 45; times 0.01 and 0.001 these are the statics. Writers not found statically |
| `0x00c86829` | `g_StereoEnabled` | 66 | bss byte at TOC slot `0x008a57e4`; the present loop takes the two-eye branch when it is non-zero. Only reader found is the present loop; writer not found statically (likely the `Debug.Stereoscopic.Enable Stereo Rendering` variable, unconfirmed) |

## Not named

- `0x000118f0` (shared scene update, once per frame) and `0x000115b0` (per-eye
  draw-list build; resets RenderManager `+0x620`/`+0x624` and calls `0x00325430`):
  roles read from the present loop's branches only, 45.
- `0x003e0060`: sets the render targets to `g_RenderGlobals+0x20c+idx*4`,
  toggles RSX method `0x1fec`, issues a four-equal-float call; a clear or copy
  between the eyes, 40.
- `0x008c3520`'s other fields (`+0` 0.5, `+4` byte, set by `0x003de220` and
  `0x003de230`) are not stereo state as far as read.

## 02.51

2026-12-21, program `/hdfury/EBOOT-ps3-hdfury-eu-0251` (TOC `0x00727408`;
second TOC `0x0073732c`, entered through `addis r2,r2,-1; addi r2,r2,0xdc`
trampolines at `0x00521a30`..`0x00522030`). The law these functions carry:
[stereo, "02.51's eye law"](../../../rendering/stereo.md#0251s-eye-law-read-2026-12-21).

**These names are not in [names.tsv](names.tsv).** That file is the 02.00
program's ([update-0251.md](update-0251.md), "Names are not imported"); 02.51
names live on this page only until the project keeps a 02.51 file. Nothing
was renamed in the Ghidra database either.

### Functions

| Address | Name (page only) | Confidence | Evidence |
| --- | --- | --- | --- |
| `0x000160b0` | `Game_PresentLoop` | 80 | The 02.00 loop's three branches (a second two-eye path on byte `base+0x24`, the 3D path on byte `0x007a7c24`, mono); eye builds `FUN_000118e8` with `Capture_SetFramePrefix` `"l-"`/`"r-"` (TOC `-0x7cf0`/`-0x7cec`); `g_GamePaused`-style byte forced to 1 for the second eye. Computes the scaled eye block at `0x000165dc..0x000166a0` |
| `0x00016cbc` | `Stereo_InitBaseParams` | 66 | Static initialiser (priority `0xffff` test at `0x00016d04`): stores 0.12, 0.5625, 0.01, 0.2, 0.01, 0.2, 0, 0 at `0x0075f10c..0x0075f128` (TOC `-0x7ca4`, `lis 0x3f10`, `-0x7d1c`, `-0x7ca0`) and zeroes the 2D block `0x0075f130..0x0075f14c`. Ghidra folds it into `FUN_00016c98` |
| `0x00018eb0` | `Video_ConfigureFramePacked` | 72 | Called once, with `(0x500, 0x5be, 0x81, ...)`: builds two display surfaces, `cellVideoOutConfigure` (LR `0x000198f4` in the RPCS3 log), `cellVideoOutGetState`, `cellGcmSetFlipMode(2)`, registers both display buffers |
| `0x00019c18` | `Video_EnterStereoMode` | 74 | Arg 0: calls `FUN_00018eb0(0x500, 0x5be, 0x81)`, stores 1 to `0x007a7c20` (word) and `0x007a7c24` (byte), `cellVideoOutGetScreenSize` (LR `0x00019e44`), screen width in mm to the eye state. Only caller `FUN_0006bb7c` at `0x0006d2d8`, after the `0x81` probe at `0x0006bdd4` |
| `0x0006bb7c` | not named (boot) | 45 | Large boot function; holds the `0x81` probe and the call above |
| `0x00064d00` | `Stereo_SetEyeOrder` | 64 | Stores +1.0 (arg 0) or -1.0 to eye state `+8`; only caller the present loop, with 0 |
| `0x00064d5c` | `Render_SetEyeIndex` | 80 | Stores the index to `+0x14` and +1.0 (index 0 or below) or -1.0 to `+0x10`. Present loop passes -1, 0, 1, as 02.00's |
| `0x00064d7c` | `Render_GetEyeIndex` | 80 | Returns `+0x14`. Callers: the backdrop `0x000a64bc` and, through trampoline `0x00521bd4`, `FUN_0034c784` and `FUN_0035ea2c` |
| `0x00064d8c` | `Stereo_GetScreenWidthMm` | 68 | Returns eye state `+0x18` (static 900.0); one caller, the present loop |
| `0x00064d98` | `Stereo_SetScreenWidthMm` | 68 | Stores `f1` to `+0x18`; one caller, `FUN_00019c18` |
| `0x00064da8` | `Stereo_LoadEyeValues` | 72 | Copies eight words from its argument to render globals `+8..+0x24` (source `+0x18` to `+0x20`, `+0x1c` to `+0x24`); present loop passes the scaled block `0x007a3388` or the 2D block `0x0075f130` |
| `0x00064d1c` | `Render_GetEyeShiftWorld` | 72 | Returns globals `+0x20` times `+0x10` times `+8`. In 02.51 `+0x20` is `s * p * 0`, so 0; callers only `FUN_001b0e84` (HUD sight) |
| `0x00064d3c` | `Render_GetEyeShiftScreen` | 72 | Same with `+0x24`; one caller, a 2D item at `0x00124f78` |
| `0x0006503c` | `Stereo_ApplyViewOffset` | 76 | Mode 0, 1, 2 selects `|globals+0x10|`, `|+0x18|`, `|+8|` (else 0.0, TOC `-0x6808`); multiplies the matrix by a translation `(e * value, 0, 0, 1)` built by `vperm` into the row `(0, 0, 0, 1)` (TOC `-0x67e0`, `-0x67dc`) |
| `0x00065c98` | `Stereo_ApplyProjectionShift` | 76 | Mode 0, 1, 2 selects `+0x14`, `+0x1c`, `+0xc`; value `-e * |65 * 0.0011111 * pair_b|` (eye state `+0xc` = 65.0, TOC `-0x679c`); same translation shape (TOC `-0x678c`, `-0x6788`) |
| `0x00066320` | not named | 45 | Applies both helpers to a (view, projection) pair with a mode argument; the backdrop calls it with mode 1 (`0x000a6c10`, `0x000a77c4`) |
| `0x0006abac` | `Render_FinishFrame` | 76 | The width controller (`cmplwi r31, 0x3eef` at `0x0006acd4`, levels at globals `+0xa8`, targets at `+0x28`); level reset when the target is under 1080 lines or `0x007a7c24` is set; in 3D video mode places the eye as `(0, 0 or 750, 1280, 720)` via `FUN_000685a0`. Direct callers: `FUN_00011c30` (scene update) and `0x0004cdd0`, `0x0004d518`, `0x0004d520` |
| `0x00069aa8` | `Render_PresentFlip` | 66 | Outside 3D video mode just calls the flip with its flag; in it, fills the 34-line gap at y = 718 and flips; toggles the display-buffer index at globals `+0x3bc` |
| `0x003ac704` | `Gcm_Flip` | 78 | Same on-time test as 02.00 (`< 29999` ticks); flag set: `FUN_00452a18` (swaps display buffers `+0x90`/`+0x94`), clear: `FUN_004527a0` (submits only) |
| `0x00368484` | `RenderManager_PrepareEye` | 60 | Reached through `0x0051caf4` from the present loop with (rm, 1) then (rm, 0), as 02.00's; stores its flag to eye state `+4` at `0x003686b0` through trampoline `0x00521c54` |

### Data

| Address | Name (page only) | Confidence | Evidence |
| --- | --- | --- | --- |
| `0x0073bb20` | `g_EyeState` | 76 | Statics: `+0` 0.5, `+4` byte 1 (flip flag), `+8` 1.0 (order), `+0xc` 65.0, `+0x10` 1.0 (eye sign), `+0x14` -1 (eye index), `+0x18` 900.0 (screen width mm). TOC `-0x680c` |
| `0x0075f10c` | `g_StereoBaseParams` | 72 | Three (a, b) pairs and a zero pair, see the function above; read only by the present loop |
| `0x007a3388` | `g_StereoScaledParams` | 72 | Present-loop output, render globals `+0x608` |
| `0x007a7c20` | `g_Stereo3dVideoMode` | 76 | Word, 1 after the `0x81` configure; tested by the present loop, `Render_FinishFrame`, `FUN_00069aa8` |
| `0x01369838` | `g_GcmDevice` | 70 | Second-TOC slot `-0x3854`; `+0x98` the last flip number (stored by both `FUN_00452a18` and `FUN_004527a0`), `+0xa8` a 64-bit display-swap count (`FUN_00452a18` only). Read live: two flip numbers per swap in 3D |
| `0x007a7c24` | `g_StereoEnabled` | 74 | Byte, 1 after the configure or when `3D Mode == "FE_ON"`; gates the two-eye branch and turns off the width throttle |

### Not found

- The 02.51 counterpart of `Stereo_ApplyEyeOffset` (`0x00182358`): the backdrop
  now calls `FUN_00066320` with mode 1 instead, and no function writes `m02`
  directly.
- Which caller `FUN_000f5d54` (mode 0) belongs to: not identified.
- The dialog behind `3D display detected, Switch to 3D mode?` (`0x006126d8`).
