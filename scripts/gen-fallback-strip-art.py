#!/usr/bin/env python3
"""Draws the Eliminator field strip's art for the fallback layer.

The art is this project's own: plain geometry computed here, white shapes in the `OAGMASK` text
format (`crates/texture/src/mask.rs`) that the widgets tint. Nothing is traced from a game file.

Run from the repository root:

    python3 scripts/gen-fallback-strip-art.py

It rewrites `assets/fallback/Data/HUD/Textures/FieldStrip.pix`, which is checked in. The atlas
layout is mirrored in `assets/fallback/Data/XML/HUD_field_strip.xml`.
"""

import sys
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "assets/fallback/Data/HUD/Textures/FieldStrip.pix"
W, H = 48, 24
SS = 4


def in_polygon(x, y, pts):
    inside = False
    n = len(pts)
    for i in range(n):
        x1, y1 = pts[i]
        x2, y2 = pts[(i + 1) % n]
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            inside = not inside
    return inside


def bar(x, y):
    return 1.0 if 0.0 <= x <= 8.0 and 0.0 <= y <= 8.0 else 0.0


def chevron(x, y):
    """A craft marker pointing up the strip, 16 wide and 16 tall."""
    return 1.0 if in_polygon(x, y, [(8, 1), (15, 15), (8, 11), (1, 15)]) else 0.0


def player(x, y):
    """The player's marker: the same shape, larger and with a notch."""
    return 1.0 if in_polygon(x, y, [(12, 1), (23, 22), (12, 16), (1, 22)]) else 0.0


# (origin x, origin y, width, height, shape)
PARTS = [
    (0, 0, 8, 8, bar),
    (8, 0, 16, 16, chevron),
    (24, 0, 24, 24, player),
]


def main():
    alpha = [[0.0] * W for _ in range(H)]
    for ox, oy, w, h, shape in PARTS:
        for py in range(h):
            for px in range(w):
                total = 0.0
                for sy in range(SS):
                    for sx in range(SS):
                        total += shape(px + (sx + 0.5) / SS, py + (sy + 0.5) / SS)
                alpha[oy + py][ox + px] = total / (SS * SS)
    lines = [
        f"OAGMASK {W} {H}",
        "# Eliminator field strip art for the fallback layer: this project's own",
        "# geometry, drawn by scripts/gen-fallback-strip-art.py.",
    ]
    for row in alpha:
        lines.append("".join("." if a < 1 / 32 else "0123456789abcdef"[min(15, round(a * 15))] for a in row))
    OUT.write_text("\n".join(lines) + "\n")
    print(f"wrote {OUT}", file=sys.stderr)


main()
