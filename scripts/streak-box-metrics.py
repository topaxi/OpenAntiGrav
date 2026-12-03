#!/usr/bin/env python3
"""Warm-bright pixel metrics of an effect's streaks in a region of a frame, for an original-vs-ours pair.

    uv run --with numpy --with pillow python3 scripts/streak-box-metrics.py --box 120,112,370,215 \\
        --label original=theirs.png:control-theirs.png --label white=ours-white.png:ours-control.png

`NAME=PNG:CONTROL` counts only the pixels the control (the same scene without the effect: ours rendered with no spark, the
original's frame before it) does not already have within `--grow` pixels, so the hull, the wall and the sky do not count.

A pixel counts when its HSV value is at least `--v`, its saturation at least `--s` and its hue lies in `--hue` degrees
(defaults 0.75, 0.45, 10..65: the orange to yellow of a spark). Prints, per image: the count, the mean hue (degrees) and
saturation of those pixels, and the longest extent (px, bounding box diagonal) of the largest 8-connected component.
`--mask-dir` writes each image's mask as a PNG so the threshold can be judged by eye.
"""

import argparse
import colorsys
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter


def components(mask):
    h, w = mask.shape
    seen = np.zeros_like(mask, dtype=bool)
    best = (0, 0.0)
    for y0 in range(h):
        for x0 in range(w):
            if not mask[y0, x0] or seen[y0, x0]:
                continue
            stack = [(y0, x0)]
            seen[y0, x0] = True
            n = 0
            ys, xs = [], []
            while stack:
                y, x = stack.pop()
                n += 1
                ys.append(y)
                xs.append(x)
                for dy in (-1, 0, 1):
                    for dx in (-1, 0, 1):
                        yy, xx = y + dy, x + dx
                        if 0 <= yy < h and 0 <= xx < w and mask[yy, xx] and not seen[yy, xx]:
                            seen[yy, xx] = True
                            stack.append((yy, xx))
            extent = math.hypot(max(xs) - min(xs) + 1, max(ys) - min(ys) + 1)
            if n > best[0]:
                best = (n, extent)
    return best


def warm_mask(path, box, v_min, s_min, hue_lo, hue_hi, s_max=1.0):
    x0, y0, x1, y1 = box
    rgb = np.asarray(Image.open(path).convert("RGB"), dtype=np.float64)[y0:y1, x0:x1] / 255.0
    mx = rgb.max(axis=2)
    mn = rgb.min(axis=2)
    d = mx - mn
    s = np.where(mx > 0, d / np.maximum(mx, 1e-9), 0.0)
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    hue = np.zeros_like(mx)
    nz = d > 1e-9
    rm = nz & (mx == r)
    gm = nz & (mx == g) & ~rm
    bm = nz & ~rm & ~gm
    hue[rm] = (60.0 * ((g - b)[rm] / d[rm])) % 360.0
    hue[gm] = 60.0 * ((b - r)[gm] / d[gm]) + 120.0
    hue[bm] = 60.0 * ((r - g)[bm] / d[bm]) + 240.0
    return (mx >= v_min) & (s >= s_min) & (s <= s_max) & (hue >= hue_lo) & (hue <= hue_hi), hue, s


def grown(mask, pixels):
    if pixels <= 0:
        return mask
    image = Image.fromarray((mask * 255).astype("uint8")).filter(ImageFilter.MaxFilter(2 * pixels + 1))
    return np.asarray(image) > 0


def measure(path, control, box, v_min, s_min, hue_lo, hue_hi, grow, s_max=1.0):
    mask, hue, s = warm_mask(path, box, v_min, s_min, hue_lo, hue_hi, s_max)
    if control:
        held, _, _ = warm_mask(control, box, v_min, s_min, hue_lo, hue_hi, s_max)
        mask = mask & ~grown(held, grow)
    count = int(mask.sum())
    largest, extent = components(mask)
    return {"count": count, "hue": float(hue[mask].mean()) if count else float("nan"),
            "sat": float(s[mask].mean()) if count else float("nan"), "largest": largest, "extent": extent}, mask


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--box", required=True, help="x0,y0,x1,y1 in pixels")
    ap.add_argument("--label", action="append", required=True, metavar="NAME=PNG")
    ap.add_argument("--v", type=float, default=0.75)
    ap.add_argument("--s", type=float, default=0.45)
    ap.add_argument("--s-max", type=float, default=1.0, help="a pixel's saturation may not exceed this (the white-blue of an arc: 0.45)")
    ap.add_argument("--hue", default="10,65")
    ap.add_argument("--grow", type=int, default=8, help="pixels the control's mask is grown by")
    ap.add_argument("--mask-dir", type=Path)
    args = ap.parse_args()
    box = tuple(int(v) for v in args.box.split(","))
    lo, hi = (float(v) for v in args.hue.split(","))
    for item in args.label:
        name, path = item.split("=", 1)
        path, _, control = path.partition(":")
        row, mask = measure(path, control or None, box, args.v, args.s, lo, hi, args.grow, args.s_max)
        print("%-10s count %5d  hue %5.1f  sat %.2f  largest %4d  extent %5.1f" % (name, row["count"], row["hue"], row["sat"], row["largest"], row["extent"]))
        if args.mask_dir:
            args.mask_dir.mkdir(parents=True, exist_ok=True)
            Image.fromarray((mask * 255).astype("uint8")).save(args.mask_dir / (name + ".png"))


if __name__ == "__main__":
    main()
