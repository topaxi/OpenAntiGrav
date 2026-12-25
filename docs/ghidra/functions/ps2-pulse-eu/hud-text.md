# The race HUD's text: which layout, which raster, which outline

Functions in `SCES_547.48` (Wipeout Pulse, PS2, SCES-54748), image base
`0x00100000`. Read 2026-12-25 from the decompile and from the EE RAM of the 23
PCSX2 save states of the PS2 pairs; compared with the pairs' GS screenshots.

The original's PS2 race text looked larger, further in and darker-rimmed than
the disc's `Arcade_HUD.xml` says. Three separate laws, none of them a safe-area
inset or a minimum text size:

| Claim | Confidence |
| --- | --- |
| A race loads `Data\XML\<mode>_HUD%d.xml`, `0` for one person; those files author the place and the `0.8` | 95 |
| At 50 Hz the text is set on a 512x512 frame buffer, at 60 Hz on 640x448, each glyph's ink rounded up to a pixel | 90 |
| `BorderColor` is parsed, stored and never read; the glyphs draw once, in the text's own colour | 90 |

## Names

| Address | Name | Confidence |
| --- | --- | --- |
| `0x0012ac40` | `Hud_LoadArcadeLayout` | 88 |
| `0x0012d760` | `Hud_LoadTournamentLayout` | 85 |
| `0x0012b778` | `Hud_LoadEliminationLayout` | 88 |
| `0x0012c960` | `Hud_LoadTimeTrialLayout` | 88 |
| `0x0012e3d0` | `Hud_LoadZoneLayout` | 88 |
| `0x001a7df0` | `Text_SetScale` | 85 |
| `0x001e5038` | `Text_BuildGlyphQuads` | 88 |
| `0x001e5c60` | `Text_MeasureString` | 90 |
| `0x0027f0c0` | `g_layout_to_raster_x` (`g_layout_to_raster_y` is the next word) | 90 |
| `0x0027f2f4` | `g_text_to_raster_x` (`g_text_to_raster_y` is the next word) | 90 |
| `0x002da9d0` | `g_text_border_colour` | 88 |

## Which layout a race loads

Each mode's constructor formats a path with the view's number, `*(viewport + 0x1d8)`:

| Loader | String | Modes |
| --- | --- | --- |
| `Hud_LoadArcadeLayout` | `Data\XML\Arcade_HUD%d.xml` (`0x002a1768`) | 3, 9, 12 (`ArcadeRace_Construct`) |
| `Hud_LoadTournamentLayout` | the same (`0x002a2418`) | 4 |
| `Hud_LoadEliminationLayout` | `Elimination_HUD%d.xml` (`0x002a1af8`) | 8 |
| `Hud_LoadTimeTrialLayout` | `TimeTrial_HUD%d.xml` (`0x002a2078`) | 5, 10 |
| `Hud_LoadZoneLayout` | `Zone_HUD%d.xml` (`0x002a2688`) | 6 |

`FUN_00147040` writes the number: `0` for one person, `1` and `2` or `3` and `4`
for a split screen. It is `0` in all 23 states. The plain names, the PSP's, are
read only by mode 1 (`MODE_AI_BATCH_TEST`), mode 2 (`Demo`) and mode 7 (`Free Play`).

`WADS2.WAD` holds `HUD0` for all four and `HUD1` to `HUD4` for Arcade alone. By
their offsets `1` and `2` are the top and bottom halves (the second 227 lines
lower), `3` and `4` the left and right ones. `HUD0` against the plain file:
the same widgets; left columns `OffsetX` 7 to 23, right ones 593 to 577 (Zone 633
to 617), the bars 400 to 390, and every `scale="0.6"` is `0.8`. The live widgets
read `HUD0`'s values: the lap column at (23, 12), the times at (23, 341), the
place at (577, 12), the bars at (390, 346).

## The raster

`Video_SetRefreshMode` ([refresh-mode.md](refresh-mode.md)) sets `g_layout_to_raster_x`/`_y`
and `g_text_to_raster_x`/`_y` to `0.8` and `8/7` at 50 Hz and to `1.0` at 60 Hz. The
display size `0x00284fe0`/`0x00284fe4` agrees in the states: 512x512 in the 21
50 Hz ones, 640x448 in the two Zone ones. The widescreen option `0x00284fe8` does not
reach the HUD.

`Text_Draw` (`0x001a7fe8`) cuts an anchor twice, `(int)((int)(x + parent) * 0.8)`, and
`Text_SetScale` multiplies the widget's scale by the text pair. `Text_BuildGlyphQuads`
then lays the line out in pixels:

1. The width is `Text_MeasureString`'s: the same walk, the last glyph's ink end unrounded.
   A centred line starts half of it back, a right-aligned one all of it.
2. The top rises by the line height (half of it for `middle`) and is **rounded up**.
3. The pen starts the first glyph's bearing left of the anchor. Each glyph adds its
   kerning and bearing, and that ink edge is **rounded up** (`ceilf`, `FUN_0023d750`); the pen goes
   on from there by the advance less the bearing.
4. The quad is the cell grown by the face's `borderExtendPixels` at the text's scale and by
   half a pixel, its uv by the same texels and half a texel.

Step 3 runs under bit 25 of the widget's `+0xec`, set on all eleven HUD widgets looked at. At
a whole scale on the 60 Hz raster it changes nothing; at 50 Hz a caption's advances of 7.2
pixels become 8, which is the "1.1x" the 50 Hz pairs show.

## The outline

`Text_ParseValues` (`0x001a7010`) keeps `BorderColor` at `+0xb8` and `Text_Draw` stores it to
`g_text_border_colour` (`0x001a85dc`; `Loading_DrawText` does the same at `0x001da7a4`). A scan
of every load and store in the executable finds those two stores and **no load**.
`Text_BuildGlyphQuads` emits one sprite a glyph in the text's colour (`0x002da9c0`). The face's
texture is white with a black rim, so the rim is black at the text's whole alpha, where the
layouts' `HudBGColour` (`0x40000000`) asks for a quarter. The PSP draws the rim as a pass of its
own in that colour ([hud.md](../../../ui/hud.md)).

## Against the frames

Correlation of the local detail (each picture less its 15 px mean) with the *unwidened*
GS screenshot, inside a box round each cluster, before and after wiring:

| Box | 17 grid pairs and Zone, mean before | after | better |
| --- | --- | --- | --- |
| Lap | 0.00 | 0.64 | 18 of 18 |
| Times | 0.11 | 0.76 | 18 of 18 |
| Bars | 0.26 | 0.52 | 18 of 18 |

The Zone pair is the 60 Hz check, once its displacement (below) is taken out: the score text
0.09 before, 0.77 on the 50 Hz raster, **0.87** on the 60 Hz one; the class name 0.58, 0.65,
**0.79**.

**The whole frame.** Mean absolute grey at 1280x720 over the 18 race pairs, lower is better:

| Ours against the original's frame | before | after | better |
| --- | --- | --- | --- |
| The page's way: the original widened by 15/14, ours as it is | 15.44 | 15.92 | 0 of 18 |
| The original as grabbed, ours squeezed by 14/15 | 15.38 | 15.86 | 0 of 18 |
| The original as grabbed, ours as it is | 27.89 | 26.61 | 17 of 18 |
| The original as grabbed, ours' world squeezed and its four HUD corners not | 16.97 | 15.70 | 17 of 18 |

The original's world is 7 % narrower than ours while its HUD fills the same width, so no single
stretch lines up both: the first two rows put our HUD beside the original's, the third puts the world
beside it, and only the fourth, a composite with the same four boxes before and after, models the
original's frame. The one pair the last two rows do not improve is Zone (37.87 to 38.54 in the
third), whose whole HUD is displaced in the original's frame (below).

**So the comparison page's whole-frame score cannot judge a HUD change on a PS2 race pair.** Judge it
on `theirs-gs.png`.

A PCSX2 frame at twice the size sits a quarter of a native pixel right of and below ours,
because the GS samples at whole coordinates. That holds for the whole frame, so nothing is
moved for it.

## The menus go through the same draw

The front end's text is the same class, and the five menu pairs were grabbed at 60 Hz, where the
pens are the whole units [menus-original.md](../../../ui/menus-original.md) measured. The outline
applies: the headings carry the dark rim ours lacked. Mean grey: Cell 1.81 to 1.58, Grid 1.69 to
1.48, Main Menu 1.87 to 1.73, Options 1.85 to 1.68, Team 2.19 to 1.99.

## Wired

`oag_title::Title::hud_ps2` (`oag_pulse::hud::PS2`): the numbered layouts and
`HudArt::raster_text` (`oag_title::hud::RasterText`), laid out by `oag_ui`'s
`quads::text::raster`; the menus by `MenuSkin::one_pass_text`. **Ours is the 60 Hz console**, whose
movies it already plays. `--hud-50hz` sets a capture's race text on the 50 Hz raster and is for
comparisons only: `compare_env.ps2_refresh_flags` adds it to a pair whose grab has 512 lines.

Every race message (`Info*`, `WrongWay`, `TimeDiffText`) is a widget of the same layouts and takes
the laws with it. No other title is touched: PSP Pulse and Pure have their own measured text laws,
and HD, 2048 and Omega share no code with this builder.

## Not read, not wired

- **The whole HUD moves.** In the Zone state the HUD screen's own position (`+0x3c`/`+0x40`,
  `0x69c9c0`) is (2.90, -6.58), and every widget inherits it; four frames later the picture has the
  HUD about 17 units right and 5 up. It is (0, 0) in the grid state read. Its writer is unread; ours holds the HUD still.
- **The split screen's `Arcade_HUD1` to `HUD4`** are not read by ours, which keeps its own split
  layout.
- The track panel at a race's start and the demo's text are drawn by renderers that take none of
  these laws.
