#!/usr/bin/env python3
"""Put two craft of a running Wipeout 2048 (Vita3K) race against each other and log what each is dealt.

Runs inside `scripts/vita-2048-weapons.py serve`, which owns the Vita3K whose memory it writes; the
race has to be past the green light:

    python3 scripts/vita-2048-weapons.py run 'OUT = "<file>"; exec(open("scripts/vita-2048-craft-pair.py").read())'
    python3 scripts/vita-2048-craft-pair.py check <file>...

Each scene is written while the emulator is held by a stop signal, then both bodies (`*(ship+0x5f84)`, `0x440`
bytes, the ring of impulses included) and the collision world's records are read under a stop as soon as
both rings hold an impulse, at most `STEPS` times a scene. `check` holds the original to the law read
off the listing: the state before a hit is the logged one less its ring's impulse
(`docs/ghidra/functions/vita-2048-eu-v104/craft-pair-contact.md`).
"""

import json
import math
import struct
import sys

CRAFT_ARRAY = 0x818A6BF8
WORLD_PTR = 0x8151FAEC
RACE_MANAGER_PTR = 0x8189BF3C
STEPS = 4
SCENE_SECONDS = 0.6
RECORDS, RECORD_COUNT, RECORD_BYTES = 0x440, 0x7440, 0x38

#: Name, the box reach as signs along the player's (left, forward), a slide along (left, up, forward),
#: the rival's yaw in degrees, both velocities along the player's (left, up, forward).
SCENES = [
    ("tail-20", (0, 1), (0.0, 0.0, 0.0), 0, (0, 0, 60), (0, 0, 40)),
    ("tail-60", (0, 1), (1.0, 0.0, 0.0), 0, (0, 0, 100), (0, 0, 40)),
    ("tail-120", (0, 1), (-0.6, 0.0, 0.0), 0, (0, 0, 140), (0, 0, 20)),
    ("side-5", (1, 0), (0.0, 0.0, 0.0), 0, (5, 0, 60), (0, 0, 60)),
    ("side-20", (1, 0), (0.0, 0.0, 2.0), 0, (20, 0, 60), (0, 0, 60)),
    ("side-20-right", (-1, 0), (0.0, 0.0, -2.0), 0, (-20, 0, 60), (0, 0, 60)),
    ("nose-on-40", (0, 1), (0.6, 0.0, 0.0), 180, (0, 0, 20), (0, 0, -20)),
    ("nose-into-side-40", (0, 1), (1.5, 0.0, 0.0), 90, (0, 0, 40), (0, 0, 0)),
]


def add(*vectors):
    return tuple(sum(c) for c in zip(*vectors))


def scale(v, k):
    return tuple(c * k for c in v)


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def through(rows, v):
    return add(*(scale(rows[i], v[i]) for i in range(3)))


def floats(blob, at, count=3):
    return struct.unpack_from("<%df" % count, blob, at)


def capture(read, write, hold, release, monotonic, out, rounds=2):
    def u32(address):
        return struct.unpack("<I", read(address, 4))[0]

    def clock():
        return read(u32(RACE_MANAGER_PTR) + 0x10E3C, 4)

    def put(body, rows, position, velocity):
        for i, row in enumerate(rows):
            write(body + 0x08 + 16 * i, struct.pack("<3f", *row))
            write(body + 0x48 + 16 * i, struct.pack("<3f", *(r[i] for r in rows)))
        write(body + 0x38, struct.pack("<3f", *position))
        write(body + 0x90, struct.pack("<3f", *velocity))
        write(body + 0x1A0, bytes(12))
        write(body + 0x200, bytes(12))

    def rings(body):
        return u32(body + 0x410)

    def snap(ship, body):
        return {"body": read(body, 0x440).hex(), "shield": floats(read(ship + 0x5634, 4), 0, 1)[0]}

    ships = [s for s in struct.unpack("<8I", read(CRAFT_ARRAY, 32)) if s]
    player = next(s for s in ships if u32(s + 0x58DC) == 0)
    rivals = [s for s in ships if s != player]
    world = u32(WORLD_PTR)
    colliders = {}
    for i in range(u32(world + 0x43C)):
        collider = u32(world + 0x3C + 4 * i)
        if collider:
            colliders[u32(collider + 8)] = collider
    body = u32(player + 0x5F84)
    hold()
    home = [floats(read(body + at, 12), 0) for at in (0x08, 0x18, 0x28, 0x38)]
    release()
    rows_out = []
    with open(out, "w") as fh:
        for number, (name, reach, slide, yaw, va, vb) in enumerate(SCENES * rounds):
            rival = rivals[number % len(rivals)]
            other = u32(rival + 0x5F84)
            half = [floats(read(colliders[b] + 0x40, 12), 0) for b in (body, other)]
            c, s = math.cos(math.radians(yaw)), math.sin(math.radians(yaw))
            left = half[0][0] + abs(c) * half[1][0] + abs(s) * half[1][2]
            ahead = half[0][2] + abs(s) * half[1][0] + abs(c) * half[1][2]
            offset = (reach[0] * (left - 0.05) + slide[0], slide[1], reach[1] * (ahead - 0.05) + slide[2])
            axes, here = home[:3], home[3]
            turned = [add(scale(axes[0], c), scale(axes[2], -s)), axes[1], add(scale(axes[2], c), scale(axes[0], s))]
            hold()
            put(body, axes, here, through(axes, va))
            put(other, turned, add(here, through(axes, offset)), through(axes, vb))
            release()
            until, seen, steps = monotonic() + SCENE_SECONDS, None, 0
            while monotonic() < until and steps < STEPS:
                if not (rings(body) and rings(other)) or clock() == seen:
                    continue
                hold()
                seen = clock()
                count = min(u32(world + RECORD_COUNT), 512)
                raw = read(world + RECORDS, RECORD_BYTES * count) if count else b""
                pairs = []
                for i in range(count):
                    record = raw[i * RECORD_BYTES:(i + 1) * RECORD_BYTES]
                    sides = [u32(x + 8) for x in struct.unpack_from("<2I", record, 0x20)]
                    if body in sides and other in sides:
                        pairs.append({"record": record.hex(), "player_first": sides[0] == body})
                row = {"scene": name, "step": steps, "t": struct.unpack("<f", seen)[0],
                       "dt": floats(read(world + 0x7450, 4), 0, 1)[0], "half": half, "pairs": pairs,
                       "immovability": [floats(read(x + 0x40, 4), 0, 1)[0] for x in (u32(body + 0x43C), u32(other + 0x43C))],
                       "player": snap(player, body), "rival": snap(rival, other)}
                release()
                fh.write(json.dumps(row) + "\n")
                rows_out.append(row)
                steps += 1
    print("%d rows, %d with the pair in contact -> %s" % (len(rows_out), sum(bool(r["pairs"]) for r in rows_out), out))


def ring(blob):
    """A body's ring: `(point, impulse, kind)`, kind `1` for a craft's record and `0` for the track's."""
    count = min(struct.unpack_from("<I", blob, 0x410)[0], 8)
    slots = [blob[0x210 + 0x40 * i:0x250 + 0x40 * i] for i in range(count)]
    return [(floats(s, 0x08), floats(s, 0x18), struct.unpack_from("<I", s, 0)[0]) for s in slots]


def check(paths):
    good = total = 0
    seen = set()
    for path in paths:
        for line in open(path):
            row = json.loads(line)
            if len(row["pairs"]) != 1:
                continue
            blobs = [bytes.fromhex(row[k]["body"]) for k in ("player", "rival")]
            record = bytes.fromhex(row["pairs"][0]["record"])
            if record in seen:
                continue
            seen.add(record)
            order = (0, 1) if row["pairs"][0]["player_first"] else (1, 0)
            point, normal = floats(record, 0), floats(record, 0x10)
            depth, _, restitution = floats(record, 0x2C)
            # A third craft's hit or the track's in the same step leaves a record with another point: such a step has no
            # known state between the two hits.
            records = [ring(b) for b in blobs]
            if any(len(r) != 1 or r[0][2] != 1 or math.dist(r[0][0], point) > 1e-3 for r in records):
                continue
            sides, denominator, at_point, centres = [], 0.0, [], []
            immovable = [row["immovability"][i] for i in order]
            delta = immovable[1] - immovable[0] if max(immovable) > 0 else 0.0
            pushes = (-0.25 - 0.2 * delta, 0.25 - 0.2 * delta)
            for slot, i in enumerate(order):
                blob, (_, impulse, _) = blobs[i], records[i][0]
                rows = [floats(blob, 0x08 + 16 * k) for k in range(3)]
                tensor = [floats(blob, 0x120 + 16 * k) for k in range(3)]
                position = add(floats(blob, 0x38), scale(normal, -pushes[slot] * depth))
                centres.append(position)
                arm = add(point, scale(position, -1))
                kick = cross(arm, impulse)
                momentum = add(floats(blob, 0x200), tuple(0.1 * dot(r, kick) for r in rows))
                world = through(rows, momentum)
                # The rate follows from the momentum by the world-axis tensor.
                rate = through(tensor, world)
                velocity = add(floats(blob, 0x90), scale(impulse, -1))
                at_point.append(add(velocity, cross(arm, rate)))
                denominator += 1.0 + dot(cross(through(tensor, cross(arm, normal)), arm), normal)
                sides.append(math.hypot(*impulse))
            vn = dot(normal, add(at_point[1], scale(at_point[0], -1)))
            j = -(1.0 + restitution) * vn / denominator
            off = math.dist(point, scale(add(*centres), 0.5))
            if off > 0.05:
                # The scene was written between the shape test and the resolver: the arms are not the hit's.
                print("%-18s step %d left out, the point is %.2f from the midpoint of the craft" % (row["scene"], row["step"], off))
                continue
            want = [abs(j) * min(1.0, 1 + 0.8 * delta), abs(j) * min(1.0, 1 - 0.8 * delta)]
            ok = all(abs(a - b) < 0.02 + 0.01 * b for a, b in zip(sides, want))
            total, good = total + 1, good + ok
            print("%-18s step %d %s vn %8.3f e %.2f D %.3f depth %.3f imm %s | took %.3f %.3f law %.3f %.3f | shields %.2f %.2f" % (
                row["scene"], row["step"], "ok  " if ok else "MISS", vn, restitution, denominator, depth, immovable, *sides, *want,
                row["player"]["shield"], row["rival"]["shield"]))
    print("%d of %d pair hits inside 1 %% + 0.02" % (good, total))


if "rd" in globals():
    capture(rd, wr, stop, cont, time.monotonic, OUT, globals().get("ROUNDS", 2))  # noqa: F821
elif __name__ == "__main__" and len(sys.argv) > 2 and sys.argv[1] == "check":
    check(sys.argv[2:])
