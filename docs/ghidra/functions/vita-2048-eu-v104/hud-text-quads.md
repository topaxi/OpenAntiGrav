# 2048 builds a HUD string from kerned ink, whole-pixel origins and half-unit quads

Static read of `eboot.elf` (2048 EU, patch v1.04, base `0x81000000`, Ghidra `/2048/eboot-vita-2048-eu-v104.elf`),
checked against the 17 `2048-vita` race pairs of `data/reference/compare-page` (Vita3K, 960x544). The
functions are undefined in the database (thumb, found through string xrefs), so the addresses are the
decompiler's, not applied symbols.

| Address | Name | Confidence |
| --- | --- | ---: |
| `0x810e3d2c` | `TextItem_Render` (`Frontend/Items/Text_Item.cpp`: colour, alpha, the item's `+0x48`/`+0x4c` offsets, then the print) | 70 |
| `0x81291438` | `Pen_Print` (a string to `Pen_BuildGlyphQuads`; a null string prints `ERROR_NULL_STRING_PASSED_TO_PEN::PRINT`) | 75 |
| `0x812908a2` | `Pen_BuildGlyphQuads` (alignment, pens, one quad per glyph) | 75 |

## The law

`TextItem_Render` leaves the text's `x`, `y`, scales and alignment in globals (`0x819488c8` and `0x819488cc` the
origin, `0x819488ec` and `0x819488f0` the x and y scales, `0x819488f4` the horizontal and `0x819488f8` the vertical
alignment) and calls `Pen_Print`. `Pen_BuildGlyphQuads` then does, per string (`S` a scale, `b`, `adv`, `w`, `h` a
glyph record's bearing `+0x0d`, advance `+0x0c`, width `+0x02`, height `+0x03`):

1. **Width** by one walk of the glyphs: `extent = -b(first) * S + sum(kern + adv) - ... + (b(last) + w(last)) * S`,
   the ink extent from the first glyph's left edge to the last glyph's right edge, **kerned** (a record's list at
   `+0x0e` of `(previous codepoint u16, amount i16)` pairs ending at a pair whose first word is `0xffff`, read by
   `FUN_8127c13a`).
2. **Horizontal alignment** on that ink extent: left `x`, centred `x - extent / 2`, right `x - extent`, then
   `- b(first) * Sx`, and **the result cut to a whole pixel** (the decompiler writes the pen through
   `(float)(int)pen` before the loop).
3. **Vertical**: `y - font[+0xd4] * Sy`, less `lineHeight * Sy` (bottom) or half of it (middle) for the
   alignment, **cut to a whole pixel** the same way. `font[+0xd4]` is a float the font object's constructor
   (`FUN_8127be2c`, `System/Render/Font.cpp`) zeroes and nothing located writes; the pairs fit it at **1.0**
   (below).
4. **Per glyph**: `ink = pen + (kern + b) * Sx`; the next pen is `pen + (kern + adv) * Sx`.
5. **The quad** (the face authors no `borderExtendPixels`; `2048HUD` in the language plugins carries none, so
   the branch at font `+0x3c == 0` runs): `x` from `ink - 0.5` to `ink + 0.5 + w * Sx`, `y` from `top - 0.5` to
   `top + 0.5 + h * Sy`, the uv from `u0 - 0.5` to `u1 + 0.5` and `v0 - 0.5` to `v1 + 0.5` in texels. The
   padded branch (a face with `borderExtendPixels`, the front-end faces) grows the quad by that pad instead.
6. **A dark pass first.** The quads are written twice when the item's shadow colour is set (`DAT_819488c4`): a
   first list at `-1.0, -1.0` in that colour, then the white one. Not wired (`HudArt::text_shadow` is `None` for
   2048): the pairs' white ink does not show it and the colour is unread.

Confidence **75** for 1, 2, 4 and 5 (decompile read to the instruction, then every one of them agrees to 0.00 px
with the 17 pairs below), **70** for the cut of both origins (the decompiler's `(int)` between two `VectorSignedToFloat`
calls, confirmed by the pairs: fractional origins `x = 945 - extent` and `y = 498.8` land on the cut value),
**65** for the texel count of the vertical offset (1.0 is what the pairs fit; where the float is written is
unread).

## Evidence: the pairs

`scripts/measure-2048-hud-offsets.py`: for each text widget, the sub-pixel shift of ours that minimises the mean absolute
grey difference over the union of both sides' near-white ink (`>= 200`). Before the law every one of the 11 text
widgets of `empire-climb` sat 0.25 to 1.1 px off in x and 0.75 to 1.0 px low; with it each is
**0.000 px in both axes** and its mean grey difference falls from 40-60 to 2.7-6.1 (`LAP` 49.4 to 2.7, `TOTAL` 45.1 to
4.6, `CURRENT` 55.5 to 6.1, `POS` 53.6 to 3.1, `8/8` 60.5 to 4.4, `XP` and its value 53.1 to 4.7 and 26.7 to 5.8,
`100%` 43.2 to 12.8). The pen cut, the kerning and the vertical offset each have their own symptom:

| What | Symptom without it |
| --- | --- |
| whole-pixel pens | `LAP` 0.5 px right, `TOTAL` 0.25 px left, a string whose first glyph has bearing 0 (`1/3`, `TOTAL`) different from one with bearing 1 (`LAP`, `CURRENT`) |
| kerning | `8/8` two pixels wider than the original (`8/` and `/8` kern by -1), `1/3` one (`/3` kerns by -1, `1/` does not) |
| vertical offset | every string exactly 1.0 px low, at scale 0.6 and at 1.0 |
| half-unit quads | glyph weight: the strokes 0.5 px thin on each side |

**Open: 4 of the 15 race pairs sit 1.0 px lower.** `moa-therma`, `modesto-heights`, `sebenco-climb` and
`talons-junction` draw every string at the authored top (as if the vertical offset were 0), the other 11 one pixel
higher; the sprites do not differ between the groups (the shield sprite sits 0.5 to 0.6 px low of ours in all
of them). The emulator build, the capture date, the circuit, the tick and the capture timing do not separate the
groups. A run-time offset in the text item's `+0x48`/`+0x4c` (`TextItem_Render` adds them) that the cut turns into
a whole pixel for some runs is the reading to test; ours draws the 11.

## Omega, HD

HD's `Font_DrawString` (`0x002cfb28`, [navigation-legend.md](../ps3-hdfury-eu/navigation-legend.md)) has the
same bearing start and no `ceilf`; whether it cuts its origin and kerns (`helv.fnt` carries no pairs) is unread.
Omega: [omega-status.md](../../../formats/omega-status.md), "2048 mode: HUD and laps".
