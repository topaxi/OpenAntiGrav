#!/usr/bin/env python3
"""Log whole Pulse Eliminators off a running PPSSPP, one JSON-lines file per race.

    scripts/psp-drive.py --port PORT menu --race-type 6 --weapons-on --any-track
    uv run --with websocket-client python3 scripts/psp-eliminator-log.py \\
        --port PORT --log PPSSPP_STDOUT --level 1 --count 8 OUT_DIR

PPSSPP must be up already, on a private display and muted, its standard output going to
the file `--log` names (`docs/reverse-engineering/ppsspp-debugger.md`). The race in
progress is ended by giving one craft its fifth kill, and every logged race is then
started from the end menu's RACE AGAIN at `--level` (0 Easy, 1 Medium, 2 Hard), with the
game's own random seed and nobody touching the player's craft.

Each file starts with a head line (shield pools, each craft's kind, the lap length, the
two weapon-AI heap words and the Cannon's held byte per craft), then one line per sample,
about twenty a second, and one line per `Ship_Damage` call. `scripts/eliminator-chain.py`
reads it. Damage is taken from a breakpoint that logs and never halts, so none is missed
between samples: PPSSPP fires only the breakpoint added last, which is why there is one.
"""

import argparse
import base64
import json
import os
import pathlib
import struct
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from ppsspp_debugger import Debugger  # noqa: E402

RACE_MANAGER = 0x08B317B4
AI_MANAGER = 0x08B34358
SKILL, CLASS, MODE = 0x08B31044, 0x08B31040, 0x08B31048
KILL_TARGET, CRAFT_COUNT = 0x08B30FB0, 0x08B30F90
SHIP_DAMAGE = 0x088439AC
TAG = "ELIMDMG"
DAMAGE_LINE = (
    TAG + " {[a0+0x360]:d} {f12:f} {a1:d} {a2:d} {[a0+0x88]:f} {[a0+0x8c]:d} "
    "{[[a0+0x4c]+0x13c]:d} {[a0+0x830]:f} {[[a0+0x4c]+0x138]:d}"
)
RACING, ENDED = 2, 3
RACE_WALL_CAP = 1800.0


def unpack(kind, data, at=0):
    return struct.unpack_from("<" + kind, data, at)[0]


def read_many(debugger, requests):
    """Pipelined `memory.read` of `(address, size)` pairs: one round trip for all."""
    tickets = {}
    for index, (address, size) in enumerate(requests):
        tickets[debugger.send("memory.read", address=address, size=size)] = index
    out, left, end = [None] * len(requests), len(requests), time.time() + 20
    while left:
        if time.time() > end:
            raise TimeoutError("memory.read")
        message = debugger._recv()
        if message is None:
            continue
        index = tickets.get(message.get("ticket"))
        if index is None:
            debugger.pending.append(message)
            continue
        out[index] = base64.b64decode(message["base64"])
        left -= 1
    return out


class Field:
    """Where one race's craft and weapon-AI objects live."""

    def __init__(self, d):
        self.manager = d.read_u32(RACE_MANAGER)
        self.crafts = [d.read_u32(self.manager + 0x78 + 4 * i) for i in range(d.read_u32(CRAFT_COUNT))]
        self.records = [d.read_u32(e + 0x4C) for e in self.crafts]
        self.ships = [d.read_u32(e + 0x94) for e in self.crafts]
        self.controls = [d.read_u32(s + 0x78) for s in self.ships]
        self.bodies = [d.read_u32(e + 0x794) for e in self.crafts]
        ai = d.read_u32(AI_MANAGER)
        self.weapon_ai = [d.read_u32(ai + 0x78 + 4 * i) for i in range(d.read_u32(ai + 0x74))]

    def head(self, d):
        skill = d.read_u32(SKILL)
        return {
            "head": 1,
            "skill": skill,
            "cls": d.read_u32(CLASS),
            "mode": d.read_u32(MODE),
            "target": d.read_u32(KILL_TARGET),
            "max": [d.read_f32(d.read_u32(s + 0x6C) + 0x84 + 4 * skill) for s in self.ships],
            "kind": [d.read_u32(e + 0x368) for e in self.crafts],
            "track_len": d.read_f32(d.read_u32(self.crafts[0] + 0x8C0)),
            "heap": [[d.read_u32(o + 0x44), d.read_u32(o + 0x4C)] for o in self.weapon_ai],
            "held_byte": [(d.read_u32(c + 0x14) >> 16) & 0xFF for c in self.controls],
        }

    def requests(self):
        out = [(self.manager + 0x7C0, 16)]
        for entity, record, controls, body in zip(self.crafts, self.records, self.controls, self.bodies):
            out += [(entity + 0x80, 16), (entity + 0x830, 4), (entity + 0x860, 4), (entity + 0x8D8, 4)]
            out += [(entity + 0x91C, 4), (entity + 0xAC8, 4), (record + 0x1B8, 12), (controls + 0x14, 4)]
            out += [(body + 0x30, 12), (body + 0x140, 12)]
        return out + [(o, 0x68) for o in self.weapon_ai]

    def row(self, data):
        """One sample: `c` per craft, `ai` per weapon-AI object."""
        crafts, at = [], 1
        for _ in self.crafts:
            pool, clock, flags, kills, distance, crossings, record, controls, position, velocity = data[at : at + 10]
            at += 10
            crafts.append([
                round(unpack("f", pool, 8), 3), unpack("I", pool, 12), unpack("I", flags),
                unpack("I", kills), round(unpack("f", distance), 1), unpack("I", crossings),
                hex(unpack("I", record)), unpack("i", record, 4), controls[1], controls[3],
                [round(v, 1) for v in struct.unpack("<3f", position)],
                [round(v, 1) for v in struct.unpack("<3f", velocity)],
                round(unpack("f", clock), 3),
            ])  # fmt: skip
        floats = lambda o, *offsets: [round(unpack("f", o, x), 2) for x in offsets]  # noqa: E731
        ai = [
            floats(o, 0x2C) + [unpack("I", o, 0x34), unpack("I", o, 0x38)]
            + floats(o, 0x3C, 0x40) + [o[0x52]] + floats(o, 0x54, 0x60)
            for o in data[at:]
        ]  # fmt: skip
        return {
            "t": round(unpack("f", data[0]), 3),
            "st": unpack("I", data[0], 8),
            "sub": unpack("I", data[0], 12),
            "c": crafts,
            "ai": ai,
        }


def connect(port):
    for _ in range(30):
        try:
            return Debugger(port, connect_timeout=30)
        except OSError:
            time.sleep(3)
    raise SystemExit(f"no PPSSPP debugger on port {port}")


def log_race(d, args, path):
    """Samples the race under way to its end, then appends its damage lines."""
    d.brk()
    for armed in d.call("cpu.breakpoint.list")["breakpoints"]:
        d.remove_breakpoint(armed["address"])
    field = Field(d)
    start = os.path.getsize(args.log)
    d.call("cpu.breakpoint.add", address=SHIP_DAMAGE, enabled=False, log=True, logFormat=DAMAGE_LINE)
    requests, began, dropped, row = field.requests(), time.time(), 0, None
    with open(path, "w") as out:
        out.write(json.dumps(field.head(d)) + "\n")
        while time.time() - began < RACE_WALL_CAP:
            try:
                d.resume()
                time.sleep(args.gap)
                d.brk()
                row = field.row(read_many(d, requests))
            except (TimeoutError, OSError):
                dropped += 1
                if dropped > 8:
                    break
                d.close()
                time.sleep(2)
                d = connect(args.port)
                continue
            out.write(json.dumps(row, separators=(",", ":")) + "\n")
            if row["st"] >= ENDED:
                break
        d.remove_breakpoint(SHIP_DAMAGE)
        d.resume()
        time.sleep(0.5)
        with open(args.log, errors="replace") as log:
            log.seek(start)
            for line in log:
                if TAG in line:
                    out.write(json.dumps({"dmg": line.split(TAG)[1].split()}) + "\n")
    print(path, "kills", [c[3] for c in row["c"]] if row else None, f"wall {time.time() - began:.0f} s", flush=True)
    return d


def race_state(d):
    manager = d.read_u32(RACE_MANAGER)
    return d.read_u32(manager + 0x7C8) if 0x08800000 <= manager < 0x0A000000 else None


def press(d, button, wait):
    d.press(button, duration=6)
    time.sleep(wait)


def to_end_menu(d):
    """From a race under way or finished to the end menu, giving a race still running its winner."""
    end = time.time() + 300
    while time.time() < end:
        name = d.state_name() or ""
        if name == "EndRace Menu":
            time.sleep(3)
            return
        if "InGame" in name and race_state(d) == RACING:
            craft = d.read_u32(d.read_u32(RACE_MANAGER) + 0x78)
            d.brk()
            d.write_u32(craft + 0x8D8, d.read_u32(KILL_TARGET))
            d.resume()
            time.sleep(3)
        elif "EndRace" in name or "Race End" in name or race_state(d) == ENDED:
            press(d, "cross", 2.0)
        else:
            time.sleep(1)
    raise SystemExit(f"no end menu, still in {d.state_name()!r}")


def race_again(d, level):
    press(d, "down", 0.8)
    for _ in range(3):
        press(d, "left", 0.4)
    for _ in range(level):
        press(d, "right", 0.5)
    press(d, "cross", 4)
    end = time.time() + 180
    while time.time() < end:
        name = d.state_name() or ""
        if "InGame" in name and race_state(d) == RACING:
            if d.read_u32(SKILL) != level:
                raise SystemExit(f"the race runs at difficulty {d.read_u32(SKILL)}, not {level}")
            return
        press(d, "cross", 1.5) if "Description" in name else time.sleep(0.5)
    raise SystemExit(f"the race never began, still in {d.state_name()!r}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--log", required=True, help="the file PPSSPP's standard output goes to")
    parser.add_argument("--level", type=int, choices=(0, 1, 2), default=1)
    parser.add_argument("--count", type=int, default=8)
    parser.add_argument("--gap", type=float, default=0.05, help="wall seconds between samples")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    d = connect(args.port)
    d.resume()
    for index in range(args.count):
        to_end_menu(d)
        race_again(d, args.level)
        d = log_race(d, args, args.out / f"level{args.level}-{index:02}.jsonl")
    d.close()


if __name__ == "__main__":
    main()
