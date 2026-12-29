#!/usr/bin/env python3
"""Wipeout Pulse (PS2)'s circuit tours: the start grid and five places of every circuit in `tour-places-pulse-ps2.json`,
original and ours (`docs/tools/compare-page.md`, "Circuit tours").

    source <scratch>/env.sh    # OAG_PCSX2_DISPLAY, OAG_PCSX2_DATA, OAG_COMPARE_PLATFORM=pulse-ps2, private XDG_*
    nice uv run --with python-xlib python3 scripts/pcsx2-tour.py --slot S --track-select-state TS.p2s --work DIR
        [--circuit ID ...] [--places ID ...]

PCSX2 is already booted on the private data directory (`pcsx2-drive.py boot`). `TS.p2s` is a state on Racebox's Track
Select with Time Trial, Venom chosen and the unlock word set, in the refresh mode the pictures are to be taken in. For
each circuit it walks into a Time Trial (the menu cursors read back from RAM) and saves a state once the HUD clock has run
`MINT_HUD_S`, then takes each place from that state: the craft's rigid body is written on the circuit's line and held at
rest, a state is saved and the GS screenshot taken `ZONE_PRESENTED_LAG` frames later, and `pcsx2-pulse-pair.py --tour-from`
builds the pair. Resumable: a place whose pair exists is skipped and a state that exists is not minted again.
Pairs are written under `<work>/staging` and a circuit moves into the tours only once every place of it is a pair.
"""

import argparse
import collections
import importlib.util
import json
import math
import shutil
import struct
import subprocess
import sys
import time
import types
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import compare_env as ce  # noqa: E402
import oag_tmp  # noqa: E402
import pcsx2_state
import ps2_weather  # noqa: E402
import tour_places  # noqa: E402

TITLE = "pulse-ps2"
#: Track Select's and Ship Select's cursors, 0-based (the screen's `n / N` is one more).
TRACK_CURSOR = 0x48DFA0
SHIP_CURSOR = 0x470A4C
TRACK_ENTRIES = 32
#: The rigid body's rows, position, transpose, velocity and two angular words (`pcsx2_trace_fields.py`; the layout is
#: the PSP's, `psp-drive.py`).
BODY_ROWS = (0x00, 0x10, 0x20)
BODY_POSITION = 0x30
BODY_TRANSPOSE = 0xC0
BODY_ZEROED = (0x140, 0x150, 0x160)
#: The HUD's lap clock is the word this far above the race clock (`pcsx2_state.CLOCK_PARTNER`).
HUD_PARTNER = pcsx2_state.CLOCK_PARTNER
#: The HUD's shield percentage, this far above the race clock: 100.0 on a fresh Time Trial, less once a hop clipped a wall.
HUD_SHIELD = 0x94
#: A circuit's state is saved once its HUD clock passes this: the music marquee is gone and the craft rests.
MINT_HUD_S = 22.0
HOPS_PER_LAP = 24
HOP_FRAMES = 6
PLACE_FRAMES = 150
#: How far a held craft may stand across the surface from its place in the grabbed state, and how fast it may move.
OFF_PLACE = 2.0
REST_SPEED = 6.0
#: How far the minted craft may stand from the line's own start, units, and how far its heading may be from it.
START_TOLERANCE = 60.0
START_HEADING_DOT = 0.8


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


drive = load("pcsx2_drive", HERE / "pcsx2-drive.py")
psp = load("psp_drive", HERE / "psp-drive.py")
walk = load("pcsx2_walk", HERE / "pcsx2-pulse-walk.py")


def log(text):
    print("TOUR " + text, file=sys.stderr, flush=True)


def f32(value):
    return struct.unpack("<I", struct.pack("<f", value))[0]


def body_writes(body, rows, position):
    """One PINE batch writing a pose at rest into the body."""
    words = []
    for row, offset in zip(rows, BODY_ROWS):
        words += [(body + offset + 4 * i, v) for i, v in enumerate(row)]
    words += [(body + BODY_POSITION + 4 * i, v) for i, v in enumerate(position)]
    for slot in range(3):
        words += [(body + BODY_TRANSPOSE + 0x10 * slot + 4 * i, rows[i][slot]) for i in range(3)]
    words += [(body + offset + 4 * i, 0.0) for offset in BODY_ZEROED for i in range(3)]
    return [struct.pack("<BII", 6, address, f32(value)) for address, value in words]


class Emulator:
    def __init__(self, args):
        self.args = args
        self.pine = drive.Pine(slot=args.slot)
        self.kb = drive.Keyboard()
        self.states = Path(drive.STATE_DIR)
        self.work = args.work

    def slot_path(self, slot):
        return self.states / ("%s.%02d.p2s" % (self.args.serial, slot))

    def run(self):
        if not drive.set_paused(self.pine, self.kb, False):
            raise RuntimeError("the VM would not run")

    def pause(self):
        if not drive.set_paused(self.pine, self.kb, True):
            raise RuntimeError("the VM would not pause")

    def load_state(self, path):
        shutil.copy(path, self.slot_path(1))
        self.run()
        self.pine.loadstate(1)
        time.sleep(2.0)
        self.run()

    def save_state(self, dest):
        source = self.slot_path(2)
        source.unlink(missing_ok=True)
        self.pine.savestate(2)
        walk.wait_written(source)
        shutil.copy(source, dest)

    def shot(self, dest):
        self.kb.focus()
        if not drive.gs_screenshot(self.kb, str(dest)):
            raise RuntimeError("no GS screenshot")

    def press(self, name, after=1.0, hold=0.1):
        self.kb.focus()
        self.kb.press_button(name, hold=hold, after=after)

    def read_f32(self, address):
        return struct.unpack("<f", struct.pack("<I", self.pine.read32(address)))[0]

    def read3(self, address):
        return struct.unpack("<3f", struct.pack("<3I", *self.pine.read_words(address, 3)))

    def cursor_to(self, address, target, count, what):
        for _ in range(80):
            have = self.pine.read32(address)
            if have == target:
                return
            near = (target - have) % count in (1, count - 1)
            self.press("down" if (target - have) % count <= count // 2 else "up", after=1.0, hold=0.1 if near else 0.3)
        raise RuntimeError("%s cursor %d, wanted %d" % (what, self.pine.read32(address), target))


def hud_visible(png):
    """True when the race HUD's mint clock hexagon is drawn (bottom left of a 1820x1024 grab, sampled right of its glyph)."""
    out = subprocess.run(["magick", str(png), "-crop", "14x14+138+920", "+repage", "-resize", "1x1", "-format",
                          "%[fx:int(255*r)],%[fx:int(255*g)],%[fx:int(255*b)]", "info:"], capture_output=True, text=True,
                         check=True).stdout
    r, g, b = (int(x) for x in out.split(","))
    return 90 <= r <= 150 and 195 <= g <= 250 and 150 <= b <= 210


def heading_crop(emu, dest):
    """The screen's heading bar, to tell one front-end screen from the next."""
    full = emu.work / "full.png"
    emu.shot(full)
    subprocess.run(["magick", str(full), "-crop", "560x80+180+5", "+repage", str(dest)], check=True)
    return dest


def confirm_leaving(emu, before):
    """Press cross until the heading bar is no longer `before`'s (a press is lost now and then)."""
    for _ in range(4):
        emu.press("cross", after=3.0)
        after = heading_crop(emu, emu.work / "heading-after.png")
        if walk.differ(before, after) > 1500:
            return
    raise RuntimeError("cross never left the screen")


def mint(args, emu, circuit, state, line_start):
    """Walk from the Track Select state into a Time Trial on `circuit` with its ship and save `state` and its sidecar."""
    emu.load_state(args.track_select_state)
    emu.cursor_to(TRACK_CURSOR, circuit["menu"], TRACK_ENTRIES, "Track Select")
    time.sleep(1.0)
    shots = state.parent / (circuit["id"] + "-shots")
    shots.mkdir(parents=True, exist_ok=True)
    emu.shot(shots / "track.png")
    confirm_leaving(emu, heading_crop(emu, emu.work / "heading-track.png"))
    ships = args.ships
    emu.cursor_to(SHIP_CURSOR, ships.index(circuit["ship"]), len(ships), "Ship Select")
    time.sleep(1.0)
    emu.shot(shots / "ship.png")
    confirm_leaving(emu, heading_crop(emu, emu.work / "heading-ship.png"))
    started = time.monotonic()
    while True:
        if time.monotonic() - started > args.load_timeout:
            raise RuntimeError("the race HUD never appeared")
        time.sleep(5.0)
        emu.shot(emu.work / "poll.png")
        if hud_visible(emu.work / "poll.png"):
            break
        # the circuit's description page waits for a button; cross is thrust once the race runs
        emu.press("cross")
    emu.pine.write32(walk.WIDESCREEN_OPTION, 1)
    probes = [state.parent / "probe-a.p2s", state.parent / "probe-b.p2s"]
    clock = None
    for _ in range(6):
        time.sleep(8.0)
        for i, probe in enumerate(probes):
            if i:
                emu.run()
                time.sleep(3.0)
            emu.pause()
            emu.save_state(probe)
        emu.run()
        clock = pcsx2_state.race_clock_between(*probes)
        if clock is not None:
            break
    if clock is None:
        raise RuntimeError("no single word ran on as the race clock between two states")
    deadline = time.monotonic() + args.load_timeout
    while emu.read_f32(clock + HUD_PARTNER) < MINT_HUD_S:
        if time.monotonic() > deadline:
            raise RuntimeError("the HUD clock never reached %.0f s" % MINT_HUD_S)
        time.sleep(1.0)
    emu.shot(shots / "grid.png")
    emu.pause()
    emu.save_state(state)
    for probe in probes:
        probe.unlink(missing_ok=True)
    found = pcsx2_state.player_craft(state)
    if found is None:
        raise RuntimeError("no player craft in the saved state")
    craft, body, pos = found
    ram = pcsx2_state._ram(state)
    forward = struct.unpack_from("<3f", ram, body + BODY_ROWS[2])
    start, start_forward = line_start[0], line_start[1]
    off = math.dist(pos, start)
    dot = sum(a * b for a, b in zip(forward, start_forward))
    log("%s: craft %.1f units from the line's start, heading dot %.3f" % (circuit["id"], off, dot))
    if off > START_TOLERANCE or dot < START_HEADING_DOT:
        state.unlink()
        raise RuntimeError("the race is not on %s %s: %.1f units, dot %.3f" % (circuit["track_dir"], circuit["layout"], off, dot))
    Path(str(state) + ".json").write_text(json.dumps(
        {"circuit": circuit["id"], "mode": "time_trial", "class": "venom", "team": circuit["ship"], "craft": "0x%x" % craft,
         "body": "0x%x" % body, "race_clock_address": "0x%x" % clock, "menu_entry": circuit["menu"]}) + "\n")


def poses(args, circuit, shares):
    """`{share: (position, forward, up)}` off the circuit's own line."""
    result = subprocess.run([str(args.places_bin), "--frame", str(args.image), circuit["track"], *map(str, shares)],
                            capture_output=True, text=True, check=True)
    got = {}
    for line in result.stdout.splitlines():
        parts = line.split(",")
        if len(parts) == 11:
            values = [float(c) for c in parts]
            got[values[0]] = (tuple(values[1:4]), tuple(values[5:8]), tuple(values[8:11]))
    if len(got) != len(set(shares)):
        raise RuntimeError("%s: %d poses for %d shares" % (circuit["id"], len(got), len(shares)))
    return got


def hop_shares(share):
    """The shares hopped through before a place at `share`: every `1 / HOPS_PER_LAP` of the lap short of it."""
    return [round(k / HOPS_PER_LAP, 5) for k in range(1, HOPS_PER_LAP) if k / HOPS_PER_LAP < share - 1e-3]


def hold(emu, body, pose, frames, pause=False):
    """Write `pose` into the body at rest and keep writing it for `frames` of the running VM; with `pause`, keep writing
    until the VM stands still, so no frame integrates a craft left alone."""
    position, forward, up = pose
    rows = psp.basis(forward, up)
    down = tuple(-c for c in rows[1])
    emu.pine.batch(body_writes(body, rows, position))
    start = emu.pine.read32(drive.FRAME_COUNTER)

    def step():
        at = emu.read3(body + BODY_POSITION)
        emu.pine.batch(body_writes(body, rows, psp.hold_step(at, position, down)))

    while emu.pine.read32(drive.FRAME_COUNTER) - start < frames:
        step()
    if pause:
        emu.kb.focus()
        emu.kb.tap("space", hold=0.03, after=0.0)
        deadline = time.monotonic() + 3.0
        while time.monotonic() < deadline:
            step()
        emu.pause()


#: Points on the Turbo icon's three white chevrons and in the gaps between them, within the crop `pickup_shown` takes.
CHEVRON = ((123, 51), (96, 66), (150, 66), (123, 80), (99, 90), (147, 90), (123, 100), (105, 110), (141, 110),
           (123, 122), (96, 135), (150, 135))
CHEVRON_GAPS = ((123, 68), (123, 90), (123, 110), (123, 140))


def pickup_shown(png):
    """True when the held Turbo's chevrons are drawn at the top centre of a 1820x1024 grab. The hexagon behind them is
    translucent and pulses, so its colour is no test."""
    return chevrons(subprocess.run(["magick", str(png), "-crop", "240x200+790+40", "+repage", "-depth", "8", "rgb:-"],
                                   capture_output=True, check=True).stdout)


def chevrons(raw):
    def white(point):
        at = 3 * (point[1] * 240 + point[0])
        return min(raw[at:at + 3]) > 215
    return sum(map(white, CHEVRON)) >= 10 and sum(map(white, CHEVRON_GAPS)) <= 1


def grab(emu, out, frames_lag):
    """A state saved on a paused VM, then PCSX2's GS screenshot `frames_lag` frames later (the presented picture trails
    the RAM, `docs/tools/compare-page.md`, the Zone pair)."""
    emu.pause()
    emu.save_state(out / "state-grab.p2s")
    frame0 = emu.pine.read32(drive.FRAME_COUNTER)
    if not drive.advance_frames(emu.pine, emu.kb, frames_lag - 1):
        raise RuntimeError("could not advance to the frame before the grab")
    before = drive.newest_snapshot()
    emu.kb.focus()
    emu.kb.down("F8")
    time.sleep(0.15)
    emu.kb.up("F8")
    time.sleep(0.4)
    if drive.newest_snapshot() != before:
        raise RuntimeError("the paused VM took the screenshot before a frame was presented")
    emu.kb.tap("F7", hold=0.05, after=0.3)
    deadline = time.monotonic() + 30.0
    while time.monotonic() < deadline:
        latest = drive.newest_snapshot()
        if latest and latest != before and Path(latest).stat().st_size > 0:
            drive._wait_until_written(latest)
            shutil.move(latest, out / "theirs-gs.png")
            break
        time.sleep(0.05)
    else:
        raise RuntimeError("no GS screenshot after the frame advance")
    frame1 = emu.pine.read32(drive.FRAME_COUNTER)
    if frame1 - frame0 != frames_lag:
        raise RuntimeError("the grab is %d frames after the state, wanted %d" % (frame1 - frame0, frames_lag))
    return frame0, frame1


def capture(args, emu, circuit, place, share, state, at, use_hops, grabdir):
    side = json.loads(Path(str(state) + ".json").read_text())
    body = int(side["body"], 0)
    emu.load_state(state)
    hops = []
    if share is not None:
        hops = [at[h] for h in hop_shares(share)] if use_hops else []
        for pose in hops:
            hold(emu, body, pose, HOP_FRAMES)
        hold(emu, body, at[share], PLACE_FRAMES, pause=True)
    else:
        emu.pause()
    if grabdir.exists():
        shutil.rmtree(grabdir)
    grabdir.mkdir(parents=True)
    frame0, frame1 = grab(emu, grabdir, 4)
    emu.run()
    ram = pcsx2_state._ram(grabdir / "state-grab.p2s")
    position = struct.unpack_from("<3f", ram, body + BODY_POSITION)
    velocity = struct.unpack_from("<3f", ram, body + BODY_ZEROED[0])
    speed = math.sqrt(sum(v * v for v in velocity))
    if share is not None:
        target, _, up = at[share]
        rows = psp.basis(at[share][1], up)
        delta = [a - b for a, b in zip(position, target)]
        along = sum(a * b for a, b in zip(delta, rows[1]))
        across = math.sqrt(max(0.0, sum(c * c for c in delta) - along * along))
        if across > OFF_PLACE or abs(along) > 3 * OFF_PLACE:
            raise RuntimeError("the craft is %.2f across and %.2f along the normal from its place" % (across, along))
    if speed > REST_SPEED:
        raise RuntimeError("the craft moves at %.2f units/s" % speed)
    clock = int(side["race_clock_address"], 0)
    before = pcsx2_state._ram(state)
    fresh = struct.unpack_from("<f", before, clock + HUD_SHIELD)[0]
    shield = struct.unpack_from("<f", ram, clock + HUD_SHIELD)[0]
    if fresh != 100.0 or not 50.0 <= shield <= 100.0:
        raise RuntimeError("the shield word reads %.2f in the circuit state and %.2f at the grab" % (fresh, shield))
    record = {"circuit": circuit["id"], "place": place, "shield_percent": shield, "share": share, "state": str(state), "craft": side["craft"],
              "hud_clock_s": struct.unpack_from("<f", ram, clock + HUD_PARTNER)[0],
              "race_clock_ram_s": struct.unpack_from("<f", ram, clock)[0], "race_clock_address": hex(clock),
              "frame_counter_at_state": frame0, "frame_counter_at_grab": frame1,
              "pickup_shown": pickup_shown(grabdir / "theirs-gs.png"),
              "placed": None if share is None else {"asked": list(at[share][0]), "forward": list(at[share][1]),
                                                    "up": list(at[share][2]), "held_frames": PLACE_FRAMES,
                                                    "hops": len(hops), "frames_per_hop": HOP_FRAMES,
                                                    "speed": speed}}
    (grabdir / "tour-capture.json").write_text(json.dumps(record, indent=2) + "\n")


def regrab_without_weather(args, emu, order):
    """Grab every place of `order` again with the weather written off: the grab state is loaded, the mist and the rain,
    snow and lens draws are written off, and the same state-then-screenshot grab is taken into `grabs-off`."""
    for circuit in order:
        for place, _ in tour_places.places(args.doc, circuit):
            source = args.work / "grabs" / ("%s-%s" % (circuit["id"], place))
            if not ((source / "state-grab.p2s").is_file() and (source / "tour-capture.json").is_file()):
                continue
            grabdir = args.work / "grabs-off" / source.name
            record = json.loads((source / "tour-capture.json").read_text())
            ram = pcsx2_state._ram(source / "state-grab.p2s")
            node = ps2_weather.find_node(ram)
            if node is None:
                log("%s %s: no weather node" % (circuit["id"], place))
                continue
            body = int(json.loads(Path(record["state"] + ".json").read_text())["body"], 0)
            placed = record["placed"]
            emu.load_state(source / "state-grab.p2s")
            for address, word, _ in ps2_weather.off_writes(ram, node):
                emu.pine.write32(address, word)
            if placed:
                hold(emu, body, (placed["asked"], placed["forward"], placed["up"]), placed["held_frames"], pause=True)
            else:
                time.sleep(0.5)
            if grabdir.exists():
                shutil.rmtree(grabdir)
            grabdir.mkdir(parents=True)
            frame0, frame1 = grab(emu, grabdir, 4)
            emu.run()
            after = pcsx2_state._ram(grabdir / "state-grab.p2s")
            clock = int(record["race_clock_address"], 0)
            was = struct.unpack_from("<3f", ram, body + BODY_POSITION)
            now = struct.unpack_from("<3f", after, body + BODY_POSITION)
            if math.dist(was, now) > OFF_PLACE:
                log("%s %s: the craft moved %.2f after the load" % (circuit["id"], place, math.dist(was, now)))
                continue
            record.update({"hud_clock_s": struct.unpack_from("<f", after, clock + HUD_PARTNER)[0],
                           "race_clock_ram_s": struct.unpack_from("<f", after, clock)[0],
                           "frame_counter_at_state": frame0, "frame_counter_at_grab": frame1,
                           "pickup_shown": pickup_shown(grabdir / "theirs-gs.png"), "weather": "off"})
            (grabdir / "tour-capture.json").write_text(json.dumps(record, indent=2) + "\n")
            log("%s %s: grabbed with the weather off" % (circuit["id"], place))


def build(args, circuit, place, share, state, grabdir):
    out = tour_places.pair_dir(args.staging, args.doc, circuit, place)
    if out.exists():
        shutil.rmtree(out)
    where = "start grid" if place == tour_places.GRID else "%d %% of the lap" % int(place.split("-")[1])
    ship = "Mirage (our Mantis hull)" if circuit["ship"] == "Mantis" else circuit["ship"]
    meta = {"id": "%s-tour-%s-%s" % (TITLE, circuit["id"], place), "title": "%s, %s" % (circuit["name"], where),
            "track": circuit["name"], "craft": ship,
            "state": "Time Trial, Venom, no opponents, craft at rest" + ("" if share is None else ", put on the place and held")}
    cmd = [sys.executable, str(HERE / "pcsx2-pulse-pair.py"), "--slot", str(args.slot), "--state", str(state),
           "--track", circuit["track_dir"], "--team", circuit["ship"], "--out", str(out), "--oag-game", str(args.oag_game),
           "--tour-from", str(grabdir), "--autopilot", "off", "--meta", json.dumps(meta),
           "--ram-write", "g_settings+0x46c=1:dev-unlock word, Track Select lists all 32 entries (menu state)",
           "--ram-write", "DAT_00284fe8=1:the game's own Aspect Ratio option on 16:9"]
    if circuit["layout"] == "reversed":
        cmd.append("--reversed")
    if share is not None:
        cmd += ["--ram-write", "player rigid body (basis, position, transpose, velocity, angular)=the place:held at rest"]
    if args.weather:
        cmd += ["--weather", args.weather]
    if args.weather == "off":
        cmd += ["--ram-write", "weather node mist opacity and target=0, rain, snow and lens effects draw index=9:weather off on both sides"]
    result = subprocess.run(cmd, capture_output=True, text=True, timeout=1200)
    (args.work / "logs").mkdir(parents=True, exist_ok=True)
    (args.work / "logs" / ("%s-%s.log" % (circuit["id"], place))).write_text(result.stdout + result.stderr)
    for waste in ("ours-trace.csv",):
        (out / waste).unlink(missing_ok=True)
    if result.returncode:
        raise RuntimeError("exit %d: %s" % (result.returncode, (result.stderr.strip().splitlines() or ["?"])[-1]))


def rebuild(args, order):
    """Build every pair that has a grab again, from the grab alone: no emulator. A pair being replaced moves only
    with the rest of its circuit's rebuilt and staged places."""
    for circuit in order:
        state = args.work / "states" / ("%s-%s.p2s" % (circuit["id"], circuit["ship"]))
        replacing = []
        for place, share in tour_places.places(args.doc, circuit):
            if args.places and place not in args.places:
                continue
            grabdir = args.work / ("grabs-off" if args.weather == "off" else "grabs") / ("%s-%s" % (circuit["id"], place))
            record = grabdir / "tour-capture.json"
            if not record.is_file() or not (grabdir / "state-grab.p2s").is_file():
                continue
            capture_record = json.loads(record.read_text())
            shown = share is not None and pickup_shown(grabdir / "theirs-gs.png")
            staged = tour_places.done(tour_places.pair_dir(args.staging, args.doc, circuit, place))
            pair = tour_places.pair_dir(args.tours, args.doc, circuit, place)
            if shown == capture_record["pickup_shown"] and (staged or tour_places.done(pair)) and not args.weather:
                if staged:
                    replacing.append(place)
                continue
            replacing.append(place)
            before = record.read_text()
            capture_record["pickup_shown"] = shown
            record.write_text(json.dumps(capture_record, indent=2) + "\n")
            try:
                build(args, circuit, place, share, state, grabdir)
                log("%s %s: rebuilt, pickup %s" % (circuit["id"], place, capture_record["pickup_shown"]))
            except (Exception, SystemExit) as error:  # noqa: BLE001
                record.write_text(before)
                log("%s %s: rebuild failed: %s" % (circuit["id"], place, error))
        tour_places.move(args.tours, args.staging, args.doc, circuit, replacing or None, log)


def selftest():
    assert hop_shares(1 / 6) == [round(k / HOPS_PER_LAP, 5) for k in range(1, 4)]
    assert hop_shares(0.0) == []
    pixels = bytearray(3 * 240 * 200)
    for x, y in CHEVRON:
        pixels[3 * (y * 240 + x):3 * (y * 240 + x) + 3] = b"\xff\xff\xff"
    assert chevrons(bytes(pixels))
    assert not chevrons(bytes(3 * 240 * 200)), "nothing drawn"
    assert not chevrons(b"\xff" * (3 * 240 * 200)), "a white board fills the gaps too"
    writes = body_writes(0x100000, ((1, 0, 0), (0, 1, 0), (0, 0, 1)), (1.0, 2.0, 3.0))
    assert len(writes) == 30 and writes[9] == struct.pack("<BII", 6, 0x100000 + BODY_POSITION, f32(1.0))
    tour_places.selftest_tour(TITLE, fake_tour)
    selftest_rebuild()
    print("pcsx2-tour selftest: ok")


def selftest_rebuild():
    """`--rebuild` replaces a circuit's pairs together: a build that fails leaves every old one."""
    import tempfile

    doc = tour_places.load(TITLE)
    circuit = doc["circuits"][0]
    every = [i for i, _ in tour_places.places(doc, circuit)]
    with tempfile.TemporaryDirectory(dir=oag_tmp.temp_root()) as tmp:
        tours, work, failing = Path(tmp) / "tours", Path(tmp) / "work", {every[-1]}
        for place in every:
            tour_places.fake_pair(tour_places.pair_dir(tours, doc, circuit, place), "old")
            grabdir = work / "grabs" / ("%s-%s" % (circuit["id"], place))
            grabdir.mkdir(parents=True)
            (grabdir / "tour-capture.json").write_text(json.dumps({"pickup_shown": True}))
            (grabdir / "state-grab.p2s").write_bytes(b"")

        def fake_build(args, circuit, place, share, state, grabdir):
            if place in failing:
                raise RuntimeError("stand-in: %s fails" % place)
            tour_places.fake_pair(tour_places.pair_dir(args.staging, args.doc, circuit, place), "new")

        def marks():
            return [json.loads((tour_places.pair_dir(tours, doc, circuit, p) / "pair.json").read_text())["mark"]
                    for p in every]

        argv = ["", "--slot", "0", "--rebuild", "--tours", str(tours), "--work", str(work), "--circuit", circuit["id"]]
        fakes = {"build": fake_build, "pickup_shown": lambda path: False, "log": lambda text: None}
        with mock.patch.dict(globals(), fakes), mock.patch.object(sys, "argv", argv):
            main()
            assert marks() == ["old"] * len(every), "a rebuild with a place missing moved pairs: %s" % marks()
            failing.clear()
            main()
        assert marks() == ["new"] * len(every), marks()


def fake_tour(tours, work, circuit, extra, take):
    """`main` over a stand-in PCSX2 and pair script, then `rebuild` over the grabs it left."""
    def fake_run(cmd, **kwargs):
        take(cmd[cmd.index("--out") + 1])
        return types.SimpleNamespace(returncode=0, stdout="", stderr="")

    def fake_capture(args, emu, circuit, place, share, state, at, hopped, grabdir):
        grabdir.mkdir(parents=True, exist_ok=True)

    def fake_mint(args, emu, circuit, state, at):
        state.write_text("")
        Path(str(state) + ".json").write_text("{}")

    argv = ["", "--slot", "0", "--track-select-state", "none", "--tours", str(tours), "--work", str(work),
            "--circuit", circuit]
    fakes = {"Emulator": lambda args: None, "mint": fake_mint, "capture": fake_capture, "log": lambda text: None,
             "subprocess": types.SimpleNamespace(run=fake_run),
             "poses": lambda args, c, shares: collections.defaultdict(lambda: (["0"] * 3,) * 3)}
    with mock.patch.dict(globals(), fakes), mock.patch.object(sys, "argv", argv + extra):
        main()


def main():
    if sys.argv[1:] == ["selftest"]:
        selftest()
        return
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--slot", type=int, required=True)
    ap.add_argument("--rebuild", action="store_true", help="build the pairs again from the grabs under --work")
    ap.add_argument("--serial", default="SCES-54748 (F8AE6FF2)")
    ap.add_argument("--track-select-state", type=Path, help="needed unless --rebuild")
    ap.add_argument("--work", type=Path, required=True, help="states, grabs and logs")
    ap.add_argument("--weather", choices=("off", "read"),
                    help="with --rebuild: build from the grabs with the original's mist state (`read`) or from the "
                         "weather-off grabs (`off`)")
    ap.add_argument("--regrab-without-weather", action="store_true",
                    help="load each place's grab state, write the weather off and grab it again into <work>/grabs-off")
    ap.add_argument("--circuit", action="append", help="only these circuit ids, in this order (repeatable)")
    ap.add_argument("--places", action="append", help="only these place ids (repeatable); the pair is taken again")
    ap.add_argument("--tours", type=Path, default=HERE.parent / "data" / "reference" / "compare-page" / "tours")
    ap.add_argument("--oag-game", type=Path, default=HERE.parent / "target" / "debug" / "oag-game")
    ap.add_argument("--places-bin", type=Path, default=HERE.parent / "target" / "debug" / "examples" / "circuit_places")
    ap.add_argument("--load-timeout", type=float, default=600.0)
    ap.add_argument("--attempts", type=int, default=2)
    args = ap.parse_args()
    args.doc = tour_places.load(TITLE)
    args.ships = args.doc["ships"]
    args.image = ce.MAIN / ce.platform(TITLE)["image"]
    args.work = args.work.resolve()
    args.work.mkdir(parents=True, exist_ok=True)
    args.staging = args.work / "staging"
    by_id = {c["id"]: c for c in args.doc["circuits"]}
    order = [by_id[i] for i in args.circuit] if args.circuit else args.doc["circuits"]
    if args.rebuild:
        rebuild(args, order)
        return
    if args.regrab_without_weather:
        regrab_without_weather(args, Emulator(args), order)
        return
    if not args.track_select_state:
        ap.error("--track-select-state is needed to capture")
    emu = Emulator(args)
    for circuit in order:
        todo = tour_places.todo(args.tours, args.staging, args.doc, circuit, args.places)
        if args.places:
            tour_places.unstage(args.staging, args.doc, circuit, todo)
        if not todo:
            tour_places.move(args.tours, args.staging, args.doc, circuit, args.places, log)
            continue
        shares = [s for _, s in todo if s is not None]
        wanted = sorted({0.0, *shares, *(h for s in shares for h in hop_shares(s))})
        at = poses(args, circuit, wanted)
        state = args.work / "states" / ("%s-%s.p2s" % (circuit["id"], circuit["ship"]))
        state.parent.mkdir(parents=True, exist_ok=True)
        started = time.monotonic()
        for attempt in range(args.attempts):
            if state.is_file() and Path(str(state) + ".json").is_file():
                break
            try:
                mint(args, emu, circuit, state, at[0.0])
            except (Exception, SystemExit) as error:  # noqa: BLE001 - one circuit must not end the batch
                log("%s: mint attempt %d failed: %s" % (circuit["id"], attempt + 1, error))
        if not Path(str(state) + ".json").is_file():
            continue
        log("%s: state ready after %.0f s" % (circuit["id"], time.monotonic() - started))
        for place, share in todo:
            for attempt in range(args.attempts):
                started = time.monotonic()
                grabdir = args.work / "grabs" / ("%s-%s" % (circuit["id"], place))
                try:
                    # hops first: one long jump can be thrown back by the game's track tracking
                    capture(args, emu, circuit, place, share, state, at, attempt % 2 == 0, grabdir)
                    taken = time.monotonic() - started
                    build(args, circuit, place, share, state, grabdir)
                    log("%s %s: ok, %.0f s capture, %.0f s in all" % (circuit["id"], place, taken, time.monotonic() - started))
                    break
                except (Exception, SystemExit) as error:  # noqa: BLE001
                    log("%s %s: attempt %d failed after %.0f s: %s" % (
                        circuit["id"], place, attempt + 1, time.monotonic() - started, error))
        tour_places.move(args.tours, args.staging, args.doc, circuit, args.places, log)


if __name__ == "__main__":
    main()
