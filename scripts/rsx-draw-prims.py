#!/usr/bin/env python3
"""A dumped frame's draws with the method, primitive and element count each really issued.

    python3 scripts/rsx-draw-prims.py <film-dir> <stem> [FIRST LAST]

`<film-dir>/ring/<stem>-4*.bin` are the spans `rpcs3-hd-contact-film.py` (or `rpcs3_draw_hook.py`) writes. One line per
draw: its number, `(method, primitive, count)`, the render target, fragment program, blend, depth test and mask, viewport,
colour mask and bound textures. `scripts/rsx-draw-list.py` prints the same state but its `idx` column is the last indexed
call's count carried forward, so a non-indexed draw after a 954-index draw reads `idx954`; this reads the count off the
draw's own `0x1814` (arrays) or `0x1824` (indexed) call. Primitive 5 is TRIANGLES, 6 TRIANGLE_STRIP, 7 TRIANGLE_FAN, 8 QUADS.
"""
import glob
import importlib.util
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import rsx_fifo  # noqa: E402

spec = importlib.util.spec_from_file_location("rsx_draw_list", os.path.join(HERE, "rsx-draw-list.py"))
draw_list = importlib.util.module_from_spec(spec)
spec.loader.exec_module(draw_list)


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    film, stem = sys.argv[1], sys.argv[2]
    lo = int(sys.argv[3]) if len(sys.argv) > 3 else 0
    hi = int(sys.argv[4]) if len(sys.argv) > 4 else 10 ** 9
    draws, _events = draw_list.draws(film + "/ring", stem)
    walk = rsx_fifo.Walk(rsx_fifo.Mem.load(sorted(glob.glob("%s/ring/%s-4*.bin" % (film, stem)))))
    prim, n, info = 0, 0, {}
    for pos, method, noninc, args in walk.run(0x1000):
        if (walk.mem.word(pos) >> 13) & 7 or method in (0x1EFC, 0xB80):
            continue
        if method == 0x1808 and args[0]:
            prim = args[0]
        if method in (0x1814, 0x1824):
            info[n] = (hex(method), prim, sum(((a >> 24) & 0xFF) + 1 for a in args))
            n += 1
    for d in draws:
        k = d["n"]
        if not lo <= k <= hi:
            continue
        tex = ["%08x" % d.get(0x1A00 + 0x20 * u, 0) for u in range(4) if d.get(0x1A00 + 0x20 * u + 0xC, 0) & 0x80000000]
        print("%d %s tgt %08x fp %08x bl %d %x/%x dep %d/%d vp %08x cm %08x tex %s" % (
            k, info.get(k), d.get(0x210, 0), d.get(0x8E4, 0), d.get(0x310, 0) & 1, d.get(0x314, 0), d.get(0x318, 0),
            d.get(0xA74, 0) & 1, d.get(0xA70, 0) & 1, d.get(0xA00, 0), d.get(0x324, 0), ",".join(tex)))


if __name__ == "__main__":
    main()
