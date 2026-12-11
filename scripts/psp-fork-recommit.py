#!/usr/bin/env python3
"""Pulse PSP: how often the original's AI re-commits its side of a fork, per fork passage.

`Ai_ChooseBranch` (`0x08854920`) writes the excluded path `ai+0x60` from three places: the coin in
state 0 (`0x08854a4c`), the reset past the merge (`0x08854ad8`) and the state-2 re-commit
(`0x08854e1c`). `capture` arms one halting execution breakpoint at `0x08854e10`, the first
instruction of the re-commit block (reached only when the sibling scores better), and logs every hit
with the slot, the lap cursor (`racer+0x248`: track, path, point), position, velocity and the two
scores (`f12` the sibling's, `f20` the craft's own). Between hits it stops the CPU every `--every`
seconds and snapshots every racer's `ai+0x58/+0x5c/+0x60`, cursor and lap word (`craft+0xacc`),
which is how the coins are counted: a racer entering state 1 is one coin, one fork passage. It also
arms logging write memchecks on each `ai+0x60` as a second counter (PCs in PPSSPP's stdout log, read
from `--log` past the offset recorded at arming); on PPSSPP v1.20.4 they logged on one capture of
three, so the snapshot count is the primary one.

`summary` turns one or more captures into passages and re-commits per race lap, split by the side
the coin chose (`excl == 1`: path 0, the primary).
`docs/ghidra/functions/psp-pulse-usa/ai-branch-choice.md`, "Re-commits on `05_Track`, measured".

    uv run --with websocket-client python3 scripts/psp-fork-recommit.py capture --port P \\
        --log data/scratch/<lane>/pp/ppsspp.log --out data/scratch/<lane>/run1.jsonl --wall 420
    python3 -I scripts/psp-fork-recommit.py summary data/scratch/<lane>/run1.jsonl ...

Start it right after `psp-drive.py restart` so the first passage is race lap 1. Raw captures are
derived game data: keep them under `data/`.
"""

import argparse
import collections
import json
import os
import re
import struct
import sys
import time
from pathlib import Path

RACERS, STRIDE, COUNT = 0x08B34420, 0x370, 0x08B35FA0
CLOCK = 0x08B344B0
SKILL, WEAPONS = 0x08B31044, 0x08B30FA8
RECOMMIT_BLOCK = 0x08854E10
PCS = {"08854a4c": "coin", "08854ad8": "reset", "08854e1c": "recommit"}


def f32(u):
    return struct.unpack("<f", struct.pack("<I", u & 0xFFFFFFFF))[0]


def regs(dbg):
    out = {}
    for c in dbg.call("cpu.getAllRegs")["categories"]:
        out.update(dict(zip(c["registerNames"], c["uintValues"])))
    return out


def pose(dbg, craft):
    body = dbg.read_u32(craft + 0x794)
    pos = struct.unpack("<3f", dbg.read(body + 0x30, 12))
    vel = struct.unpack("<3f", dbg.read(body + 0x140, 12))
    return [round(v, 2) for v in pos], [round(v, 2) for v in vel]


def racer_rows(dbg, racers):
    rows = []
    for i, (r, craft, ai) in enumerate(racers):
        _, path, point, _ = struct.unpack("<4I", dbg.read(r + 0x248, 16))
        state, p5c, excl = struct.unpack("<3i", dbg.read(ai + 0x58, 12))
        pos, _ = pose(dbg, craft)
        rows.append({"slot": i, "lap": dbg.read_u32(craft + 0xACC), "state": state, "p5c": p5c,
                     "excl": excl, "path": path, "point": point, "pos": pos})
    return rows


def topology(dbg, racers):
    """Each path's entry and exit junction as path indices (`prev0, prev1, next0, next1`)."""
    track = dbg.read_u32(racers[0][0] + 0x248)
    paths = dbg.read_u32(dbg.read_u32(track + 4) + 0x10)
    out = []
    p = 0
    while True:
        rec = struct.unpack("<8I", dbg.read(paths + p * 0x20, 0x20))
        if not 0x08000000 <= rec[3] < 0x0A000000 or p >= 16:
            break
        row = {"path": p, "points": rec[0]}
        for name, at in (("entry", rec[3]), ("exit", rec[4])):
            j = struct.unpack("<4I", dbg.read(at, 16))
            row[name] = [((v - paths) // 0x20) if v else None for v in j]
        out.append(row)
        p += 1
    return out


def capture(a):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from ppsspp_debugger import Debugger

    dbg = Debugger(a.port)
    dbg.brk()
    out = open(a.out, "w")

    def emit(kind, **kw):
        kw.update(kind=kind, wall=round(time.time(), 3))
        out.write(json.dumps(kw) + "\n")
        out.flush()

    racers = []
    for i in range(dbg.read_u32(COUNT)):
        r = RACERS + i * STRIDE
        racers.append((r, dbg.read_u32(r), dbg.read_u32(r + 4)))
    by_ai = {ai: i for i, (_, _, ai) in enumerate(racers)}
    players = [i for i, (_, _, ai) in enumerate(racers) if dbg.read_u8(ai + 0xA8)]
    for b in dbg.call("memory.breakpoint.list")["breakpoints"]:
        dbg.call("memory.breakpoint.remove", address=b["address"], size=b["size"])
    for b in dbg.call("cpu.breakpoint.list")["breakpoints"]:
        dbg.remove_breakpoint(b["address"])
    for _, _, ai in racers:
        dbg.call("memory.breakpoint.add", address=ai + 0x60, size=4, enabled=False, log=True,
                 read=False, write=True, change=False)
    log_offset = os.path.getsize(a.log) if a.log else 0
    dbg.add_breakpoint(RECOMMIT_BLOCK)
    emit("start", racers=[[hex(r), hex(c), hex(ai)] for r, c, ai in racers], players=players,
         skill=dbg.read_u32(SKILL), weapons=dbg.read_u8(WEAPONS), log=a.log, log_offset=log_offset,
         clock=dbg.read_f32(CLOCK), state=dbg.state_name(), rows=racer_rows(dbg, racers),
         topology=topology(dbg, racers))
    print("armed: %d racers, players %s, g_skill_level %d" % (len(racers), players, dbg.read_u32(SKILL)))
    start = time.time()
    hits = 0
    last_print = 0.0
    try:
        while time.time() - start < a.wall:
            # `ppsspp-debugger.md`, "`cpu.stepping` is rebroadcast": drain before resuming.
            dbg.call("cpu.status")
            dbg.pending = []
            dbg.call("cpu.resume")
            hit = False
            try:
                dbg.wait_for_break(RECOMMIT_BLOCK, timeout=a.every)
                hit = True
            except TimeoutError:
                dbg.brk()
                hit = dbg.call("cpu.status")["pc"] == RECOMMIT_BLOCK
            clock = dbg.read_f32(CLOCK)
            if hit:
                g = regs(dbg)
                slot = by_ai.get(g["s0"], -1)
                if slot < 0:
                    emit("recommit", clock=clock, slot=-1, s0=hex(g["s0"]))
                    continue
                r, craft, ai = racers[slot]
                _, path, point, _ = struct.unpack("<4I", dbg.read(r + 0x248, 16))
                state, p5c, excl = struct.unpack("<3i", dbg.read(ai + 0x58, 12))
                pos, vel = pose(dbg, craft)
                hits += 1
                emit("recommit", clock=clock, slot=slot, path=path, point=point, state=state, p5c=p5c,
                     excl=excl, pos=pos, vel=vel, f12=f32(g["f12"]), f20=f32(g["f20"]),
                     lap=dbg.read_u32(craft + 0xACC))
                print("re-commit slot %d path %d point %d sibling %.2f own %.2f" %
                      (slot, path, point, f32(g["f12"]), f32(g["f20"])), flush=True)
            else:
                rows = racer_rows(dbg, racers)
                emit("snap", clock=clock, state=dbg.state_name(), rows=rows)
                if time.time() - last_print > 20:
                    last_print = time.time()
                    print("clock %.1f laps %s" % (clock, [x["lap"] for x in rows]), flush=True)
                if a.log and os.path.getsize(a.log) - log_offset > 200_000_000:
                    print("log past 200 MB, stopping")
                    break
    finally:
        dbg.brk()
        dbg.remove_breakpoint(RECOMMIT_BLOCK)
        for b in dbg.call("memory.breakpoint.list")["breakpoints"]:
            emit("memcheck", address=hex(b["address"]), hits=b.get("hits"))
            dbg.call("memory.breakpoint.remove", address=b["address"], size=b["size"])
        emit("end", clock=dbg.read_f32(CLOCK), hits=hits, log_end=os.path.getsize(a.log) if a.log else 0)
        dbg.resume()
        print("done: %d re-commits" % hits)


def passages(path):
    """Per slot, each fork passage: the lap word at its coin, the coin's `excl`, its re-commits."""
    ev = [json.loads(line) for line in open(path)]
    head = ev[0]
    cur, out = {}, collections.defaultdict(list)
    last = {r["slot"]: r for r in head["rows"]}
    for r in head["rows"]:
        if r["state"] == 1:
            cur[r["slot"]] = {"lap": r["lap"], "excl": r["excl"], "rc": [], "crossed": False}
            out[r["slot"]].append(cur[r["slot"]])
    for e in ev[1:]:
        if e["kind"] == "snap":
            for r in e["rows"]:
                s = r["slot"]
                if r["state"] == 1 and last[s]["state"] != 1:
                    cur[s] = {"lap": r["lap"], "excl": r["excl"], "rc": [], "crossed": False}
                    out[s].append(cur[s])
                if r["state"] == 2 and s in cur:
                    cur[s]["crossed"] = True
                last[s] = r
        elif e["kind"] == "recommit" and e.get("slot", -1) in cur:
            p = cur[e["slot"]]
            p["crossed"] = True
            p["rc"].append(e)
    return head, ev, out


def memcheck_counts(head, ev):
    """The memchecks' own count per PC, when they logged."""
    end = ev[-1]
    if not head.get("log") or end.get("log_end", 0) <= head["log_offset"]:
        return None
    ai = {int(r[2], 16) + 0x60 for r in head["racers"]}
    blob = open(head["log"], "rb").read()[head["log_offset"]:end["log_end"]].decode(errors="replace")
    c = collections.Counter()
    for m in re.finditer(r"CHK Write32\(CPU\) at ([0-9a-f]+) .*?PC=([0-9a-f]+)", blob):
        if int(m.group(1), 16) in ai:
            c[PCS.get(m.group(2), m.group(2))] += 1
    return dict(c)


def summary(a):
    total = collections.Counter()
    for path in a.captures:
        head, ev, out = passages(path)
        players = set(head["players"])
        laps = collections.defaultdict(collections.Counter)
        for s, ps in out.items():
            if s in players:
                continue
            for p in ps:
                if not p["crossed"]:
                    continue
                # The lap word reads 2 before the line; the coin of a passage is thrown in the lap
                # before it, so the passage is race lap `word - 1`.
                c = laps[p["lap"] - 1]
                c["passages"] += 1
                c["primary_coin"] += p["excl"] == 1
                c["primary_recommitted"] += p["excl"] == 1 and bool(p["rc"])
                c["alternate_recommitted"] += p["excl"] != 1 and bool(p["rc"])
                c["recommits"] += len(p["rc"])
        print(path, "g_skill_level", head["skill"], "weapons", head["weapons"])
        print("  lap passages primary_coin primary_recommitted alternate_recommitted recommits")
        for lap in sorted(laps):
            c = laps[lap]
            print("  %3d %8d %12d %19d %21d %9d" % (lap, c["passages"], c["primary_coin"],
                                                     c["primary_recommitted"], c["alternate_recommitted"],
                                                     c["recommits"]))
            total.update(c)
        points = sorted((e["path"], e["point"]) for ps in out.values() for p in ps for e in p["rc"])
        print("  re-commit cursor (path, point):", points)
        mc = memcheck_counts(head, ev)
        print("  memcheck log:", mc if mc is not None else "nothing logged")
    if total["passages"]:
        print("total", dict(total), "re-commits per passage %.2f" % (total["recommits"] / total["passages"]))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("capture")
    c.add_argument("--port", type=int, required=True)
    c.add_argument("--out", required=True)
    c.add_argument("--log", help="PPSSPP's stdout log, for the memcheck counter")
    c.add_argument("--every", type=float, default=4.0, help="snapshot interval, seconds of wall clock")
    c.add_argument("--wall", type=float, default=420.0)
    c.set_defaults(run=capture)
    s = sub.add_parser("summary")
    s.add_argument("captures", nargs="+")
    s.set_defaults(run=summary)
    a = ap.parse_args()
    a.run(a)


if __name__ == "__main__":
    main()
