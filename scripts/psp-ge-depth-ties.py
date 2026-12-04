#!/usr/bin/env python3
"""Where a recorded GE frame's coarse depth makes one batch's EQUAL pass add onto another's pixels.

    uv run --with zstandard --with pillow --with numpy python3 scripts/psp-ge-depth-ties.py frames DUMP OUTDIR \\
        --prims LO:HI --zscale S --zcenter C [--lane L] [--display 93] [--port 45093]
    uv run --with zstandard --with pillow --with numpy python3 scripts/psp-ge-depth-ties.py predict DUMP FRAME \\
        --prims LO:HI --box Y0:Y1,X0:X1 [--zscale S --zcenter C]

`frames` replays DUMP (a `scripts/psp-ge-dump.py dump`) twice in PPSSPP's software renderer with every PRIM after
HI removed: as recorded (`plain.png`), and with the viewport's ZSCALE/ZCENTER rewritten to S/C and the depth range
opened to 0..65535 on the chunks of PRIMs LO..HI (`fine.png`). The window is read at the framebuffer's own pixels
(nearest buffer filtering, `scripts/psp-ge-level-map.py`'s ini). Their difference is what the coarse depth alone
does to the picture, measured inside the reference renderer.

`predict` replays PRIMs LO..HI offline with PPSSPP v1.20.4's rules for coverage and depth
(`GPU/Software/TransformUnit.cpp`, `Rasterizer.cpp`, `BinManager.cpp`): world, view and projection multiplied in
f32, x and y snapped to 1/16 pixel (`* 16 + 0.375`, less the GE offset), the vertex depth truncated to an integer,
edge functions sampled at `16 * pixel + 7` with the top-left bias, depth interpolated in f32 from the integer
vertex depths and truncated, strips alternating winding under the cull face, and the depth test and write of each
PRIM as its registers stand at its PRIM word (the dump's init block first). Texture alpha is not read, so an
alpha-tested PRIM covers its whole triangle. It marks a double add where two of the EQUAL-tested PRIMs draw, or one
draws over a pixel an extra pass (`TEXMAPMODE` 2, depth write) of another batch wrote; batches are paired by their
vertex bytes. It prints the predicted pixels against FRAME's saturated ones (all channels >= 250) in the box, then
the same with the depth range replaced (`--zscale`/`--zcenter`) as the control.

Output is derived game data: keep it under data/, never commit it.
"""

import argparse
import importlib.util
import os
import struct
import subprocess
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
F32 = np.float32


def _load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


GE = _load("ge", ROOT / "scripts/psp-ge-dump.py")


def f24(value):
    return struct.unpack("<f", struct.pack("<I", (value & 0xFFFFFF) << 8))[0]


def f24_bits(value):
    return struct.unpack("<I", struct.pack("<f", value))[0] >> 8


def m43(m):
    out = np.zeros((4, 4), F32)
    out[:, :3] = np.array(m, F32).reshape(4, 3)
    out[3, 3] = 1
    return out


def mul(a, b):
    out = np.zeros((4, 4), F32)
    for i in range(4):
        for j in range(4):
            s = F32(0)
            for k in range(4):
                s = F32(s + F32(a[i, k] * b[k, j]))
            out[i, j] = s
    return out


def passes(func, z, ref):
    return (False, True, z == ref, z != ref, z < ref, z <= ref, z > ref, z >= ref)[func]


class Prim:
    def __init__(self, index, reg, world, view, proj, verts, count, kind):
        self.index, self.reg, self.verts, self.count, self.kind = index, reg, verts, count, kind
        self.matrix = mul(mul(m43(world), m43(view)), np.array(proj, F32).reshape(4, 4))

    @property
    def z_func(self):
        return self.reg.get(0xDE, 0) & 7

    @property
    def z_test(self):
        return self.reg.get(0x23, 0) & 1

    @property
    def z_write(self):
        return bool(self.z_test and not self.reg.get(0xE7, 0) & 1)

    @property
    def extra_pass(self):
        return (self.reg.get(0xC0, 0) & 3) == 2 and self.z_write


def prims(path, lo, hi):
    """PRIMs `lo..hi` of the dump with the registers and matrices in force at each PRIM word."""
    cmds, push = GE.load(path)
    reg, world, view, proj = {}, [0.0] * 12, [0.0] * 12, [0.0] * 16
    wn = vn = pn = 0
    verts, index, out = None, 0, []
    for kind, size, offset in cmds:
        if kind == 2:
            verts = bytes(push[offset : offset + size])
            continue
        if kind not in (0, 1):
            continue
        for word in struct.unpack_from("<%dI" % (size // 4), push, offset):
            op, v = word >> 24, word & 0xFFFFFF
            if kind == 0:
                if not 0x3A <= op <= 0x3F:
                    reg[op] = v
                continue
            if op == 0x3A:
                wn = v & 0xF
            elif op == 0x3B:
                if wn < 12:
                    world[wn] = f24(v)
                wn += 1
            elif op == 0x3C:
                vn = v & 0xF
            elif op == 0x3D:
                if vn < 12:
                    view[vn] = f24(v)
                vn += 1
            elif op == 0x3E:
                pn = v & 0xF
            elif op == 0x3F:
                if pn < 16:
                    proj[pn] = f24(v)
                pn += 1
            if op == 0x04:
                if lo <= index <= hi:
                    out.append(Prim(index, dict(reg), list(world), list(view), list(proj), verts, v & 0xFFFF, (v >> 16) & 7))
                index += 1
            reg[op] = v
    return out


def screen(prim, depth):
    """The PRIM's vertices as PPSSPP's screen coordinates: x, y in 1/16 pixel, the integer depth, out of range."""
    r = prim.reg
    stride, at, fmt = GE._layout(r.get(0x12, 0))
    xs, ys = F32(f24(r[0x42])), F32(f24(r[0x43]))
    xc, yc = F32(f24(r[0x45])), F32(f24(r[0x46]))
    zs, zc = (F32(depth[0]), F32(depth[1])) if depth else (F32(f24(r[0x44])), F32(f24(r[0x47])))
    ox, oy = F32(r.get(0x4C, 0) & 0xFFFF), F32(r.get(0x4D, 0) & 0xFFFF)
    m = prim.matrix
    out = []
    for i in range(prim.count):
        x, y, z = (F32(c) for c in GE._read_pos(prim.verts, i * stride + at, fmt))
        c = [F32(F32(F32(F32(x * m[0, j]) + F32(y * m[1, j])) + F32(z * m[2, j])) + m[3, j]) for j in range(4)]
        sx = F32(F32(c[0] * xs) / c[3]) + xc
        sy = F32(F32(c[1] * ys) / c[3]) + yc
        sz = F32(F32(c[2] * zs) / c[3]) + zc
        bad = sx < 0 or sy < 0 or sx >= 4095.96875 or sy >= 4095.96875 or sz < 0 or sz >= 65536 or c[3] < 0
        out.append((int(F32(F32(sx * F32(16)) + F32(0.375)) - ox), int(F32(F32(sy * F32(16)) + F32(0.375)) - oy), int(sz), bad))
    return out


def triangles(prim, verts):
    cull = prim.reg.get(0x1D, 0) & 1
    face = prim.reg.get(0x9B, 0) & 1
    if prim.kind == 3:
        rings = [((verts[j], verts[j + 1], verts[j + 2]), 0) for j in range(0, prim.count - 2, 3)]
    elif prim.kind == 4:
        rings = []
        for j in range(2, prim.count):
            ring = [None] * 3
            for t in range(j - 2, j + 1):
                ring[t % 3] = verts[t]
            rings.append((tuple(ring), j % 2))
    else:
        raise SystemExit(f"PRIM {prim.index}: primitive type {prim.kind} is not handled")
    for ring, wind in rings:
        if not cull:
            yield ring
            yield ring[::-1]
        elif face ^ wind:
            yield ring
        else:
            yield ring[::-1]


def right_or_flat_bottom(v, a, b):
    if a[1] == b[1]:
        return v[1] < a[1]
    return v[0] < a[0] + int((b[0] - a[0]) * (v[1] - a[1]) / (b[1] - a[1]))


def raster(prim, tri, depth, drawn, size, minz, maxz):
    v0, v1, v2 = tri
    d01 = (v0[0] - v1[0], v0[1] - v1[1])
    d02 = (v0[0] - v2[0], v0[1] - v2[1])
    if d01[0] * d02[1] - d01[1] * d02[0] < 0:
        return
    if (d01[0] == 0 and d02[0] == 0) or (d01[1] == 0 and d02[1] == 0):
        return
    h, w = size
    x0, x1 = max(min(v[0] for v in tri) >> 4, 0), min(max(v[0] for v in tri) >> 4, w - 1)
    y0, y1 = max(min(v[1] for v in tri) >> 4, 0), min(max(v[1] for v in tri) >> 4, h - 1)
    if x1 < x0 or y1 < y0:
        return
    px, py = np.meshgrid(np.arange(x0, x1 + 1) * 16 + 7, np.arange(y0, y1 + 1) * 16 + 7)

    def edge(a, b):
        return ((a[1] - b[1]) * px + (b[0] - a[0]) * py + (b[1] * a[0] - b[0] * a[1])).astype(np.int32)

    w0, w1, w2 = edge(v1, v2), edge(v2, v0), edge(v0, v1)
    inside = (w0 + (-1 if right_or_flat_bottom(v0, v1, v2) else 0) >= 0)
    inside &= w1 + (-1 if right_or_flat_bottom(v1, v2, v0) else 0) >= 0
    inside &= w2 + (-1 if right_or_flat_bottom(v2, v0, v1) else 0) >= 0
    if v0[2] == v1[2] == v2[2]:
        if not minz <= v0[2] <= maxz:
            return
        z = np.full(px.shape, v2[2], np.int32)
    else:
        total = int(w0.flat[0]) + int(w1.flat[0]) + int(w2.flat[0])
        if total == 0:
            return
        zf = (w0.astype(F32) * F32(v0[2]) + w1.astype(F32) * F32(v1[2])) + w2.astype(F32) * F32(v2[2])
        z = (zf * (F32(1) / F32(total))).astype(np.int32)
        inside &= (z >= minz) & (z <= maxz)
    for yy, xx in zip(*np.nonzero(inside)):
        y, x, zz = y0 + yy, x0 + xx, int(z[yy, xx])
        if prim.z_test and not passes(prim.z_func, zz, int(depth[y, x])):
            continue
        if prim.z_write:
            depth[y, x] = zz
        drawn[y][x].append(prim.index)


def replay(found, depth_range=None, size=(272, 480)):
    """Per pixel, the PRIMs that passed every modelled test, in order."""
    depth = np.zeros(size, np.int32)
    drawn = [[[] for _ in range(size[1])] for _ in range(size[0])]
    for prim in found:
        r = prim.reg
        minz, maxz = (0, 0xFFFF) if depth_range else (r.get(0xD6, 0) & 0xFFFF, r.get(0xD7, 0xFFFF) & 0xFFFF)
        verts = screen(prim, depth_range)
        for tri in triangles(prim, verts):
            if any(v[3] for v in tri):
                continue
            raster(prim, tri, depth, drawn, size, minz, maxz)
    return drawn


def double_adds(found, drawn, size=(272, 480)):
    extra = {p.index: p.verts for p in found if p.extra_pass}
    equal = {p.index: p.verts for p in found if p.z_test and p.z_func == 2 and not p.z_write}
    twin = {k: next((e for e, b in extra.items() if b == v), None) for k, v in equal.items()}
    out = np.zeros(size, bool)
    for y in range(size[0]):
        for x in range(size[1]):
            seq = drawn[y][x]
            adds = [k for k in seq if k in equal]
            if len(adds) >= 2:
                out[y, x] = True
            elif adds:
                before = [k for k in seq[: seq.index(adds[0])] if k in extra]
                out[y, x] = bool(before) and before[-1] != twin[adds[0]]
    return out


def chunk_range(path, lo, hi):
    cmds, push = GE.load(path)
    index, first, last = 0, None, None
    for ci, (kind, size, offset) in enumerate(cmds):
        if kind != 1:
            continue
        for word in struct.unpack_from("<%dI" % (size // 4), push, offset):
            if word >> 24 == 0x04:
                if index == lo - 1:
                    first = ci
                if index == hi:
                    last = ci
                index += 1
    return first, last


def frames(args):
    replay_mod = _load("replay", ROOT / "scripts/psp-ge-replay.py")
    lo, hi = (int(p) for p in args.prims.split(":"))
    src = Path(args.dump)
    data = src.read_bytes()
    cmds, push = GE.load(src)
    first, last = chunk_range(src, lo, hi)
    out = Path(args.outdir).resolve()
    out.mkdir(parents=True, exist_ok=True)
    ini = out / "native-pixels.ini"
    ini.write_text("[CPU]\nHideSlowWarnings = True\n[DisplayLayout.Landscape]\nBufferFiltering = 2\n")
    os.environ["PPSSPP_EXTRA_INI"] = str(ini)
    for name, fine in (("plain", False), ("fine", True)):
        edited = bytearray(push)
        for _, off in replay_mod.prims(cmds, push, last + 1, 10**9):
            struct.pack_into("<I", edited, off, 0)
        if fine:
            for op, val in ((0x44, f24_bits(args.zscale)), (0x47, f24_bits(args.zcenter)), (0xD6, 0), (0xD7, 0xFFFF)):
                replay_mod.set_words(cmds, edited, op, val, first, last)
        dump = out / f"{name}.ppdmp"
        replay_mod.build(data, edited, dump)
        replay_mod.replay_shot(dump, out / f"{name}.png", args.lane, args.display, args.port)
    subprocess.run([ROOT / "scripts/ppsspp-start.sh", args.lane, "stop"], stdout=sys.stderr)
    from PIL import Image

    plain = np.asarray(Image.open(out / "plain.png").convert("RGB")).astype(int)
    fine = np.asarray(Image.open(out / "fine.png").convert("RGB")).astype(int)
    diff = (plain - fine).sum(-1)
    print(f"pixels the coarse depth changes: {(diff != 0).sum()} ({(diff > 0).sum()} brighter, {(diff < 0).sum()} darker)")
    print(f"saturated: plain {(plain.min(2) >= 250).sum()}, fine {(fine.min(2) >= 250).sum()}")


def predict(args):
    from PIL import Image

    lo, hi = (int(p) for p in args.prims.split(":"))
    (y0, y1), (x0, x1) = ((int(a) for a in p.split(":")) for p in args.box.split(","))
    box = (slice(y0, y1), slice(x0, x1))
    frame = np.asarray(Image.open(args.frame).convert("RGB")).astype(int)
    white = frame.min(2) >= 250
    found = prims(args.dump, lo, hi)
    for label, rng in (("as recorded", None), ("control", (args.zscale, args.zcenter))):
        marked = double_adds(found, replay(found, rng))
        grown = np.zeros_like(marked)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                grown |= np.roll(np.roll(marked, dy, 0), dx, 1)
        print(
            f"{label}: saturated {white[box].sum()}, predicted {marked[box].sum()}, hit {(marked & white)[box].sum()}, "
            f"saturated within 1 px {(white & grown)[box].sum()}, false {(marked & ~white)[box].sum()}"
        )
        if label == "as recorded":
            for y, x in zip(*np.nonzero((marked & ~white)[box])):
                print(f"  false at ({y + y0}, {x + x0})")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    f = sub.add_parser("frames")
    f.add_argument("dump")
    f.add_argument("outdir")
    p = sub.add_parser("predict")
    p.add_argument("dump")
    p.add_argument("frame")
    p.add_argument("--box", default="0:272,0:480")
    for q in (f, p):
        q.add_argument("--prims", required=True)
        q.add_argument("--zscale", type=float, default=-24000.0)
        q.add_argument("--zcenter", type=float, default=41000.0)
    f.add_argument("--lane", default="replay")
    f.add_argument("--port", type=int, default=45093)
    f.add_argument("--display", type=int, default=93)
    args = ap.parse_args()
    frames(args) if args.cmd == "frames" else predict(args)


if __name__ == "__main__":
    sys.exit(main())
