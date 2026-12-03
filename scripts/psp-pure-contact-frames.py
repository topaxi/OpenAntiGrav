#!/usr/bin/env python3
"""Steer Pure's player craft into a wall on a running PPSSPP and photograph every update from the first contact spark.

The contact counterpart of `psp-pure-absorb-frames.py` (its window and crop helpers are reused): load a Time Trial state, hold
cross and the left stick at `--stick X`, and run to the first call of `ShipCollisionFx_Trigger` (`0x0888e340`, `f12` the
clamped intensity, `a1` the kind, `a2` the damaged flag, `docs/ghidra/functions/psp-pure-usa/rocket-and-collision-fx.md`): that
update is frame 0. A v1.20.4 debugger fires only the most recently added execution breakpoint, so the body's address is learned
first from one `Ship_UpdateCraft` stop (`0x0892d214`, `a1` the body) and the run then alternates: the trigger for frame 0, then
`Ship_UpdateCraft` for each of the `--frames` updates after it. Each frame is a 480x272 crop of the window at its native size,
taken with the CPU stopped (the picture on screen lags the stop by about two updates,
`docs/rendering/weapon-absorb-pairs.md`), with the body's basis rows, position and velocity (`psp-pure-pair.py`'s `read_pose`).

    source data/scratch/<lane>/pp/env.sh
    uv run --with websocket-client python3 scripts/psp-pure-contact-frames.py --port $OAG_PPSSPP_PORT \\
        --display $DISPLAY --state data/saves/pure-psp/<state>.ppst --home $PP_HOME --out data/scratch/<lane>/cap/contact --stick 1.0

`frames.jsonl` holds, per frame, its index (0 is the first trigger call), the update count, the pose and the speed; `trigger.json`
the first call's registers (with `--spawn`, the effect spawned: its name) (and what `--damaged` and `--intensity` wrote: the original's own call has `a2` 1 on a wall scrape, so the
no-damage spark is forced, a probe write, not a contact that was observed).
"""

import argparse
import base64
import importlib.util
import json
import math
import struct
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from ppsspp_debugger import Debugger  # noqa: E402

spec = importlib.util.spec_from_file_location("absorb_frames", HERE / "psp-pure-absorb-frames.py")
frames = importlib.util.module_from_spec(spec)
spec.loader.exec_module(frames)

SHIP_UPDATE_CRAFT = 0x0892D214
SHIP_COLLISION_FX_TRIGGER = 0x0888E340
#: `FUN_08871e1c`, the effect spawn (`a1` the effect name's address): what `ShipCollisionFx_Trigger` calls once its 0.8 s gate lets a spark through.
EFFECT_SPAWN = 0x08871E1C
BODY_VELOCITY = 0x180


def pose(dbg, body):
    """The body's basis rows, position and velocity (`psp-pure-pair.py`'s `read_pose`), and the speed."""
    rows = struct.unpack("<12f", dbg.read(body, 48))
    pos = struct.unpack("<3f", dbg.read(body + 0x30, 12))
    vel = struct.unpack("<3f", dbg.read(body + BODY_VELOCITY, 12))
    return {"right": rows[0:3], "up": rows[4:7], "fwd": rows[8:11], "pos": pos, "vel": vel,
            "speed": math.sqrt(sum(c * c for c in vel))}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--port", type=int, required=True)
    ap.add_argument("--display", required=True)
    ap.add_argument("--home", required=True)
    ap.add_argument("--state", required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--stick", type=float, default=1.0, help="left stick x while cross is held (-1 left, 1 right)")
    ap.add_argument("--frames", type=int, default=45, help="updates photographed after the first trigger call")
    ap.add_argument("--spawn", action="store_true",
                    help="frame 0 is the update the spark is spawned in (the effect spawn, `FUN_08871e1c`, named `WO_SHIP_COLL_SPARK_*`), not the first trigger call: "
                         "the trigger's own gate swallows the first calls of a slow scrape, so the first call is not always the spawn")
    ap.add_argument("--damaged", type=int, default=None, help="write this into the trigger's damaged argument (a2) at the first call: 0 spawns the no-damage spark")
    ap.add_argument("--intensity", type=float, default=None, help="write this into the trigger's intensity argument (f12) at the first call")
    ap.add_argument("--dump-at", default="", help="frame indices at which to ask for a GE dump (`gpu.record.dump`, census with psp-ge-dump.py); -1 is the control, taken at the first update, before any contact")
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    uv = ["uv", "run", "--with", "websocket-client", "python3"]
    dbg0 = Debugger(args.port)
    if dbg0.is_stepping():
        dbg0.call("cpu.resume")
        time.sleep(1.0)
    dbg0.close()
    frames.native_window()
    subprocess.run([*uv, str(HERE / "psp-state.py"), "--port", str(args.port), "--home", args.home, "load", "2",
                    "--file", args.state, "--serial", frames.SERIAL], check=True,
                   env={**__import__("os").environ, "DISPLAY": args.display})
    origin = frames.native_window()
    dbg = Debugger(args.port)
    log = []
    trigger = None
    dump_frames = [int(v) for v in args.dump_at.split(",") if v]
    replies = []
    receive = dbg._recv

    def spy():
        message = receive()
        if message and message.get("event") == "gpu.record.dump" and "uri" in message:
            replies.append(message)
        return message

    dbg._recv = spy
    asked = []

    def ask(index):
        if index in dump_frames:
            asked.append((index, dbg.send("gpu.record.dump")))

    def collect():
        while replies and asked:
            index, _ticket = asked.pop(0)
            _, b64 = replies.pop(0)["uri"].split(",", 1)
            (args.out / ("ge-f%02d.ppdmp" % index if index >= 0 else "ge-control.ppdmp")).write_bytes(base64.b64decode(b64))

    try:
        dbg.hold(cross=True)
        dbg.analog(args.stick, 0.0)
        for _ in dbg.each_hit(SHIP_UPDATE_CRAFT, 1, timeout=60.0):
            body = frames.a0(dbg, "a1")
            ask(-1)
        stops = EFFECT_SPAWN if args.spawn else SHIP_COLLISION_FX_TRIGGER
        for _ in dbg.each_hit(stops, 400 if args.spawn else 1, timeout=90.0):
            regs = {}
            floats = {}
            for c in dbg.call("cpu.getAllRegs")["categories"]:
                regs.update(zip(c["registerNames"], c["uintValues"]))
                floats.update(zip(c["registerNames"], c["floatValues"]))
            trigger = {"a0": regs["a0"], "a1": regs["a1"], "a2": regs["a2"], "f12": float(floats["f12"])}
            if args.spawn:
                name = dbg.read_cstring(regs["a1"], 40) if 0x08800000 <= regs["a1"] < 0x0A000000 else ""
                if not name.startswith("WO_SHIP_COLL_SPARK"):
                    continue
                trigger = {"spawned": name, "a1": regs["a1"]}
            if args.damaged is not None:
                dbg.call("cpu.setReg", name="a2", value=args.damaged)
                trigger["a2_written"] = args.damaged
            if args.intensity is not None:
                dbg.call("cpu.setReg", category=1, register=12, value=struct.unpack("<I", struct.pack("<f", args.intensity))[0])
                trigger["f12_written"] = args.intensity
            log.append({"frame": 0, "hit": 0, **pose(dbg, body)})
            frames.shot(args.display, origin, args.out / "f+00.png")
            ask(0)
            break
        for hit, _ in dbg.each_hit(SHIP_UPDATE_CRAFT, args.frames, timeout=60.0):
            index = hit + 1
            log.append({"frame": index, "hit": hit + 1, **pose(dbg, body)})
            frames.shot(args.display, origin, args.out / ("f+%02d.png" % index))
            ask(index)
            collect()
    finally:
        dbg.analog(0.0, 0.0)
        dbg.hold(cross=False)
        dbg.resume()
        dbg.close()
    (args.out / "frames.jsonl").write_text("".join(json.dumps(r) + "\n" for r in log))
    (args.out / "trigger.json").write_text(json.dumps(trigger))
    print("trigger %s, %d frames in %s" % (trigger, len(log), args.out), file=sys.stderr)


if __name__ == "__main__":
    main()
