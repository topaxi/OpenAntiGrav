#!/usr/bin/env python3
"""Which of HD 02.51's render passes run once per eye in stereo 3D.

Attaches to a live `rpcs3-drive.py serve` session (same XDG environment) that is
in a race with 3D on, and reads the RSX command stream while the emulator is
stopped by SIGSTOP. One eye's flush fills one of two ring buffers, entered from
the flip contexts at IO 0x11000 and 0x12000 and ended by the composite into the
1280x1470 buffer (viewport y 0 is the first eye, 750 the second).

    rpcs3-hd-stereo-passes.py snap OUT [--mono] [--count 2]
    rpcs3-hd-stereo-passes.py rate              # flip calls per display swap
    rpcs3-hd-stereo-passes.py eyes 0|1          # the two-eye byte 0x007a7c24
    rpcs3-hd-stereo-passes.py table DIR...      # offline, over `snap` output

Addresses are 02.51's (`docs/rendering/stereo.md`, "Which passes run per eye").
"""
import argparse
import collections
import glob
import importlib.util
import os
import random
import signal
import struct
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import rsx_fifo  # noqa: E402

GUEST = 0x300000000
IO = 0x40000000
RING = 0xA00000
STARTS = (0x11000, 0x12000)
EYE_BYTE = 0x007A7C24
GCM_DEVICE = 0x01369838


def drive():
    spec = importlib.util.spec_from_file_location("rpcs3_drive", os.path.join(HERE, "rpcs3-drive.py"))
    module = importlib.util.module_from_spec(spec)
    sys.modules["rpcs3_drive"] = module
    spec.loader.exec_module(module)
    return module


def live():
    module = drive()
    info = module.live_session()
    if not info:
        raise SystemExit("no live `rpcs3-drive.py serve` session in this environment")
    return info, module.RemoteMem(info["socket"])


def read(mem, address, size):
    mem.seek(GUEST + address)
    return mem.read(size)


def draws(path, start):
    """Every BEGIN_END pair reached from `start`, with the registers it was issued under."""
    mem = rsx_fifo.Mem.load([path])
    regs, constants, out, count = {}, {}, [], 0
    for pos, meth, noinc, args in rsx_fifo.Walk(mem).run(start):
        if (mem.word(pos) >> 13) & 7:
            continue
        if meth == 0x1EFC and len(args) >= 5:
            for k in range((len(args) - 1) // 4):
                constants[args[0] + k] = args[1 + 4 * k: 5 + 4 * k]
        if meth in (0x1EFC, 0x0B80):
            continue
        for i, value in enumerate(args):
            regs[meth if noinc else meth + 4 * i] = value
        if meth in (0x1814, 0x1824):
            count += sum((a >> 24) + 1 for a in args)
        if meth == 0x1808:
            if args[0]:
                count = 0
            else:
                draw = dict(regs)
                draw["c"] = dict(constants)
                draw["cnt"] = count
                out.append(draw)
    return out


def is_composite(d):
    return d.get(0x208) == 0x148 and d.get(0x200, 0) >> 16 == 1280 and d.get(0x204, 0) >> 16 == 1470


def one_eye(path, start):
    """The draws of one eye's frame and its composite's viewport y, or None."""
    ds = draws(path, start)
    ends = [i for i, d in enumerate(ds) if is_composite(d)]
    # A frame starts with the card passes; a stream that does not is a buffer
    # caught half overwritten.
    if not ends or group(ds[0]) != "512x256 cards":
        return None
    return ds[: ends[-1] + 1], ds[ends[0]].get(0x0A04, 0) & 0xFFFF


def group(d):
    colour, surface, width = d.get(0x210, 0), d.get(0x208, 0), d.get(0x200, 0) >> 16
    if is_composite(d):
        return "composite and HUD, 1280x1470"
    if surface == 0x128:
        return "ship depth maps"
    if surface == 0x149:
        return "ship sun occlusion maps"
    if surface == 0x123:
        return "planar reflection 640x360" if width == 640 else "512x256 cards"
    if colour == 0x1E00000:
        return "stencil volume draws"
    if surface == 0x3148:
        return "scene 1280x720, other draws"
    return "post %dx%d" % (width, d.get(0x204, 0) >> 16)


def snap(args):
    info, mem = live()
    pid = info["emulator_pid"]
    os.makedirs(args.out, exist_ok=True)
    got = collections.Counter()
    for i in range(args.tries):
        path = os.path.join(args.out, "s%02d-%08x.bin" % (i, IO))
        os.kill(pid, signal.SIGSTOP)
        try:
            blob = b"".join(read(mem, IO + o, 0x200000) for o in range(0, RING, 0x200000))
        finally:
            os.kill(pid, signal.SIGCONT)
        with open(path, "wb") as handle:
            handle.write(blob)
        keep = False
        for start in STARTS:
            eye = one_eye(path, start)
            # 3D: one kept frame per composite position; --mono: per ring buffer.
            key = None if not eye else (start if args.mono else eye[1])
            if eye and got[key] < args.count:
                got[key] += 1
                keep = True
                print("%s entry %05x draws %d composite y %d" % (path, start, len(eye[0]), eye[1]), flush=True)
        if not keep:
            os.unlink(path)
        if len(got) == 2 and min(got.values()) >= args.count:
            return 0
        time.sleep(random.random() * 0.4)
    print("incomplete: %s" % dict(got))
    return 1


def rate(args):
    _, mem = live()

    def counters():
        return (struct.unpack(">I", read(mem, GCM_DEVICE + 0x98, 4))[0],
                struct.unpack(">Q", read(mem, GCM_DEVICE + 0xA8, 8))[0])

    before = counters()
    time.sleep(args.seconds)
    after = counters()
    flips, swaps = after[0] - before[0], after[1] - before[1]
    print("eye byte %d, flip calls %d, swaps %d, ratio %.3f"
          % (read(mem, EYE_BYTE, 1)[0], flips, swaps, flips / max(1, swaps)))
    return 0


def eyes(args):
    _, mem = live()
    mem.seek(GUEST + EYE_BYTE)
    mem.write(bytes([args.value]))
    print("eye byte", read(mem, EYE_BYTE, 1)[0])
    return 0


def camera(d):
    return tuple(tuple(d["c"].get(k, ())) for k in (256, 257, 258, 259))


def history_reads(ds):
    """Render targets sampled before this stream wrote them: an earlier flush's picture."""
    targets = {d.get(0x210) for d in ds} | {0x29F0000, 0x2A30000}
    written, out = set(), collections.Counter()
    for d in ds:
        for unit in range(16):
            base = 0x1A00 + 0x20 * unit
            if d.get(base + 0xC, 0) & 0x80000000 and d.get(base) in targets and d.get(base) not in written:
                out["%07x" % d.get(base)] += 1
        written.add(d.get(0x210))
    return dict(out)


def table(args):
    columns = []
    for directory in args.dirs:
        for path in sorted(glob.glob(os.path.join(directory, "*.bin"))):
            for start in STARTS:
                eye = one_eye(path, start)
                if eye:
                    label = "%s/%s y%d" % (os.path.basename(directory.rstrip("/")),
                                           os.path.basename(path)[:3], eye[1])
                    columns.append((label, eye[0]))
    names = []
    for _, ds in columns:
        names.extend(k for k in (group(d) for d in ds) if k not in names)
    print("draws (distinct colour and depth targets)")
    print("%-32s" % "pass" + "".join("%18s" % label for label, _ in columns))
    for name in names:
        row = "%-32s" % name
        for _, ds in columns:
            inside = [d for d in ds if group(d) == name]
            row += "%18s" % ("%d (%d)" % (len(inside), len({(d.get(0x210), d.get(0x214)) for d in inside})))
        print(row)
    print("%-32s" % "total" + "".join("%18d" % len(ds) for _, ds in columns))
    for label, ds in columns:
        print("%s: history reads %s" % (label, history_reads(ds)))
    for i, (label_a, a) in enumerate(columns):
        for label_b, b in columns[i + 1:]:
            if label_a.split("/")[0] != label_b.split("/")[0] or label_a.split()[1] == label_b.split()[1]:
                continue
            print("vertex constants c[256..259], distinct blocks %s / %s / common" % (label_a, label_b))
            for name in names:
                sa = {camera(d) for d in a if group(d) == name}
                sb = {camera(d) for d in b if group(d) == name}
                print("    %-32s %3d %3d %3d" % (name, len(sa), len(sb), len(sa & sb)))
            break
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("snap")
    p.add_argument("out")
    p.add_argument("--mono", action="store_true", help="the eye byte is 0: keep frames of each ring buffer")
    p.add_argument("--count", type=int, default=2)
    p.add_argument("--tries", type=int, default=100)
    p.set_defaults(run=snap)
    p = sub.add_parser("rate")
    p.add_argument("--seconds", type=float, default=10.0)
    p.set_defaults(run=rate)
    p = sub.add_parser("eyes")
    p.add_argument("value", type=int, choices=(0, 1))
    p.set_defaults(run=eyes)
    p = sub.add_parser("table")
    p.add_argument("dirs", nargs="+")
    p.set_defaults(run=table)
    args = parser.parse_args()
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main())
