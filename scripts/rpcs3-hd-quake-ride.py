#!/usr/bin/env python3
"""Step a Wipeout HD Quake over the player, one game frame at a time, on an attached RPCS3.

    source data/scratch/<lane>/env.sh
    scripts/emu-restore-state.sh <lane> data/saves/hd-fury/<weapons-on grid state> --no-gdb
    OAG_RPCS3_ATTACH=1 OAG_RPCS3_NO_GDB=1 uv run --with evdev python3 scripts/emu-run.py -- \\
        python3 -u scripts/rpcs3-hd-quake-ride.py --out data/scratch/<lane>/run1 [--frames 64] [--control]

The player (or, with `--shooter rival`, a rival put at its grid pose) fires a
Quake (held-weapon state 2) from the grid, and the player is
put at `--settled`, a pose down its own heading that the craft rests at, so the
wave (270 u/s from 15 ahead) reaches it from behind near its peak. The player's
own wave lands no hit on it; a rival's does (damage and slowdown). `--control` makes the same move with no Quake. Keep `--frames`
at 64 or less: the attached session is cut off at 240 s. Stop the target only a
frame at a time; holding it stopped for long stalls the RSX on semaphore timeouts.

Each stepped frame keeps the screenshot, the body pose,
`g_quake`'s age/t/amplitude, the camera from the pushbuffer, the drawn hull
matrix nearest the body, and the RSX ring (read the `StaticQuake` registers with
`scripts/hd-quake-uniforms.py <out>/ring <stem>`). Raw captures are derived game
data: keep them under `data/`.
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


rocket = load("rpcs3_hd_rocket_film", "rpcs3-hd-rocket-film.py")
film = rocket.film
drive = rocket.drive
place = rocket.place
pair = rocket.pair
import compare_env  # noqa: E402
import ps3_pose  # noqa: E402
import rpcs3_hd_field  # noqa: E402

QUAKE_STATE = 2
SLOT_STATE = 0x204
SLOT_FIRE = 0x200
QUAKE_BIT = 0x8
G_QUAKE = 0x00AE98C0
#: The craft struct window scanned for a float that follows the wave's amplitude.
SHIP_WINDOW = 0x8000


def quake_fields(gdb):
    blob = gdb.read(G_QUAKE, 0x400)

    def f(at):
        return struct.unpack_from(">f", blob, at)[0]

    return {"age": f(0x140), "t": f(0x148), "amp": f(0x380),
            "spans": struct.unpack_from(">I", blob, 0x78)[0]}


class Run:
    def __init__(self, session, gdb, mem, args, out):
        self.session, self.gdb, self.mem, self.args, self.out = session, gdb, mem, args, out
        self.ship = self.body = None
        self.rows = []
        self.candidates = []

    def clock(self):
        return self.mem.f32(self.ship + film.LAP_CLOCK)

    def step(self, ticks=1):
        for _ in range(ticks):
            start = self.clock()
            self.gdb.resume()
            deadline = time.time() + 8.0
            while time.time() < deadline:
                now = self.clock()
                if now - start >= 1.0 / 60 - 1e-4 or now < start:
                    break
                time.sleep(0.002)
            else:
                self.gdb.pause()
                sys.exit("the lap clock stopped at %.4f" % start)
            self.gdb.pause()

    def pose(self):
        return place.read_pose(self.gdb, self.body)

    def teleport(self, pose):
        place.write_pose(self.gdb, self.body, tuple(pose["pos"]), [tuple(x) for x in pose["rows"]], 0.0)
        self.gdb.write(self.body + place.B_VELOCITY, struct.pack(">3f", 0.0, 0.0, 0.0))

    def record(self, label, shoot=True):
        n = len(self.rows)
        stem = "f%03d" % n
        pose = self.pose()
        row = {"n": n, "stem": stem, "label": label, "clock": self.clock(), "quake": quake_fields(self.gdb),
               "pos": list(pose["pos"]), "rows": [list(r) for r in pose["rows"]],
               "shield": self.mem.f32(self.ship + film.SHIELD)}
        candidates, hulls = [], []
        for chain, size in drive.PUSHBUFFER_REGIONS:
            at = drive.resolve_chain(self.gdb, chain)
            if at:
                blob = self.gdb.read(at, size)
                candidates.extend(ps3_pose.packet_candidates(blob, base=at))
                hulls.extend(ps3_pose.hull_matrices(blob, base=at))
        row["hull"] = ps3_pose.hull_near(hulls, pose["pos"], radius=40.0, min_count=3)
        self.candidates.append(candidates)
        if shoot:
            time.sleep(self.args.flush)
            drive.screenshot(self.out / ("%s.png" % stem), trim=True)
            rocket.ring_dump(self.gdb.read, self.out, stem)
        (self.out / ("ship-%03d.bin" % n)).write_bytes(self.gdb.read(self.ship, SHIP_WINDOW))
        self.rows.append(row)
        q = row["quake"]
        print("%s %-8s clock %.3f age %.3f amp %.2f pos %.2f %.2f %.2f shield %.2f"
              % (stem, label, row["clock"], q["age"], q["amp"], *pose["pos"], row["shield"]), flush=True)

    def rival_fires(self, ship, origin):
        """Put the rival at the player's grid pose and set its Quake state and fire bit
        (`quake.md`, "Which held weapon is the Quake"), stepping until the wave leaves."""
        body = place.u32(self.gdb.read(ship + place.OFF_BODY, 4))
        slot = place.u32(self.gdb.read(ship + film.AUTOPILOT_SLOT, 4))
        before = quake_fields(self.gdb)
        for n in range(30):
            place.write_pose(self.gdb, body, tuple(origin["pos"]), [tuple(x) for x in origin["rows"]], 0.0)
            if n % 10 == 0:
                self.gdb.write(slot + SLOT_STATE, struct.pack(">ii", QUAKE_STATE, QUAKE_STATE))
                bits = place.u32(self.gdb.read(slot + SLOT_FIRE, 4))
                self.gdb.write(slot + SLOT_FIRE, struct.pack(">I", bits | QUAKE_BIT))
            self.step()
            q = quake_fields(self.gdb)
            if q["age"] > 0 and abs(q["age"] - before["age"]) > 1e-6:
                return q
        sys.exit("the rival's Quake never left: %s" % quake_fields(self.gdb))

    def go(self):
        args = self.args
        self.gdb.pause()
        for _ in range(60):
            try:
                self.ship, self.body = place.find_player(self.gdb)
                clock = self.clock()
            except RuntimeError:
                clock = 0.0
            if clock >= args.fire_after:
                break
            self.gdb.resume()
            if clock < 0.5:
                self.session.tap("cross", settle=6)
            else:
                time.sleep(2)
            self.gdb.pause()
        else:
            sys.exit("the race never reached %.1f s on the lap clock" % args.fire_after)
        origin = self.pose()
        settled = dict(origin, pos=tuple(float(v) for v in args.settled.split(",")))
        print("origin %s" % (origin["pos"],), flush=True)
        self.record("origin", shoot=False)
        ships = struct.unpack(">8I", self.gdb.read(place.CRAFT_ARRAY, 32))
        print("player %08x ships %s" % (self.ship, " ".join("%08x" % s for s in ships)), flush=True)
        slot = place.u32(self.gdb.read(self.ship + film.AUTOPILOT_SLOT, 4))
        before = quake_fields(self.gdb)
        if args.control:
            self.teleport(settled)
            for _ in range(args.frames):
                self.step()
                self.record("control")
        else:
            if args.shooter == "rival":
                rival = next(s for s in ships if s and s != self.ship)
                print("rival %08x" % rival, flush=True)
                self.teleport(settled)
                q = self.rival_fires(rival, origin)
            else:
                self.gdb.write(slot + SLOT_STATE, struct.pack(">ii", QUAKE_STATE, QUAKE_STATE))
                self.session.pad.set("triangle", True)
                for n in range(90):
                    self.step()
                    q = quake_fields(self.gdb)
                    if q["age"] > 0 and abs(q["age"] - before["age"]) > 1e-6:
                        break
                    if n == 6:
                        self.session.pad.set("triangle", False)
                        self.session.pad.set("triangle", True)
                else:
                    sys.exit("no Quake left: %s" % quake_fields(self.gdb))
                self.session.pad.set("triangle", False)
                q = quake_fields(self.gdb)
            print("fired: %s" % q, flush=True)
            if args.shooter == "player":
                self.teleport(settled)
            self.record("fired")
            for _ in range(args.frames):
                self.step()
                self.record("wave")
        picks = ps3_pose.pick_camera(self.candidates)
        for row, (camera, reason, count) in zip(self.rows, picks):
            row["camera"] = camera
            row["camera_reason"] = reason
        (self.out / "run.json").write_text(json.dumps(
            {"ship": "%08x" % self.ship, "origin": origin["pos"], "settled": settled["pos"], "args": vars(args),
             "frames": self.rows}, indent=1, default=str) + "\n")
        print("done: %d frames in %s" % (len(self.rows), self.out), flush=True)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--settled", default="32.5554,-49.7214,-181.392",
                    help="x,y,z the player is put at after the shot, a pose the craft rests at (the default is "
                         "165 units down Talon's Junction's grid straight)")
    ap.add_argument("--shooter", choices=["player", "rival"], default="player",
                    help="rival: a rival fires from the player's grid pose, so the wave is a hit on the player")
    ap.add_argument("--control", action="store_true", help="the same teleport with no Quake fired")
    ap.add_argument("--frames", type=int, default=64)
    ap.add_argument("--fire-after", type=float, default=5.0)
    ap.add_argument("--flush", type=float, default=0.15)
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    with drive.Session("attached", str(args.out / "logs")) as session:
        if not session.attach:
            sys.exit("attach to a `serve` (OAG_RPCS3_ATTACH=1): this script does not boot")
        pair.set_window(*compare_env.platform("hd-fury")["output"])
        handle = session.open_mem()
        gdb = rocket.Frozen(session.proc.pid, handle)
        try:
            Run(session, gdb, rpcs3_hd_field.Mem(handle), args, args.out).go()
        finally:
            session.pad.set("triangle", False)
            if gdb.stopped:
                gdb.resume()


if __name__ == "__main__":
    main()
