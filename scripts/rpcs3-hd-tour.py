#!/usr/bin/env python3
"""Wipeout HD/Fury's circuit tours: the start grid and five places of every Time Trial layout in `tour-places-hd.json`,
original and ours (`docs/tools/compare-page.md`, "HD tours").

    source data/scratch/<lane>/env.sh          # scripts/emu-env.sh, with OAG_COMPARE_PLATFORM=hd-fury in it
    nice python3 scripts/rpcs3-hd-tour.py --lane <lane> --oag-game <one frozen build> [--circuit ID]... [--places ID]...

One cold boot per layout (a restored save state paints garbage on the glass), walked to Time Trial with the circuit's
ship; the start grid and each place are then taken from that race with `rpcs3-hd-pair.py`, the places with `--place`.
Pairs are written under `<work>/staging` and a circuit moves into the tours only once every place of it is a pair
(with `--places`, only once all the named ones are). Resumable: a place whose pair exists, staged or moved, is skipped. A refused place is tried `--attempts` times, never with a looser check,
and left for the next run with its log under `data/scratch/<lane>/tour/logs`.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import time
import types
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import compare_env as ce  # noqa: E402
import tour_places  # noqa: E402

ROOT = HERE.parent
TITLE = "hd"
#: Seconds after `serve` reports the Main Menu before the walk presses anything, for a loaded machine.
MENU_WAIT_S = "25"


def log(text):
    print("TOUR " + text, file=sys.stderr, flush=True)


def run(cmd, env, timeout, out=None):
    result = subprocess.run([str(c) for c in cmd], env=env, cwd=ROOT, capture_output=True, text=True, timeout=timeout)
    if out is not None:
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(result.stdout + result.stderr)
    return result


def drive(args, env, *words, timeout=300):
    return run([sys.executable, HERE / "rpcs3-drive.py", *words], env, timeout)


def loaded_world(env):
    tty = Path(env["XDG_CACHE_HOME"]) / "rpcs3" / "TTY.log"
    lines = [l for l in tty.read_text(errors="replace").splitlines() if "Loading World" in l]
    return lines[-1] if lines else ""


def boot(args, env, circuit):
    """Cold boot and walk to the layout with its ship; leave `serve` up on the race."""
    drive(args, env, "stop")
    cache = Path(env["XDG_CACHE_HOME"]) / "rpcs3"
    (cache / "TTY.log").unlink(missing_ok=True)
    walk_env = dict(env, OAG_HD_REVERSE="1" if circuit["reverse"] else "0", OAG_HD_MENU_WAIT=MENU_WAIT_S)
    result = run(["bash", HERE / "emu-hd-glass-boot.sh", args.lane, circuit["menu"], circuit["ship"].lower(),
                  "tour-" + circuit["id"]], walk_env, 900, args.work / "logs" / (circuit["id"] + "-boot.log"))
    if result.returncode:
        raise RuntimeError("walk failed: %s" % (result.stderr.strip().splitlines() or ["?"])[-1])
    world = loaded_world(env)
    if circuit["track"].lower() not in world.lower():
        raise RuntimeError("loaded %r, wanted %s" % (world, circuit["track"]))
    env = dict(env, OAG_RPCS3_ATTACH="1")
    assist = run([sys.executable, HERE / "rpcs3-hd-pilot-assist.py", "--off"], env, 120)
    if assist.returncode:
        raise RuntimeError("Pilot Assist: %s" % assist.stderr[-200:])
    restart = run(["uv", "run", "--with", "evdev", "python3", HERE / "rpcs3-drive.py", "--log-dir", args.work / "restart",
                   "restart"], env, 300)
    if restart.returncode:
        raise RuntimeError("restart: %s" % restart.stderr[-200:])


def places_on_line(args, circuit, shares):
    """`{share: [x, y, z, fx, fy, fz, ux, uy, uz]}` off the circuit's own line."""
    if not shares:
        return {}
    result = subprocess.run([str(args.places_bin), "--frame", str(args.image), circuit["track"], *map(str, shares)],
                            capture_output=True, text=True, check=True)
    got = {}
    for line in result.stdout.splitlines():
        parts = line.split(",")
        if len(parts) == 11:
            got[float(parts[0])] = parts[1:4] + parts[5:11]
    missing = [s for s in shares if s not in got]
    if missing:
        raise RuntimeError("%s: no line point for %s" % (circuit["track"], missing))
    return got


def take_pair(args, env, doc, circuit, place, share, pose):
    out = tour_places.pair_dir(args.staging, doc, circuit, place)
    if out.exists():
        shutil.rmtree(out)
    out.parent.mkdir(parents=True, exist_ok=True)
    where = "start grid" if share is None else "%d %% of the lap" % int(place.split("-")[1])
    meta = {"id": "%s-tour-%s-%s" % (TITLE, circuit["id"], place), "title": "%s, %s" % (circuit["name"], where),
            "track": circuit["name"], "craft": circuit["ship"],
            "state": "Time Trial, Venom, no opponents, craft at rest" + ("" if share is None else ", put on the place and held")}
    cmd = ["uv", "run", "--with", "evdev", "python3", HERE / "rpcs3-hd-pair.py", "--out", out, "--team", circuit["ship"],
           "--track", circuit["track"], "--oag-game", args.oag_game, "--image", args.image, "--meta", json.dumps(meta),
           "--exact-pose"]
    if pose is not None:
        cmd += ["--place=" + ",".join(pose)]
        if args.place_settle:
            cmd += ["--place-settle", str(args.place_settle)]
    result = run(cmd, dict(env, OAG_RPCS3_ATTACH="1", OAG_HD_CAPTURE_KIND="cold_boot",
                           OAG_HD_CAPTURE_PATH="cold boot (no savestate): the glass stays clean"),
                 900, args.work / "logs" / ("%s-%s.log" % (circuit["id"], place)))
    if result.returncode or not tour_places.done(out):
        lines = [l for l in (result.stdout + result.stderr).splitlines() if l.startswith(("MISMATCH", "REFUSED")) or "rror" in l]
        raise RuntimeError("exit %d: %s" % (result.returncode, " | ".join(lines[-4:]) or result.stderr[-200:]))
    # The raw shots, ours' trace and ours' private profile are the bulk of a pair and nothing reads them again.
    for waste in out.glob("capture/*.png"):
        waste.unlink()
    (out / "ours-trace.csv").unlink(missing_ok=True)
    shutil.rmtree(out / "ours-profile", ignore_errors=True)


def selftest():
    """`main` over a stand-in emulator: pairs are staged and move only when the circuit is whole."""
    def run_tour(tours, work, circuit, extra, take):
        def fake_run(cmd, env, timeout, out=None):
            take(cmd[cmd.index("--out") + 1])
            return types.SimpleNamespace(returncode=0, stdout="", stderr="")

        argv = ["", "--lane", "selftest", "--oag-game", "none", "--tours", str(tours), "--work", str(work), "--circuit", circuit]
        fakes = {"boot": lambda *a: None, "drive": lambda *a, **k: None, "run": fake_run, "log": lambda text: None,
                 "places_on_line": lambda args, c, shares: {s: ["0"] * 9 for s in shares}}
        with mock.patch.dict(globals(), fakes), mock.patch.object(sys, "argv", argv + extra), \
                mock.patch.dict(os.environ, {"OAG_COMPARE_PLATFORM": "hd-fury"}):
            main()

    tour_places.selftest_tour(TITLE, run_tour)
    print("rpcs3-hd-tour selftest: ok")


def main():
    if sys.argv[1:] == ["selftest"]:
        selftest()
        return
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--lane", required=True, help="scratch directory name under data/scratch/")
    ap.add_argument("--circuit", action="append", help="only these layout ids (repeatable), in this order")
    ap.add_argument("--places", action="append", help="only these place ids (repeatable); the pair is taken again")
    ap.add_argument("--tours", type=Path, default=ce.MAIN / "data" / "reference" / "compare-page" / "tours")
    ap.add_argument("--work", type=Path, help="logs (default data/scratch/<lane>/tour)")
    ap.add_argument("--image", type=Path, default=ce.MAIN / "data" / "images" / "hdfury-ps3-eu-dec.iso")
    ap.add_argument("--oag-game", type=Path, required=True)
    ap.add_argument("--places-bin", type=Path, default=ROOT / "target" / "debug" / "examples" / "circuit_places")
    ap.add_argument("--place-settle", type=float, help="game seconds to hold before the shot, for a place that settles slowly")
    ap.add_argument("--attempts", type=int, default=2)
    args = ap.parse_args()
    if os.environ.get("OAG_COMPARE_PLATFORM") != "hd-fury":
        sys.exit("source the lane's env.sh with OAG_COMPARE_PLATFORM=hd-fury: the emulator's profile is read at boot")
    args.work = args.work or ce.MAIN / "data" / "scratch" / args.lane / "tour"
    args.staging = args.work / "staging"
    env = dict(os.environ, OAG_NO_AUDIO="1")
    doc = tour_places.load(TITLE)
    by_id = {c["id"]: c for c in doc["circuits"]}
    circuits = [by_id[i] for i in args.circuit] if args.circuit else doc["circuits"]
    left = []
    try:
        for circuit in circuits:
            todo = tour_places.todo(args.tours, args.staging, doc, circuit, args.places)
            if args.places:
                tour_places.unstage(args.staging, doc, circuit, todo)
            if not todo:
                tour_places.move(args.tours, args.staging, doc, circuit, args.places, log)
                continue
            at = places_on_line(args, circuit, [s for _, s in todo if s is not None])
            booted = False
            for place, share in todo:
                for attempt in range(args.attempts):
                    started = time.monotonic()
                    try:
                        if not booted:
                            boot(args, env, circuit)
                            booted = True
                            log("%s: in the race after %.0f s" % (circuit["id"], time.monotonic() - started))
                            started = time.monotonic()
                        take_pair(args, env, doc, circuit, place, share, None if share is None else at[share])
                        log("%s %s: ok in %.0f s" % (circuit["id"], place, time.monotonic() - started))
                        break
                    except (Exception, SystemExit) as error:  # noqa: BLE001 - one place must not end the batch
                        log("%s %s: attempt %d failed after %.0f s: %s" % (
                            circuit["id"], place, attempt + 1, time.monotonic() - started, error))
                        booted = False
                else:
                    left.append("%s/%s" % (circuit["id"], place))
            tour_places.move(args.tours, args.staging, doc, circuit, args.places, log)
    finally:
        drive(args, env, "stop")
    log("done; not taken: %s" % (", ".join(left) or "none"))


if __name__ == "__main__":
    main()
