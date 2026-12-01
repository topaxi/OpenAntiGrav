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
that of the changed pixels with a saturated colour (`--glyph white`: every channel near white, a title whose icon is white
on a tinted backdrop; `--connected`: the box is the largest connected component of the changed pixels, and the glyph is
looked for inside it; `--floor N` the white glyph's floor); `(x, y, w, h)` on the frame's own grid, delta ours less theirs. `--window X0,Y0,X1,Y1` sets where the box can be
(default Pure's top middle).

    uv run ... python3 scripts/measure-pure-hud-offsets.py --rim HELD_PAIR CONTROL_PAIR --window X0,Y0,X1,Y1 \
        [--channel g-r] [--floors 50,60] [--floor 200] [--glyph-window X0,Y0,X1,Y1]

For a scene that moves between held and control (HD's sky and flyers): the backdrop box is that of the held frame's own
tinted rim pixels (`channel` over `floors`), the control frame's count of them beside it, and the glyph the near-white
pixels inside `--glyph-window`.

    uv run ... python3 scripts/measure-pure-hud-offsets.py --windows THEIRS.png OURS.png NAME=X0,Y0,X1,Y1 ...

The same correlation offset as the text windows, over any named windows of two whole frames: where only a HUD element's
place is wanted and the scene behind it differs (`(dx, dy)` and the score; no width or height).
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
#: A white icon's pixels: every channel above this (the tinted translucent backdrop stays under it).
WHITE_FLOOR = 240.0


def bounding_box(mask, window):
    ys, xs = np.nonzero(mask)
    if not len(xs):
        return None
    x0, y0 = window[0] + int(xs.min()), window[1] + int(ys.min())
    return (x0, y0, int(xs.max() - xs.min()) + 1, int(ys.max() - ys.min()) + 1)


def largest_component(mask):
    """The largest 8-connected component of `mask`: the backdrop, without a stray animated pixel elsewhere in the window."""
    seen = np.zeros_like(mask)
    best = []
    for start in zip(*np.nonzero(mask)):
        if seen[start]:
            continue
        seen[start] = True
        stack, found = [start], []
        while stack:
            y, x = stack.pop()
            found.append((y, x))
            for v in range(max(y - 1, 0), min(y + 2, mask.shape[0])):
                for u in range(max(x - 1, 0), min(x + 2, mask.shape[1])):
                    if mask[v, u] and not seen[v, u]:
                        seen[v, u] = True
                        stack.append((v, u))
        if len(found) > len(best):
            best = found
    out = np.zeros_like(mask)
    for at in best:
        out[at] = True
    return out


def pickup(held, control, window=PICKUP_WINDOW, glyph="saturated", connected=False, floor=WHITE_FLOOR):
    """`glyph`: "saturated" for Pure's coloured glyph, "white" for a white icon on a tinted backdrop (Pulse, HD)."""
    x0, y0, x1, y1 = window
    for threshold in (8, 24):
        found = {}
        for side in ("theirs", "ours"):
            a = picture(held / (side + ".png"))[y0:y1, x0:x1]
            b = picture(control / (side + ".png"))[y0:y1, x0:x1]
            changed = np.abs(a - b).max(axis=2) > threshold
            if glyph == "white":
                inked = a.min(axis=2) > floor
            else:
                inked = a.max(axis=2) - a.min(axis=2) > GLYPH_CHROMA
            ys, xs = np.nonzero(changed)
            if len(xs) and (xs.min() == 0 or ys.min() == 0 or xs.max() == x1 - x0 - 1 or ys.max() == y1 - y0 - 1):
                print("note: %s changed pixels touch the window's edge at threshold %d" % (side, threshold))
            if connected:
                changed = largest_component(changed)
                box = bounding_box(changed, (0, 0))
                if box is not None:
                    within = np.zeros_like(changed)
                    within[box[1]:box[1] + box[3], box[0]:box[0] + box[2]] = True
                    inked = inked & within
            found[side] = (bounding_box(changed, window), bounding_box(changed & inked, window))
        for index, label in enumerate(("box", "glyph")):
            theirs, ours = found["theirs"][index], found["ours"][index]
            delta = None if theirs is None or ours is None else tuple(o - t for t, o in zip(theirs, ours))
            print("threshold %2d %-5s theirs %s ours %s delta %s" % (threshold, label, theirs, ours, delta))


def rim(held, control, window, channel, floors, glyph_floor, glyph_window):
    """HD's backdrop box, for a scene that moves between held and control: the box of the held frame's own tinted rim
    pixels (`channel` "g-r" for green, "r-g" for pink, above each floor), with the control frame's count beside it (the
    rim must be absent there), and the white glyph inside `glyph_window` (the hexagon's inside, so a white cloud cannot
    count). No frame difference, so animation cannot leak in."""
    x0, y0, x1, y1 = window
    first, second = ("rgb".index(c) for c in channel.split("-"))
    for floor in floors:
        found = {}
        for side in ("theirs", "ours"):
            a = picture(held / (side + ".png"))[y0:y1, x0:x1]
            b = picture(control / (side + ".png"))[y0:y1, x0:x1]
            mask = a[..., first] - a[..., second] > floor
            gx0, gy0, gx1, gy1 = glyph_window
            white = picture(held / (side + ".png"))[gy0:gy1, gx0:gx1].min(axis=2) > glyph_floor
            found[side] = (bounding_box(mask, window), bounding_box(white, glyph_window))
            stray = int((b[..., first] - b[..., second] > floor).sum())
            print("floor %2d %-6s rim %d px, control %d px" % (floor, side, int(mask.sum()), stray))
        for index, label in enumerate(("rim", "glyph")):
            theirs, ours = found["theirs"][index], found["ours"][index]
            delta = None if theirs is None or ours is None else tuple(o - t for t, o in zip(theirs, ours))
            print("floor %2d %-6s theirs %s ours %s delta %s" % (floor, label, theirs, ours, delta))


def main():
    if len(sys.argv) >= 5 and sys.argv[1] == "--windows":
        theirs, ours = picture(Path(sys.argv[2])), picture(Path(sys.argv[3]))
        for given in sys.argv[4:]:
            name, box = given.split("=")
            dx, dy, score = offset(theirs, ours, tuple(int(v) for v in box.split(",")))
            print("%-8s %-18s dx %+.2f dy %+.2f ncc %.3f" % (name, box, dx, dy, score))
        return
    if len(sys.argv) >= 4 and sys.argv[1] == "--rim":
        rest = dict(zip(sys.argv[4::2], sys.argv[5::2]))
        rim(Path(sys.argv[2]), Path(sys.argv[3]), tuple(int(v) for v in rest["--window"].split(",")), rest.get("--channel", "g-r"),
            tuple(int(v) for v in rest.get("--floors", "50,60").split(",")), float(rest.get("--floor", 200)),
            tuple(int(v) for v in rest.get("--glyph-window", rest["--window"]).split(",")))
        return
    if len(sys.argv) >= 4 and sys.argv[1] == "--pickup":
        rest = [a for a in sys.argv[4:] if a != "--connected"]
        extra = dict(zip(rest[::2], rest[1::2]))
        window = tuple(int(v) for v in extra["--window"].split(",")) if "--window" in extra else PICKUP_WINDOW
        pickup(Path(sys.argv[2]), Path(sys.argv[3]), window, extra.get("--glyph", "saturated"), "--connected" in sys.argv,
               float(extra.get("--floor", WHITE_FLOOR)))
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
