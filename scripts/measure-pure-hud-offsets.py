#!/usr/bin/env python3
"""Per-element offset of ours' Pure HUD against the original's, on the race pairs' 480x272 PNGs.

    uv run --with numpy --with pillow python3 scripts/measure-pure-hud-offsets.py PAIRS_DIR IMAGE [--per-pair]

PAIRS_DIR holds `<circuit>/{theirs,ours}.png` (`data/reference/compare-page/pure-psp`, or a copy), IMAGE is the Pure
USA disc, read for the layout's two fonts through `target/debug/oag-wad` (`cargo build -p oag-tools`). One window per
glyph: the glyph's box where the original draws it (`docs/ui/hud.md`, "Pure's HUD text pens"), plus a pixel. Each
window's `(dx, dy)` is the shift of ours that best matches theirs (zero-normalised cross-correlation, parabolic
sub-pixel peak); the gauge, which is three models and not text, has fixed windows. An element's figure is the
largest magnitude over its glyphs and the pairs.

    uv run --with numpy --with pillow python3 scripts/measure-pure-hud-offsets.py --pickup HELD_PAIR CONTROL_PAIR

The held-pickup box, from two pairs made by `psp-pure-pair.py --hold ID` and `--hold 0` of one state. On each side the box
is the bounding box of the pixels the pickup changed (`|held - control|`, so scenery and camera cancel), and the glyph box
that of the changed pixels with a saturated colour; `(x, y, w, h)` on the 480x272 grid, delta ours less theirs.
"""

import math
import struct
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import oag_tmp  # noqa: E402

import numpy as np  # noqa: E402
from PIL import Image  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
SEARCH = 5
#: A window whose best correlation is below this is not scored (the glyph differs or the background swamps it).
FLOOR = 0.5

#: The strings each pair's frame shows, off `theirs.png`: the Time Trial's running clock and medal countdown.
STRINGS = {
    "blue-ridge": ("0.06.7", "2.31.3"), "chenghou": ("0.06.5", "2.33.5"), "citta-nuova": ("0.02.8", "2.53.1"),
    "karbonis": ("0.01.4", "1.50.5"), "mandrashee": ("0.03.8", "1.55.1"), "manor-top": ("0.04.0", "2.17.0"),
    "modesto": ("0.17.7", "2.00.2"), "sagarmartha": ("0.05.0", "2.06.9"), "sebenco-climb": ("0.00.7", "2.26.2"),
    "sinucit": ("0.02.0", "3.17.9"), "sol-2": ("0.01.7", "2.20.2"), "vineta": ("0.16.6", "1.53.3"),
}

#: Windows `(x0, y0, x1, y1)` of what is not text: the gauge's three models (`docs/formats/pure-status.md`).
MODELS = {
    "speed bar outline": (309, 238, 478, 253),
    "km/h": (454, 244, 478, 252),
    "shield bar": (309, 254, 475, 266),
}

#: Text that names the song playing, which only one pair shares between the two sides.
NOW_PLAYING = {"sinucit": (79, 243, 170, 268)}


def fnt(path):
    data = path.read_bytes()
    count, codepoints, offsets, line_height = struct.unpack_from("<IIII", data, 4)
    glyphs = {}
    for i in range(count):
        if struct.unpack_from("<H", data, codepoints + 2 * i)[0] == 0:
            break
        at = struct.unpack_from("<I", data, offsets + 4 * i)[0]
        cp, w, h, _u0, _u1, _v0, _v1, advance, bearing = struct.unpack_from("<HBBHHHHBb", data, at)
        glyphs[chr(cp)] = (w, h, advance, bearing)
    return line_height, glyphs


def fonts(image):
    out = Path(oag_tmp.temp_root()) / "pure-hud-fonts"
    out.mkdir(parents=True, exist_ok=True)
    loaded = {}
    for face, name in (("HUD", "HUDFont.fnt"), ("HUDSmall", "small.fnt")):
        done = subprocess.run([str(ROOT / "target/debug/oag-wad"), "cat", "%s:PSP_GAME/USRDIR/Data.wad" % image,
                               "Data\\FE\\Fonts\\%s" % name], capture_output=True, check=True)
        (out / name).write_bytes(done.stdout)
        loaded[face] = fnt(out / name)
    return loaded


def glyph_boxes(face, text, x, y, scale, align="left", bottom=False):
    """The box `(x0, y0, x1, y1)` of every inked glyph, where the original puts it."""
    line_height, glyphs = face
    cells = [glyphs.get(c) or glyphs[c.upper()] for c in text]
    if align == "right":
        pen = -cells[0][3] * scale
        for _w, _h, advance, bearing in cells[:-1]:
            pen = math.ceil(pen + bearing * scale) - bearing * scale + advance * scale
        x -= pen + (cells[-1][3] + cells[-1][0]) * scale
    top = math.ceil(y - line_height * scale if bottom else y)
    pen = x - cells[0][3] * scale
    boxes = []
    for w, h, advance, bearing in cells:
        left = math.ceil(pen + bearing * scale)
        if w:
            boxes.append((left, top, left + w * scale, top + h * scale))
        pen = left - bearing * scale + advance * scale
    return boxes


def elements(loaded, current, bronze):
    """Each element's windows, from `TimeTrial_HUD.xml`'s widgets (Item offsets applied, lap one's 17 px taken off)."""
    hud, small = loaded["HUD"], loaded["HUDSmall"]
    text = {
        "CURRENT": glyph_boxes(small, "CURRENT", 4, -1, 1.0),
        "current time": glyph_boxes(hud, current, 4, 30, 0.9, bottom=True),
        "BEST": glyph_boxes(small, "BEST", 4, 29, 1.0),
        "best time": glyph_boxes(hud, "0.00.00", 4, 54, 0.6, bottom=True),
        "BRONZE TIME": glyph_boxes(small, "BRONZE TIME", 476, -1, 1.0, "right"),
        "medal time": glyph_boxes(hud, bronze, 476, 30, 0.9, "right", bottom=True),
        "LAP": glyph_boxes(small, "LAP", 4, 230, 1.0),
        "lap number": glyph_boxes(hud, "1", 3, 262, 1.0, bottom=True),
        "lap slash": glyph_boxes(hud, "/", 10, 263, 0.6, bottom=True),
        "lap total": glyph_boxes(hud, "3", 23, 266, 0.6, bottom=True),
        "speed digits": glyph_boxes(hud, "0", 436, 235, 0.9, bottom=True),
    }
    windows = {
        name: [(math.floor(a) - 1, math.floor(b) - 1, math.ceil(c) + 1, math.ceil(d) + 1) for a, b, c, d in boxes]
        for name, boxes in text.items()
    }
    windows.update({name: [box] for name, box in MODELS.items()})
    return windows


def picture(path):
    """The frame in colour: a yellow caption on a light background has almost no grey contrast."""
    return np.asarray(Image.open(path).convert("RGB"), dtype=np.float64)


def offset(theirs, ours, window):
    """`(dx, dy, score)`: ours' picture sits `(dx, dy)` right and down of theirs in this window."""
    x0, y0, x1, y1 = window
    x0, y0 = max(x0, 0), max(y0, 0)
    x1, y1 = min(x1, theirs.shape[1]), min(y1, theirs.shape[0])
    a = theirs[y0:y1, x0:x1]
    a = a - a.mean(axis=(0, 1))
    scores = np.full((2 * SEARCH + 1, 2 * SEARCH + 1), -2.0)
    for dy in range(-SEARCH, SEARCH + 1):
        for dx in range(-SEARCH, SEARCH + 1):
            if x0 + dx < 0 or y0 + dy < 0 or x1 + dx > ours.shape[1] or y1 + dy > ours.shape[0]:
                continue
            b = ours[y0 + dy:y1 + dy, x0 + dx:x1 + dx]
            b = b - b.mean(axis=(0, 1))
            norm = math.sqrt((a * a).sum() * (b * b).sum())
            scores[dy + SEARCH, dx + SEARCH] = (a * b).sum() / norm if norm else 0.0
    row, col = np.unravel_index(np.argmax(scores), scores.shape)

    def peak(before, at, after):
        bend = before - 2 * at + after
        return 0.0 if before < -1 or after < -1 or bend >= 0 else 0.5 * (before - after) / bend

    best = scores[row, col]
    dx = col - SEARCH + (peak(scores[row, col - 1], best, scores[row, col + 1]) if 0 < col < 2 * SEARCH else 0.0)
    dy = row - SEARCH + (peak(scores[row - 1, col], best, scores[row + 1, col]) if 0 < row < 2 * SEARCH else 0.0)
    return float(dx), float(dy), float(best)


#: Where the pickup box can be, `(x0, y0, x1, y1)`: the top middle, clear of the HUD's clocks.
PICKUP_WINDOW = (180, 0, 300, 64)
#: A saturated pixel's `max - min` channel, over the glyph's own colours' and under the grey grid's and the sky's.
GLYPH_CHROMA = 100.0


def bounding_box(mask):
    ys, xs = np.nonzero(mask)
    if not len(xs):
        return None
    x0, y0 = PICKUP_WINDOW[0] + int(xs.min()), PICKUP_WINDOW[1] + int(ys.min())
    return (x0, y0, int(xs.max() - xs.min()) + 1, int(ys.max() - ys.min()) + 1)


def pickup(held, control):
    x0, y0, x1, y1 = PICKUP_WINDOW
    for threshold in (8, 24):
        found = {}
        for side in ("theirs", "ours"):
            a = picture(held / (side + ".png"))[y0:y1, x0:x1]
            changed = np.abs(a - picture(control / (side + ".png"))[y0:y1, x0:x1]).max(axis=2) > threshold
            saturated = a.max(axis=2) - a.min(axis=2) > GLYPH_CHROMA
            found[side] = (bounding_box(changed), bounding_box(changed & saturated))
        for index, label in enumerate(("box", "glyph")):
            theirs, ours = found["theirs"][index], found["ours"][index]
            delta = None if theirs is None or ours is None else tuple(o - t for t, o in zip(theirs, ours))
            print("threshold %2d %-5s theirs %s ours %s delta %s" % (threshold, label, theirs, ours, delta))


def main():
    if len(sys.argv) == 4 and sys.argv[1] == "--pickup":
        pickup(Path(sys.argv[2]), Path(sys.argv[3]))
        return
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if len(args) != 2:
        sys.exit(__doc__)
    pairs, image = Path(args[0]), args[1]
    per_pair = "--per-pair" in sys.argv
    loaded = fonts(image)
    table = {}
    for name, (current, bronze) in STRINGS.items():
        theirs, ours = picture(pairs / name / "theirs.png"), picture(pairs / name / "ours.png")
        found_here = elements(loaded, current, bronze)
        if name in NOW_PLAYING:
            found_here["now playing"] = [NOW_PLAYING[name]]
        for element, windows in found_here.items():
            found = [offset(theirs, ours, w) for w in windows]
            scored = [f for f in found if f[2] >= FLOOR]
            entry = table.setdefault(element, {"windows": 0, "scored": 0, "dx": [], "dy": [], "pairs": {}})
            entry["windows"] += len(found)
            entry["scored"] += len(scored)
            entry["dx"] += [f[0] for f in scored]
            entry["dy"] += [f[1] for f in scored]
            entry["pairs"][name] = scored
    print("%-18s %9s %8s %8s %8s %8s" % ("element", "scored", "|dx| max", "|dx| med", "|dy| max", "|dy| med"))
    for element, entry in table.items():
        dx, dy = np.abs(entry["dx"] or [math.nan]), np.abs(entry["dy"] or [math.nan])
        print("%-18s %4d/%-4d %8.2f %8.2f %8.2f %8.2f"
              % (element, entry["scored"], entry["windows"], dx.max(), np.median(dx), dy.max(), np.median(dy)))
    if per_pair:
        print()
        for element, entry in table.items():
            for name, scored in entry["pairs"].items():
                worst_x = max((f[0] for f in scored), key=abs, default=math.nan)
                worst_y = max((f[1] for f in scored), key=abs, default=math.nan)
                print("%-18s %-14s dx %+5.2f dy %+5.2f (%d glyphs)" % (element, name, worst_x, worst_y, len(scored)))


if __name__ == "__main__":
    main()
