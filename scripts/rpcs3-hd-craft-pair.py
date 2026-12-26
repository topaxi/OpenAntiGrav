#!/usr/bin/env python3
"""Put two craft of a running HD/Fury race against each other and log what the pair resolver does.

    scripts/emu-restore-state.sh <lane> data/saves/hd-fury/hd-racebox-talons-venom-weapons-grid-rpcs3-20574.SAVESTAT.zst --interpreter
    OAG_RPCS3_ATTACH=1 uv run --with evdev python3 scripts/emu-run.py -- \\
        python3 -u scripts/rpcs3-hd-craft-pair.py capture --out <file>
    python3 scripts/rpcs3-hd-craft-pair.py check <file>...

`capture` writes the player's craft and one rival into each scene of `SCENES` at the entry of
`Physics_StepWorld` (`0x000f8610`) and lets the original run. At every call of
`Body_ResolveContactPair` (`0x000f8a7c`) and at the instruction after it (`0x000f8a80`) it logs both
bodies, so nothing but the resolver lies between the two reads; both boxes, the contact record, and
both shields at the next step's entry come with them. Needs a `serve` started with `--interpreter`:
`Z0` breakpoints do not fire under the LLVM recompiler.

`check` runs the law read off the listing on the entry bytes and compares both craft
(`docs/ghidra/functions/ps3-hdfury-eu/craft-pair-contact.md`).
"""

import argparse
import importlib.util
import json
import math
import struct
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

AT_STEP = 0x000F8610
AT_PAIR = 0x000F8A7C
AFTER_PAIR = 0x000F8A80
WORLD_PTR = 0x009389E4
SHIELD = 0x5FA0
RACE_CLOCK = 0x7014
BODY_BYTES = 0x4D0
COLLIDER_BYTES = 0x1A0

#: Name, the rival's offset from the player as signs of the two boxes' reach along (right, forward)
#: plus a slide in units along (right, up, forward), the rival's yaw in degrees, and both craft's
#: velocity along the player's (right, up, forward), then the player's angular momentum in body axes.
SCENES = [
    ("tail-20", (0, 1), (0.0, 0.0, 0.0), 0, (0, 0, 60), (0, 0, 40), (0, 0, 0)),
    ("tail-60", (0, 1), (0.0, 0.0, 0.0), 0, (0, 0, 100), (0, 0, 40), (0, 0, 0)),
    ("tail-60-off-centre", (0, 1), (1.5, 0.0, 0.0), 0, (0, 0, 100), (0, 0, 40), (0, 0, 0)),
    ("tail-120", (0, 1), (-0.8, 0.0, 0.0), 0, (0, 0, 140), (0, 0, 20), (0, 0, 0)),
    ("side-5", (1, 0), (0.0, 0.0, 0.0), 0, (5, 0, 60), (0, 0, 60), (0, 0, 0)),
    ("side-20", (1, 0), (0.0, 0.0, 3.0), 0, (20, 0, 60), (0, 0, 60), (0, 0, 0)),
    ("side-20-left", (-1, 0), (0.0, 0.0, -3.0), 0, (-20, 0, 60), (0, 0, 60), (0, 0, 0)),
    ("nose-on-40", (0, 1), (0.6, 0.0, 0.0), 180, (0, 0, 20), (0, 0, -20), (0, 0, 0)),
    ("nose-on-160", (0, 1), (0.0, 0.0, 0.0), 180, (0, 0, 80), (0, 0, -80), (0, 0, 0)),
    ("nose-into-side-40", (0, 1), (2.0, 0.0, 0.0), 90, (0, 0, 40), (0, 0, 0), (0, 0, 0)),
    ("oblique-30", (0, 1), (1.0, 0.0, 0.0), 30, (0, 0, 70), (0, 0, 40), (0, 0, 0)),
    ("spinning-side-10", (1, 0), (0.0, 0.0, 2.0), 0, (10, 0, 60), (0, 0, 60), (0.0, 30.0, 0.0)),
    ("parting-0.3", (1, 0), (0.0, 0.0, 0.0), 0, (-0.3, 0, 60), (0, 0, 60), (0, 0, 0)),
    ("parting-3", (1, 0), (0.0, 0.0, 0.0), 0, (-3, 0, 60), (0, 0, 60), (0, 0, 0)),
]


def load(name, filename):
    spec = importlib.util.spec_from_file_location(name, HERE / filename)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def floats(blob, at, count=3):
    return struct.unpack_from(">%df" % count, blob, at)


def add(*vectors):
    return tuple(sum(c) for c in zip(*vectors))


def scale(v, k):
    return tuple(c * k for c in v)


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def through(rows, v):
    """`v` given along three rows, in world axes."""
    return add(*(scale(rows[i], v[i]) for i in range(3)))


def write_craft(gdb, place, body, pos, rows, velocity, momentum):
    place.write_pose(gdb, body, pos, rows, 0.0)
    gdb.write(body + place.B_VELOCITY, struct.pack(">3f", *velocity))
    gdb.write(body + 0x1C0, struct.pack(">3f", *momentum))


def place_scene(gdb, place, scene, home, player, rival):
    _, reach, slide, yaw, va, vb, momentum = scene
    rows = home["rows"]
    right = place._cross(rows[2], rows[1])
    axes = (right, rows[1], rows[2])
    extents = []
    for body in (player, rival):
        collider = struct.unpack(">I", gdb.read(body + 0x4CC, 4))[0]
        extents.append([v * 0.5 for v in struct.unpack(">3f", gdb.read(collider + 0x190, 12))])
    turn = math.radians(yaw)
    forward = add(scale(rows[2], math.cos(turn)), scale(right, math.sin(turn)))
    # How far the turned rival's box reaches along the player's right and forward axes.
    c, s = abs(math.cos(turn)), abs(math.sin(turn))
    reach_right = extents[0][0] + c * extents[1][0] + s * extents[1][2]
    reach_forward = extents[0][2] + s * extents[1][0] + c * extents[1][2]
    offset = (reach[0] * (reach_right - 0.1) + slide[0], slide[1], reach[1] * (reach_forward - 0.1) + slide[2])
    here = home["pos"]
    write_craft(gdb, place, player, here, rows, through(axes, va), momentum)
    write_craft(gdb, place, rival, add(here, through(axes, offset)), place.basis_rows(forward, rows[1]),
                through(axes, vb), (0.0, 0.0, 0.0))


def capture(args):
    drive = load("rpcs3_drive", "rpcs3-drive.py")
    own_box = load("own_box", "rpcs3-hd-own-box.py")
    import rpcs3_place as place
    from rpcs3_debugger import Debugger

    args.out.parent.mkdir(parents=True, exist_ok=True)
    port = int(drive.GDB_SERVER.rsplit(":", 1)[1])
    rows_out = []
    with drive.Session("x", str(args.out.parent / "logs"), interpreter=True) as session, Debugger(port=port) as gdb:
        read = own_box.Reader(gdb)
        while True:
            gdb.pause()
            ship, player = place.find_player(gdb)
            now = read.floats(ship + RACE_CLOCK, 1)[0]
            gdb.resume()
            print("race clock %.2f" % now, flush=True)
            if now > args.after:
                break
            if now < 0.01:
                session.tap("cross", settle=6)
            else:
                time.sleep(2)
        gdb.pause()
        ships = [s for s in struct.unpack(">8I", gdb.read(place.CRAFT_ARRAY, 32)) if s]
        owner = {read.u32(s + place.OFF_BODY): s for s in ships}
        rivals = [b for b, s in owner.items() if s != ship]
        home = place.read_pose(gdb, player)
        print("ships %s player body %#x at %s" % (len(ships), player, home["pos"]), flush=True)
        shields = lambda bodies: [read.floats(owner[b] + SHIELD, 1)[0] for b in bodies]  # noqa: E731
        gdb.add_breakpoint(AT_STEP)
        for number, scene in enumerate([s for s in SCENES if not args.scenes or s[0] in args.scenes] * args.rounds):
            rival = rivals[(number + args.first) % len(rivals)]
            tid, _, _ = read.run_to((AT_STEP,), 20.0)
            place_scene(gdb, place, scene, home, player, rival)
            gdb.add_breakpoint(AT_PAIR)
            open_rows, step = [], 0
            while step < args.steps:
                read.step_over(tid, AT_STEP) if step == 0 or arrived == AT_STEP else None
                found = read.run_to((AT_STEP, AT_PAIR), 20.0, only=tid)
                if found is None:
                    sys.exit("%s: the step never came round" % scene[0])
                _, regs, arrived = found
                if arrived == AT_STEP:
                    step += 1
                    for row in open_rows:
                        row["shield_after"] = shields(row["bodies"])
                    open_rows = []
                    continue
                contact, a, b = (read.gpr(regs, i) for i in (4, 5, 6))
                row = {"scene": scene[0], "step": step, "player": player, "bodies": [a, b],
                       "contact": gdb.read(contact, 0x40).hex(),
                       "dt": read.floats(read.u32(WORLD_PTR) + 0x17774, 1)[0],
                       "team": [gdb.read(read.u32(read.u32(owner[x] + 0x6298) + 0x1B4), 48).split(b"\0")[0].decode("latin1") for x in (a, b)],
                       "shield": shields((a, b)),
                       "before": [gdb.read(x, BODY_BYTES).hex() for x in (a, b)],
                       "boxes": [gdb.read(read.u32(x + 0x4CC), COLLIDER_BYTES).hex() for x in (a, b)]}
                gdb.add_breakpoint(AFTER_PAIR)
                read.step_over(tid, AT_PAIR)
                if read.run_to((AFTER_PAIR,), 20.0, only=tid) is None:
                    sys.exit("%s: the resolver never returned" % scene[0])
                row["after"] = [gdb.read(x, BODY_BYTES).hex() for x in (a, b)]
                gdb.remove_breakpoint(AFTER_PAIR)
                rows_out.append(row)
                open_rows.append(row)
                args.out.write_text("\n".join(json.dumps(r) for r in rows_out) + "\n")
                print("%s step %d: %s against %s" % (scene[0], step, *row["team"]), flush=True)
            gdb.remove_breakpoint(AT_PAIR)
            read.step_over(tid, AT_STEP)
        args.out.write_text("\n".join(json.dumps(r) for r in rows_out) + "\n")
        gdb.remove_breakpoint(AT_STEP)
        gdb.resume()
    print("%d resolver calls -> %s" % (len(rows_out), args.out))
    return 0


class Body:
    """The words of one captured rigid body the resolver reads and writes."""

    def __init__(self, blob):
        self.velocity = floats(blob, 0x190)
        self.rate = floats(blob, 0x1A0)
        self.momentum = floats(blob, 0x1C0)
        self.rows = [floats(blob, 0x1D0 + 16 * i) for i in range(3)]
        self.position = floats(blob, 0x200)
        self.world_tensor = [floats(blob, 0x90 + 16 * i) for i in range(3)]
        self.inverse_mass = floats(blob, 0x4B0 if blob[0x4B4] else 0x4A8, 1)[0]
        self.angular_share = floats(blob, 0x4C0, 1)[0]


def law(contact, a, b, restitution_plus_one=None):
    """`(j, vn, D)` and each craft's `(velocity, position)` after, or `None` for a parting pair."""
    point, normal = floats(contact, 0), floats(contact, 0x10)
    depth, _, restitution = floats(contact, 0x28)
    one_plus_e = restitution_plus_one or 1.0 + restitution
    denominator, at_point = 0.0, []
    for body in (a, b):
        arm = add(point, scale(body.position, -1))
        at_point.append(add(body.velocity, cross(arm, through(body.rows, body.rate))))
        turned = through(body.world_tensor, cross(arm, normal))
        denominator += body.inverse_mass + dot(cross(turned, arm), normal)
    vn = dot(normal, add(at_point[1], scale(at_point[0], -1)))
    if vn > 0.5:
        return None
    j = -one_plus_e * vn / denominator
    after = []
    for body, sign in ((a, -1), (b, 1)):
        after.append((add(body.velocity, scale(normal, sign * j * body.inverse_mass)),
                      add(body.position, scale(normal, sign * 0.25 * depth))))
    return j, vn, denominator, after


def check(args):
    passed = total = 0
    for path in args.files:
        for line in path.read_text().splitlines():
            row = json.loads(line)
            contact = bytes.fromhex(row["contact"])
            before = [Body(bytes.fromhex(x)) for x in row["before"]]
            after = [Body(bytes.fromhex(x)) for x in row["after"]]
            point, normal, depth = floats(contact, 0), floats(contact, 0x10), floats(contact, 0x28)[0]
            said = law(contact, *before)
            moved = [math.dist(x.velocity, y.velocity) for x, y in zip(before, after)]
            if said is None:
                ok = moved == [0.0, 0.0]
                print("%-20s step %d parting, untouched: %s" % (row["scene"], row["step"], ok))
                continue
            j, vn, denominator, want = said
            ok, notes = True, []
            for i, sign in ((0, -1), (1, 1)):
                dv = math.dist(want[i][0], after[i].velocity)
                dp = math.dist(want[i][1], after[i].position)
                arm = add(point, scale(before[i].position, -1))
                kick = cross(arm, scale(normal, sign * j))
                momentum = tuple(m - before[i].angular_share * dot(r, kick)
                                 for m, r in zip(before[i].momentum, before[i].rows))
                dl = math.dist(momentum, after[i].momentum)
                spun = math.dist(before[i].rate, after[i].rate)
                paid = row["shield"][i] - row.get("shield_after", row["shield"])[i]
                ok &= dv < 0.001 + 1e-4 * abs(j) and dp < 0.0005 and dl < 0.001 + 1e-3 * math.hypot(*kick) * 0.1
                notes.append("dv %.1e dL %.1e dx %.1e spun %.4f paid %.3f/%.3f" % (dv, dl, dp, spun, paid, 0.035 * abs(j)))
            total += 1
            passed += ok
            print("%-20s step %d %s vn %8.3f e %.2f D %.4f depth %.4f |J| %8.3f got %8.3f %8.3f | %s" % (
                row["scene"], row["step"], "ok  " if ok else "MISS", vn, floats(contact, 0x30, 1)[0], denominator, depth,
                j, *moved, " | ".join(notes)))
    print("%d of %d resolved contacts inside the tolerance" % (passed, total))
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="verb", required=True)
    cap = sub.add_parser("capture")
    cap.add_argument("--out", type=Path, required=True)
    cap.add_argument("--after", type=float, default=6.0, help="race clock to start at, past the green light")
    cap.add_argument("--steps", type=int, default=3, help="physics steps logged per scene")
    cap.add_argument("--scenes", nargs="+", help="only these scenes")
    cap.add_argument("--rounds", type=int, default=1)
    cap.add_argument("--first", type=int, default=0, help="which rival takes the first scene")
    chk = sub.add_parser("check")
    chk.add_argument("files", type=Path, nargs="+")
    args = ap.parse_args()
    return capture(args) if args.verb == "capture" else check(args)


if __name__ == "__main__":
    sys.exit(main())
