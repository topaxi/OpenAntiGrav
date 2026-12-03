#!/usr/bin/env python3
"""Fire a Missile and log every update of chosen particles in Wipeout Pure (USA, PPSSPP).

Breaks at `0x0893e998` in `ParticleSystem_UpdateParticles` (`s2` the particle, `s4` the
instance), after the drawn size `+0x70` is written and before the channel vector is
integrated, and checks each drawn size against two models: the baked one-segment step and the
size keys read at the age. Run it while the countdown of a Time Trial is still on (a
`*-restart.ppst` state, `scripts/psp-state.py load`); it holds cross and grants the Missile
after `--skip` game updates, as `psp-pure-weapon-fire.py` does.

    uv run --with websocket-client python3 scripts/psp-pure-particle-size-probe.py \\
        --port 45796 --out data/scratch/<lane>/drift.json

`--size-lo/--size-hi` pick the emitter by its size block; the defaults are
`WO_MISSILE_BOUNCE`'s `drift_down`
(`docs/ghidra/functions/psp-pure-usa/particle-channels.md`, "Read live").
"""

import argparse
import importlib.util
import json
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from ppsspp_debugger import Debugger  # noqa: E402

_spec = importlib.util.spec_from_file_location("psp_particle_size", HERE / "psp-particle-size-probe.py")
pulse = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pulse)

SHIP_UPDATE_WEAPONS = 0x0892935C
AFTER_DRAW_SIZE = 0x0893E998
# `lui s7, imm` and `lwc1 f13, imm(s7)`: the update's step in seconds, as relocated at load.
STEP_LUI = 0x0893E4E4
STEP_LOAD = 0x0893E6BC
MISSILE = 2


def gpr(dbg):
    reply = dbg.call("cpu.getAllRegs")
    category = next(c for c in reply["categories"] if c["name"] == "GPR")
    return dict(zip(category["registerNames"], category["uintValues"]))


def step_address(dbg):
    high, load = dbg.read_u32(STEP_LUI), dbg.read_u32(STEP_LOAD)
    if high >> 26 != 0x0F or load >> 26 != 0x31:
        raise SystemExit("not the lui/lwc1 pair: %#x %#x" % (high, load))
    offset = load & 0xFFFF
    return (((high & 0xFFFF) << 16) + offset - (0x10000 if offset & 0x8000 else 0)) & 0xFFFFFFFF


def fire(dbg, skip):
    dbg.hold(cross=True)
    for index, _ in dbg.each_hit(SHIP_UPDATE_WEAPONS, skip + 1, timeout=60.0):
        if index < skip:
            continue
        ship = gpr(dbg)["a0"]
        holder = dbg.read_u32(ship + 0xD0)
        record = dbg.read_u32(dbg.read_u32(ship + 200) + 0x48)
        dbg.write_u32(holder + 0x1D8, MISSILE)
        dbg.write(record + 0x15, bytes([1]))
        print("granted the Missile at update %d (ship %#x)" % (index, ship), file=sys.stderr)


def probe(dbg, condition, hits, step_at):
    rows, resources = [], {}
    dbg.brk()
    dbg.add_breakpoint(AFTER_DRAW_SIZE, condition)
    dbg.resume()
    try:
        for _ in range(hits):
            try:
                dbg.wait_for_break(AFTER_DRAW_SIZE, timeout=15)
            except TimeoutError:
                break
            regs = gpr(dbg)
            particle, instance = regs["s2"], regs["s4"]
            raw = dbg.read(particle, 0xA0)
            at = lambda offset: struct.unpack_from("<f", raw, offset)[0]
            resource = dbg.read_u32(instance + 0x20)
            if resource not in resources:
                resources[resource] = pulse.read_resource(dbg, resource)
            rows.append(
                {
                    "particle": particle,
                    "resource": resource,
                    "dt_s": dbg.read_f32(step_at),
                    "severity": dbg.read_f32(instance + 0x34),
                    "segment": struct.unpack_from("<I", raw, 0x30)[0],
                    "drawn": at(0x70),
                    "age": at(0x90),
                    "rate": at(0x94),
                    "life_s": at(0x88),
                }
            )
            dbg.resume()
    finally:
        if not dbg.is_stepping():
            dbg.brk()
        dbg.remove_breakpoint(AFTER_DRAW_SIZE)
        dbg.hold(cross=False)
        dbg.resume()
    return rows, resources


def histories(rows):
    """Each particle's rows from its first update: a new one starts when a slot's age falls back."""
    out, current = [], {}
    for row in rows:
        known = current.get(row["particle"])
        if known is None or row["age"] <= known[-1]["age"]:
            known = []
            out.append(known)
            current[row["particle"]] = known
        known.append(row)
    # Born inside the capture: the first logged age is one update's worth.
    return [h for h in out if h[0]["age"] <= 1.01 * h[0]["dt_s"] * h[0]["rate"] + 1e-6]


def stepped_replay(resource, history):
    value, segment, last_age = resource["start"][1], 0, 0.0
    for row in history:
        age = row["age"]
        step, last_age = age - last_age, age
        times = resource["times"]
        if segment + 1 < len(times) and age > times[segment + 1]:
            segment += 1
        yield row, value, segment
        value += resource["size_rates"][segment] * step


def report(rows, resources):
    born = histories(rows)
    stepped, keyed, wrong = [], [], 0
    for history in born:
        resource = resources[history[0]["resource"]]
        for row, value, segment in stepped_replay(resource, history):
            wrong += segment != row["segment"]
            stepped.append(abs(value * row["severity"] - row["drawn"]))
            keyed.append(abs(pulse.keys_at(resource, row["age"]) * row["severity"] - row["drawn"]))
    if not stepped:
        print("no particle was seen from its birth")
        return
    mean_dt = sum(r["dt_s"] for r in rows) / len(rows)
    print("updates %d, particles %d, segment mismatches %d" % (len(stepped), len(born), wrong))
    print("step seconds: mean %.5f min %.5f max %.5f" % (mean_dt, min(r["dt_s"] for r in rows), max(r["dt_s"] for r in rows)))
    for label, errors in (
        ("replay of the original's steps", stepped),
        ("keys at the age", keyed),
    ):
        print("%-32s max error %.2g mean %.2g" % (label + ":", max(errors), sum(errors) / len(errors)))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--size-lo", type=float, default=0.3)
    parser.add_argument("--size-hi", type=float, default=1.0)
    parser.add_argument("--hits", type=int, default=2600)
    parser.add_argument("--skip", type=int, default=205)
    args = parser.parse_args()
    condition = "[[s4+0x20]+0x4e4]==%#x && [[s4+0x20]+0x4e8]==%#x" % (
        pulse.float_bits(args.size_lo),
        pulse.float_bits(args.size_hi),
    )
    args.out.parent.mkdir(parents=True, exist_ok=True)
    dbg = Debugger(args.port)
    try:
        step_at = step_address(dbg)
        print("step global %#x" % step_at, file=sys.stderr)
        fire(dbg, args.skip)
        rows, resources = probe(dbg, condition, args.hits, step_at)
    finally:
        dbg.close()
    args.out.write_text(json.dumps({"resources": resources, "rows": rows}))
    if rows:
        report(rows, resources)
    print("wrote %s (%d rows)" % (args.out, len(rows)))


if __name__ == "__main__":
    main()
