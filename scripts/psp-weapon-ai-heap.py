#!/usr/bin/env python3
"""Pulse PSP: the weapon AI's two never-written heap words, per opponent, live.

`docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`, "The two heap words, traced to
their bytes". Three subcommands against a private PPSSPP (`scripts/ppsspp-start.sh`):

    arm    before the race loads (a cold boot, then `psp-drive.py menu --single-race`):
           a logging, non-halting breakpoint on `AiManager_AddWeaponAi`'s return
           (`0x08834d8c`, `v0` the new object), and with `--range ADDR SIZE` a logging
           write watch over the heap range the objects will land in. PPSSPP's stdout
           (`ppsspp.log`) then carries `WAI_NEW obj=...` per object and every write.
    read   with the race up: each object's owner racer, `+0x44`, `+0x4c`, heap header.
    watch  logged read+write watches on every object's `+0x44`/`+0x4c` plus a control
           word, run SECONDS, print the hit counts and the words before and after.

    uv run --with websocket-client python3 scripts/psp-weapon-ai-heap.py --port 8091 read
"""

import argparse
import json
import struct
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ppsspp_debugger import Debugger  # noqa: E402

G_AI_MANAGER = 0x08B34358
G_RACE_MANAGER = 0x08B317B4
MANAGER_COUNT = 0x74
MANAGER_OBJECTS = 0x78
RACE_MANAGER_CRAFTS = 0x78
ALLOC_RETURN = 0x08834D8C
WORDS = (0x44, 0x4C)


def objects(d):
    mgr = d.read_u32(G_AI_MANAGER)
    return [d.read_u32(mgr + MANAGER_OBJECTS + 4 * i) for i in range(d.read_u32(mgr + MANAGER_COUNT))]


def arm(d, args):
    d.brk()
    d.call(
        "cpu.breakpoint.add",
        address=ALLOC_RETURN,
        enabled=False,
        log=True,
        logFormat="WAI_NEW obj={v0} mgr={s2}",
    )
    if args.range:
        address, size = (int(v, 0) for v in args.range)
        d.call(
            "memory.breakpoint.add",
            address=address,
            size=size,
            enabled=False,
            log=True,
            read=False,
            write=True,
            change=False,
        )
    d.resume()
    print("armed")


def read(d, _args):
    d.brk()
    racers = [d.read_u32(d.read_u32(G_RACE_MANAGER) + RACE_MANAGER_CRAFTS + 4 * i) for i in range(8)]
    rows = []
    for index, obj in enumerate(objects(d)):
        owner = d.read_u32(obj)
        rows.append(
            {
                "index": index,
                "object": hex(obj),
                "racer": racers.index(owner) if owner in racers else None,
                "w44": hex(d.read_u32(obj + 0x44)),
                "w4c": hex(d.read_u32(obj + 0x4C)),
                "header": [hex(v) for v in struct.unpack("<4I", d.read(obj - 0x10, 0x10))],
            }
        )
    print(json.dumps(rows, indent=1))


def watch(d, args):
    d.brk()
    objs = objects(d)
    words = lambda: {hex(o): [hex(d.read_u32(o + w)) for w in WORDS] for o in objs}  # noqa: E731
    before = words()
    armed = [o + w for o in objs for w in WORDS] + [args.control]
    for address in armed:
        if not 0x08800000 <= address < 0x0A000000:
            raise SystemExit("watch address %#x is outside PSP RAM" % address)
        d.call(
            "memory.breakpoint.add",
            address=address,
            size=4,
            enabled=False,
            log=True,
            read=True,
            write=True,
            change=False,
        )
    d.resume()
    time.sleep(args.seconds)
    d.brk()
    hits = {hex(b["address"]): b.get("hits") for b in d.call("memory.breakpoint.list")["breakpoints"]}
    after = words()
    for address in armed:
        d.call("memory.breakpoint.remove", address=address, size=4)
    d.resume()
    print(json.dumps({"before": before, "after": after, "hits": hits}, indent=1))


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--port", type=int, default=47810)
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("arm")
    p.add_argument("--range", nargs=2, metavar=("ADDR", "SIZE"))
    p.set_defaults(run=arm)
    sub.add_parser("read").set_defaults(run=read)
    p = sub.add_parser("watch")
    p.add_argument("seconds", type=float)
    p.add_argument("control", type=lambda v: int(v, 0), help="a word written every frame, e.g. craft+0x2ec")
    p.set_defaults(run=watch)
    args = parser.parse_args()
    d = Debugger(args.port, connect_timeout=60)
    try:
        args.run(d, args)
    finally:
        d.close()


if __name__ == "__main__":
    main()
