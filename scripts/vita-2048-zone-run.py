#!/usr/bin/env python3
"""A whole Wipeout 2048 (Vita, EU v1.04) Zone run of the original, sampled: frames, the guest's stage words and the hull matrices.

    export HOME=<scratch>/vhome SDL_AUDIODRIVER=dummy OAG_VITA3K_CACHE=<scratch>/vc OAG_VITA3K_CONFIG=<scratch>/vc/config.yml
    uv run --with numpy python3 -u scripts/vita-2048-zone-run.py --out <scratch>/run --seconds 220 [--rename altima] \\
        --display 96 --socket wayland-mine --hold-shield

Walks to the HD Campaign's Uplift Zone cell (Vineta K; `--rename CIRCUIT` writes another circuit's name into the cell record) with
`vita-2048-pair.py`'s own walk, then every `--every` seconds stops the guest, grabs the window and reads the words of
`docs/rendering/2048-zone-frame.md`, "Guest words", and the visualiser levels and light probe state (`read_zone_levels`); every `--hull-every` seconds the same stop also scans the drawn-hull matrices.
`--hold-shield` writes the player craft's health (`craft+0x5634`) to 100 every 0.2 s: the craft flies itself and otherwise crashes
near zone 7. That is a memory write, so a pair built from such a run records it (`--ram-write`).

Writes `zone-frames/NNNN.png`, `samples.jsonl` and `zone-capture.json`. For a pair, copy the wanted sample to a directory as
`zone-frames/NNN.png` plus `NNN.json` (`hulls`, `hulls_found`, `wall_s`, `frozen_s`, `levels`) and pass it to `vita-2048-pair.py --zone-from`.
`--retry` pauses and Retries first: the walk's own HUD check sees the race only once zone 1 has passed.
Leaves Vita3K running; stop it with `vita3k-drive.py --display N stop`, by pid if it ignores that.
"""

import argparse
import importlib.util
import json
import os
import signal
import struct
import sys
import threading
import time
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
GUEST = 0x400000000
SHIELD_HEALTH = 0x5634


def load_pair():
    sys.path.insert(0, str(HERE))
    spec = importlib.util.spec_from_file_location("vita_2048_pair", HERE / "vita-2048-pair.py")
    mod = importlib.util.module_from_spec(spec)
    sys.modules["vita_2048_pair"] = mod
    spec.loader.exec_module(mod)
    return mod


class Guest:
    def __init__(self, pid):
        self.mem = open("/proc/%d/mem" % pid, "r+b", 0)

    def read(self, addr, fmt):
        self.mem.seek(GUEST + addr)
        return struct.unpack("<" + fmt, self.mem.read(struct.calcsize(fmt)))[0]

    def craft(self):
        return self.read(self.read(0x8189D8C8, "I"), "I")

    def hold_shield(self):
        craft = self.craft()
        if craft:
            self.mem.seek(GUEST + craft + SHIELD_HEALTH)
            self.mem.write(struct.pack("<f", 100.0))

    def state(self):
        out = {}
        try:
            out["health"] = self.read(self.craft() + SHIELD_HEALTH, "f")
            slot = self.read(0x8151F0EC, "I")
            if slot:
                for off in (0x634, 0x638, 0x640, 0x644):
                    out["p+%x" % off] = self.read(slot + off, "i")
            out["stage_cur"] = self.read(0x816C6BAC, "i")
            out["stage_next"] = self.read(0x8151C6F4, "i")
            out["stage_prev"] = self.read(0x8151C6F8, "i")
        except (OSError, struct.error) as error:
            out["error"] = str(error)
        return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--seconds", type=float, default=220.0)
    ap.add_argument("--every", type=float, default=0.35)
    ap.add_argument("--hull-every", type=float, default=6.0)
    ap.add_argument("--rename", help="a circuit folder name written over Vineta_K in the cell records (a substituted event)")
    ap.add_argument("--hold-shield", action="store_true")
    ap.add_argument("--load-wait", type=float, default=25.0, help="seconds to wait out the load (a loaded machine needs more)")
    ap.add_argument("--retry", action="store_true", help="pause and Retry once the HUD is up, so the samples start at the race start")
    ap.add_argument("--display", type=int, required=True)
    ap.add_argument("--socket", required=True)
    args = ap.parse_args()
    pair = load_pair()
    walk = SimpleNamespace(display=args.display, socket=args.socket, boot_timeout=150.0, load_timeout=150.0, load_wait=args.load_wait,
                           game_mode="hd", node=[600, 395], node_recentred=[527, 297], node_template=None, hop=[], node_pick=0,
                           patch_hull_shake=True, rename_track=("Vineta_K", args.rename) if args.rename else None,
                           dismiss_popup=False, zone_capture=args.seconds, vita_pid=None, hull_shake=None, track_rename=None)
    frames = args.out / "zone-frames"
    frames.mkdir(parents=True, exist_ok=True)
    session = pair.Session(args.display, args.out / "frames")
    up = threading.Event()

    def heartbeat():
        waited = 0
        while not up.wait(30.0):
            waited += 30
            print("walking", waited, "s", flush=True)

    threading.Thread(target=heartbeat, daemon=True).start()
    pair.boot_and_walk(session, walk)
    up.set()
    pid = walk.vita_pid
    if pid is None:
        sys.exit("Vita3K was already running: its memory is only open to the process that launched it, stop it first")
    print("HUD up, vita3k pid", pid, flush=True)
    if args.retry:
        session.key("Return")
        time.sleep(2.0)
        session.tap(pair.PAUSE_RETRY)
        time.sleep(2.0)
        session.tap(pair.RETRY_YES)
        time.sleep(1.0)
    guest = Guest(pid)
    # The walk's HUD check also passes the white event card, where a lost Play tap leaves the guest on a loaded machine: tap on until a
    # craft is alive.
    for _ in range(20):
        if guest.state().get("health", 0.0) > 0.0:
            break
        session.tap(pair.CONFIRM)
        time.sleep(5.0)
        print("no live craft yet, tapped again", flush=True)
    else:
        sys.exit("STALLED: no craft is alive after the walk")
    done = threading.Event()

    def hold():
        while not done.wait(0.2):
            try:
                guest.hold_shield()
            except (OSError, struct.error):
                pass

    if args.hold_shield:
        threading.Thread(target=hold, daemon=True).start()
    start = time.monotonic()
    index = 0
    scanned = -args.hull_every
    try:
        with open(args.out / "samples.jsonl", "w") as log:
            while time.monotonic() - start < args.seconds:
                os.kill(pid, signal.SIGSTOP)
                try:
                    now = time.monotonic() - start
                    session.drive.screenshot(session.display, session.wid, frames / ("%04d.png" % index))
                    state = guest.state()
                    levels = pair.read_zone_levels(pid)
                    hulls = None
                    if now - scanned >= args.hull_every:
                        hulls = pair.scan_hull_matrices(pid)[:12]
                        scanned = now
                finally:
                    os.kill(pid, signal.SIGCONT)
                record = {"index": index, "wall_s": round(now, 2), "state": state, "levels": levels}
                if hulls is not None:
                    record["hulls"] = [{"count": n, "position": list(p), "rows_left_up_forward_scaled": list(r)} for n, p, r in hulls]
                log.write(json.dumps(record) + "\n")
                log.flush()
                if index % 20 == 0:
                    print(index, round(now, 1), state, flush=True)
                index += 1
                time.sleep(args.every)
    finally:
        done.set()
        (args.out / "zone-capture.json").write_text(json.dumps(
            {"hull_shake": walk.hull_shake, "track_rename": walk.track_rename, "held_shield": args.hold_shield}, indent=1))


if __name__ == "__main__":
    main()
