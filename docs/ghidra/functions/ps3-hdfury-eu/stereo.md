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
