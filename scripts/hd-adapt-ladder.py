#!/usr/bin/env python3
"""Candidate reductions of a dumped HD scene target, against the original's own adaptation readback.

    uv run --with numpy python3 scripts/hd-adapt-ladder.py OUT STEM [BIAS]

Reads `OUT/STEM-scene.bin` and `STEM-probe.json` (`scripts/rpcs3-hd-adapt-probe.py`). Prints two tables against
`FunkLayer + 0x25c`:

- the original's reduction as its draws set it up at 1920x1080 (one bilinear tap per texel, sizes read off the
  vertex constants, 8 bits a level, alpha never curved), with the stored bytes averaged as they are, or decoded on
  fetch and encoded on write;
- ours' reduction (`crates/post/shaders/hd_bloom.wesl`: a half copy decoded to linear, a linear quarter, a first
  step that re-encodes, coverage-weighted means) with the sRGB curve and with the 2.2 power, and the scene's own
  mean byte luma.

`BIAS` is the original ladder's rounding, `floor(255 v + BIAS)` at every level (default 0.5, nearest).

`docs/rendering/hd-track-tone.md`, "The adaptation averages the stored bytes", and
`docs/ghidra/functions/ps3-hdfury-eu/front-end-model-lighting.md`, "The adaptation on the front end's own scene".
"""

import json
import sys
from pathlib import Path

import numpy as np

LUMA = np.array([0.3, 0.59, 0.11])
SIZES = [(960, 540), (480, 270), (240, 135), (120, 67), (60, 34), (30, 18), (16, 10), (8, 6), (4, 4), (2, 2), (1, 1)]


def decode(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def encode_srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 1e-12) ** (1 / 2.4) - 0.055)


def encode_power(c):
    return np.clip(c, 0, 1) ** (1 / 2.2)


def box2(a):
    h, w = a.shape[:2]
    return a[: h // 2 * 2, : w // 2 * 2].reshape(h // 2, 2, w // 2, 2, -1).mean((1, 3))


def tap(src, width, height):
    """One bilinear sample at each destination texel's centre, clamped to the source."""
    rows, cols = src.shape[:2]
    x = (np.arange(width) + 0.5) * cols / width - 0.5
    y = (np.arange(height) + 0.5) * rows / height - 0.5
    x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = (x - x0)[None, :, None], (y - y0)[:, None, None]
    x1, y1 = np.clip(x0 + 1, 0, cols - 1), np.clip(y0 + 1, 0, rows - 1)
    x0, y0 = np.clip(x0, 0, cols - 1), np.clip(y0, 0, rows - 1)
    top = src[y0][:, x0] * (1 - fx) + src[y0][:, x1] * fx
    bottom = src[y1][:, x0] * (1 - fx) + src[y1][:, x1] * fx
    return top * (1 - fy) + bottom * fy


def original_ladder(rgba, fetch, store, bias=0.5):
    level = rgba
    for width, height in SIZES:
        read = np.concatenate([fetch(level[..., :3]), level[..., 3:]], axis=-1)
        out = tap(read, width, height)
        out = np.concatenate([store(out[..., :3]), out[..., 3:]], axis=-1)
        level = np.floor(np.clip(out, 0, 1) * 255 + bias) / 255
    return level[0, 0]


def our_ladder(quarter, encode):
    rgb = encode(quarter)
    share = np.ones(rgb.shape[:2])
    height, width = rgb.shape[:2]
    while width > 1 and height > 1:
        next_height, next_width = (height + 1) // 2, (width + 1) // 2
        total = np.zeros((next_height, next_width, 3))
        weight = np.zeros((next_height, next_width))
        for dy in range(2):
            for dx in range(2):
                part, part_share = rgb[dy::2, dx::2], share[dy::2, dx::2]
                total[: part.shape[0], : part.shape[1]] += part * part_share[..., None]
                weight[: part.shape[0], : part.shape[1]] += part_share
        rgb, share = total / np.maximum(weight, 1e-6)[..., None], weight * 0.25
        height, width = next_height, next_width
    return float((rgb * share[..., None]).sum((0, 1)) / max(share.sum(), 1e-6) @ LUMA)


def main():
    directory, stem = Path(sys.argv[1]), sys.argv[2]
    bias = float(sys.argv[3]) if len(sys.argv) > 3 else 0.5
    raw = np.frombuffer((directory / f"{stem}-scene.bin").read_bytes(), dtype=np.uint8)
    raw = raw.reshape(1080, 2048, 4)[:, :1920]
    byte = raw[..., 1:4].astype(np.float64) / 255.0
    rgba = np.concatenate([byte, raw[..., :1].astype(np.float64) / 255.0], axis=-1)
    probe = json.loads((directory / f"{stem}-probe.json").read_text())["at_pause"]
    original = probe["luma_25c"]
    mean = float(byte.reshape(-1, 3).mean(0) @ LUMA)
    if mean == 0.0:
        sys.exit("%s: the scene is all black: the pause fell between the clear and the draws, retake it" % stem)
    print("original +0x240 bytes %s, +0x25c %.5f, +0x254 %.5f" % (
        [round(v * 255, 2) for v in probe["mean_240"]], original, probe["adapted_254"]))
    print("scene mean byte luma %.5f (original %+.2f %% over it)" % (mean, 100 * (original / mean - 1)))

    print("the original's ladder on these bytes:")
    ident = lambda c: c
    for name, fetch, store in (
        ("bytes averaged", ident, ident),
        ("decode on fetch, sRGB write", decode, encode_srgb),
        ("decode on fetch, 2.2 write", decode, encode_power),
    ):
        texel = original_ladder(rgba, fetch, store, bias)
        luma = float(texel[:3] @ LUMA)
        print("  %-30s bytes %s alpha %d luma %.5f %+.2f %%" % (
            name, [int(round(v * 255)) for v in texel[:3]], round(texel[3] * 255), luma, 100 * (luma / original - 1)))

    quarter = box2(decode(box2(byte)))
    print("ours' ladder on these bytes:")
    for name, encode in (("sRGB re-encode", encode_srgb), ("2.2 re-encode", encode_power)):
        luma = our_ladder(quarter, encode)
        print("  %-30s luma %.5f %+.2f %% against +0x25c, %+.2f %% against the byte mean" % (
            name, luma, 100 * (luma / original - 1), 100 * (luma / mean - 1)))


if __name__ == "__main__":
    main()
