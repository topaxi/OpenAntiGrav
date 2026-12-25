#!/usr/bin/env python3
"""The RSX command ring of HD's Cannon firing, frame by frame, on an attached RPCS3 with no GDB stub.

    source data/scratch/<lane>/env.sh
    scripts/emu-restore-state.sh <lane> data/saves/hd-fury/<weapons-on grid state> --no-gdb
    OAG_RPCS3_ATTACH=1 OAG_RPCS3_NO_GDB=1 uv run --with evdev python3 scripts/rpcs3-hd-cannon-ring.py --out DIR

Starts the race, writes the Cannon (`arm_cannon`, pickup state 3 and its rounds) into the player's slot, holds TRIANGLE and steps single
game frames, keeping each frame's picture, clock sidecar and command ring (`ring/`). Read a ring with
`scripts/rsx-draw-list.py DIR/ring STEM --samplers --const 467` (`docs/ghidra/functions/ps3-hdfury-eu/
particle-render.md`, "Which program each particle draw binds"). Raw captures stay under `data/`.
"""
import argparse
import glob
import importlib.util
import json
import struct
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, HERE / file)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


rocket = load("rpcs3_hd_rocket_film", "rpcs3-hd-rocket-film.py")
ring = load("rpcs3_hd_particle_ring", "rpcs3-hd-particle-ring.py")
drive, place, film = rocket.drive, rocket.place, rocket.film
import compare_env  # noqa: E402
import ps3_pose  # noqa: E402
import rpcs3_hd_field  # noqa: E402
import rsx_fifo  # noqa: E402

TRIANGLE_STRIP = 6


def strip_spans(read, out, stem):
    """The vertex bytes of the frame's short triangle strips (the Cannon's quads are 4-vertex strips,
    which the particle ring's `QUADS` walk skips)."""
    walk = rsx_fifo.Walk(rsx_fifo.Mem.load(sorted(glob.glob("%s/%s-4*.bin" % (out / "ring", stem)))))
    regs, prim, batches, spans = {}, 0, [], set()
    for _pos, method, noninc, args in walk.run(0x1000):
        for i, v in enumerate(args):
            regs[method if noninc else method + 4 * i] = v
        if method == 0x1814:
            batches += [((a & 0xFFFFFF), (a >> 24) + 1) for a in args]
        if method != 0x1808:
            continue
        if args[0]:
            prim, batches = args[0], []
        elif prim == TRIANGLE_STRIP and batches and sum(c for _, c in batches) <= 8:
            fmt, off = regs.get(0x1740, 0), regs.get(0x1680, 0)
            stride = (fmt >> 8) & 0xFF
            base = (rocket.FIFO if off >> 31 else rocket.LOCAL) + (off & 0x7FFFFFFF)
            lo = min(f for f, _ in batches)
            spans.add((base + lo * stride, sum(c for _, c in batches) * stride))
    for addr, size in sorted(spans):
        (out / "ring" / ("%s-%08x.bin" % (stem, addr))).write_bytes(read(addr, size))
    return len(spans)


def pose_now(gdb, mem, ship, body, pressed):
    """The pose, field and camera candidates of this stop, in the shape `scripts/hd-weapon-pair.py` reads."""
    pose = place.read_pose(gdb, body)
    pose["race_clock_s"] = mem.f32(ship + film.LAP_CLOCK)
    pose["fire_clock_before_s"] = pose["fire_clock_after_s"] = pressed
    pose["field"] = rpcs3_hd_field.field_rows(mem)
    candidates = []
    for chain, size in drive.PUSHBUFFER_REGIONS:
        at = drive.resolve_chain(gdb, chain)
        if at:
            candidates.extend(ps3_pose.packet_candidates(gdb.read(at, size), base=at))
    return pose, candidates


def shoot(session, gdb, mem, args, out):
    gdb.pause()
    for _ in range(60):
        try:
            ship, body = place.find_player(gdb)
            clock = mem.f32(ship + film.LAP_CLOCK)
        except RuntimeError:
            clock = 0.0
        if clock >= args.fire_after:
            break
        gdb.resume()
        if clock < 0.5:
            session.tap("cross", settle=6)
        else:
            time.sleep(2)
        gdb.pause()
    else:
        sys.exit("the race never reached %.1f s on the lap clock" % args.fire_after)
    slot = place.u32(gdb.read(ship + film.AUTOPILOT_SLOT, 4))
    ring.arm_cannon(gdb.read, gdb, slot)
    session.pad.set("cross", True)
    pressed = mem.f32(ship + film.LAP_CLOCK)
    session.pad.set("triangle", True)
    shots = []
    for n in range(args.frames):
        clock0 = mem.f32(ship + film.LAP_CLOCK)
        gdb.resume()
        deadline = time.time() + 20.0
        while time.time() < deadline and mem.f32(ship + film.LAP_CLOCK) - clock0 < args.stride / 60 - 1e-4:
            time.sleep(0.002)
        gdb.pause()
        time.sleep(0.5)
        stem = "c%02d" % n
        shot, _clock = drive.grab_with_clock(out / (stem + ".png"), trim=True)
        pose, candidates = pose_now(gdb, mem, ship, body, pressed)
        shots.append((n, shot, candidates, pose))
        quads = rocket.ring_dump(gdb.read, out, stem)
        strips = strip_spans(gdb.read, out, stem)
        print("%s lap clock %.3f, %d QUADS draw(s), %d short strip span(s)" % (
            stem, mem.f32(ship + film.LAP_CLOCK), quads, strips), flush=True)
    session.pad.set("triangle", False)
    session.pad.set("cross", False)
    picks = ps3_pose.pick_camera([c for _, _, c, _ in shots])
    for (n, shot, _, pose), (camera, reason, count) in zip(shots, picks):
        record = drive.describe(camera, reason, count, drive.track_name(), shot, None, None, pose)
        (out / ("%02d.json" % n)).write_text(json.dumps(record, indent=2) + "\n")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--fire-after", type=float, default=5.0, help="lap clock seconds before the Cannon is given")
    ap.add_argument("--frames", type=int, default=12, help="stops to keep")
    ap.add_argument("--stride", type=int, default=3, help="game frames run between stops")
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    with drive.Session("attached", str(args.out / "logs")) as session:
        if not session.attach:
            sys.exit("attach to a `serve` (OAG_RPCS3_ATTACH=1): this script does not boot")
        compare = compare_env.platform("hd-fury")
        rocket.pair.set_window(*compare["output"])
        handle = session.open_mem()
        gdb = rocket.Frozen(session.proc.pid, handle)
        try:
            shoot(session, gdb, rpcs3_hd_field.Mem(handle), args, args.out)
        finally:
            if gdb.stopped:
                gdb.resume()


if __name__ == "__main__":
    main()
