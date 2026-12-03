#!/usr/bin/env python3
"""The shape of HD's particle quads per texture: long side, short side and their ratio in view units, and colour.

    scripts/hd-particle-geometry.py --gtf DIR [--textures textures.json] [--only NAME,...] [--per-frame] FILM...

`FILM` and `--gtf` are those of `hd-particle-uv.py` (a capture of `rpcs3-hd-particle-ring.py`). A view-space quad's
sides are world units, so they compare against ours whatever the camera. `v-long` counts quads whose long side
carries the texture's `v` axis, which a stretched bar does and a rolled square billboard does not; the particle
draws of a class 6 emitter are the stretched ones (`docs/ghidra/functions/ps3-hdfury-eu/engine-trail.md`,
"The class-6 draw law").
"""
import argparse
import collections
import importlib.util
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
_spec = importlib.util.spec_from_file_location("hd_particle_uv", HERE / "hd-particle-uv.py")
uv = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(uv)


def shape(quad):
    """`(long, short, long_runs_in_v)` of one quad, or `None` for a degenerate one."""
    sides = [math.dist(quad[k][:3], quad[(k + 1) % 4][:3]) for k in range(4)]
    a, b = (sides[0] + sides[2]) / 2, (sides[1] + sides[3]) / 2
    if min(a, b) <= 1e-4:
        return None
    long_edge = 0 if a >= b else 1
    p, q = quad[long_edge], quad[long_edge + 1]
    return max(a, b), min(a, b), abs(p[8] - q[8]) > abs(p[7] - q[7])


def quantiles(values):
    ordered = sorted(values)
    at = lambda f: ordered[min(int(f * len(ordered)), len(ordered) - 1)]  # noqa: E731
    return at(0.1), at(0.5), at(0.9)


def report(label, rows):
    longs, shorts = [r[0] for r in rows], [r[1] for r in rows]
    ratios = [r[0] / r[1] for r in rows]
    colour = tuple(sorted(r[3][i] for r in rows)[len(rows) // 2] for i in range(4))
    depth = sorted(r[4] for r in rows)[len(rows) // 2]
    print("%-52s n=%-5d long %.3f/%.3f/%.3f short %.3f/%.3f/%.3f ratio %.2f/%.2f/%.2f v-long %d%% rgba %s depth %.1f" % (
        label, len(rows), *quantiles(longs), *quantiles(shorts), *quantiles(ratios),
        100 * sum(r[2] for r in rows) // len(rows), colour, depth))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("films", nargs="+", type=Path)
    ap.add_argument("--gtf", required=True)
    ap.add_argument("--textures", type=Path, help="textures.json of another capture, for a film with no tex/")
    ap.add_argument("--only", help="comma separated texture names")
    ap.add_argument("--per-frame", action="store_true")
    args = ap.parse_args()
    wanted = set(args.only.split(",")) if args.only else None
    for film in args.films:
        table = uv.names(args.textures or film / "tex" / "textures.json", args.gtf)
        stems = sorted({p.name.split("-")[0] for p in (film / "ring").glob("*.bin")},
                       key=lambda s: (s != "pre", s))
        total = collections.defaultdict(list)
        for stem in stems:
            frame = collections.defaultdict(list)
            for offset, quad in uv.particle_quads(film, stem):
                name = table.get("%08x" % offset, "unmatched:%08x" % offset)
                got = shape(quad) if quad[0][6] else None
                if got is None or (wanted and name not in wanted):
                    continue
                depth = -sum(v[2] for v in quad) / 4
                frame[name].append((*got, tuple(quad[0][3:7]), depth))
            for name, rows in sorted(frame.items()):
                total[name] += rows
                if args.per_frame:
                    report("%s %s %s" % (film.name, stem, name), rows)
        for name, rows in sorted(total.items()):
            report("%s ALL %s" % (film.name, name), rows)


if __name__ == "__main__":
    main()
