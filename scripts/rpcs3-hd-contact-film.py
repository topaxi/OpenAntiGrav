#!/usr/bin/env python3
"""A film of HD's contact sparks, a wall scrape or a craft-to-craft contact, with the particle draws' command ring.

    source data/scratch/<lane>/env.sh    # (no OAG_RPCS3_GDB: `emu-hd-race-walk.sh` keeps the stub off)
    scripts/emu-hd-race-walk.sh <lane> 8 0 0                      # Talon's Junction, the Fury Feisar, on the grid
    OAG_RPCS3_ATTACH=1 uv run --with evdev python3 scripts/emu-run.py -- \\
        python3 scripts/rpcs3-hd-contact-film.py --out DIR --mode wall [--side 1] [--drift 1.5]
    ... --mode pair [--back 3]
    ... --mode floor [--drift 3] [--hold 3]      # `--drift 0` is the no-push control

An attached RPCS3 in a running race (START RACE is tapped until the lap clock runs). CROSS is held, so the
player accelerates. `--mode wall` shifts the player's body `--drift` units a game frame along its own right row (`--side` 1 or -1) until
the contact words report a wall record, then `--hold` frames more; `--mode pair` holds the player `--back`
units behind the nearest rival ahead, sharing its velocity and basis, as `rpcs3-hd-missile-film.py` does. `--mode floor`
pushes the body `--drift` units into the road along its own down axis for the first `--hold` frames (the push of
`rpcs3-hd-floor-spark-ride.py`, which needs a gdb stub) and keeps every frame from the first push. From the first
frame the craft's contact words read a contact (`ship + 0x690c` the frame's largest impulse, `ship + 0x6910`
the record's word 0: zero for a wall, non-zero for a craft; `collision-cues.md`) it keeps every game frame for
`--frames`: the screenshot, the command ring with the vertex spans of its `QUADS` draws (`ring/`), mip level 0 of
every texture a particle draw binds (`tex/`), the player's and every craft's pose and the contact words. A stop
often catches the ring with no particle draw in it: such a frame keeps its screenshot only. The screenshot
lags the ring (the ring is the frame being built, the picture the last one presented): pair a ring with a later picture. `scripts/hd-particle-quads.py` and
`scripts/hd-particle-uv.py` read a film.

The emulator is stepped one game frame at a time off the lap clock (1/60 s a step), as `rpcs3-hd-particle-ring.py`
does. Evidence: docs/ghidra/functions/ps3-hdfury-eu/ship-collision-fx.md, "The spark's look against ours".
"""
import argparse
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


ring = load("rpcs3_hd_particle_ring", "rpcs3-hd-particle-ring.py")
rocket, film, drive, place = ring.rocket, ring.film, ring.drive, ring.place
import compare_env  # noqa: E402
import ps3_pose  # noqa: E402
import rpcs3_hd_field  # noqa: E402

IMPULSE = 0x690C
RECORD_WORD = 0x6910


def contact_words(mem, ship):
    return mem.f32(ship + IMPULSE), mem.u32(ship + RECORD_WORD)


def record_classes(mem, body):
    """The class word of each contact record in the body's ring (`body + 0x220`, `0x50` apart, count at `+0x4a0`):
    1 floor, 3 mag floor, 2 reset (`collision-cues.md`, "which records carry no friction")."""
    count = mem.u32(body + 0x4A0)
    return [count] + [mem.u32(body + 0x264 + 0x50 * i) for i in range(6)]


def run(session, gdb, mem, args, out):
    read = gdb.read
    for _ in range(60):
        gdb.pause()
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
    else:
        sys.exit("the race never reached %.1f s on the lap clock" % args.fire_after)
    session.pad.set("cross", True)
    if args.mode == "floor" and args.run_up > 0:
        end = mem.f32(ship + film.LAP_CLOCK) + args.run_up
        while mem.f32(ship + film.LAP_CLOCK) < end:
            gdb.resume()
            time.sleep(0.2)
            gdb.pause()
    rival_body = None
    if args.mode == "pair":
        for _ in range(600):
            best = film.nearest_ahead(gdb, ship, place.read_pose(gdb, body))
            if best:
                rival_body = best[2]
                break
            gdb.resume()
            time.sleep(0.5)
            gdb.pause()
        else:
            sys.exit("no rival ahead of the player")
    state = {"contact": False, "pushed": 0}

    def step():
        if args.mode == "floor":
            if state["pushed"] < args.hold:
                state["pushed"] += 1
                pose = place.read_pose(gdb, body)
                down = [-x for x in pose["rows"][1]]
                pos = tuple(pose["pos"][i] + down[i] * args.drift for i in range(3))
                place.write_pose(gdb, body, pos, [tuple(x) for x in pose["rows"]],
                                 sum(v * v for v in pose["vel"]) ** 0.5)
                vel = [pose["vel"][i] + down[i] * args.slam for i in range(3)]
                gdb.write(body + place.B_VELOCITY, struct.pack(">3f", *vel))
        elif rival_body is not None:
            film.place_behind(gdb, body, rival_body, args.back)
        elif not state["contact"] or state["pushed"] < args.hold:
            state["pushed"] += state["contact"]
            pose = place.read_pose(gdb, body)
            right = pose["rows"][0]
            pos = tuple(pose["pos"][i] + right[i] * args.drift * args.side for i in range(3))
            place.write_pose(gdb, body, pos, [tuple(x) for x in pose["rows"]],
                             sum(v * v for v in pose["vel"]) ** 0.5)
            gdb.write(body + place.B_VELOCITY, struct.pack(">3f", *pose["vel"]))
        clock0 = mem.f32(ship + film.LAP_CLOCK)
        gdb.resume()
        deadline = time.time() + 8.0
        while time.time() < deadline:
            now = mem.f32(ship + film.LAP_CLOCK)
            if now - clock0 >= 1.0 / 60 - 1e-4 or now < clock0:
                break
            time.sleep(0.002)
        else:
            gdb.pause()
            sys.exit("the lap clock stopped at %.4f" % clock0)
        gdb.pause()

    (out / "tex").mkdir(exist_ok=True)
    index = {}
    shots = {}
    frames = []
    trail = []
    first = None

    def sample(stem, n):
        quads = rocket.ring_dump(read, out, stem)
        if not quads:
            for stale in (out / "ring").glob("%s-*.bin" % stem):
                stale.unlink()
        time.sleep(args.flush)
        drive.screenshot(out / ("%s.png" % stem), trim=True)
        if quads:
            ring.dump_textures(read, out, stem, index)
        impulse, word = contact_words(mem, ship)
        candidates = []
        for chain, size in drive.PUSHBUFFER_REGIONS:
            at = drive.resolve_chain(gdb, chain)
            if at:
                candidates.extend(ps3_pose.packet_candidates(gdb.read(at, size), base=at))
        pose = place.read_pose(gdb, body)
        pose["race_clock_s"] = mem.f32(ship + film.LAP_CLOCK)
        pose["craft"] = film.craft_poses(gdb)
        frames.append((stem, out / ("%s.png" % stem), candidates, pose))
        shots[stem] = {"classes": record_classes(mem, body), "frame": n, "since_contact": n - first, "race_clock_s": mem.f32(ship + film.LAP_CLOCK),
                       "impulse": impulse, "record_word": word, "player": place.read_pose(gdb, body),
                       "craft": film.craft_poses(gdb), "quads_draws": quads}
        (out / "shots.json").write_text(json.dumps(shots, indent=1) + "\n")
        print("%s: %d QUADS draw(s), impulse %.2f word %#x" % (stem, quads, impulse, word), flush=True)

    for n in range(args.max_frames):
        step()
        impulse, word = contact_words(mem, ship)
        wall = args.mode == "wall" and impulse > 0 and word == 0
        pair = args.mode == "pair" and impulse > 0 and word != 0
        trail.append({"frame": n, "impulse": impulse, "word": word, "classes": record_classes(mem, body)})
        floor = args.mode == "floor"
        if first is None and (wall or pair or floor):
            first = n
            state["contact"] = True
            print("frame %d: %s contact, impulse %.2f" % (n, args.mode, impulse), flush=True)
        if first is not None:
            sample("c%03d" % (n - first), n)
            if n - first >= args.frames:
                break
    (out / "trail.json").write_text(json.dumps(trail) + "\n")
    picks = ps3_pose.pick_camera([c for _, _, c, _ in frames])
    for (stem, shot, _, pose), (camera, reason, count) in zip(frames, picks):
        record = drive.describe(camera, reason, count, drive.track_name(), shot, None, None, pose)
        (out / ("%s.json" % stem)).write_text(json.dumps(record, indent=2) + "\n")
    session.pad.release_all()
    if first is None:
        sys.exit("no %s contact in %d frames" % (args.mode, args.max_frames))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--mode", choices=("wall", "pair", "floor"), required=True)
    ap.add_argument("--side", type=float, default=1.0, help="wall mode: 1 shifts along the body's right row, -1 the other way")
    ap.add_argument("--drift", type=float, default=1.5, help="wall mode: units shifted sideways every game frame before the contact; floor mode: units into the road "
                             "a frame, 0 is the control")
    ap.add_argument("--hold", type=int, default=3, help="wall mode: game frames the shift goes on after the first contact; floor mode: game frames pushed")
    ap.add_argument("--run-up", type=float, default=0.0, help="floor mode: lap clock seconds accelerating before the first push")
    ap.add_argument("--slam", type=float, default=0.0, help="floor mode: downward speed added to the body on every pushed frame")
    ap.add_argument("--back", type=float, default=3.0, help="pair mode: units behind the rival")
    ap.add_argument("--frames", type=int, default=24, help="game frames kept from the first contact")
    ap.add_argument("--max-frames", type=int, default=400, help="game frames to wait for the contact")
    ap.add_argument("--flush", type=float, default=0.2)
    ap.add_argument("--fire-after", type=float, default=5.0, help="lap clock seconds to run before the first placement")
    args = ap.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    with drive.Session("attached", str(out / "logs")) as session:
        if not session.attach:
            sys.exit("attach to a `serve` (OAG_RPCS3_ATTACH=1): this script does not boot")
        ring.pair.set_window(*compare_env.platform("hd-fury")["output"])
        handle = session.open_mem()
        gdb = rocket.Frozen(session.proc.pid, handle)
        try:
            run(session, gdb, rpcs3_hd_field.Mem(handle), args, out)
        finally:
            if gdb.stopped:
                gdb.resume()
    print("done: %s" % out, flush=True)


if __name__ == "__main__":
    main()
