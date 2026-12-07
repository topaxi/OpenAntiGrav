#!/usr/bin/env python3
"""2048's HUD against the original's on the `2048-vita` race pairs: per-element offset and HUD-only grey error.

    uv run --with numpy --with pillow python3 scripts/measure-2048-hud-offsets.py THEIRS_DIR [OURS_DIR]

THEIRS_DIR holds `<pair>/theirs.png` (`data/reference/compare-page/2048-vita`, or a copy); OURS_DIR (default THEIRS_DIR)
holds `<pair>/ours.png`, which is where a re-render into a scratch copy goes (`docs/tools/compare-page.md`; never
re-render the shared pairs from a worktree). Both are 960x544.

Two tables. The first is the mean absolute grey difference over the union of both sides' near-white ink (>= 225) in each HUD
box, so road behind the HUD does not count, and the whole frame beside it. The second is, per text widget and sprite
group, the sub-pixel shift (px, eighths; x then y) of ours that best matches theirs inside that widget's box: the figure the
text law in `docs/formats/2048-hud.md` ("The text builder") is read from. Boxes are the widgets' authored places.
"""

import sys
from itertools import product
from pathlib import Path

import numpy as np
from PIL import Image

#: HUD boxes of the first table: (x, y, width, height) on 960x544.
BOXES = {
    "lap": (0, 0, 135, 66), "timers": (0, 68, 240, 56), "pos": (830, 0, 130, 66),
    "xp": (800, 68, 160, 40), "shield": (0, 355, 110, 185), "bar": (600, 484, 360, 60),
}
#: Widget boxes of the second table.
WIDGETS = {
    "LAP": (10, 8, 60, 20), "Laps": (10, 28, 70, 38), "TOTAL": (10, 70, 100, 20), "TotalTime": (140, 70, 90, 20),
    "CURRENT": (10, 95, 125, 20), "CurrentTime": (140, 95, 90, 20), "POS": (880, 8, 70, 20), "Position": (865, 28, 85, 36),
    "XP": (815, 68, 48, 24), "XPvalue": (920, 68, 30, 24), "shield%": (20, 495, 70, 25), "shieldIcon": (0, 358, 100, 136),
}


def grey(path):
    return np.asarray(Image.open(path).convert("L"), dtype=np.float32)


def crop(a, box):
    x, y, w, h = box
    return a[y:y + h, x:x + w]


def shifted(a, dx, dy):
    """`a` moved by (dx, dy) px, bilinear, black in."""
    h, w = a.shape
    ix, iy = int(np.floor(dx)), int(np.floor(dy))
    fx, fy = dx - ix, dy - iy

    def at(ox, oy):
        out = np.zeros_like(a)
        out[max(0, oy):min(h, h + oy), max(0, ox):min(w, w + ox)] = a[max(0, -oy):h - max(0, oy), max(0, -ox):w - max(0, ox)]
        return out

    return (at(ix, iy) * (1 - fx) * (1 - fy) + at(ix + 1, iy) * fx * (1 - fy)
            + at(ix, iy + 1) * (1 - fx) * fy + at(ix + 1, iy + 1) * fx * fy)


def ink_union(t, o, floor):
    m = (t >= floor) | (o >= floor)
    near = m.copy()
    for dy, dx in product(range(-2, 3), range(-2, 3)):
        near |= np.roll(np.roll(m, dy, 0), dx, 1)
    return m, near


def best_shift(t, o, box, rng=2.0, step=0.125):
    ct, co = crop(t, box), crop(o, box)
    _, near = ink_union(ct, co, 200)
    if not near.any():
        return None
    scored = sorted((float(np.abs(ct - shifted(co, dx, dy))[near].mean()), dx, dy)
                    for dy in np.arange(-rng, rng + 1e-6, step) for dx in np.arange(-rng, rng + 1e-6, step))
    return scored[0][1], scored[0][2], float(np.abs(ct - co)[near].mean()), scored[0][0]


def main(argv):
    theirs_dir = Path(argv[1])
    ours_dir = Path(argv[2]) if len(argv) > 2 else theirs_dir
    pairs = sorted(d.name for d in theirs_dir.iterdir() if (d / "theirs.png").exists() and (ours_dir / d.name / "ours.png").exists())
    print("HUD-only mean abs grey over the ink union (0-255); whole = mean abs grey of the frame")
    print("%-24s %7s %7s  %s" % ("pair", "whole", "HUD", "  ".join("%-6s" % n for n in BOXES)))
    shifts = {}
    for p in pairs:
        t, o = grey(theirs_dir / p / "theirs.png"), grey(ours_dir / p / "ours.png")
        total, count, row = 0.0, 0, []
        for box in BOXES.values():
            ct, co = crop(t, box), crop(o, box)
            m, _ = ink_union(ct, co, 225)
            d = float(np.abs(ct - co)[m].sum())
            total, count = total + d, count + int(m.sum())
            row.append(d / m.sum() if m.any() else 0.0)
        print("%-24s %7.2f %7.2f  %s" % (p, np.abs(t - o).mean(), total / count if count else 0.0, "  ".join("%6.1f" % v for v in row)))
        shifts[p] = {n: best_shift(t, o, b) for n, b in WIDGETS.items()}
    print("\nshift of ours that best matches theirs (px, x then y)")
    print("%-24s %s" % ("pair", "  ".join("%-11s" % n for n in WIDGETS)))
    for p, row in shifts.items():
        print("%-24s %s" % (p, "  ".join(("%+.2f,%+.2f" % (v[0], v[1])) if v else "     -     " for v in row.values())))


if __name__ == "__main__":
    main(sys.argv)
