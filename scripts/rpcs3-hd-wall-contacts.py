#!/usr/bin/env python3
"""Log every physics step of the HD/Fury player's craft under a scripted stick, with its contacts.

Player input only: `cross` is held and the left stick swings as `A * sin(2 pi t / period)` on the
**game's** clock (`world+0x40`, the seconds `Collision_ProcessPairs` accumulates), so a slow host
does not change the input. One JSON line per step:

    t, dt          the collision world's clock and its last delta (`world+0x17774`)
    ctl            the five floats at `*(craft+0x84)`: steer, thrust, airbrake left, right, pitch
    pos vel rate r0 up fw   the body (`+0x200`, `+0x190`, `+0x1a0`, `+0x1d0`..`+0x1f0`)
    tau            `body+0x180`, the world torque a contact queues for the next step
    contacts       every record of `world+0xd760` (point, normal, depth, friction, restitution,
                   and whether the craft's own collider is one of the two)
    imp            `ship+0x690c`, the frame's largest contact impulse that the cue law reads
    flags thr speed shield  `craft+0x264`, `craft+0x30c`, `craft+0x340`, `ship+0x5fa0`
    assist         Pilot Assist's acting sign, enabled byte, penalty timer, blend (`craft+0x380`)

`--assist on|off` writes the save flag the original's gate reads each frame
(`docs/ghidra/functions/ps3-hdfury-eu/pilot-assist.md`). `--summary FILE...` prints the episode
table of captures instead (an episode is a run of steps whose contact array holds a wall record of
the craft; steps up to `--join` apart stay one episode). It also counts the `.GRIND` and
`.COLLISIONS` starts `Ship_UpdateCollisionCues` would make of the same steps
(`docs/ghidra/functions/ps3-hdfury-eu/collision-cues.md`). `--flatten FILE...` writes the
space-separated rows `hd_wall_contact_ground_truth::walk_a_capture` steps this engine from, each
beside its capture as `.flat`.

    scripts/emu-restore-state.sh <lane> data/saves/hd-fury/hd-timetrial-talons-feisar-venom-rpcs3-20683.SAVESTAT.zst
    OAG_RPCS3_ATTACH=1 uv run --with evdev python3 scripts/emu-run.py -- \\
        python3 -u scripts/rpcs3-hd-wall-contacts.py --out <file> --assist off --seconds 90

Evidence page: docs/ghidra/functions/ps3-hdfury-eu/wall-response.md.
"""
import argparse
import importlib.util
import json
import math
import statistics
import struct
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

GUEST = 0x300000000
CRAFT_ARRAY = 0x0098D7C0
WORLD_PTR = 0x009389E4
OPTIONS_PTR = 0x008B098C
OPT_PILOT_ASSIST = 0x473


def capture(args):
    spec = importlib.util.spec_from_file_location("rpcs3_drive", HERE / "rpcs3-drive.py")
    drive = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(drive)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with drive.Session("x", str(args.out.parent / "logs")) as session:
        mem = session.open_mem()

        def rd(address, n):
            mem.seek(GUEST + address)
            return mem.read(n)

        def u32(address):
            return struct.unpack(">I", rd(address, 4))[0]

        def f32(address):
            return struct.unpack(">f", rd(address, 4))[0]

        ship = next(s for s in struct.unpack(">8I", rd(CRAFT_ARRAY, 32)) if s and u32(s + 0x7A60) == 0)
        body, craft, world = u32(ship + 0x6944), u32(ship + 0x5FAC), u32(WORLD_PTR)
        collider = u32(body + 0x4CC)
        options = u32(u32(OPTIONS_PTR))
        if args.assist != "leave":
            mem.seek(GUEST + options + OPT_PILOT_ASSIST)
            mem.write(bytes([args.assist == "on"] * 2))
        print("ship %#x body %#x craft %#x world %#x collider %#x half %s assist flag %s" % (
            ship, body, craft, world, collider,
            struct.unpack(">3f", rd(collider + 0x190, 12)), rd(options + OPT_PILOT_ASSIST, 2).hex()), flush=True)
        start = last = f32(world + 0x40)
        # The craft rests before the script starts, so the first row is a pose to seed from.
        go = start + args.lead
        rows, torn, pressed = [], 0, False
        began = time.time()
        with args.out.open("w") as fh:
            while last - go < args.seconds and time.time() - began < args.seconds * 4 + 60:
                now = f32(world + 0x40)
                if now == last:
                    time.sleep(0.0005)
                    continue
                # The step that moved the clock still has its contact loop to run.
                time.sleep(args.wait)
                b = rd(body + 0x180, 0x90)
                count = u32(world + 0xF760)
                raw = rd(world + 0xD760, 0x40 * min(count, 128)) if count else b""
                c = rd(craft + 0x264, 0x130)
                ctl = struct.unpack(">5f", rd(u32(craft + 0x84), 20))
                imp = f32(ship + 0x690C)
                shield = f32(ship + 0x5FA0)
                if f32(world + 0x40) != now:
                    torn += 1
                v = lambda off: struct.unpack_from(">3f", b, off - 0x180)  # noqa: E731
                g = lambda off, k=">f": struct.unpack_from(k, c, off - 0x264)[0]  # noqa: E731
                contacts = []
                for i in range(min(count, 128)):
                    r = raw[i * 0x40:(i + 1) * 0x40]
                    c0, c1 = struct.unpack_from(">2I", r, 0x20)
                    depth, friction, restitution = struct.unpack_from(">3f", r, 0x28)
                    contacts.append({"p": struct.unpack_from(">3f", r, 0), "n": struct.unpack_from(">3f", r, 0x10),
                                     "d": depth, "mu": friction, "e": restitution,
                                     "own": collider in (c0, c1),
                                     "class": u32((c1 if c0 == collider else c0) + 0x74)})
                row = {"t": now, "dt": f32(world + 0x17774), "ctl": ctl, "tau": v(0x180), "vel": v(0x190),
                       "rate": v(0x1A0), "r0": v(0x1D0), "up": v(0x1E0), "fw": v(0x1F0), "pos": v(0x200),
                       "contacts": contacts, "imp": imp, "flags": g(0x264, ">I"), "thr": g(0x30C),
                       "speed": g(0x340), "shield": shield,
                       "assist": [g(0x380), g(0x384, ">B"), g(0x38C), g(0x390)]}
                fh.write(json.dumps(row) + "\n")
                rows.append(row)
                last = now
                if now >= go:
                    if not pressed:
                        session.pad.set("cross", True)
                        pressed = True
                    session.pad.stick(args.amplitude * math.sin(2 * math.pi * (now - go) / args.weave)
                                      if args.weave else 0.0, 0.0)
        session.pad.stick(0.0, 0.0)
        session.pad.set("cross", False)
    print("%d steps, %.2f game s, %d torn, %.1f host s -> %s" % (
        len(rows), last - start, torn, time.time() - began, args.out), flush=True)
    return summary([args.out], args.join)


def episodes(rows, join):
    """`[(first index, steps)]` of the runs whose rows hold a friction-bearing record of the craft."""
    runs = []
    for i, row in enumerate(rows):
        if not any(c["own"] and c["mu"] > 0.0 for c in row["contacts"]):
            continue
        if runs and i - runs[-1][1] <= join:
            runs[-1][1] = i
        else:
            runs.append([i, i])
    return runs


def cue_starts(rows):
    """`(grinds, hits)` the cue law starts for a person's craft over the rows."""
    grinds = hits = grind_wait = hit_wait = 0
    for row in rows:
        impulse = row["imp"]
        walls = [c for c in row["contacts"] if c["own"] and c["mu"] > 0.0]
        normal = max(walls, key=lambda c: c["d"])["n"] if walls else (0.0, 0.0, 0.0)
        nose_on = abs(sum(a * b for a, b in zip(normal, row["fw"]))) > math.cos(0.7)
        if hit_wait:
            hit_wait -= 1
        elif impulse > 3.0 and (nose_on or impulse > 18.0):
            hits, hit_wait = hits + 1, 6
        if grind_wait:
            grind_wait -= 1
        elif impulse > 0.5 and not nose_on:
            grinds, grind_wait = grinds + 1, 1
    return grinds, hits


def flatten(paths):
    for path in paths:
        out = Path(path).with_suffix(".flat")
        with out.open("w") as fh:
            for line in Path(path).read_text().splitlines():
                row = json.loads(line)
                values = [row["t"], row["dt"], *row["ctl"]]
                for key in ("tau", "vel", "rate", "r0", "up", "fw", "pos"):
                    values += row[key]
                own = [c for c in row["contacts"] if c["own"]]
                values += [row["imp"], row["flags"], row["thr"], len(own)]
                fh.write(" ".join(repr(v) for v in values) + "\n")
        print(out)
    return 0


def summary(paths, join):
    for path in paths:
        rows = [json.loads(line) for line in Path(path).read_text().splitlines() if line.strip()]
        runs = episodes(rows, join)
        lengths = [b - a + 1 for a, b in runs]
        gaps = [runs[i + 1][0] - runs[i][1] - 1 for i in range(len(runs) - 1)]
        steps = sum(any(c["own"] and c["mu"] > 0 for c in r["contacts"]) for r in rows)
        speeds = [math.hypot(*r["vel"]) for r in rows]
        print("%s: %.1f s, %d contact steps, %d episodes, longest %d, median %s, median gap %s, "
              "gaps under 7: %d, mean speed %.1f, grinds %d, hits %d, assist acting %d steps, dt %.4f..%.4f" % (
                  Path(path).name, rows[-1]["t"] - rows[0]["t"], steps, len(runs), max(lengths, default=0),
                  statistics.median(lengths) if lengths else "-", statistics.median(gaps) if gaps else "-",
                  sum(g < 7 for g in gaps), statistics.mean(speeds), *cue_starts(rows),
                  sum(r["assist"][0] != 0 for r in rows),
                  min(r["dt"] for r in rows), max(r["dt"] for r in rows)))
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out", type=Path)
    ap.add_argument("--assist", choices=["on", "off", "leave"], default="leave")
    ap.add_argument("--seconds", type=float, default=60.0, help="game seconds after the throttle goes down")
    ap.add_argument("--lead", type=float, default=0.5, help="game seconds logged at rest first")
    ap.add_argument("--weave", type=float, default=0.0, help="stick swing period in game seconds, 0 centred")
    ap.add_argument("--amplitude", type=float, default=1.0)
    ap.add_argument("--wait", type=float, default=0.003, help="seconds between the clock moving and the read")
    ap.add_argument("--join", type=int, default=1, help="rows apart that still count as one episode")
    ap.add_argument("--summary", type=Path, nargs="+")
    ap.add_argument("--flatten", type=Path, nargs="+")
    args = ap.parse_args()
    if args.flatten:
        return flatten(args.flatten)
    if args.summary:
        return summary(args.summary, args.join)
    if not args.out:
        ap.error("--out is required for a capture")
    return capture(args)


if __name__ == "__main__":
    sys.exit(main())
