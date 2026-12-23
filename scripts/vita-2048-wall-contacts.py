#!/usr/bin/env python3
"""Log every physics frame of the Wipeout 2048 (Vita3K) player's craft under a scripted stick, with its contacts.

Player input only, through a seated virtual pad: cross is held and the left stick swings as
`A * sin(2 pi t / period)` on the **race** clock (`*0x8189bf3c + 0x10e3c`). Reads are `/proc/<pid>/mem`
of a Vita3K this process launched. One JSON line per clock value:

    t              the race clock
    pos vel rate r0 up fw   the body `*(ship+0x5f84)` (`+0x38`, `+0x90`, `+0x1a0`, `+0x08/+0x18/+0x28`)
    contacts       records of the world `*0x8151faec` (count `+0x7440`, `+0x440`, stride `0x38`) that the
                   player's body owns: point, normal, the other side's material, depth, friction,
                   restitution, and whether a second body is on the other side
    imp            `ship+0x5f54`, the largest contact impulse the cue law (`0x811c5c3a`) reads
    steer thr      the player's driver block `+0xd8`/`+0xdc` (what the game took from the pad)
    assist         the two Pilot Assist bytes of the save block, Extreme and Normal
    shield         `ship+0x5634`

A frame is sampled several times; `imp` and the contact list are the fullest sample of that clock value,
the pose the last. `place` puts the craft back on a saved `pose` between runs, so one loaded race serves them all;
keep a run shorter than a lap, or the race ends. `--summary` prints the episode table of captures and the `.GRIND`/`.COLLISIONS` starts
the cue law makes of them, its waits counted in frames as the original counts them.

`run(s, pad, pid, ...)` is called by a driver that holds Vita3K as its child; see
`docs/ghidra/functions/vita-2048-eu-v104/wall-contacts.md` for the address evidence.
"""
import argparse
import json
import math
import statistics
import struct
import sys
import time
from pathlib import Path

GUEST = 0x400000000
CRAFT_ARRAY = 0x818A6BF8
WORLD_PTR = 0x8151FAEC
RACE_MANAGER_PTR = 0x8189BF3C
PLAYER_RACER_PTR = 0x8189D8C8
SAVE_PTR = 0x81545468
ASSIST_EXTREME = 0x3260E
ASSIST_NORMAL = 0x32664


class Guest:
    def __init__(self, pid):
        self.mem = open("/proc/%d/mem" % pid, "r+b", buffering=0)

    def read(self, address, n):
        self.mem.seek(GUEST + address)
        return self.mem.read(n)

    def write(self, address, data):
        self.mem.seek(GUEST + address)
        self.mem.write(data)

    def u32(self, address):
        return struct.unpack("<I", self.read(address, 4))[0]

    def f32(self, address):
        return struct.unpack("<f", self.read(address, 4))[0]


def player(g):
    """`(ship, body)` of the one craft whose controller kind (`+0x58dc`) is 0."""
    ships = [s for s in struct.unpack("<8I", g.read(CRAFT_ARRAY, 32)) if s]
    mine = [s for s in ships if g.u32(s + 0x58DC) == 0]
    if len(mine) != 1:
        raise RuntimeError("%d craft with controller kind 0 of %d" % (len(mine), len(ships)))
    return mine[0], g.u32(mine[0] + 0x5F84)


def clock(g):
    manager = g.u32(RACE_MANAGER_PTR)
    return g.f32(manager + 0x10E3C) if manager else 0.0


def set_assist(g, extreme, normal=False):
    save = g.u32(SAVE_PTR)
    g.write(save + ASSIST_EXTREME, bytes([extreme]))
    g.write(save + ASSIST_NORMAL, bytes([normal]))


def assist(g):
    save = g.u32(SAVE_PTR)
    return [g.read(save + ASSIST_EXTREME, 1)[0], g.read(save + ASSIST_NORMAL, 1)[0]]


def sample(g, ship, body, world):
    b = g.read(body, 0x1B0)
    v = lambda off: struct.unpack_from("<3f", b, off)  # noqa: E731
    count = min(g.u32(world + 0x7440), 512)
    raw = g.read(world + 0x440, 0x38 * count) if count else b""
    contacts = []
    for i in range(count):
        r = raw[i * 0x38:(i + 1) * 0x38]
        c0, c1 = struct.unpack_from("<2I", r, 0x20)
        b0 = g.u32(c0 + 8) if c0 else 0
        b1 = g.u32(c1 + 8) if c1 else 0
        if body not in (b0, b1):
            continue
        material, depth, friction, restitution = struct.unpack_from("<I3f", r, 0x28)
        contacts.append({"p": struct.unpack_from("<3f", r, 0), "n": struct.unpack_from("<3f", r, 0x10),
                         "m": material, "d": depth, "mu": friction, "e": restitution,
                         "pair": bool(b0 and b1)})
    s = g.read(ship + 0x5630, 0x8)
    return {"pos": v(0x38), "vel": v(0x90), "rate": v(0x1A0), "r0": v(0x08), "up": v(0x18), "fw": v(0x28),
            "contacts": contacts, "imp": g.f32(ship + 0x5F54), "cue_angle": g.f32(ship + 0x5F70),
            "shield": struct.unpack_from("<f", s, 4)[0]}


def driver(g):
    racer = g.u32(PLAYER_RACER_PTR)
    d = g.u32(racer + 4) if racer else 0
    return struct.unpack("<2f", g.read(d + 0xD8, 8)) if d else (0.0, 0.0)


def pose(g, body):
    """The body's rows and position, to `place` back later."""
    return [g.read(body + off, 12) for off in (0x08, 0x18, 0x28, 0x38)]


def place(g, body, saved):
    """Put the body back at a saved `pose` at rest: the rows, their transpose, the position, and a zero velocity,
    rate and angular momentum (`docs/reverse-engineering/vita3k-capture.md`, "The teleport that works")."""
    r0, up, fw, pos = saved
    for off, data in zip((0x08, 0x18, 0x28, 0x38), saved):
        g.write(body + off, data)
    for row, off in enumerate((0x48, 0x58, 0x68)):
        g.write(body + off, b"".join(axis[4 * row:4 * row + 4] for axis in (r0, up, fw)))
    for off in (0x90, 0x1A0, 0x200):
        g.write(body + off, bytes(12))


def stick(pad, x):
    from evdev import ecodes as e
    pad.write(e.EV_ABS, e.ABS_X, int(max(-1.0, min(1.0, x)) * 32767))
    pad.syn()


def throttle(pad, down):
    from evdev import ecodes as e
    pad.write(e.EV_KEY, e.BTN_SOUTH, int(down))
    pad.syn()


def run(g, pad, out, seconds, weave=0.0, amplitude=1.0, host_limit=600.0):
    """Log `seconds` of race clock from the next time the clock moves, the throttle held from then."""
    ship, body = player(g)
    world = g.u32(WORLD_PTR)
    stick(pad, 0.0)
    throttle(pad, False)
    began = time.time()
    first = clock(g)
    while clock(g) == first:
        if time.time() - began > 60:
            raise RuntimeError("the race clock never moved (%r)" % first)
        time.sleep(0.001)
    go = clock(g)
    throttle(pad, True)
    rows, current, last = [], None, None
    began = time.time()
    with open(out, "w") as fh:
        while True:
            now = clock(g)
            if now != last:
                if current:
                    current["steer"], current["thr"] = driver(g)
                    current["assist"] = assist(g)
                    fh.write(json.dumps(current) + "\n")
                    rows.append(current)
                current, last = None, now
                if now - go >= seconds or now < go:
                    break
                if weave:
                    stick(pad, amplitude * math.sin(2 * math.pi * (now - go) / weave))
            if time.time() - began > host_limit:
                print("host limit", file=sys.stderr)
                break
            one = sample(g, ship, body, world)
            one["t"] = now
            if current:
                one["imp"] = max(one["imp"], current["imp"])
                if len(current["contacts"]) > len(one["contacts"]):
                    one["contacts"] = current["contacts"]
            current = one
            time.sleep(0.001)
    stick(pad, 0.0)
    throttle(pad, False)
    print("%d frames, %.2f game s, %.1f host s, ship %#x body %#x -> %s" % (
        len(rows), rows[-1]["t"] - go if rows else 0.0, time.time() - began, ship, body, out))


def walls(row):
    """The craft's records against the track that carry friction."""
    return [c for c in row["contacts"] if not c["pair"] and c["mu"] > 0.0]


def episodes(rows, join):
    runs = []
    for i, row in enumerate(rows):
        if not walls(row):
            continue
        if runs and i - runs[-1][1] <= join:
            runs[-1][1] = i
        else:
            runs.append([i, i])
    return runs


def cue_starts(rows):
    """`(grinds, hits)` of `0x811c5c3a` over the frames: a countdown per frame, `6` after a hit, `1` after a grind."""
    grinds = hits = grind_wait = hit_wait = 0
    for row in rows:
        impulse = row["imp"]
        angle = math.acos(min(1.0, abs(row["cue_angle"])))
        if hit_wait:
            hit_wait -= 1
        elif impulse > 3.0 and (angle < 0.7 or impulse > 18.0):
            hits, hit_wait = hits + 1, 6
        if grind_wait:
            grind_wait -= 1
        elif impulse > 0.5 and angle >= 0.7:
            grinds, grind_wait = grinds + 1, 1
    return grinds, hits


def flatten(paths, period=2.5):
    """The rows `zz_contact_2048::zz_step_2048` steps, beside each capture as `.flat`:
    `t steer velocity rate right up forward position impulse walls`. The stick is the sine the run
    drove, its amplitude read from the file's name (`full`, `half`, else centred)."""
    for path in paths:
        amplitude = 1.0 if "_full" in path.name else 0.5 if "_half" in path.name else 0.0
        rows = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
        out = path.with_suffix(".flat")
        with out.open("w") as fh:
            for row in rows:
                steer = amplitude * math.sin(2 * math.pi * (row["t"] - rows[0]["t"]) / period)
                values = [row["t"], steer]
                for key in ("vel", "rate", "r0", "up", "fw", "pos"):
                    values += row[key]
                values += [row["imp"], len(walls(row))]
                fh.write(" ".join(repr(float(v)) for v in values) + "\n")
        print(out)


def summary(paths, join=1):
    for path in paths:
        rows = [json.loads(line) for line in Path(path).read_text().splitlines() if line.strip()]
        runs = episodes(rows, join)
        lengths = [b - a + 1 for a, b in runs]
        steps = sum(bool(walls(r)) for r in rows)
        dts = [b["t"] - a["t"] for a, b in zip(rows, rows[1:])]
        print("%s: %.1f s, %d frames, %d contact frames, %d episodes, longest %d, median %s, mean speed %.1f, "
              "grinds %d, hits %d, pair frames %d, dt med %.4f max %.4f, assist %s, max |steer| %.2f, materials %s" % (
                  Path(path).name, rows[-1]["t"] - rows[0]["t"], len(rows), steps, len(runs),
                  max(lengths, default=0), statistics.median(lengths) if lengths else "-",
                  statistics.mean(math.hypot(*r["vel"]) for r in rows), *cue_starts(rows),
                  sum(any(c["pair"] for c in r["contacts"]) for r in rows), statistics.median(dts), max(dts),
                  sorted({tuple(r["assist"]) for r in rows}), max(abs(r["steer"]) for r in rows),
                  sorted({(c["m"], round(c["mu"], 4)) for r in rows for c in r["contacts"] if not c["pair"]})))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--summary", type=Path, nargs="+", default=[])
    ap.add_argument("--flatten", type=Path, nargs="+", default=[])
    ap.add_argument("--join", type=int, default=1)
    a = ap.parse_args()
    flatten(a.flatten)
    summary(a.summary, a.join)
