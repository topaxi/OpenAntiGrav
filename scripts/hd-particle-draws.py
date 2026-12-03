#!/usr/bin/env python3
"""Every particle `QUADS` draw of one frame of a `rpcs3-hd-particle-ring.py` dump: the bound texture, the blend, the quads
live, their view-space depth range, largest size and the first vertex's RGBA.

    scripts/hd-particle-draws.py data/scratch/<lane>/ring-mod60 a00425

The vertex is 16 bytes, position as three half floats, four colour bytes, two half-float texture coordinates
(`docs/ghidra/functions/ps3-hdfury-eu/particle-render.md`). A texture one run binds and a control does not names an effect's
emitter (the damage smoke's `0x0bbb7f80`), and the colour bytes are what the effect's colour law made of the light.
"""
import glob
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rsx_fifo  # noqa: E402
if len(sys.argv) < 3:
    sys.exit(__doc__)
film, stem = Path(sys.argv[1]), sys.argv[2]
files = {int(p.rsplit("-", 1)[1].split(".")[0], 16): Path(p).read_bytes() for p in glob.glob("%s/ring/%s-*.bin" % (film, stem))}
def read(addr, n):
    for base, blob in files.items():
        if base <= addr and addr + n <= base + len(blob):
            return blob[addr - base:addr - base + n]
walk = rsx_fifo.Walk(rsx_fifo.Mem.load(sorted(glob.glob("%s/ring/%s-4*.bin" % (film, stem)))))
regs, prim, batches = {}, 0, []
for _pos, method, noninc, args in walk.run(0x1000):
    for i, v in enumerate(args):
        regs[method if noninc else method + 4 * i] = v
    if method == 0x1814:
        batches += [((a & 0xFFFFFF), (a >> 24) + 1) for a in args]
    if method != 0x1808:
        continue
    if args[0]:
        prim, batches = args[0], []
        continue
    fmt, off = regs.get(0x1740, 0), regs.get(0x1680, 0)
    if prim != 8 or not batches or (fmt >> 8 & 0xFF, fmt >> 4 & 0xF, fmt & 0xF) != (16, 3, 3):
        continue
    base = (0x40000000 if off >> 31 else 0xC0000000) + (off & 0x7FFFFFFF)
    quads, lost = [], 0
    for first, count in batches:
        blob = read(base + first * 16, count * 16)
        if blob is None:
            lost += count // 4; continue
        for q in range(count // 4):
            quads.append([struct.unpack_from(">3e2x4B2e", blob, (q * 4 + k) * 16) for k in range(4)])
    blend = "add" if (regs.get(0x318, 0) & 0xFFFF) == 1 else "over"
    tex = "%08x" % regs.get(0x1A00, 0)
    if not quads:
        print(tex, blend, "0 quads, lost", lost); continue
    live = [q for q in quads if any(v[2] != 0 for v in q)]
    def size(q): return max(abs(q[0][0]-q[2][0]), abs(q[0][1]-q[2][1]))
    zs = [-sum(v[2] for v in q)/4 for q in live]
    al = [q[0][6] if False else q[0][5] for q in live]
    print(tex, blend, "quads", len(quads), "live", len(live), "lost", lost,
          "depth %.1f..%.1f" % (min(zs), max(zs)) if live else "", "size_max %.2f" % max(map(size, live)) if live else "",
          "rgba0", live[0][0][3:7] if live else "")
