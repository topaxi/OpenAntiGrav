#!/usr/bin/env python3
"""Read engine-parameter value entries (`ibl`, `probeOffsetAndDiffuse`, `Refbrightness`) out of a running Vita3K at the Empire Climb grid.

    export HOME=<scratch>/vhome SDL_AUDIODRIVER=dummy OAG_VITA3K_CACHE=<scratch>/vc OAG_VITA3K_CONFIG=<scratch>/vc/config.yml OAG_VITA3K_DISPLAY=<n>
    python3 scripts/vita-2048-param-probe.py --out <scratch>/probe --display <n>

Walks `vita-2048-pair.py`'s way to the grid (Empire Climb, node 190 25), stops the guest and scans its writable memory for the
address of each parameter's name string. The registrar `EngineParams_RegisterSlot` (`0x812f3f8c`) lays one 0x18-byte entry per
slot: name pointer at +8, the current value pointer at +0xc, element count at +0x10, size in words at +0x12, type at +0x14.
`EngineParams_SetSlot` (`0x812ee0c0`) copies a value into a frame arena and stores that pointer at +0xc, so an entry with a
non-zero +0xc names the live value; this prints it as halves and floats (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`,
"The race variants' light").

**The walk to the grid is the part that was run; the scan stage was not reached live** (the guest hung on the title or the Game
Mode grid on every boot of the lane that wrote it), so the entry layout above is read from the registrar and setter decompilations,
not from a dump. Needs numpy and a Vita3K that is this process's child.
"""

import argparse
import importlib.util
import json
import os
import signal
import struct
import sys
import time
from pathlib import Path
from types import SimpleNamespace

import numpy as np

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("vita_2048_pair", HERE / "vita-2048-pair.py")
pair = importlib.util.module_from_spec(spec)
sys.modules["vita_2048_pair"] = pair
spec.loader.exec_module(pair)

_hop = pair.hop_to_grid


def _hop_checked(s, hop):
    """A guest that froze on the Game Mode grid ignores the tile taps: stop at once so the caller can relaunch."""
    if pair.on_game_mode(s.shot("walk-after-tile.png")):
        sys.exit("HANG: still on the Game Mode grid after the tile taps")
    return _hop(s, hop)


pair.hop_to_grid = _hop_checked


def _heartbeat():
    start = time.monotonic()
    while True:
        time.sleep(40)
        print("heartbeat %.0f s" % (time.monotonic() - start), flush=True)


NAMES = {"ibl": 0x81508F48, "probeOffsetAndDiffuse": 0x815094E0, "Refbrightness": 0x81509508}


def scan(pid, words):
    mem = open("/proc/%d/mem" % pid, "rb", 0)
    hits = {n: [] for n in words}
    chunk = 1 << 26
    for line in open("/proc/%d/maps" % pid):
        span, perms = line.split()[:2]
        lo, hi = (int(v, 16) for v in span.split("-"))
        if not perms.startswith("rw") or not pair.HOST_WINDOW[0] <= lo < pair.HOST_WINDOW[1]:
            continue
        for start in range(lo, hi, chunk):
            try:
                mem.seek(start)
                data = mem.read(min(chunk, hi - start))
            except OSError:
                continue
            u = np.frombuffer(data[: len(data) // 4 * 4], dtype="<u4")
            for n, w in words.items():
                hits[n] += [start + int(i) * 4 for i in np.where(u == w)[0]]
    return hits


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--display", type=int, default=int(os.environ.get("OAG_VITA3K_DISPLAY", 0)) or None)
    ap.add_argument("--settle", type=float, default=3.0)
    args = ap.parse_args()
    out = args.out
    out.mkdir(parents=True, exist_ok=True)
    ns = SimpleNamespace(display=args.display, socket="wayland-oag%d" % args.display, patch_hull_shake=False, boot_timeout=150.0,
                         load_timeout=240.0, game_mode="single", rename_track=None, hop=[], node=(190, 25), node_recentred=None,
                         node_template=None, node_pick=0, load_wait=25.0, zone_capture=0.0, vita_pid=None)
    s = pair.Session(args.display, out / "frames")
    for name in ("shot", "tap", "key"):
        def beat(*a, _f=getattr(s, name), _n=name, **k):
            print("walk %s %s" % (_n, a[:1]), flush=True)
            return _f(*a, **k)
        setattr(s, name, beat)
    import threading
    threading.Thread(target=_heartbeat, daemon=True).start()
    try:
        pair.boot_and_walk(s, ns)
    except BaseException:
        if ns.vita_pid:
            os.kill(ns.vita_pid, signal.SIGKILL)
        raise
    pid = ns.vita_pid
    try:
        time.sleep(args.settle)
        s.shot("grid.png")
        os.kill(pid, signal.SIGSTOP)
        hits = scan(pid, NAMES)
        mem = open("/proc/%d/mem" % pid, "rb", 0)
        res = {}
        for name, found in hits.items():
            res[name] = []
            for host in found:
                mem.seek(host - 8)
                ent = mem.read(0x18)
                if len(ent) < 0x18:
                    continue
                ptr = struct.unpack_from("<I", ent, 0xC)[0]
                count, size, kind = struct.unpack_from("<HHH", ent, 0x10)
                rec = {"entry_host": hex(host - 8), "value_ptr": hex(ptr), "count": count, "size_words": size, "type": hex(kind)}
                if ptr and size:
                    mem.seek(pair.GUEST_BASE + ptr)
                    raw = mem.read(size * 4)
                    rec["f16"] = [float(x) for x in np.frombuffer(raw, dtype="<f2")]
                    rec["f32"] = [float(x) for x in np.frombuffer(raw[: len(raw) // 4 * 4], dtype="<f4")]
                res[name].append(rec)
                print(name, rec, flush=True)
        (out / "params.json").write_text(json.dumps(res, indent=1))
    finally:
        try:
            os.kill(pid, signal.SIGCONT)
        except OSError:
            pass
        os.kill(pid, signal.SIGKILL)


if __name__ == "__main__":
    main()
