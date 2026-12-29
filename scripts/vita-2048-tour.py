#!/usr/bin/env python3
"""Wipeout 2048's circuit tours: the start grid and five places of every circuit in `tour-places-2048.json`, original and ours.

    export HOME=<scratch>/vhome SDL_AUDIODRIVER=dummy OAG_VITA3K_CACHE=<scratch>/vc OAG_VITA3K_CONFIG=<scratch>/vc/config.yml
    OAG_VITA3K_DISPLAY=98 XDG_CONFIG_HOME=<scratch>/profile/cfg OAG_NO_AUDIO=1 \\
    python3 scripts/vita-2048-tour.py [--circuit ID ...] [--places ID ...] [--attempts 3]

One Vita3K boot per circuit: walk into a solo race on the circuit with the circuit's ship (`vita-2048-pair.py`, whose flows
this drives), take the grid pair through a Retry, then put the craft on each place and take its pair. Resumable: a place
whose pair exists is skipped, a refused or failed one is taken again on the next run, and neither ends the circuit. A boot
that does not reach the race is retried (`--attempts`). `docs/tools/compare-page.md`, "Circuit tours".

The pairs land in `<tours>/2048/<circuit>/<place>/` (default `data/reference/compare-page/tours`, the private
repository); `scripts/compare-page.py` reads them from there, there is no manifest. They are written under `<work>/staging`
first and a circuit moves in only once every place of it is a pair (`tour_places.commit`).
"""

import argparse
import importlib.util
import io
import json
import os
import shutil
import signal
import subprocess
import sys
import time
import traceback
import types
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import tour_places  # noqa: E402

SOURCE_ROOT = HERE.parent
#: The HD Campaign's Time Trial node on its map as it opens, and where the map puts it once its card was closed again.
HD_TIME_TRIAL_NODE = (421, 385)
HD_TIME_TRIAL_RECENTRED = (533, 333)
#: The circuit that node authors: every other one is written over its name in the guest's memory.
HD_TIME_TRIAL_TRACK = "Anulpha_Pass"
#: The 2048 campaign's first node (a Race on `tower`, the one open on a fresh save), flown with no opponents.
SINGLE_NODE = (484, 265)
#: How long a place taken straight after the boot holds before its grabs: past the countdown's grid pin, about 4 s in, and
#: short of the guest's next pull of a held body (`docs/tools/compare-page.md`, "Circuit tours").
COUNTDOWN_SETTLE_S = 6.0
#: A solo race's scene has few scenery nodes, so the clock heads far fewer node pairs than a full field's 1000.
SOLO_CLOCK_MIN_NODES = 8
#: Select Team on the HD and Fury campaigns: the two tabs, then the twelve team icons.
TAB_FURY = (321, 133)
TEAM_ICONS = {
    "Feisar": (66, 216), "Qirex": (168, 216), "Piranha": (270, 216), "AG_Systems": (372, 216),
    "Triakis": (66, 300), "Goteki": (168, 300), "EGX": (270, 300), "Assegai": (372, 300),
    "Mirage": (66, 384), "Harimau": (168, 384), "Auricom": (270, 384), "Icaras": (372, 384),
}


#: Select Team in the 2048 campaign: five team columns by four class rows (`team-grid.md`, "Geometry"), a craft's cell at its centre.
NATIVE_COLUMNS = ("Feisar2048", "AG_Systems2048", "Qirex2048", "Auricom2048", "Piranha2048")
#: The row of each variant number: speed, combat (`fighter`), agility, prototype down the grid.
NATIVE_ROWS = {"3": 0, "1": 1, "2": 2, "4": 3}
#: The circuit the campaign's first event authors: every other native one is written over its name in the guest's memory.
SINGLE_TRACK = "tower"
#: The one native craft a fresh save opens, so no pick is made for it.
STARTING_CRAFT = "Feisar2048\\3"


def native_cell(ship):
    """The Select Team cell of a native craft id (`AG_Systems2048\\1`)."""
    team, variant = ship.split("\\")
    return 56 + 82 * NATIVE_COLUMNS.index(team), 190 + 67 * NATIVE_ROWS[variant]


def load_pair_module():
    spec = importlib.util.spec_from_file_location("vita_2048_pair", HERE / "vita-2048-pair.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def team_taps(ship):
    """The taps that pick an HD craft on the HD campaign's Select Team. `_c1` is the Fury tab's craft."""
    name, _, variant = ship.partition("_c1") if ship.endswith("_c1") else (ship, "", "")
    # Select Team opens on the HD tab, and a tap on the tab already open switches to the other one, so only a Fury craft taps a tab.
    return ([TAB_FURY] if ship.endswith("_c1") else []) + [TEAM_ICONS[name]]


def pair_argv(args, doc, circuit, place, out, pose, settle=None):
    """The pair script's command line for one place of one circuit."""
    meta = {
        "id": "%s-tour-%s-%s" % (doc["title"], circuit["id"], place),
        "title": "%s, %s" % (circuit["name"], "start grid" if place == tour_places.GRID else "%d %% of the lap" % int(place.split("-")[1]) if place.startswith("lap-") else place),
        "track": circuit["name"],
        "craft": circuit["ship"],
        "state": "Time Trial, no opponents" if circuit["campaign"] == "hd" else "2048 Event 1, a race: the rivals are held off the track at the places, present on the grid",
    }
    argv = ["--out", str(out), "--walk", "--autopilot", "off", "--skip-craft-offset", "--display", str(args.display),
            "--track", circuit["track"], "--team", circuit["ship"], "--mode", "single_race" if circuit["campaign"] == "single" else "time_trial", "--oag-game", str(args.oag_game),
            "--clock-min-nodes", str(SOLO_CLOCK_MIN_NODES), "--meta", json.dumps(meta), "--boot-timeout", str(args.boot_timeout), "--load-wait", str(args.load_wait)]
    if circuit["campaign"] == "hd":
        argv += ["--game-mode", "hd", "--node", *map(str, HD_TIME_TRIAL_NODE), "--node-recentred", *map(str, HD_TIME_TRIAL_RECENTRED)]
        if circuit["guest"] != HD_TIME_TRIAL_TRACK:
            argv += ["--rename-track", HD_TIME_TRIAL_TRACK, circuit["guest"]]
        for point in team_taps(circuit["ship"]):
            argv += ["--team-tap", str(point[0]), str(point[1])]
    else:
        argv += ["--game-mode", "single", "--node", *map(str, SINGLE_NODE), "--dismiss-popup"]
        if circuit["guest"] != SINGLE_TRACK:
            argv += ["--rename-track", SINGLE_TRACK, circuit["guest"]]
        if circuit["ship"] != STARTING_CRAFT:
            argv += ["--craft-tap", *map(str, native_cell(circuit["ship"]))]
    if pose is not None:
        if circuit["campaign"] != "hd":
            argv += ["--hide-rivals"]
        argv += ["--place", pose, "--place-settle", str(args.place_settle if settle is None else settle), "--place-hud", "--place-camera", "chase"]
    return argv


def poses(args, circuit, shares):
    """`{share: "x,y,z,yaw"}` off the circuit's own line, ours' `--pose` numbers."""
    example = args.places_bin
    result = subprocess.run([str(example), str(args.source), circuit["track"], *map(str, shares)], capture_output=True, text=True, check=True)
    got = {}
    for line in result.stdout.splitlines():
        parts = line.split(",")
        if len(parts) == 5:
            got[float(parts[0])] = ",".join(parts[1:])
    return got


def player_ship(pair_module, pid):
    """The team directory of the player's craft, read off the guest (`vita_2048_field.team_id`)."""
    import vita_2048_field as vf
    ship, _, _ = pair_module.find_player_body(pid)
    with open("/proc/%d/mem" % pid, "rb", 0) as mem:
        m = vf.Mem(mem)
        return vf.team_id(m.text(m.u32(m.u32(ship + vf.CRAFT_MODEL_RECORD) + vf.MODEL_LOCATION)))


def stop_vita(pid):
    """Kill the Vita3K this run launched (it ignores SIGTERM once hung) and reap it."""
    if pid is None:
        return
    try:
        os.kill(pid, signal.SIGKILL)
        os.waitpid(pid, 0)
    except (ProcessLookupError, ChildProcessError):
        pass


def take_circuit(pm, args, doc, circuit, wanted):
    """One boot: the grid pair (if wanted) and each wanted place. Returns `{place: outcome}`; raises when the race was never reached."""
    shares = [s for _, s in wanted if s is not None]
    at = poses(args, circuit, shares) if shares else {}
    outcome = {}
    first_id, first_share = wanted[0]
    out = tour_places.pair_dir(args.staging, doc, circuit, first_id)
    first = pm.parser().parse_args(pair_argv(args, doc, circuit, first_id, out, None))
    pm.prepare(first)
    session = pm.Session(first.display, args.work / circuit["id"] / "frames")
    state = {"pid": None, "shake": None, "rename": None}
    try:
        pm.boot_and_walk(session, first)
        state.update(pid=first.vita_pid, shake=first.hull_shake, rename=first.track_rename)
        ship = player_ship(pm, first.vita_pid)
        if (ship or "").lower() != circuit["ship"].lower():
            raise RuntimeError("the race flies %r, the list says %r: the Select Team tap or the save is wrong" % (ship, circuit["ship"]))
        for place, share in wanted:
            out = tour_places.pair_dir(args.staging, doc, circuit, place)
            if out.exists():
                shutil.rmtree(out)
            pose = None if share is None else at[share]
            # A boot that takes a place first writes the craft while the countdown still pins it to the grid, which pulls it
            # back about 4 s in: its grabs wait that out.
            settle = args.place_settle if (place, share) != wanted[0] else max(args.place_settle, COUNTDOWN_SETTLE_S)
            run = pm.parser().parse_args(pair_argv(args, doc, circuit, place, out, pose, settle))
            _, pair, plat, profile_dir, which, env = pm.prepare(run)
            run.vita_pid, run.hull_shake, run.track_rename = state["pid"], state["shake"], state["rename"]
            started = time.monotonic()
            try:
                if share is None:
                    pm.grid_main(run, out, pair, plat, profile_dir, which, env, s=session)
                else:
                    pm.place_main(run, out, pair, plat, profile_dir, which, env, s=session)
                outcome[place] = "ok %.0f s" % (time.monotonic() - started)
            except SystemExit as stop:
                outcome[place] = "refused or stopped (%s)" % stop.code
            except Exception as error:
                traceback.print_exc()
                outcome[place] = "failed: %s" % error
            print("TOUR %s %s: %s" % (circuit["id"], place, outcome[place]), file=sys.stderr, flush=True)
            if not Path("/proc/%d" % state["pid"]).exists():
                break
    finally:
        stop_vita(state["pid"] if state["pid"] is not None else getattr(first, "vita_pid", None))
    return outcome


def log(text):
    print("TOUR " + text, file=sys.stderr, flush=True)


def selftest():
    """`main` over a stand-in pair module: pairs are staged and move only when the circuit is whole."""
    def run_tour(tours, work, circuit, extra, take):
        ship = next(c["ship"] for c in tour_places.load("2048")["circuits"] if c["id"] == circuit)

        class Parser:
            def parse_args(self, argv):
                return types.SimpleNamespace(out=Path(argv[argv.index("--out") + 1]), display=1)

        def walk(session, first):
            first.vita_pid, first.hull_shake, first.track_rename = os.getpid(), None, None

        pm = types.SimpleNamespace(
            parser=Parser, Session=lambda *a: None, boot_and_walk=walk,
            prepare=lambda run: (None, None, None, None, None, None),
            grid_main=lambda run, out, *a, **k: take(out), place_main=lambda run, out, *a, **k: take(out))
        argv = ["", "--tours", str(tours), "--work", str(work), "--circuit", circuit, "--display", "1", "--min-free-gb", "0"]
        fakes = {"load_pair_module": lambda: pm, "player_ship": lambda *a: ship, "stop_vita": lambda pid: None,
                 "poses": lambda args, c, shares: {s: "0,0,0,0" for s in shares}, "log": lambda text: None}
        with mock.patch.dict(globals(), fakes), mock.patch.object(sys, "argv", argv + extra), \
                mock.patch.object(sys, "stderr", io.StringIO()):
            main()

    tour_places.selftest_tour("2048", run_tour)
    print("vita-2048-tour selftest: ok")


def main():
    if sys.argv[1:] == ["selftest"]:
        selftest()
        return
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--title", default="2048")
    ap.add_argument("--circuit", action="append", help="only these circuit ids (repeatable)")
    ap.add_argument("--places", action="append", help="only these place ids (repeatable); the pair is taken again")
    ap.add_argument("--tours", type=Path, default=SOURCE_ROOT / "data" / "reference" / "compare-page" / "tours")
    ap.add_argument("--work", type=Path, default=None, help="walk frames (default beside XDG_CONFIG_HOME)")
    ap.add_argument("--source", type=Path, default=SOURCE_ROOT / "data" / "extracted" / "vita" / "PCSF00007")
    ap.add_argument("--oag-game", type=Path, default=SOURCE_ROOT / "target" / "debug" / "oag-game")
    ap.add_argument("--places-bin", type=Path, default=SOURCE_ROOT / "target" / "debug" / "examples" / "circuit_places")
    ap.add_argument("--display", type=int, default=int(os.environ.get("OAG_VITA3K_DISPLAY", 0)))
    ap.add_argument("--attempts", type=int, default=3, help="boots per circuit before giving up on it")
    ap.add_argument("--boot-timeout", type=float, default=150.0)
    ap.add_argument("--load-wait", type=float, default=30.0)
    ap.add_argument("--place-settle", type=float, default=3.0)
    ap.add_argument("--min-free-gb", type=float, default=60.0)
    args = ap.parse_args()
    if not args.display:
        sys.exit("--display (or OAG_VITA3K_DISPLAY) must name this session's own Xwayland display")
    args.work = args.work or Path(os.environ["XDG_CONFIG_HOME"]).parent / "tour-work"
    args.staging = args.work / "staging"
    doc = tour_places.load(args.title)
    pm = load_pair_module()
    totals = {}
    for circuit in doc["circuits"]:
        if args.circuit and circuit["id"] not in args.circuit:
            continue
        for attempt in range(args.attempts):
            wanted = tour_places.todo(args.tours, args.staging, doc, circuit, args.places)
            if args.places and attempt == 0:
                tour_places.unstage(args.staging, doc, circuit, wanted)
            elif args.places:
                wanted = [p for p in wanted if not tour_places.done(tour_places.pair_dir(args.staging, doc, circuit, p[0]))]
            if not wanted:
                break
            free = shutil.disk_usage(args.tours.parent).free / 1e9
            if free < args.min_free_gb:
                sys.exit("%.0f GB free, under %.0f: stopped before %s" % (free, args.min_free_gb, circuit["id"]))
            started = time.monotonic()
            print("TOUR %s attempt %d: %s" % (circuit["id"], attempt + 1, [p for p, _ in wanted]), file=sys.stderr, flush=True)
            try:
                got = take_circuit(pm, args, doc, circuit, wanted)
            except (SystemExit, Exception) as error:
                if not isinstance(error, SystemExit):
                    traceback.print_exc()
                got = {"boot": "failed: %s" % (error.code if isinstance(error, SystemExit) else error)}
            took = time.monotonic() - started
            print("TOUR %s attempt %d done in %.0f s: %s" % (circuit["id"], attempt + 1, took, json.dumps(got)), file=sys.stderr, flush=True)
            totals.setdefault(circuit["id"], []).append({"seconds": round(took), "got": got})
            args.work.mkdir(parents=True, exist_ok=True)
            (args.work / ("times-%s.json" % circuit["id"])).write_text(json.dumps(totals[circuit["id"]], indent=1))
        tour_places.move(args.tours, args.staging, doc, circuit, args.places, log)
    for circuit in doc["circuits"]:
        left = [p for p, _ in tour_places.missing(args.tours, doc, circuit)]
        if left:
            print("TOUR missing %s: %s" % (circuit["id"], left), file=sys.stderr)


if __name__ == "__main__":
    main()
