#!/usr/bin/env python3
"""Drop the player's craft from a height and log one stream of the original's collision-fx chain.

The PPSSPP v1.20.4 debugger fires only the newest execution breakpoint, so one run logs one stream; a state
loaded the same way replays bit-identically, so the three streams of one drop line up by tick:

    --bp ship     `Ship_UpdateCraft` (0x08849618): body pose, velocity, speed, the contact ring's length (body+0x370)
    --bp record   the friction read in `Ship_DispatchCollisionFx` (0x0883df38): every contact record the ring loop
                  walks (`s1`, `body + 0x170 + n*0x40`): point, normal, friction (`+0x30`), impulse, owners
    --bp contact  `Body_RecordContact` (0x0884dbf4), the player's body only: every contact the solver resolved, before the
                  ring's cap and before the dispatch's gates: point, normal, depth, friction (`contact+0x34`), `p` (`f12`)
    --bp addcontact  the tail of `Collision_AddContact` (0x08816a14), every new contact in the world: `s0` the contact,
                  `s2` the mesh collider (`+0x60` owner, `+0x64` friction, `+0x6c` surface type: 0 Wall? read, see the doc), `s3` the box
    --bp trigger  `ShipCollisionFx_Trigger` (0x089246b4): `a0` instance, `a1` kind, `a2` damaged, `f12` intensity,
                  the instance's gate (`a0+100`) against the world clock, the caller `ra`, the record in `s1`

    source env.sh; DISPLAY=$DISPLAY uv run --with websocket-client python3 scripts/psp-floor-landing-log.py \\
        --port 45094 --bp trigger --height 30 --speed 60 --hits 400 --out drop.jsonl

Start with a race state loaded and stopped at `Ship_UpdateCraft` (`psp-state.py load N --stop-at 0x08849618`). The
craft is placed `--height` units above its own pose along its up row, with `--speed` along its forward row, then
the CPU runs on. Raw logs are derived game data: keep them under `data/`.
"""

import argparse
import json
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ppsspp_debugger import Debugger

SHIP_UPDATE_CRAFT = 0x08849618
RECORD_READ = 0x0883DF38
FX_TRIGGER = 0x089246B4
RECORD_CONTACT = 0x0884DBF4
ADD_CONTACT = 0x08816A14
ADD_ENTRY = 0x08816864
BODY_POINTER = 0x1CC
G_INGAME = 0x08AB0818
CLOCK = 0x08B344B0
BPS = {"ship": SHIP_UPDATE_CRAFT, "record": RECORD_READ, "trigger": FX_TRIGGER, "contact": RECORD_CONTACT, "addcontact": ADD_CONTACT, "addentry": ADD_ENTRY}


def regs(dbg):
    all_regs = dbg.call("cpu.getAllRegs")["categories"]
    gpr = next(c for c in all_regs if c["name"] == "GPR")
    fpu = next(c for c in all_regs if c["name"] == "FPU")
    g = dict(zip(gpr["registerNames"], gpr["uintValues"]))
    f12 = struct.unpack("<f", struct.pack("<I", dict(zip(fpu["registerNames"], fpu["uintValues"]))["f12"]))[0]
    return g, f12


def ram(a):
    return 0x08800000 <= a < 0x0A000000


def f3(raw, at):
    return [round(v, 5) for v in struct.unpack_from("<3f", raw, at)]


def run(args):
    dbg = Debugger(args.port)
    g, _ = regs(dbg)
    craft = g["a0"]
    body = dbg.read_u32(craft + BODY_POINTER)
    raw = dbg.read(body, 0x400)
    row1, row2, pos = (struct.unpack_from("<3f", raw, o) for o in (0x10, 0x20, 0x30))
    new_pos = tuple(p + u * args.height for p, u in zip(pos, row1))
    if args.pose:
        pose = json.loads(args.pose)
        up, fwd = pose["up"], pose["fwd"]
        right = [fwd[1] * up[2] - fwd[2] * up[1], fwd[2] * up[0] - fwd[0] * up[2], fwd[0] * up[1] - fwd[1] * up[0]]
        left = [-c for c in right]
        for at, row in ((0x00, left), (0x10, up), (0x20, fwd)):
            dbg.write(body + at, struct.pack("<3f", *row))
        for slot in range(3):
            dbg.write(body + 0xC0 + 0x10 * slot, struct.pack("<3f", left[slot], up[slot], fwd[slot]))
        dbg.write(body + 0x30, struct.pack("<3f", *pose["pos"]))
        dbg.write(body + 0x140, struct.pack("<3f", *pose["vel"]))
        dbg.write(body + 0x150, struct.pack("<3f", 0, 0, 0))
        dbg.write(body + 0x160, struct.pack("<3f", 0, 0, 0))
    elif not args.no_place:
        dbg.write(body + 0x30, struct.pack("<3f", *new_pos))
        dbg.write(body + 0x140, struct.pack("<3f", *(c * args.speed for c in row2)))
        dbg.write(body + 0x150, struct.pack("<3f", 0, 0, 0))
        dbg.write(body + 0x160, struct.pack("<3f", 0, 0, 0))
    if args.throttle:
        dbg.hold(cross=True)
    print("craft %#x body %#x placed %s -> %s" % (craft, body, pos, new_pos), file=sys.stderr)
    out = args.out.open("w")
    address = BPS[args.bp]
    import subprocess
    import time
    spawn_row = None
    shot_pose = None
    shot_clock = None
    n = 0
    start = dbg.read_f32(CLOCK)
    cond = "a0 == 0x%x" % body if args.bp == "contact" else None
    try:
        for _, _ in dbg.each_hit(address, args.hits, timeout=args.wait, condition=cond):
            g, f12 = regs(dbg)
            if dbg.read_f32(CLOCK) > start + args.seconds:
                break
            b = dbg.read(body, 0x400)
            row = {"cycles": dbg.call("cpu.status")["ticks"], "clock": dbg.read_f32(CLOCK),
                   "pos": f3(b, 0x30), "vel": f3(b, 0x140), "speed": round(struct.unpack_from("<f", b, 0x398)[0], 4),
                   "nring": struct.unpack_from("<I", b, 0x370)[0]}
            rec = dbg.read(g["s1"], 0x40) if args.bp != "ship" and ram(g["s1"]) else b""
            if rec:
                row["rec"] = {"addr": g["s1"], "point": f3(rec, 0x10), "impulse": f3(rec, 0x20),
                              "friction": round(struct.unpack_from("<f", rec, 0x30)[0], 6),
                              "proxy": hex(struct.unpack_from("<I", rec, 0x34)[0])}
            if args.bp == "contact":
                c = dbg.read(g["a1"], 0x40)
                row["contact"] = {"point": f3(c, 0), "normal": f3(c, 0x10), "depth": round(struct.unpack_from("<f", c, 0x30)[0], 5),
                                  "friction": round(struct.unpack_from("<f", c, 0x34)[0], 5), "p": round(f12, 5),
                                  "words": [hex(v) for v in struct.unpack_from("<4I", c, 0x20)]}
            if args.bp == "addentry":
                row["args"] = {r: hex(g[r]) for r in ("a0", "a1", "a2", "a3", "t0", "t1", "ra")}
                row["peek"] = {r: [hex(v) for v in struct.unpack_from("<4I", dbg.read(g[r] + 0x60, 0x10))]
                               for r in ("a0", "a1", "a2", "a3") if ram(g[r])}
            if args.bp == "trigger":
                now = dbg.read_f32(dbg.read_u32(G_INGAME) + 0x40)
                gate = dbg.read_f32(g["a0"] + 100) if ram(g["a0"]) else None
                row.update({"a0": g["a0"], "kind": g["a1"], "damaged": g["a2"], "f12": round(f12, 5),
                            "ra": hex(g["ra"]), "gate": gate, "now": now,
                            "spawns": None if gate is None else bool(g["a1"] > 1 or gate <= now)})
            out.write(json.dumps(row, separators=(",", ":")) + "\n")
            n += 1
            if args.shot:
                row["rows"] = {"left": f3(b, 0x00), "up": f3(b, 0x10), "fwd": f3(b, 0x20)}
                row["a0"] = g["a0"]
            if args.shot and row.get("damaged") == 0 and row.get("spawns"):
                spawn_row = row
                if args.shot_wait <= 0:
                    subprocess.run(["import", "-window", "root", str(args.shot)], check=True)
                    shot_clock = dbg.read_f32(CLOCK)
                    args.shot = None
                break
            if n % 50 == 0:
                out.flush()
                print("hit %d clock %.3f pos %s vel %s" % (n, row["clock"], row["pos"], row["vel"]), file=sys.stderr, flush=True)
    except TimeoutError:
        print("no further hit within --wait: the stream ended", file=sys.stderr)
    out.close()
    dbg.resume()
    if args.shot:
        time.sleep(args.shot_wait)
        dbg.brk()
        subprocess.run(["import", "-window", "root", str(args.shot)], check=True)
        shot_clock = dbg.read_f32(CLOCK)
        sb = dbg.read(body, 0x400)
        shot_pose = {"left": f3(sb, 0), "up": f3(sb, 0x10), "fwd": f3(sb, 0x20), "pos": f3(sb, 0x30), "vel": f3(sb, 0x140)}
        dbg.resume()
    if spawn_row is not None:
        spawn_row["shot_clock"] = shot_clock
        spawn_row["shot_pose"] = shot_pose
        args.out.with_suffix(".spawn.json").write_text(json.dumps(spawn_row))
    print("wrote %s: %d rows" % (args.out, n))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--port", type=int, required=True)
    ap.add_argument("--bp", choices=sorted(BPS), required=True)
    ap.add_argument("--height", type=float, default=30.0)
    ap.add_argument("--speed", type=float, default=0.0)
    ap.add_argument("--hits", type=int, default=400)
    ap.add_argument("--pose", help='JSON {"pos","up","fwd","vel"}: place the craft exactly (a pose our physics reported)')
    ap.add_argument("--shot", type=Path, help="after the first spawning a2==0 call, run on --shot-wait wall seconds, stop, and save the display here")
    ap.add_argument("--shot-wait", type=float, default=0.12)
    ap.add_argument("--no-place", action="store_true", help="a control: leave the craft where the state put it")
    ap.add_argument("--throttle", action="store_true", help="hold the throttle (cross) for the whole run")
    ap.add_argument("--wait", type=float, default=15.0, help="wall seconds to wait for one hit")
    ap.add_argument("--seconds", type=float, default=4.0, help="stop this many race-clock seconds after the load")
    ap.add_argument("--out", type=Path, required=True)
    run(ap.parse_args())


if __name__ == "__main__":
    main()
