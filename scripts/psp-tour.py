#!/usr/bin/env python3
"""Wipeout Pulse (PSP)'s circuit tours: the start grid and five places of every circuit in `tour-places-pulse-psp.json`,
original and ours (`docs/tools/compare-page.md`, "Circuit tours").

    XDG_CONFIG_HOME=<scratch>/profile/cfg OAG_NO_AUDIO=1 \\
    nice python3 scripts/psp-tour.py --lane <lane> --display 99 --port 49200 [--circuit ID ...] [--places ID ...]

It starts its own muted PPSSPP (`ppsspp-start.sh`, software renderer) on a private memstick: a copy of the save
directory named by `--save` and the four DLC packs from `data/dlc`, their `.edat` names upper-cased. For each circuit it
walks a Time Trial from a fresh boot with the circuit's ship and saves a state once the race clock runs, then takes each
pair from that state with `psp-pulse-pair.py`, the places with `--place`. Resumable: a place whose pair exists is skipped,
and a state that exists is not minted again. A refused or failed place is tried `--attempts` times and left for the next run.
Pairs are written under `<work>/staging` and a circuit moves into the tours only once every place of it is a pair.
"""

import argparse
import collections
import importlib.util
import json
import math
import os
import re
import shutil
import subprocess
import sys
import time
import types
import zipfile
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import compare_env as ce  # noqa: E402
import psp_pure_tour  # noqa: E402
import tour_places  # noqa: E402

ROOT = HERE.parent
TITLE = "pulse-psp"
#: The folder the game looks for packs in, on a USA boot too (`docs/formats/dlc-pack.md`, "Running a pack in the original").
DLC_ID = "UCES00465"
SAVE_DIR = "UCES00465P0000"
#: A minted state is saved once the race clock passes this many seconds: past the GO board, the craft at rest.
MINT_CLOCK_S = 6.0
HOPS_PER_LAP = 24
#: How far the craft at the minted state may stand from ours' own tick-0 start of the asked circuit, units.
START_TOLERANCE = 40.0


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


drive = load("psp_drive", HERE / "psp-drive.py")


def log(text):
    print("TOUR " + text, file=sys.stderr, flush=True)


def mute_notifications(psp):
    # The emulator keeps its own `NotificationPos` in ppsspp.ini, which the appended ini does not override: a loaded
    # machine would draw "Running slow" over the frame.
    ini = psp / "SYSTEM" / "ppsspp.ini"
    text = ini.read_text() if ini.is_file() else "[General]\n"
    if re.search(r"(?m)^NotificationPos = ", text):
        text = re.sub(r"(?m)^NotificationPos = .*$", "NotificationPos = -1", text)
    else:
        text = text.replace("[General]\n", "[General]\nNotificationPos = -1\n", 1)
    ini.parent.mkdir(parents=True, exist_ok=True)
    ini.write_text(text)


def prepare_home(home, save):
    """A private memstick: the pristine save copied over whatever the last run left, and the DLC packs beside it."""
    psp = home / ".config" / "ppsspp" / "PSP"
    target = psp / "SAVEDATA" / SAVE_DIR
    if target.exists():
        shutil.rmtree(target)
    shutil.copytree(save, target)
    mute_notifications(psp)
    packs = psp / "GAME" / DLC_ID
    if not packs.is_dir():
        packs.mkdir(parents=True)
        zips = sorted((ce.MAIN / "data" / "dlc").glob("WipEout Pulse*.zip"))
        if len(zips) != 4:
            sys.exit("expected the four Pulse packs under data/dlc, found %d" % len(zips))
        for archive in zips:
            with zipfile.ZipFile(archive) as z:
                for member in z.namelist():
                    name = Path(member).name
                    if name.endswith(".edat"):
                        # The game matches `.EDAT`: a lower-case name is not listed on a case-sensitive memstick.
                        (packs / (name[:-5] + ".EDAT")).write_bytes(z.read(member))


class Emulator:
    def __init__(self, args, work):
        self.args = args
        self.scratch = ce.MAIN / "data" / "scratch"
        self.home = self.scratch / args.lane / "pp" / "home"
        self.extra = work / "ppsspp-extra.ini"
        work.mkdir(parents=True, exist_ok=True)
        plat = ce.platform(args.platform)
        self.extra.write_text(ce.ppsspp_ini(plat))
        self.image = ce.MAIN / plat["image"]
        self.env = {**os.environ, "DISPLAY": "127.0.0.1:%d" % args.display, "OAG_SHOT_DISPLAY": "127.0.0.1:%d" % args.display,
                    "PP_HOME": str(self.home), "PPSSPP_EXTRA_INI": str(self.extra), "PPSSPP_START_SCRATCH": str(self.scratch),
                    "OAG_NO_AUDIO": "1", "OAG_DLC": str(ce.MAIN / "data" / "dlc")}
        if args.emulator_dir:
            self.env["PATH"] = "%s%s%s" % (args.emulator_dir.resolve(), os.pathsep, self.env["PATH"])
        args.emulator = Path(shutil.which("PPSSPPSDL", path=self.env["PATH"]))

    def stop(self):
        subprocess.run([str(HERE / "ppsspp-start.sh"), self.args.lane, "stop"], env=self.env, stdout=subprocess.DEVNULL)

    def start(self):
        self.stop()
        if self.args.title == TITLE:
            prepare_home(self.home, self.args.save)
        else:
            mute_notifications(self.home / ".config" / "ppsspp" / "PSP")
        subprocess.run([str(HERE / "ppsspp-start.sh"), self.args.lane, str(self.args.display), str(self.args.port), str(self.image)],
                       env=self.env, check=True, stdout=subprocess.DEVNULL)
        os.environ["DISPLAY"] = self.env["DISPLAY"]


def settle(args):
    """Wait for a fresh instance's debugger. Pure's pair script loads its own state, so it needs only the socket."""
    if args.title == psp_pure_tour.TITLE:
        psp_pure_tour.wait_for_debugger(args.port)
    else:
        connect(args.port).close()


def connect(port):
    end = time.time() + 90
    while True:
        try:
            dbg = drive.Debugger(port)
            if dbg.state_name():
                return dbg
        except Exception:  # noqa: BLE001 - the emulator is still booting
            if time.time() > end:
                raise
        time.sleep(2.0)


def walk(dbg, menu_index, ship_index):
    """From a fresh boot into a Time Trial at Venom: the circuit `menu_index` down Track Select, the ship `ship_index`
    down Ship Select (both cursors open on the first entry with a fresh copy of the save)."""
    for _ in range(3):
        for state, keys in drive.FIRST_BOOT:
            if dbg.state_name() == state:
                for button, times in keys:
                    drive.tap(dbg, button, times)
                time.sleep(2.0)
    for _ in range(15):
        if drive.named(dbg.state_name(), drive.MAIN_MENU):
            break
        drive.tap(dbg, "circle", 1, wait=1.5)
    drive.expect(dbg, drive.MAIN_MENU, "backing out with circle")
    time.sleep(2.0)
    for _ in range(4):
        drive.tap(dbg, "down", wait=1.0)
        drive.tap(dbg, "cross", 1, wait=3.0)
        if drive.named(dbg.state_name(), drive.RACEBOX):
            break
        drive.tap(dbg, "circle", 1, wait=2.0)
    drive.expect(dbg, drive.RACEBOX, "entering Racebox")
    # Track Select lists every circuit with the dev-unlock byte set; the packs' mounting can rewrite the profile, so it is
    # written here rather than at the main menu.
    dbg.write(dbg.read_u32(drive.PROFILE_POINTER) + drive.DEV_UNLOCK_BYTE, b"\x01")
    drive.tap(dbg, "cross", 1, wait=3.0)
    drive.expect(dbg, drive.CUSTOM_RACE, "entering Custom Race")
    drive.tap(dbg, "left", drive.SATURATE, wait=0.4)
    drive.tap(dbg, "right", drive.RACE_TYPE_TIME_TRIAL, wait=0.5)
    drive.tap(dbg, "down", wait=0.6)
    drive.tap(dbg, "left", drive.SATURATE, wait=0.4)
    drive.tap(dbg, "up", wait=0.6)
    drive.tap(dbg, "cross", 1, wait=3.0)
    drive.expect(dbg, drive.TRACK_SELECT, "confirming the race settings")
    drive.tap(dbg, "down", menu_index, wait=0.7)
    drive.tap(dbg, "cross", 1, wait=3.0)
    drive.tap(dbg, "down", ship_index, wait=1.2)
    drive.tap(dbg, "cross", 1, wait=3.0)
    drive.expect(dbg, drive.IN_GAME, "confirming the ship", timeout=60.0)


def race_clock(dbg, pair_module):
    return dbg.read_f32(pair_module.CLOCK_ADDRESS)


def wait_for_go(dbg, pair_module):
    """Dismiss the track description and wait until the race clock passes `MINT_CLOCK_S`."""
    end, pressed = time.time() + 240, time.time()
    while time.time() < end:
        time.sleep(2.0)
        clock = race_clock(dbg, pair_module)
        if clock >= MINT_CLOCK_S:
            return clock
        if clock <= 0.0 and time.time() - pressed > 15.0:
            dbg.press("cross", duration=6)
            pressed = time.time()
    raise RuntimeError("the race clock never reached %.0f s" % MINT_CLOCK_S)


def team_of_player(dbg):
    definition = dbg.read_u32(0x08B3104C)
    return dbg.read_cstring(dbg.read_u32(definition + 0x74))


def our_start(args, emu, circuit, work):
    csv = work / ("start-%s.csv" % circuit["id"])
    subprocess.run([str(args.oag_game), str(emu.image), "--race", "--track", circuit["track"], "--team", circuit["ship"],
                    "--no-audio", "--ticks", "0", "--trace-out", str(csv)], env=emu.env, check=True,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return ce.pose_of(ce.csv_row(csv, 0))["pos"]


def mint(args, emu, circuit, state, work, pair_module):
    """Walk into the circuit and save the state its pairs are taken from. Refuses a state on another circuit or ship."""
    emu.start()
    dbg = connect(args.port)
    dbg.resume()
    walk(dbg, circuit["menu"], args.ships.index(circuit["ship"]))
    clock = wait_for_go(dbg, pair_module)
    craft = drive.find_craft(dbg)
    at = drive.read_progress(dbg, craft)["pos"]
    team = team_of_player(dbg)
    dbg.close()
    start = our_start(args, emu, circuit, work)
    off = math.dist(at, start)
    log("%s: clock %.1f, team %r, craft %.1f units from ours' start" % (circuit["id"], clock, team, off))
    if off > START_TOLERANCE:
        raise RuntimeError("the race is not on %s: %.1f units from its start" % (circuit["track"], off))
    if team.lower().replace(" ", "_").replace("-", "") != circuit["ship"].lower():
        raise RuntimeError("the race flies %r, the list says %r" % (team, circuit["ship"]))
    state.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["uv", "run", "--with", "websocket-client", "python3", str(HERE / "psp-state.py"), "--port", str(args.port),
                    "--home", str(emu.home), "save", "1", "--keep", str(state)], env=emu.env, check=True)
    Path(str(state) + ".json").write_text(json.dumps(
        {"circuit": circuit["id"], "mode": "time_trial", "class": "venom", "team": circuit["ship"], "layout": circuit["layout"]}) + "\n")


def poses(args, emu, circuit, shares):
    """`{share: (position, forward, up)}` off the circuit's own line."""
    result = subprocess.run([str(args.places_bin), "--frame", str(emu.image), circuit["track"], *map(str, shares)],
                            env=emu.env, capture_output=True, text=True, check=True)
    got = {}
    for line in result.stdout.splitlines():
        parts = line.split(",")
        if len(parts) == 11:
            got[float(parts[0])] = (parts[1:4], parts[5:8], parts[8:11])
    return got


def hop_shares(share, per_lap=HOPS_PER_LAP):
    """The shares hopped through before a place at `share`: every `1 / per_lap` of the lap short of it."""
    return [round(k / per_lap, 5) for k in range(1, per_lap) if k / per_lap < share - 1e-3]


def pulse_pair_command(args, emu, circuit, state, out, meta, pose, hops):
    cmd = ["uv", "run", "--with", "websocket-client", "python3", str(HERE / "psp-pulse-pair.py"), "--port", str(args.port),
           "--out", str(out), "--track", circuit["track_dir"], "--layout", circuit["layout"], "--team", circuit["ship"],
           "--state", str(state), "--oag-game", str(args.oag_game), "--meta", json.dumps(meta),
           "--emulator-binary", str(args.emulator)]
    if args.emulator_patch:
        cmd += ["--emulator-patch", args.emulator_patch]
    if pose is not None:
        position, forward, up = pose
        cmd += ["--mid-lap", "--hud-readout", "--place=" + ",".join(position), "--tangent=" + ",".join(forward),
                "--up=" + ",".join(up), "--place-ticks", str(args.place_ticks)]
        cmd += ["--via=" + ",".join([*p, *f, *u]) for p, f, u in hops]
    return cmd


def require_close_view(out):
    """Refuse a Pulse place in any view but the close chase: `psp-pulse-pair.py` takes the cockpit view too, and a state or a
    load can come up in another one. The record goes so the place reads as not taken. `psp-pure-pair.py` switches to the
    close chase itself and stops when it cannot."""
    view = json.loads((out / "pair.json").read_text())["original"]["camera_view"]["view"]
    if view != "close":
        (out / "pair.json").unlink()
        raise RuntimeError("the original's camera is the %s view, not the close chase" % view)


def take_pair(args, emu, doc, circuit, place, pose, state, hops=()):
    out = tour_places.pair_dir(args.staging, doc, circuit, place)
    if out.exists():
        shutil.rmtree(out)
    where = "start grid" if place == tour_places.GRID else "%d %% of the lap" % int(place.split("-")[1])
    meta = {"id": "%s-tour-%s-%s" % (args.title, circuit["id"], place), "title": "%s, %s" % (circuit["name"], where),
            "track": circuit["name"], "craft": circuit["ship"],
            "state": "Time Trial, %s, no opponents, craft at rest" % ("Vector" if args.title == psp_pure_tour.TITLE else "Venom") + ("" if pose is None else ", put on the place and held")}
    if args.title == psp_pure_tour.TITLE:
        cmd = psp_pure_tour.pair_command(args, emu, circuit, state, out, meta, pose, hops)
    else:
        cmd = pulse_pair_command(args, emu, circuit, state, out, meta, pose, hops)
    out.parent.mkdir(parents=True, exist_ok=True)
    result = subprocess.run(cmd, env=emu.env, capture_output=True, text=True, timeout=900)
    (args.work / "logs").mkdir(parents=True, exist_ok=True)
    (args.work / "logs" / ("%s-%s.log" % (circuit["id"], place))).write_text(result.stdout + result.stderr)
    # The screenshots the frame was cropped from and ours' full trace are the bulk of a pair and nothing reads them again.
    for waste in ("shots",):
        shutil.rmtree(out / waste, ignore_errors=True)
    for waste in ("ours-trace.csv", "spawn-trace.csv", "layout-forward.csv", "layout-reversed.csv"):
        (out / waste).unlink(missing_ok=True)
    if result.returncode:
        raise RuntimeError("exit %d: %s" % (result.returncode, (result.stderr.strip().splitlines() or ["?"])[-1]))
    if args.title == TITLE:
        require_close_view(out)


def selftest():
    """The place's arithmetic, no emulator needed: the hold law, the written basis and the hops."""
    down = (0.0, -1.0, 0.0)
    target = (10.0, 5.0, 0.0)
    assert drive.hold_step((13.0, 4.0, 2.0), target, down) == (10.0, 4.0, 0.0), "sink kept, the slide undone"
    assert drive.hold_step((10.0, 5.0 - drive.HOLD_SINK - 0.5, 0.0), target, down) == target, "past the play it is put back"
    row0, row1, row2 = drive.basis((0.0, 0.3, 2.0), (0.0, 1.0, 0.0))
    for a, b in ((row0, row1), (row1, row2), (row0, row2)):
        assert abs(sum(x * y for x, y in zip(a, b))) < 1e-6, "rows are orthogonal"
    cross = (row0[1] * row1[2] - row0[2] * row1[1], row0[2] * row1[0] - row0[0] * row1[2],
             row0[0] * row1[1] - row0[1] * row1[0])
    assert all(abs(c - r) < 1e-6 for c, r in zip(cross, row2)), "cross(row0, row1) = row2"
    hops = hop_shares(0.5)
    assert hops and hops == sorted(hops) and all(0.0 < h < 0.5 for h in hops), hops
    tour_places.selftest_tour(TITLE, fake_tour)
    print("psp-tour selftest: ok")


def fake_tour(tours, work, circuit, extra, take):
    """`main` over a stand-in PPSSPP and pair script."""
    def fake_emulator(args, at):
        args.emulator = "none"
        return types.SimpleNamespace(env={}, image="none", home=at, start=lambda: None, stop=lambda: None)

    def fake_run(cmd, **kwargs):
        take(cmd[cmd.index("--out") + 1])
        return types.SimpleNamespace(returncode=0, stdout="", stderr="")

    def fake_mint(args, emu, circuit, state, at, pair_module):
        state.parent.mkdir(parents=True, exist_ok=True)
        state.write_text("")

    argv = ["", "--lane", "selftest", "--display", "0", "--port", "0", "--tours", str(tours), "--work", str(work),
            "--circuit", circuit]
    fakes = {"Emulator": fake_emulator, "load": lambda name, path: None, "settle": lambda args: None,
             "mint": fake_mint, "log": lambda text: None, "subprocess": types.SimpleNamespace(run=fake_run),
             "poses": lambda args, emu, c, shares: collections.defaultdict(lambda: (["0"] * 3,) * 3)}
    with mock.patch.dict(globals(), fakes), mock.patch.object(sys, "argv", argv + extra), \
            mock.patch.dict(os.environ, {"XDG_CONFIG_HOME": str(ce.MAIN / "data" / "scratch" / "selftest")}):
        main()


def main():
    if sys.argv[1:] == ["selftest"]:
        selftest()
        return
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--title", choices=(TITLE, psp_pure_tour.TITLE), default=TITLE)
    ap.add_argument("--lane", required=True, help="scratch directory name under data/scratch/")
    ap.add_argument("--display", type=int, required=True)
    ap.add_argument("--port", type=int, required=True)
    ap.add_argument("--save", type=Path, default=Path.home() / ".config" / "ppsspp" / "PSP" / "SAVEDATA" / SAVE_DIR,
                    help="the save directory copied (read only) into the private memstick before each boot")
    ap.add_argument("--circuit", action="append", help="only these circuit ids (repeatable)")
    ap.add_argument("--places", action="append", help="only these place ids (repeatable); the pair is taken again")
    ap.add_argument("--tours", type=Path, default=ROOT / "data" / "reference" / "compare-page" / "tours")
    ap.add_argument("--work", type=Path, help="states and logs (default data/scratch/<lane>/tour)")
    ap.add_argument("--oag-game", type=Path, default=ROOT / "target" / "debug" / "oag-game")
    ap.add_argument("--places-bin", type=Path, default=ROOT / "target" / "debug" / "examples" / "circuit_places")
    ap.add_argument("--place-ticks", type=int, help="craft updates a place is held for (default: Pulse 180, Pure 90)")
    ap.add_argument("--emulator-dir", type=Path, help="the directory of the PPSSPPSDL to run (with its assets) instead of the "
                                                      "one on PATH")
    ap.add_argument("--emulator-patch", help="what that build changes from the release, recorded in each pair")
    ap.add_argument("--attempts", type=int, default=2)
    args = ap.parse_args()
    if not os.environ.get("XDG_CONFIG_HOME", "").startswith(str(ce.MAIN / "data" / "scratch")):
        sys.exit("XDG_CONFIG_HOME must be a directory under data/scratch/<lane>/: oag-game persists settings there")
    args.work = args.work or ce.MAIN / "data" / "scratch" / args.lane / "tour"
    args.staging = args.work / "staging"
    pure = args.title == psp_pure_tour.TITLE
    args.platform = psp_pure_tour.PLATFORM if pure else TITLE
    args.place_ticks = args.place_ticks or (psp_pure_tour.PLACE_TICKS if pure else 180)
    title_mint = psp_pure_tour.mint if pure else mint
    doc = tour_places.load(args.title)
    args.ships = doc["ships"]
    emu = Emulator(args, args.work)
    pair_module = load("psp_pair", HERE / ("psp-pure-pair.py" if pure else "psp-pulse-pair.py"))
    try:
        for circuit in doc["circuits"]:
            if args.circuit and circuit["id"] not in args.circuit:
                continue
            todo = tour_places.todo(args.tours, args.staging, doc, circuit, args.places)
            if args.places:
                tour_places.unstage(args.staging, doc, circuit, todo)
            if not todo:
                tour_places.move(args.tours, args.staging, doc, circuit, args.places, log)
                continue
            state = args.work / "states" / ("%s-%s-%s.ppst" % (args.title, circuit["id"], circuit["ship"]))
            started = time.monotonic()
            for attempt in range(args.attempts):
                if state.is_file():
                    break
                try:
                    title_mint(args, emu, circuit, state, args.work, pair_module)
                except (Exception, SystemExit) as error:  # noqa: BLE001 - one circuit must not end the batch
                    log("%s: mint attempt %d failed: %s" % (circuit["id"], attempt + 1, error))
            if not state.is_file():
                continue
            log("%s: state ready after %.0f s" % (circuit["id"], time.monotonic() - started))
            shares = [s for _, s in todo if s is not None]
            hopped = sorted({h for s in shares for n in range(args.attempts) for h in hop_shares(s, HOPS_PER_LAP * 4 ** n)})
            at = poses(args, emu, circuit, shares + [h for h in hopped if h not in shares]) if shares else {}
            emu.start()
            settle(args)
            for place, share in todo:
                for attempt in range(args.attempts):
                    started = time.monotonic()
                    # Hops first, coarse then four times finer: the game throws a craft back from some jumps (up to 1100
                    # units), and finer hops keep its track tracking on the craft there.
                    hops = [at[h] for h in hop_shares(share, HOPS_PER_LAP * 4 ** attempt)] if share is not None else []
                    try:
                        take_pair(args, emu, doc, circuit, place, None if share is None else at[share], state, hops)
                        log("%s %s: ok in %.0f s" % (circuit["id"], place, time.monotonic() - started))
                        break
                    except (Exception, SystemExit) as error:  # noqa: BLE001
                        log("%s %s: attempt %d failed after %.0f s: %s" % (
                            circuit["id"], place, attempt + 1, time.monotonic() - started, error))
                        emu.start()
                        settle(args)
            tour_places.move(args.tours, args.staging, doc, circuit, args.places, log)
    finally:
        emu.stop()


if __name__ == "__main__":
    main()
