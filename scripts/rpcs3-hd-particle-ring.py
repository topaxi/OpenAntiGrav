#!/usr/bin/env python3
"""A held weapon fired on HD with the particle draws' command ring and bound textures, on an attached RPCS3.

    source data/scratch/<lane>/env.sh
    scripts/emu-restore-state.sh <lane> data/saves/hd-fury/<weapons-on grid state> --no-gdb
    OAG_RPCS3_ATTACH=1 OAG_RPCS3_NO_GDB=1 uv run --with evdev python3 scripts/rpcs3-hd-particle-ring.py \\
        --out data/scratch/<lane>/films/plasma1 --state 7 --window 0.1,0.9 [--back 30]

The state is a Racebox race with Weapons On, `START RACE` up (or any running race), or a Detonator grid. The
script starts the race, writes the pickup `--state` (0 Rocket, 1 Missile, 2 Quake, 7 Plasma, 9 Bomb,
10 LeachBeam; none in Detonator) to the player's slot, optionally holds the player `--back` units behind the
nearest rival (or holds it still, turned `--yaw` degrees, for a wall hit), writes a full EMP charge (`--emp-charge`), holds `--button` for `--press-frames` game frames and then steps single game frames. At every frame of each `--window` (seconds
since the press) it keeps the frame, the command ring with the vertex spans of its `QUADS` draws (`ring/`) and mip level 0 of every texture
a particle draw binds (`tex/<offset>.bin` with `tex/textures.json`). `scripts/hd-particle-uv.py` reads them.
A stop often catches the ring with no particle draw in it, so a frame whose ring holds none is dropped.

The emulator is frozen with `SIGSTOP`, as `rpcs3-hd-rocket-film.py` does.
"""
import argparse
import glob
import importlib.util
import json
import math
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
film, drive, place, pair = rocket.film, rocket.drive, rocket.place, rocket.pair
import compare_env  # noqa: E402
import rpcs3_hd_field  # noqa: E402
import rsx_fifo  # noqa: E402

#: `detonator-emp.md`: `**RACE_MANAGER` is the race manager, `+EMP_CHARGE` its EMP charge, `craft+EMP_GAUGE` the gauge.
RACE_MANAGER = 0x008A6814
EMP_CHARGE = 0x2DD8
EMP_GAUGE = 0x7DA0
#: The weapon stats table pointer array and the field `CannonManager_ArmSlot` loads the round count from
#: (`ship-collision-fx.md`, "The Cannon's craft hit against the original").
WEAPON_STATS = 0x009389A4
CANNON_ROUNDS = 0x84
CANNON_DAMAGE = 0x90
CANNON = 3
#: Pickup-slot words the Cannon's trigger and craft hit read and write.
SLOT_ROUNDS = 0x164
SLOT_HIT_DAMAGE = 0x120
SLOT_HIT_KIND = 0x138
SLOT_HIT_BY = 0x13C
#: `ship+SHIP_STATE`: 4 is the blast, 5 the wreck (`ship-destroy.md`, "The state machine").
SHIP_STATE = 0x5FA4

#: Bytes per 4x4 block (DXT) or per texel (linear 32 bit) by the format byte with the LN/UN bits off.
BLOCK_BYTES = {0x86: 8, 0x87: 16, 0x88: 16}
TEXEL_BYTES = {0x85: 4, 0x9E: 4}


def texture_bytes(fmt, rect):
    """Mip level 0's size in bytes, or `None` for a format this does not size."""
    code = (fmt >> 8) & 0x9F
    width, height = rect >> 16, rect & 0xFFFF
    if code in BLOCK_BYTES:
        return max(width // 4, 1) * max(height // 4, 1) * BLOCK_BYTES[code]
    if code in TEXEL_BYTES:
        return width * height * TEXEL_BYTES[code]
    return None


def bound_textures(ring, stem):
    """`{(offset, format, rect)}` of unit 0 at every particle `QUADS` draw of one dumped ring."""
    walk = rsx_fifo.Walk(rsx_fifo.Mem.load(sorted(glob.glob("%s/%s-4*.bin" % (ring, stem)))))
    regs, prim, found = {}, 0, set()
    for _pos, method, noninc, args in walk.run(0x1000):
        for i, v in enumerate(args):
            regs[method if noninc else method + 4 * i] = v
        if method != 0x1808:
            continue
        if args[0]:
            prim = args[0]
            continue
        fmt = regs.get(0x1740, 0)
        if prim == 8 and (fmt >> 8 & 0xFF, fmt >> 4 & 0xF, fmt & 0xF) == (16, 3, 3) and 0x1A00 in regs:
            found.add((regs[0x1A00], regs.get(0x1A04, 0), regs.get(0x1A18, 0)))
    return found


def dump_textures(read, out, stem, index):
    for offset, fmt, rect in sorted(bound_textures(out / "ring", stem)):
        key = "%08x" % offset
        size = texture_bytes(fmt, rect)
        if key in index or size is None:
            continue
        base = rocket.LOCAL if fmt & 3 == 1 else rocket.FIFO
        (out / "tex" / (key + ".bin")).write_bytes(read(base + offset, size))
        index[key] = {"format": "%08x" % fmt, "width": rect >> 16, "height": rect & 0xFFFF}
    (out / "tex" / "textures.json").write_text(json.dumps(index, indent=1) + "\n")


def cannon_stats(read):
    """`(rounds, damage per bullet)` from the live table `CannonManager_ArmSlot` reads."""
    index = place.u32(read(WEAPON_STATS + 0xC, 4))
    stats = place.u32(read(WEAPON_STATS + index * 4, 4))
    return (struct.unpack(">i", read(stats + CANNON_ROUNDS, 4))[0],
            struct.unpack(">f", read(stats + CANNON_DAMAGE, 4))[0])


def arm_cannon(read, gdb, slot):
    """The writes `CannonManager_ArmSlot` makes when the Cannon is rolled; the fire bit stays the game's own."""
    rounds, damage = cannon_stats(read)
    writes = [(0x174, b"\x00"), (0x175, b"\x01"), (0x16C, bytes(4)), (0x170, bytes(4)),
              (0x180, b"\xff" * 16), (0x190, b"\xff" * 4), (SLOT_ROUNDS, struct.pack(">i", rounds)),
              (rocket.SLOT_STATE, struct.pack(">ii", CANNON, CANNON))]
    for offset, blob in writes:
        gdb.write(slot + offset, blob)
        print("arm: slot %#x +%#x <- %s" % (slot, offset, blob.hex()), flush=True)
    print("arm: rounds %d, damage per bullet %.3f" % (rounds, damage), flush=True)


def turned(pos, rows, yaw_deg, side):
    """`(pos, rows)` moved `side` units along the first basis row and turned `yaw_deg` about the second:
    positive `yaw_deg` turns the third row (forward) towards the first."""
    c, s = math.cos(math.radians(yaw_deg)), math.sin(math.radians(yaw_deg))
    right, up, forward = rows
    new_forward = [c * forward[i] + s * right[i] for i in range(3)]
    new_right = [c * right[i] - s * forward[i] for i in range(3)]
    return [pos[i] + side * right[i] for i in range(3)], [new_right, list(up), new_forward]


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
    slot = place.u32(read(ship + film.AUTOPILOT_SLOT, 4))
    if args.arm_cannon:
        arm_cannon(read, gdb, slot)
        session.pad.set("cross", True)
    elif args.state is not None:
        gdb.write(slot + rocket.SLOT_STATE, struct.pack(">ii", args.state, args.state))
        session.pad.set("cross", True)
    rival_body = rival_ship = None
    if args.back > 0:
        for _ in range(600):
            best = film.nearest_ahead(gdb, ship, place.read_pose(gdb, body))
            if best:
                rival_ship, rival_body = best[1], best[2]
                break
            gdb.resume()
            time.sleep(0.5)
            gdb.pause()

    parked = None
    if args.yaw is not None:
        if rival_body is not None:
            sys.exit("--yaw parks the player where the race left it; it does not combine with --back")
        here = place.read_pose(gdb, body)
        parked = turned(here["pos"], here["rows"], args.yaw, args.side)

    wrecked = {}

    def follow_wreck():
        """Once the rival is destroyed, hold the player behind its position along the heading it had then: a
        settling wreck has no velocity to hang the camera on."""
        if rival_ship is None or not args.follow_wreck:
            return False
        if not wrecked:
            if place.u32(read(rival_ship + SHIP_STATE, 4)) < 4:
                return False
            here = place.read_pose(gdb, body)
            wrecked["rows"] = [list(r) for r in here["rows"]]
            wrecked["state_at"] = mem.f32(ship + film.LAP_CLOCK)
        there = place.read_pose(gdb, rival_body)
        forward = wrecked["rows"][2]
        pos = tuple(there["pos"][i] - forward[i] * args.back for i in range(3))
        place.write_pose(gdb, body, pos, [tuple(x) for x in wrecked["rows"]], 0.0)
        gdb.write(body + place.B_VELOCITY, struct.pack(">3f", *there["vel"]))
        return True

    def step():
        if rival_body is not None and not follow_wreck():
            speed = film.place_behind(gdb, body, rival_body, args.back)
            if args.side:
                here = place.read_pose(gdb, body)
                rows = [tuple(x) for x in here["rows"]]
                pos = tuple(here["pos"][i] + args.side * rows[0][i] for i in range(3))
                place.write_pose(gdb, body, pos, rows, speed)
                gdb.write(body + place.B_VELOCITY, struct.pack(">3f", *place.read_pose(gdb, rival_body)["vel"]))
        if parked is not None:
            place.write_pose(gdb, body, tuple(parked[0]), [tuple(x) for x in parked[1]], 0.0)
            gdb.write(body + place.B_VELOCITY, struct.pack(">3f", 0.0, 0.0, 0.0))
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

    for _ in range(args.settle):
        step()
    (out / "tex").mkdir(exist_ok=True)
    index = {}
    shots = {}

    def sample(stem, age):
        quads = rocket.ring_dump(read, out, stem)
        if not quads and stem != "pre":
            for stale in (out / "ring").glob("%s-*.bin" % stem):
                stale.unlink()
            return
        time.sleep(args.flush)
        drive.screenshot(out / ("%s.png" % stem), trim=True)
        dump_textures(read, out, stem, index)
        pose = place.read_pose(gdb, body)
        hit = {}
        if rival_ship:
            theirs = place.u32(read(rival_ship + film.AUTOPILOT_SLOT, 4))
            hit = {"rival_hit_kind": place.u32(read(theirs + SLOT_HIT_KIND, 4)),
                   "rival_hit_by": place.u32(read(theirs + SLOT_HIT_BY, 4)),
                   "rival_hit_damage": mem.f32(theirs + SLOT_HIT_DAMAGE)}
        shots[stem] = {"cannon_rounds": struct.unpack(">i", read(slot + SLOT_ROUNDS, 4))[0], **hit,
                       "age_since_press_s": age, "race_clock_s": mem.f32(ship + film.LAP_CLOCK),
                       "player": pose, "craft": film.craft_poses(gdb), "quads_draws": quads,
                       "rival_shield": mem.f32(rival_ship + film.SHIELD) if rival_ship else None,
                       "rival_ship": "%08x" % rival_ship if rival_ship else None,
                       "rival_state": place.u32(read(rival_ship + SHIP_STATE, 4)) if rival_ship else None,
                       "rival_dead_at_clock": wrecked.get("state_at")}
        (out / "shots.json").write_text(json.dumps(shots, indent=1) + "\n")
        print("%s: age %.3f, %d QUADS draw(s), %d texture(s)" % (stem, age, quads, len(index)), flush=True)

    sample("pre", -1.0)
    if args.emp_charge is not None:
        manager = place.u32(read(place.u32(read(RACE_MANAGER, 4)), 4))
        gdb.write(manager + EMP_CHARGE, struct.pack(">I", args.emp_charge))
        gdb.write(ship + EMP_GAUGE, struct.pack(">f", 1.0))
    if args.rival_shield is not None:
        if rival_ship is None:
            sys.exit("--rival-shield needs --back (the rival is the craft the player is held behind)")
        gdb.write(film.AI_FLOOR, struct.pack(">f", 0.0))
        gdb.write(rival_ship + film.SHIELD, struct.pack(">f", args.rival_shield))
    session.pad.set(args.button, True)
    pressed = mem.f32(ship + film.LAP_CLOCK)
    frames = 0
    windows = [tuple(float(a) for a in w.split(",")) for w in args.window]
    end = max(hi for _, hi in windows)
    for _ in range(1200):
        age = mem.f32(ship + film.LAP_CLOCK) - pressed
        if any(lo - 1e-6 <= age <= hi + 1e-6 for lo, hi in windows):
            sample("a%05d" % round(age * 1000), age)
        if age > end:
            break
        step()
        frames += 1
        if frames == args.press_frames:
            session.pad.set(args.button, False)
    session.pad.set(args.button, False)
    session.pad.set("cross", False)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--state", type=int, help="held-weapon state to fire")
    ap.add_argument("--arm-cannon", action="store_true",
                    help="grant the Cannon the way the game does (slot state 3, rounds, ready); use with "
                         "--press-frames of 60 or more, the Cannon fires one round every 0.1 s while held")
    ap.add_argument("--button", default="triangle", help="the fire button (l1 fires Detonator's EMP)")
    ap.add_argument("--emp-charge", type=int, help="write this Detonator EMP charge and a full gauge before the press")
    ap.add_argument("--window", required=True, action="append",
                    help="FROM,TO seconds since the press, sampled every game frame; repeatable")
    ap.add_argument("--back", type=float, default=0.0, help="hold the player this far behind a rival; 0 flies free")
    ap.add_argument("--yaw", type=float,
                    help="hold the player still where the race left it, turned this many degrees (a wall hit)")
    ap.add_argument("--side", type=float, default=0.0, help="with --yaw or --back: units moved along the player's right axis (a --back miss control)")
    ap.add_argument("--rival-shield", type=float,
                    help="with --back: write the rival's shield pool at the press and the AI shield floor to 0 "
                         "(`rpcs3-hd-missile-film.py --ai-floor`), so a Missile leaves it MODERATE (60) or CRITICAL (50)")
    ap.add_argument("--follow-wreck", action="store_true",
                    help="with --back: once the rival is destroyed, hold the player behind the wreck's position")
    ap.add_argument("--press-frames", type=int, default=4, help="game frames TRIANGLE stays down")
    ap.add_argument("--settle", type=int, default=20)
    ap.add_argument("--flush", type=float, default=0.2)
    ap.add_argument("--fire-after", type=float, default=5.0)
    args = ap.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    with drive.Session("attached", str(out / "logs")) as session:
        if not session.attach:
            sys.exit("attach to a `serve` (OAG_RPCS3_ATTACH=1): this script does not boot")
        pair.set_window(*compare_env.platform("hd-fury")["output"])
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
