#!/usr/bin/env python3
"""The player fires its own Quake while DRIVING (or at rest) and the script keeps the firer's lift per tick.

    source data/scratch/<lane>/env.sh
    scripts/emu-restore-state.sh <lane> data/saves/hd-fury/<weapons-on grid state> --no-gdb
    OAG_RPCS3_ATTACH=1 OAG_RPCS3_NO_GDB=1 uv run --with evdev python3 scripts/emu-run.py -- \\
        python3 -u scripts/rpcs3-hd-quake-own-fire.py --out data/scratch/<lane>/run1 [--speed 150 | --rest]

`rpcs3-hd-quake-ride.py` put the shooter 165 units ahead of the wave at rest, so the first ticks
of a wave over its own firer were never read. Here nothing is teleported: the race starts, cross is
held until the body's speed reaches `--speed` (`--rest` fires from the grid), the Quake state is
written and triangle pressed, and from the tick the fire is armed until `--frames` ticks after the
wave leaves each game tick is stepped and kept: the lap-clock dt, the body's pose and velocity,
`g_quake`'s age, `t` and amplitude, the firer's `ship + 0x6a20..0x6a30` (the lift's offset vector),
`+0x6a74` (the value the hit gate reads) and `+0x6a64` (the latch), and the camera from the
pushbuffer. No screenshot or ring dump per tick unless `--shots N` asks for the first N: the attached session is cut off at 240 s.
`quake-own-fire-analyse.py` turns the `run.json` into the lift, the wave's distance and the eye.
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


ride = load("rpcs3_hd_quake_ride", "rpcs3-hd-quake-ride.py")
film, drive, place, pair = ride.film, ride.drive, ride.place, ride.pair
import compare_env  # noqa: E402
import ps3_pose  # noqa: E402
import rpcs3_hd_field  # noqa: E402

#: The craft fields kept per tick: the offset vector and the gate's value
#: (`docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "The lift's law").
OFFSET_AT = 0x6A20
GATE_AT = 0x6A74
LATCH_AT = 0x6A64


def speed_of(vel):
    return sum(v * v for v in vel) ** 0.5


class OwnFire(ride.Run):
    def tick(self):
        """One stepped game tick; returns the lap clock's own dt."""
        before = self.clock()
        self.step()
        return self.clock() - before

    def keep(self, label, dt, shoot=False):
        self.record(label, shoot=shoot)
        row = self.rows[-1]
        blob = self.gdb.read(self.ship + OFFSET_AT, 0x60)
        row["dt"] = dt
        row["offset"] = list(struct.unpack_from(">3f", blob, 0))
        row["offset_w"] = struct.unpack_from(">f", blob, 12)[0]
        row["gate"] = self.mem.f32(self.ship + GATE_AT)
        row["latch"] = struct.unpack(">I", self.gdb.read(self.ship + LATCH_AT, 4))[0]
        vel = self.pose()["vel"]
        row["vel"] = list(vel)
        row["speed"] = speed_of(vel)

    def drive_up(self):
        """Hold cross, resume in slices, stop at `--speed` (or at rest: do nothing)."""
        if self.args.rest:
            return
        self.session.pad.set("cross", True)
        for _ in range(80):
            self.gdb.resume()
            time.sleep(0.15)
            self.gdb.pause()
            vel = self.pose()["vel"]
            print("drive clock %.2f speed %.1f pos %s" % (self.clock(), speed_of(vel), self.pose()["pos"]),
                  flush=True)
            if speed_of(vel) >= self.args.speed:
                return
        sys.exit("the craft never reached %.0f" % self.args.speed)

    def go(self):
        args = self.args
        self.gdb.pause()
        for _ in range(300):
            try:
                self.ship, self.body = place.find_player(self.gdb)
                clock = self.clock()
            except RuntimeError:
                clock = 0.0
            print("wait clock %.2f" % clock, flush=True)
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
        print("origin %s speed %.1f clock %.2f" % (origin["pos"], speed_of(origin["vel"]), self.clock()),
              flush=True)
        self.drive_up()
        slot = place.u32(self.gdb.read(self.ship + film.AUTOPILOT_SLOT, 4))
        before = ride.quake_fields(self.gdb)
        fired_at = None
        self.gdb.write(slot + ride.SLOT_STATE, struct.pack(">ii", ride.QUAKE_STATE, ride.QUAKE_STATE))
        self.session.pad.set("triangle", True)
        self.keep("armed", 0.0)
        for n in range(90):
            dt = self.tick()
            q = ride.quake_fields(self.gdb)
            fired = q["age"] > 0 and abs(q["age"] - before["age"]) > 1e-6
            self.keep("wave" if fired else "armed", dt, shoot=fired and args.shots > 0)
            if fired:
                fired_at = len(self.rows) - 1
                break
            if n == 6:
                self.session.pad.set("triangle", False)
                self.session.pad.set("triangle", True)
        else:
            sys.exit("no Quake left: %s" % ride.quake_fields(self.gdb))
        self.session.pad.set("triangle", False)
        print("fired at row %d: %s speed %.1f" % (fired_at, self.rows[-1]["quake"], self.rows[-1]["speed"]),
              flush=True)
        for n in range(args.frames):
            dt = self.tick()
            self.keep("wave", dt, shoot=n + 1 < args.shots)
        picks = ps3_pose.pick_camera(self.candidates)
        for row, (camera, reason, count) in zip(self.rows, picks):
            row["camera"] = camera
            row["camera_reason"] = reason
        (self.out / "run.json").write_text(json.dumps(
            {"ship": "%08x" % self.ship, "origin": origin["pos"], "fired_at": fired_at, "args": vars(args),
             "frames": self.rows}, indent=1, default=str) + "\n")
        print("done: %d frames in %s" % (len(self.rows), self.out), flush=True)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--speed", type=float, default=150.0, help="body speed to fire at (cross held)")
    ap.add_argument("--rest", action="store_true", help="fire from the grid, no throttle")
    ap.add_argument("--frames", type=int, default=60, help="ticks kept after the wave leaves")
    ap.add_argument("--shots", type=int, default=0,
                    help="keep a screenshot and the RSX ring for this many ticks from the fire (slow: 1 s each)")
    ap.add_argument("--fire-after", type=float, default=5.0)
    ap.add_argument("--flush", type=float, default=0.15)
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    with drive.Session("attached", str(args.out / "logs")) as session:
        if not session.attach:
            sys.exit("attach to a `serve` (OAG_RPCS3_ATTACH=1): this script does not boot")
        pair.set_window(*compare_env.platform("hd-fury")["output"])
        handle = session.open_mem()
        gdb = ride.rocket.Frozen(session.proc.pid, handle)
        try:
            OwnFire(session, gdb, rpcs3_hd_field.Mem(handle), args, args.out).go()
        finally:
            session.pad.set("triangle", False)
            session.pad.set("cross", False)
            if gdb.stopped:
                gdb.resume()


if __name__ == "__main__":
    main()
