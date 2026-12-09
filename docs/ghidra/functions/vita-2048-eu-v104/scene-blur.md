# The scene blur: what a pause screen's `<SceneBlur>` draws over the parked race

2026-12-09, `2048-pause-sceneblur`. `eboot.elf` (WipEout 2048, Vita, `PCSF00007` EU, patch
v1.04), Ghidra program `/2048/eboot-vita-2048-eu-v104.elf`, read headless
(`analyzeHeadless -readOnly -noanalysis`, a post script that decompiles and lists). Static
reading only: no Vita3K run (see "Not measured"). The shaders are read off the GXP containers
the executable embeds (`scripts/vita-gxp.py dump`, `scripts/vita-usse.py disasm`, programs #35
and #38).

## The law

```text
a pause screen's <SceneBlur> item (no task):
  on the screen opening:  if the blur is off, start it:  a = 0, stopping = 0, active = 1
  on the screen closing:  stopping = 1
each frame while active (PostFx_RunFrame takes its blur branch):
  the race's chain runs as on a race frame (gate, two blurs, wo_composite_nocc_fp with the
    vignette), into a held picture instead of the frame; no exposure step after it
  a      = stopping ? (a - 1, and below 0: a = 0, stopping = 0, active = 0)
                    : min(a + 0.03, 1)
  down   = (mean of 4 taps of the held picture, one texel out on each diagonal)^2
                                                   wo_blur_ds_fp, into the quarter target
  blur   = the two wo_blur_fp passes over down     the race glow's own kernel and offsets
  out    = sqrt((1 - a) * held^2 + a * blur + screenTint)
                                                   wo_composite_notonemap_fp, full screen,
                                                   pos.w = 0 (no vignette of its own)
```

So the blur comes in over 34 frames (1.13 s at the 30 frames a second a 2048 race draws,
[ai-controls.md](ai-controls.md)) and goes the frame after the screen closes. Confidence: **80**
for the law as a whole (static, every piece read and the two programs read; no live run), **85**
for the switch and the ramp (three small functions read whole), **80** for the downsample and
the blend (the programs' own instructions), **75** that the downsample's taps are the gate's
(the same code shape builds them, below).

## Addresses

| Address | Name | Conf. | What |
| --- | --- | --- | --- |
| `0x8103b632` | `PostFx_SceneBlur` | 80 | The blur branch's pass list. Steps `a` (`+0.03` up to 1, or `-1.0` and clear when stopping); the downsample (`wo_bloom_gate_vp` with `wo_blur_ds_fp`, patched program `0x816af1b0`) from the held picture into the quarter target `0x816aef1c`; `wo_blur_vp`/`wo_blur_fp` into `0x816aef60` with `offset = (0.5/w, 0.5/h)`, then into `0x816aefa4` with `(-0.5/w, 0.5/h)`; then `wo_composite_vp` with `wo_composite_notonemap_fp` (patched `0x816af218`) over a quad of four corners at `(+-1, +-1)` with `pos.w` 0, `mainTex` the held picture and `bloomTex` `0x816aefc4` (the third target's texture), `bloomFactor = half(a, 1 - a)`, `accumFactor` 0 and `screenTintColour` from `FUN_813b1d28(0x816af050)`. |
| `0x8103d100` | `SceneBlur_Start` | 85 | `(byte)`: the argument into `0x8151c6ac`, `a = 0`, stopping 0, active 1. |
| `0x8103d12e` | `SceneBlur_Stop` | 85 | Stopping = 1. |
| `0x8103d13c` | `SceneBlur_IsActive` | 85 | Returns active (`0x8151c6a8`). Called by `PostFx_RunFrame`, `0x810363d8` and the front end's cards. |
| `0x810d60aa` | `SceneBlurItem_OnEnable` | 75 | The item's slot after the base call `FUN_81064900`: mode 0 or 1 and not active: `SceneBlur_Start(1)`; mode 3: `SceneBlur_Stop`. |
| `0x810d60dc` | `SceneBlurItem_OnDisable` | 75 | Mode 2 and not active: `SceneBlur_Start(1)`; mode 0 or 4: `SceneBlur_Stop`; then the base `FUN_81064dc0`. |
| `0x810363d8` | `PostFx_SwapSceneBuffer` | 60 | While the blur is active it returns at once: the scene buffer index `0x816ae284` and its size stop rotating, so the race picture under the blur is the frame it was parked on. |
| `0x8151c6a0` (data) | `g_SceneBlurAmount` | 85 | `a`, a float. |
| `0x8151c6a4` (data) | `g_SceneBlurStopping` | 80 | A byte. |
| `0x8151c6a8` (data) | `g_SceneBlurActive` | 85 | A byte. |
| `0x8151c6ac` (data) | `g_SceneBlurStartArg` | 55 | The byte `SceneBlur_Start` takes; the item always passes 1. `PostFx_RenderChain` (`0x810387b4`) reads it: with 0 and the blur active it forces its last argument to 1. What that argument switches is unread. |

**Not in the database as functions** (vtable slots of `SceneBlur_Item`, decompiled after an
in-memory disassembly, not renamed): `0x810d5fc4` reads the item's `<Values>`: `task`
(`0x8144fb70`) into a 32-byte buffer, then mode 0 unless it is `onenable` (1), `ondisable` (2),
`offenable` (3) or `offdisable` (4), stored at `+0xa0`; `0x810d6114` does what
`SceneBlurItem_OnEnable` does when the item's flag `+0x30 & 0x80` is set (a screen opening with
the item already shown; not followed further). The item is registered by a static initializer
at `0x810d65ee`: the name `SceneBlur` (`0x81450010`) into the factory `0x81778928` through
`0x810646d6`, vtable `0x8150df8c`; the source file string is
`Frontend/Items/SceneBlur_Item.cpp` (`0x8144fb30`).

### `PostFx_RunFrame` (`0x81036800`) takes the blur branch

With `SceneBlur_IsActive` false it runs the race frame as [exposure.md](exposure.md) reads it
(`PostFx_RenderChain` into the frame, then `Exposure_AdaptFromReadback` when `0x8151c5bc` is
set). With it true it calls `PostFx_RenderChain` with the photo capture's two arguments at their defaults (0, 1.0)
and the target changed to the side surface `0x816ae6d8` (and its texture `0x816ae6f8`), then `PostFx_SceneBlur(frame, ...,
texture of 0x816ae6f8, (0, 0, 1, 1), 1)`, and never the exposure step: the exposure holds while
the blur is on.

## The two programs

Program numbers are `scripts/vita-gxp.py list` on the patch's `eboot.elf` (container = virtual
address `- 0x81000000 + 0x1000`).

- **`wo_blur_ds_fp`** (#35, container `0x815292c8`, sampler `tex` only): `pa0 + pa2 + pa4 + pa6`
  (the four taps), `* sa0.x`, then `pa0 * pa0`, alpha `1 * c15.y`. The literal block is the
  pair `(0, 0x34003400)`: `sa0 = half2(0.25, 0.25)`, so the tap mean, squared. The taps are
  placed by `wo_bloom_gate_vp` with `offset0..3` packed from `1/w`, `1/h` and their negations
  of the held picture's size: the same code `PostFx_RenderChain` uses for its gate (decompiles
  of `0x8103b632` lines building `-1/h`, `1/w`, `-1/w` match `0x810387b4`'s), which
  [exposure.md](exposure.md) reads as one texel out on each diagonal.
- **`wo_composite_notonemap_fp`** (#38, container `0x815297fc`): uniforms `bloomFactor`,
  `accumFactor`, `screenTintColour`, samplers `mainTex`, `bloomTex`. Secondary program:
  `sa0.w = accumFactor`. Primary: `r0 = main * sa0.y + sa0.z`; `pa0 = main * r0 + tint`;
  `pa0 = bloom * sa0.x + pa0`; then `rsq` and `rcp` per channel (a square root); alpha
  `sa0.w`. With `bloomFactor = (a, 1 - a, 0, 0)`: `sqrt((1 - a) main^2 + a bloom + tint)`.

## What the bands outside the panel show

The pause panel is `(0, 15, 960, 510)` at `0x50ffffff`; rows 0 to 14 and 525 to 543 of the
Vita frame (`data/reference/2048-circuit-names/vineta-k-pause.png`) are outside it. They are
the blurred race and nothing else: across the panel's edge the frame is continuous under
`panel = 0.686 s + 80` (x 420 to 560: row 14 reads 103, row 15 reads 152 = 103 x 0.686 + 80;
row 524 reads 93, row 525 reads 18, and (93 - 80) / 0.686 = 19). No darkening quad, tint or
band is drawn: the scene blur's quad has no vignette of its own, and the dark top corners
(row 0, x 0 to 90: 5, 4, 12) are the race composite's own vignette, carried into the held
picture and blurred. Where they are dark in the original they are dark in the scene there.
Confidence **85** (two edges, three column ranges).

## Ours

`oag_post::wo_composite::Chain::run_blurred` runs the same passes over our race chain: the
composite into a held target laid out as the scene target, `fs_downsample` into the first
quarter target, the race glow's two blur pipelines, `fs_scene_blur` into the frame
(`law::downsample`, `law::scene_blur`, `law::scene_blur_step`). The switch is the disc's:
`oag_ui::screen::Screen::scene_blur` reads `<SceneBlur>` with its `task`, and
`oag_ui_screens::pause::PauseScreen::blurs_scene` finds it on the screen or a screen it is
nested in (`PauseMenuTop` on every 2048 pause screen). The menus step `a` on their 60 Hz tick
by half the original's 0.03 (the original steps per frame at 30 a second; the pause's own frame
rate is not measured) and the race resets it to 0 the frame it runs again. It stays on through
every page of the paused menus: the pause options' shell (`pause_optionsshell` in
`InGame_PauseOptions.xml`) authors its own `<SceneBlur>`.

Differences, stated:

- **Resolution: a normalisation of the read law** (the lead's choice, 2026-12-10). The Vita
  runs the downsample and the blurs on its quarter targets, 240x136 of a 960x544 frame. Ours
  keeps that grid relative to the frame: above 544 rows the downsample's taps sit one Vita
  texel out (`rows / 544` of ours) and the downsample and both blurs run on 136 rows (the
  width by the frame's shape: 241x136 at 1920x1080 and at 3840x2160); at or below 544 rows it is
  the plain quarter, the original's own (`scene_blur_grid`, `Uniform::for_scene_blur`). So the
  pause is as soft at 1080p and 4K as on the Vita, where a blur on our own quarter would be half
  as wide at 1080p and near sharp at 4K. The four taps then sample fewer of the frame's
  pixels than the Vita's do (one in sixteen at 4K, one in four at 1080p); on a parked picture
  that is a still pattern, not a shimmer. The race glow keeps our own quarter grid.
- **The exposure while paused** is ours's still-picture rule (`settle_again` re-primes it on the
  parked picture each frame), where the original skips the step: both hold one value.
- **The screen tint** is 0, as in ours's race composite (its source is unread).
- `Restart 2048` (`task="onenable"`), the race-end screens and `PauseMenuControls` also hold a
  `<SceneBlur>`; the brief covered the pause only and nothing here wires them.

Tests: `oag_post::wo_composite::tests::the_scene_blur_spreads_an_edge_and_blends_by_its_amount`
(a real device: the edge spread, and a half blend equal to `law::scene_blur` of the sharp and
the full one), `the_scene_blur_ramps_by_its_step_and_stops_at_once`;
`main_menu_ground_truth::y2048s_pause_screens_are_touch_pages_tile_for_tile_in_the_served_copy`
(`check_scene_blur`: the disc's items through our reader);
`pause_scene_blur_ground_truth::the_pause_screen_blurs_the_race_and_the_resume_drops_it_at_once`
(the game: edge energy over the track 1.5 s into the pause under 0.35 of the race's, and back
above 0.6 of it one tick after the resume); `the_scene_blur_grid_is_the_vitas_quarter_of_the_frame`
and `the_scene_blur_is_as_soft_relative_to_the_frame_above_the_vitas_rows` (a real device: the
spread of an edge on a 1088-row frame is more than 1.6 times its spread on a 544-row one; 30
against 28 pixels without the normalisation). Before and after at 960x544 on the first campaign
event: edge energy over the same patch 7.39 (main) and 1.27 (blurred); at 1920x1080 4.88 (main),
0.90 on our own quarter grid, 0.68 on the Vita's.

## Omega and HD

- **Omega: checked, differs.** Its `eboot.bin` carries the item (`SceneBlur_Item.cpp` under
  `C:\WOPS4\Wipeout\Code\Frontend\Items\`), `wo_blur_ds_fp` and `wo_composite_notonemap_fp`,
  but no pause file it reads authors a `<SceneBlur>`: all three copies of
  `Data\Plugins\Frontend\Gui\ingame_definition.xml` (`data00`, `data08`, `data09`) hold none
  (`omegas_pause_screens_are_hds_without_the_invites_row_in_every_archive`), and Omega's measured
  pause is a sharp scene under a `0x80000000` tint (correlation 0.99 with the frame before,
  [pause-menu.md](../../../ui/pause-menu.md)).
- **HD: checked, differs.** HD/Fury's `EBOOT.elf` holds no `SceneBlur` string and no
  `wo_blur_ds_fp`; its pause file holds no `<SceneBlur>`
  (`hds_pause_screens_are_the_five_single_player_widget_lists`).

## Not measured

No Vita3K run: the law is static. What a run would settle, with the recipe in
[vita3k-capture.md](../../../reverse-engineering/vita3k-capture.md): a watch on `0x8151c6a0`
across a pause (34 frames to 1.0, then 0 the frame after the resume), and a frame of a pause
held 2 s on a circuit we can race the same way to pair the softness pixel for pixel.
