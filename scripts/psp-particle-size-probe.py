#!/usr/bin/env python3
"""Fire a Missile by a real press and log every update of chosen particles in Wipeout Pulse (USA, PPSSPP).

Breaks at `0x088f6964` in `ParticleSystem_UpdateParticles` (`s1` the particle, `s3` the
instance), after the drawn size `+0x70` is written and before the channel vector is integrated,
and checks each particle's drawn size against two models: the baked one-segment step and the
size keys read at the age. Load a time-trial grid state first (`scripts/psp-state.py`); the
script waits for the throttle gate, then presses square 120 frames after it.

    python3 scripts/psp-particle-size-probe.py --port 45696 --out data/scratch/<lane>/drift.json \
        --size-lo 0.3 --size-hi 1.0 --hits 2600

The default `--size-lo/--size-hi` pick `WO_MISSILE_BOUNCE`'s `drift_down`
(`docs/ghidra/functions/psp-pulse-usa/particle-channels.md`, "Read live").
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

_spec = importlib.util.spec_from_file_location("psp_weapon_pair", HERE / "psp-weapon-pair.py")
pair = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pair)

AFTER_DRAW_SIZE = 0x088F6964
# `DAT_08b6207c`: this update's step in seconds.
DT_SECONDS = 0x08B6207C


def float_bits(value):
    return struct.unpack("<I", struct.pack("<f", value))[0]


def press_missile(dbg, frames_after_go):
    dbg.resume()
    dbg.hold(cross=True)
    go = None
    frame = 0
    for _, _ in dbg.each_hit(pair.WEAPONS_DISPATCH_FIRE, 6000, timeout=60):
        manager = dbg.read_u32(pair.RACE_MANAGER)
        player = dbg.read_u32(manager + pair.PLAYER_OFFSET) if pair.ram(manager) else 0
        if not pair.ram(player):
            continue
        record = dbg.read_u32(player + pair.RECORD_OFFSET)
        craft = dbg.read_u32(player + pair.ENTITY_CRAFT)
        if not (pair.ram(record) and pair.ram(craft)):
            continue
        throttle = struct.unpack("<f", dbg.read(craft + pair.THROTTLE, 4))[0]
        if go is None and throttle > 0.0:
            go = frame
        if go is not None and frame - go >= frames_after_go:
            dbg.write_u32(record + pair.TARGET_WORD, pair.HELD_IDS[pair.BITS["missile"]])
            dbg.hold(cross=True, square=True)
            return
        frame += 1
        if frame > 900:
            break
    raise SystemExit("the throttle gate never lifted")


def read_resource(dbg, address):
    block = dbg.read(address + 0x4D8, 0x90)
    count = max(0, min(struct.unpack_from("<i", block, 8)[0], 16))
    times = struct.unpack("<32f", dbg.read(address + 0x9F0, 128))
    rates = struct.unpack("<64f", dbg.read(address + 0xA70, 256))
    used = next((i + 1 for i, t in enumerate(times) if t > 1e30), 32)
    return {
        "lo": struct.unpack_from("<f", block, 0xC)[0],
        "hi": struct.unpack_from("<f", block, 0x10)[0],
        "keys": [struct.unpack_from("<2f", block, 0x14 + 8 * k) for k in range(count)],
        "times": times[:used],
        "size_rates": [rates[4 * k + 1] for k in range(used)],
        "start": struct.unpack("<4f", dbg.read(address + 0xC70, 16)),
    }


def probe(dbg, condition, hits):
    rows, resources = [], {}
    dbg.brk()
    dbg.add_breakpoint(AFTER_DRAW_SIZE, condition)
    dbg.resume()
    try:
        for _ in range(hits):
            try:
                dbg.wait_for_break(AFTER_DRAW_SIZE, timeout=12)
            except TimeoutError:
                break
            regs = pair.gpr(dbg)
            particle, instance = regs["s1"], regs["s3"]
            raw = dbg.read(particle, 0xA0)
            at = lambda offset: struct.unpack_from("<f", raw, offset)[0]
            resource = dbg.read_u32(instance + 0x20)
            if resource not in resources:
                resources[resource] = read_resource(dbg, resource)
            rows.append(
                {
                    "particle": particle,
                    "resource": resource,
                    "dt_s": dbg.read_f32(DT_SECONDS),
                    "severity": dbg.read_f32(instance + 0x34),
                    "segment": struct.unpack_from("<I", raw, 0x30)[0],
                    "drawn": at(0x70),
                    "age": at(0x90),
                    "life_max_s": at(0x88),
                }
            )
            dbg.resume()
    finally:
        if not dbg.is_stepping():
            dbg.brk()
        dbg.remove_breakpoint(AFTER_DRAW_SIZE)
        dbg.hold(cross=False, square=False)
        dbg.resume()
    return rows, resources


def keys_at(resource, age):
    keys = resource["keys"]
    if age <= keys[0][0]:
        value = keys[0][1]
    elif age >= keys[-1][0]:
        value = keys[-1][1]
    else:
        for (t0, v0), (t1, v1) in zip(keys, keys[1:]):
            if age <= t1:
                value = v0 if t1 == t0 else v0 + (v1 - v0) * (age - t0) / (t1 - t0)
                break
    return resource["lo"] + (resource["hi"] - resource["lo"]) * value


def report(rows, resources):
    """The largest and mean error of each model over every particle seen from its birth."""
    particles, current = [], {}
    for row in rows:
        known = current.get(row["particle"])
        if known is None or row["age"] <= known[-1]["age"]:
            known = []
            particles.append(known)
            current[row["particle"]] = known
        known.append(row)
    stepped, keyed, segments_wrong = [], [], 0
    for history in particles:
        resource = resources[history[0]["resource"]]
        if history[0]["age"] > 0.05:
            continue
        value, segment, last_age = resource["start"][1], 0, 0.0
        for row in history:
            age = row["age"]
            step, last_age = age - last_age, age
            times = resource["times"]
            if segment + 1 < len(times) and age > times[segment + 1]:
                segment += 1
            segments_wrong += segment != row["segment"]
            stepped.append(abs(value * row["severity"] - row["drawn"]))
            keyed.append(abs(keys_at(resource, age) * row["severity"] - row["drawn"]))
            value += resource["size_rates"][segment] * step
    if not stepped:
        print("no particle was seen from its birth")
        return
    print("updates %d, particles %d, segment mismatches %d" % (len(stepped), len(particles), segments_wrong))
    print("stepped:     max error %.2g mean %.2g" % (max(stepped), sum(stepped) / len(stepped)))
    print("keys at age: max error %.2g mean %.2g" % (max(keyed), sum(keyed) / len(keyed)))
    mean_dt = sum(r["dt_s"] for r in rows) / len(rows)
    print("dt seconds: mean %.5f" % mean_dt)


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--size-lo", type=float, default=0.3)
    parser.add_argument("--size-hi", type=float, default=1.0)
    parser.add_argument("--hits", type=int, default=2600)
    parser.add_argument("--go-offset", type=int, default=120)
    args = parser.parse_args()
    condition = "[[s3+0x20]+0x4e4]==%#x && [[s3+0x20]+0x4e8]==%#x" % (
        float_bits(args.size_lo),
        float_bits(args.size_hi),
    )
    args.out.parent.mkdir(parents=True, exist_ok=True)
    dbg = Debugger(args.port)
    try:
        press_missile(dbg, args.go_offset)
        rows, resources = probe(dbg, condition, args.hits)
    finally:
        dbg.close()
    args.out.write_text(json.dumps({"resources": resources, "rows": rows}))
    if rows:
        report(rows, resources)
    print("wrote %s (%d rows)" % (args.out, len(rows)))


if __name__ == "__main__":
    main()
