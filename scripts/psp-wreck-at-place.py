#!/usr/bin/env python3
"""Fly the original's Autopilot to a place and wreck the player there; log the destroy camera.

Needs a PPSSPP with a debugger port, a race loaded at the grid (a save state) and the player's
craft under the accelerator. `--target X,Y,Z` is the place; the wreck is made at the closest
approach within `--radius`. `log.json` carries the path (with `craft+0xc3c` and the camera's
station per frame), the authored stations and the camera fields after the wreck, and `kNNN.png`
are frames after it. `--watch` logs the first writes to `craft+0xc3c` instead; `--camwatch` logs
the first write to the camera's station 100 frames after the wreck
(`docs/ghidra/functions/psp-pulse-usa/camera.md`, "The craft's latched station").

    DISPLAY=127.0.0.1:94 uv run --with websocket-client python3 scripts/psp-wreck-at-place.py \\
        --port 49001 --display 127.0.0.1:94 --out data/scratch/<lane>/run

Raw captures are derived game data: write them under `data/`, never commit them.
"""
import argparse
import importlib.util
import json
import struct
import sys
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS))
from ppsspp_debugger import Debugger  # noqa: E402


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, SCRIPTS / file)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


wreck = load("wreck", "psp-wreck-capture.py")
post = load("post", "psp-postrace.py")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, required=True)
    ap.add_argument("--display", required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--target", default="26,-51.1,129.5", help="X,Y,Z to wreck at")
    ap.add_argument("--arm-after", type=int, default=30)
    ap.add_argument("--radius", type=float, default=14.0)
    ap.add_argument("--shots", default="0,10,25,40,60,90,115")
    ap.add_argument("--watch", action="store_true")
    ap.add_argument("--camwatch", action="store_true")
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    target = [float(v) for v in args.target.split(",")]
    shots = {int(v) for v in args.shots.split(",")}
    dbg = Debugger(args.port)
    log = {"target": target, "path": [], "frames": []}
    try:
        dbg.resume()
        dbg.hold(cross=True)
        go = None
        frame = 0
        for _, _ in post.hits(dbg, post.WEAPONS_DISPATCH_FIRE, 3000, timeout=60.0):
            manager = dbg.read_u32(post.RACE_MANAGER)
            if not post.ram(manager):
                continue
            player = dbg.read_u32(manager + post.PLAYER_OFFSET)
            if not post.ram(player):
                continue
            craft = dbg.read_u32(player + post.ENTITY_CRAFT)
            record = dbg.read_u32(player + post.ENTITY_RECORD)
            if not (post.ram(craft) and post.ram(record)):
                continue
            if go is None and post.f32s(dbg, craft + 0x2B8, 1)[0] > 0.0:
                go = frame
                print("GO", go, file=sys.stderr)
            if go is not None and frame - go >= args.arm_after:
                dbg.write_u32(record + post.HELD_WORD, 0xFFFFFFFF)
                dbg.write_u32(record + post.FIRE_WORD, dbg.read_u32(record + post.FIRE_WORD) | post.AUTOPILOT_BIT)
                print("autopilot bit at", frame, file=sys.stderr)
                break
            frame += 1
            if frame > 1500:
                raise SystemExit("no GO")
        for _, _ in post.hits(dbg, post.WEAPONS_DISPATCH_FIRE, 3, timeout=30.0):
            pass
        dbg.brk()
        dbg.write(record + post.AUTO_TIMER, struct.pack("<f", 1.0e9))

        entity = wreck.pick_entity(dbg, argparse.Namespace(nearest=False, slot=-1))
        craft = dbg.read_u32(entity + 0x94)
        print("entity %#x" % entity, file=sys.stderr)
        if args.watch:
            dbg.call("memory.breakpoint.add", address=entity + 0xC3C, size=4, write=True, read=False, enabled=True, log=False)
            seen = []
            while len(seen) < 6:
                dbg.pending = []
                dbg.call("cpu.resume")
                while True:
                    m = dbg._recv()
                    if m and m.get("event") == "cpu.stepping" and m.get("pc") is not None and m.get("reason", "").startswith("memory"):
                        break
                    if m and m.get("event") == "cpu.stepping":
                        print("step", m, file=sys.stderr)
                        break
                r = wreck.regs(dbg)
                seen.append({"pc": r["pc"], "ra": r["ra"], "val": dbg.read_u32(entity + 0xC3C), "regs": {k: r[k] for k in ("a0","a1","a2","a3","v0","v1","s0","s1","s2")}, "pos": wreck.position(dbg, entity)})
                print(hex(r["pc"]), hex(r["ra"]), hex(seen[-1]["val"]), file=sys.stderr)
            dbg.call("memory.breakpoint.remove", address=entity + 0xC3C, size=4)
            log["writes"] = seen
            dbg.resume()
            return
        injected = None
        n = 0
        for _ in dbg.each_hit(wreck.SHIP_UPDATE_CRAFT, 100000, timeout=60.0):
            if wreck.regs(dbg)["a0"] != craft:
                continue
            pos = wreck.position(dbg, entity)
            dist = sum((pos[k] - target[k]) ** 2 for k in range(3)) ** 0.5
            if injected is None:
                log["path"].append({"n": n, "pos": pos, "dist": dist, "c3c": dbg.read_u32(entity + 0xC3C), "cam_station": dbg.read_u32(dbg.read_u32(wreck.CAMERA_OBJECT) + 0x1D4)})
                if n % 100 == 0:
                    print("frame", n, [round(v, 1) for v in pos], round(dist, 1), file=sys.stderr)
                if dist < args.radius and n > 60 and len(log["path"]) > 1 and dist >= log["path"][-2]["dist"]:
                    log["nodes"] = wreck.camera_nodes(dbg)
                    log["inject_pos"] = pos
                    log["inject_dist"] = dist
                    log["inject_c3c"] = dbg.read_u32(entity + 0xC3C)
                    wreck.inject(dbg, entity, 4)
                    injected = n
                    print("injected at", n, pos, dist, file=sys.stderr)
                if n > 3000:
                    raise SystemExit("never reached the place")
            if injected is not None:
                k = n - injected
                row = {"c3c": dbg.read_u32(entity + 0xC3C), "station": dbg.read_u32(dbg.read_u32(wreck.CAMERA_OBJECT) + 0x1D4), "since": k, "pos": pos, "state": dbg.read_u32(entity + 0x8C),
                       "camera": wreck.camera_row(dbg)}
                if k in shots:
                    row["shot"] = "k%03d.png" % k
                    wreck.pair.shoot(args.display, args.out / row["shot"])
                log["frames"].append(row)
                if args.camwatch and k == 100:
                    cam = dbg.read_u32(wreck.CAMERA_OBJECT)
                    dbg.call("memory.breakpoint.add", address=cam + 0x1D4, size=4, write=True, read=False, enabled=True, log=False)
                    hits = []
                    while len(hits) < 1:
                        dbg.pending = []
                        dbg.call("cpu.resume")
                        while True:
                            m = dbg._recv()
                            if m and m.get("event") == "cpu.stepping":
                                break
                        r = wreck.regs(dbg)
                        if r["pc"] == wreck.SHIP_UPDATE_CRAFT:
                            continue
                        hits.append({"pc": hex(r["pc"]), "ra": hex(r["ra"]), "station": hex(dbg.read_u32(cam + 0x1D4)), "c3c": hex(dbg.read_u32(entity + 0xC3C)), "pos": wreck.position(dbg, entity), "state": dbg.read_u32(entity + 0x8C)})
                        print("camwrite", hits[-1], file=sys.stderr)
                    dbg.call("memory.breakpoint.remove", address=cam + 0x1D4, size=4)
                    log["camwrites"] = hits
                    break
                if k >= max(shots):
                    break
            n += 1
        dbg.resume()
    finally:
        (args.out / "log.json").write_text(json.dumps(log, indent=1))
        dbg.close()


if __name__ == "__main__":
    main()
