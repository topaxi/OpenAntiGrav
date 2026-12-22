#!/usr/bin/env python3
"""Ask the running original which triangle a chosen segment hits.

    uv run --with websocket-client python3 scripts/psp-raycast-vectors.py --port P \\
        --vectors V.jsonl --out F.jsonl

Pulse PSP USA (UCUS-98712), any state with a race loaded. Stops at the next call of
`Collision_RaycastWorld` (0x08816ac0), then calls it once per line of `--vectors` by
rewinding `pc` with the segment's ends written over that call's own, and puts the
registers and the segment back before it resumes. Each input line carries `p0` and
`p1`; the output adds `tested`, one `[collider, triangle, plane distance or null]` per
candidate `Collision_RaycastMesh` tested in the order it tested them, `best` (the
distance to beat before each), `hit`, `point`, `normal` and `collider`. A box collider's
test is not listed. PPSSPP v1.20.4 fires only the last breakpoint armed, so there is one,
and the call returns to it too: the stack pointer tells the two apart.
`docs/ghidra/functions/psp-pulse-usa/collision.md`, "Equal distances".
"""

import argparse
import json
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ppsspp_debugger import Debugger  # noqa: E402

RAYCAST_WORLD = 0x08816AC0
TESTED = 0x088167B4  # Collision_SegmentTriangle has returned to Collision_RaycastMesh
RESULT_BYTES = 0x2C


def registers(dbg):
    out = {}
    for category in dbg.call("cpu.getAllRegs")["categories"]:
        out[category["id"]] = dict(zip(category["registerNames"], category["uintValues"]))
    return out


def set_registers(dbg, saved):
    for name, value in saved[0].items():
        if name not in ("zero", "pc"):
            dbg.call("cpu.setReg", name=name, value=value)


def ask(dbg, saved, ends):
    general = saved[0]
    for address, end in zip((general["a1"], general["a2"]), ends):
        dbg.write(address, struct.pack("<4f", *end, 1.0))
    dbg.write(general["a3"], bytes(RESULT_BYTES))
    set_registers(dbg, saved)
    dbg.call("cpu.setReg", name="ra", value=TESTED)
    dbg.call("cpu.setReg", name="pc", value=RAYCAST_WORLD)
    tested, best = [], []
    while True:
        # A round trip first, so a rebroadcast of the last stop is not taken for the next.
        dbg.call("cpu.status")
        dbg.pending = []
        dbg.call("cpu.resume")
        dbg.wait_for_break(TESTED)
        now = registers(dbg)[0]
        if now["sp"] == general["sp"]:
            break
        # s1 already points one entry below the list, whose base is 0x3c into it.
        triangle = struct.unpack("<H", dbg.read(now["s1"] + 0x3C, 2))[0]
        collider = dbg.read_u32(now["sp"] + 0xC4)
        distance = dbg.read_f32(now["sp"] + 0x88)
        tested.append([collider, triangle, distance if now["v0"] else None])
        best.append(dbg.read_f32(now["s2"]))
    hit = registers(dbg)[0]["v0"] & 0xFF
    raw = dbg.read(general["a3"], RESULT_BYTES)
    return {
        "tested": tested,
        "best": best,
        "hit": hit,
        "point": struct.unpack_from("<3f", raw, 0),
        "normal": struct.unpack_from("<3f", raw, 0x10),
        "collider": struct.unpack_from("<I", raw, 0x20)[0],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--vectors", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    vectors = [json.loads(line) for line in args.vectors.read_text().splitlines()]
    with Debugger(args.port) as dbg:
        dbg.brk()
        dbg.add_breakpoint(RAYCAST_WORLD)
        dbg.call("cpu.resume")
        dbg.wait_for_break(RAYCAST_WORLD)
        dbg.remove_breakpoint(RAYCAST_WORLD)
        saved = registers(dbg)
        general = saved[0]
        ends = [dbg.read(general[name], 16) for name in ("a1", "a2")]
        dbg.add_breakpoint(TESTED)
        try:
            with args.out.open("w") as out:
                for index, vector in enumerate(vectors):
                    answer = ask(dbg, saved, (vector["p0"], vector["p1"]))
                    out.write(json.dumps({**vector, "original": answer}) + "\n")
                    if index % 50 == 0:
                        print(f"{index + 1} of {len(vectors)}", flush=True)
        finally:
            dbg.remove_breakpoint(TESTED)
            for name, raw in zip(("a1", "a2"), ends):
                dbg.write(general[name], raw)
            set_registers(dbg, saved)
            dbg.call("cpu.setReg", name="pc", value=RAYCAST_WORLD)
            dbg.resume()


if __name__ == "__main__":
    main()
