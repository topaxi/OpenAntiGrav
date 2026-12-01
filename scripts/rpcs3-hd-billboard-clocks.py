#!/usr/bin/env python3
"""HD's billboard slot animation times against the scenery clock, on a live RPCS3.

    source data/scratch/<lane>/env.sh      # a `rpcs3-drive.py serve` with a race running 15 s or more
    OAG_RPCS3_ATTACH=1 uv run --with evdev python3 scripts/rpcs3-hd-billboard-clocks.py --log-dir DIR [--samples 5]

Prints each billboard slot's node time (slots 1 to 8), then samples slot 7's (the FX-350 card),
slot 8's (the start gantry), a scenery node's and the player's lap clock together. Reads only,
no pause and no GDB. Slot `k`'s struct is `P + 0x10 + (k - 1) * 0x100` with `P = u32(0x008b6f38)`,
its node is at `struct + 0xc`, and every `MeshImporter` under it keeps its time at `+0xc0`
(`docs/ghidra/functions/ps3-hdfury-eu/billboards.md`, "Every billboard slot but the gantry runs on
the scenery clock").
"""

import argparse
import importlib.util
import struct
import sys
import time
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, HERE / file)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


drive = load("rpcs3_drive", "rpcs3-drive.py")
import rpcs3_hd_field as field  # noqa: E402

BILLBOARD_SLOTS = 0x008B6F38


def importers(mem, root, depth=3, limit=400):
    """The `MeshImporter` objects a slot's container node points at, a few levels down."""
    seen, frontier, found = {root}, [(root, 0)], []
    while frontier and len(seen) < limit:
        node, level = frontier.pop(0)
        for word in struct.unpack(">64I", mem.rd(node, 256)):
            if not 0x30000000 <= word < 0x36000000 or word % 4 or word in seen:
                continue
            seen.add(word)
            vtable = mem.u32(word)
            if vtable == field.MESH_IMPORTER_VTABLE:
                found.append(word)
            if level + 1 < depth and 0x00860000 <= vtable < 0x00880000:
                frontier.append((word, level + 1))
    return found


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--samples", type=int, default=5)
    ap.add_argument("--interval", type=float, default=2.0)
    ap.add_argument("--image", default=str(HERE.parent / "data/images/hdfury-ps3-eu-dec.iso"))
    ap.add_argument("--log-dir", type=Path, required=True)
    args = ap.parse_args()
    with drive.Session(args.image, str(args.log_dir), attach=True) as session:
        mem = field.Mem(session.open_mem())
        table = mem.u32(BILLBOARD_SLOTS)
        slots = {}
        for slot in range(1, 9):
            root = mem.u32(table + 0x10 + (slot - 1) * 0x100 + 0xC)
            if root:
                slots[slot] = importers(mem, root)
        for slot, nodes in slots.items():
            times = sorted({round(mem.f32(a + field.TIME_OFFSET), 3) for a in nodes})
            print("slot %d: %d MeshImporter(s), time(s) %s" % (slot, len(nodes), times))
        billboard = {a for nodes in slots.values() for a in nodes}
        scan = [(a, t) for a, t, stamp in field.scenery_nodes(mem)
                if abs(t - stamp) < 1e-3 and t > field.GANTRY_WINDOW_END and a not in billboard]
        if not scan:
            sys.exit("no scenery node past %.1f s yet: run it later in the race" % field.GANTRY_WINDOW_END)
        mode = Counter(round(t, 2) for _, t in scan).most_common(1)[0][0]
        scenery = next(a for a, t in scan if round(t, 2) == mode)
        for _ in range(args.samples):
            player = next(r for r in field.field_rows(mem) if r["player"])
            seven = mem.f32(slots[7][0] + field.TIME_OFFSET)
            scene = mem.f32(scenery + field.TIME_OFFSET)
            print("lap %.3f  slot7 %.3f  slot8 %.3f  scenery %.3f  scenery-slot7 %.3f"
                  % (player["clock"], seven, mem.f32(slots[8][0] + field.TIME_OFFSET), scene, scene - seven))
            time.sleep(args.interval)


if __name__ == "__main__":
    main()
