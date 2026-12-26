#!/usr/bin/env python3
"""One original-vs-ours pair of Wipeout Pulse (PS2) from a savestate, environment-checked.

    source <scratch>/ps2/env.sh      # OAG_PCSX2_DISPLAY, OAG_PCSX2_DATA, private XDG_*, OAG_COMPARE_PLATFORM=pulse-ps2
    uv run --with python-xlib python3 scripts/pcsx2-pulse-pair.py \\
        --slot 28098 --state data/saves/pulse-ps2/<point>.p2s --track 03_Track --out <dir> [--allow-own-camera]

Needs a booted PCSX2 on the private data directory started with `OAG_COMPARE_PLATFORM=pulse-ps2` (so its ini
carries the profile's upscale and screenshot size, `pcsx2-drive.py boot`). Loads the state, takes PCSX2's own
GS screenshot while the VM stands still on the state's frame, and resizes it ONCE (Lanczos) to the profile's
output size; ours is rendered natively at that size. The ship pose, the race clock and the camera node are
read out of the state file's own EE RAM (`pcsx2_state.py`), so what is compared is the state's frame, not
the frame some ticks later. Ours is run a second time with `--trace-out` to MEASURE its pose at the rendered
tick. The camera is the original's own: its eye, orientation and vertical field are read out of the state's EE RAM
(`pcsx2_state.camera`, the object `Camera_SubmitScene` runs on) and fed to ours (`cam_*` columns of the pose row,
`--camera-fov`), as the PSP and HD pairs do. The state must have the game's own `Aspect Ratio` option on `16:9`
(`DAT_00284fe8` = 1, `docs/ghidra/functions/ps2-pulse-eu/camera.md`): a pair whose state is on `4:3` is refused,
because the profile is the PS2's widescreen and the projection aspect is read back and checked.
"""

import argparse
import json
import math
import os
import shutil
import struct
import subprocess
import sys
import time
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
import compare_env as ce  # noqa: E402
import compare_provenance as cp  # noqa: E402

#: Our race's tick at which the race clock leaves 0: `oag_race::COUNTDOWN_TICKS`, read from ours by `compare_env.go_tick` (one
#: length for every title today; it was a hard-coded 276 here until 2026-10-21, 4 ticks late).
GO_TICK = ce.go_tick()
import pcsx2_pine  # noqa: E402
import pcsx2_state
import ps2_weather  # noqa: E402

#: EE address of the race clock in the Moa Therma White state (f32 seconds; it is not the same in every boot,
#: `pcsx2_state.race_clock_address` finds it): 23.39 at a state whose HUD read 0:23.2 and 26.97 after about
#: 3.6 s more of emulation (two states, 2026-10-20). The HUD runs about 0.2 s behind it, so the check is loose.
CLOCK_ADDRESS = 0x70EE9C
CLOCK_TOLERANCE_S = 0.1
#: The HUD's lap clock reads the RAM float (EE `0x70EE9C`) LESS a constant: that float runs from the start of the countdown,
#: the HUD clock from GO. Measured 2026-10-21 on three grabs of one state, each bracketed by clock reads (the HUD digit read off
#: the frame, the bracket the RAM clock at the key press and at the file's appearance): HUD 0:20.9 in 25.10..25.77, 0:22.2 in
#: 26.24..27.89 and 0:21.6 in 25.73..25.89, so the offset lies in 4.2..4.87, 4.04..5.69 and 4.13..4.29 s: **4.2 to 4.29, taken
#: as 4.25 s (255 ticks)**. That is not our countdown (272 ticks, 4.53 s, measured on Pulse PSP); the PS2's own is unmeasured
#: beyond this. The 0.19 s this replaces was read off a state where the two clocks were not compared at one instant.
CLOCK_HUD_OFFSET_S = 4.25
#: How far a flying craft's cached basis may trail its body's (`pcsx2_state.crafts`): 0.0135 at zone 5 on Talon's Junction White, 10x the resting bound.
ZONE_CACHE_TOLERANCE = 0.05
#: Frames run after the `Aspect Ratio` write before a paused grab: the picture was still in the 4:3 projection five frames after it
#: and in the 16:9 one from the sixth.
ZONE_SETTLE_FRAMES = 30
#: Frames the presented picture trails the RAM: the state the pose is read from is saved this many before the grab
#: (docs/tools/compare-page.md, the Zone pair).
ZONE_PRESENTED_LAG = 4
#: The game's `Aspect Ratio` option, 1 = 16:9 (`docs/ghidra/functions/ps2-pulse-eu/camera.md`).
WIDESCREEN_OPTION = 0x00284FE8


def run(cmd, **kw):
    print("+", " ".join(str(c) for c in cmd), file=sys.stderr)
    return subprocess.run([str(c) for c in cmd], check=True, **kw)


def load_drive():
    import importlib.util
    spec = importlib.util.spec_from_file_location("pcsx2_drive", HERE / "pcsx2-drive.py")
    drive = importlib.util.module_from_spec(spec)
    sys.path.insert(0, str(HERE))
    spec.loader.exec_module(drive)
    return drive


def resume(slot):
    """Run the VM: a previous trace or state save leaves it paused, and the GS screenshot hotkey does nothing
    on a paused one (`screenshot FAILED`). The load that follows leaves the VM standing on the state's frame."""
    drive = load_drive()
    pine = drive.Pine(slot=slot)
    drive.set_paused(pine, drive.Keyboard(), False)


def grab_with_clock(slot, dest, clock_address, timeout=30.0):
    """PCSX2's own GS screenshot (the F8 hotkey, as `pcsx2-drive.py shot`) taken in this process, with the race clock
    read over PINE every few milliseconds from the key press until the file appears. Returns `(first, last)`, the clock
    at the key press and at the first look that saw the file: the screenshot is of a frame presented between the two,
    a bracket of a few tenths of a second of emulated time where a clock read before and after a separate `shot`
    process (a `uv run` start-up of seconds, the VM running at a third of real time throughout) spanned one to three."""
    drive = load_drive()
    kb, pine = drive.Keyboard(), drive.Pine(slot=slot)

    def clock():
        return struct.unpack("<f", struct.pack("<I", pine.read32(clock_address)))[0]

    before = drive.newest_snapshot()
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        kb.focus()
        first = clock()
        kb.down("F8")
        last = first
        t_down = time.monotonic()
        released = False
        while time.monotonic() - t_down < 4.0:
            if not released and time.monotonic() - t_down > 0.12:
                kb.up("F8")
                released = True
            last = clock()
            latest = drive.newest_snapshot()
            if latest and latest != before and os.path.getsize(latest) > 0:
                drive._wait_until_written(latest)
                shutil.move(latest, dest)
                return first, last
            time.sleep(0.01)
        if not released:
            kb.up("F8")
    sys.exit("no GS screenshot within %.0f s" % timeout)


def wait_state_written(path, timeout=60.0):
    """A state PINE is writing: it appears, grows, and is a readable zip holding the EE RAM when it is whole."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        time.sleep(0.5)
        try:
            if path.exists() and "eeMemory.bin" in zipfile.ZipFile(path).namelist():
                return
        except (zipfile.BadZipFile, OSError):
            pass
    sys.exit("savestate %s never became a complete zip" % path)


def zone_capture(args, pair, out):
    """A Zone frame, phase 1. A Zone craft is at speed, so a grab of a VM that runs on (the race pair's) would put the picture and the
    state's pose several units apart. Here the VM is paused on the loaded frame, a state is saved, and `ZONE_PRESENTED_LAG` frames
    later the GS screenshot is requested (F8, which a paused VM holds until it presents) with one frame advanced (F7): the file shows
    the saved state's frame, the presented picture trailing the RAM."""
    drive = load_drive()
    serial = args.serial
    states = Path(drive.STATE_DIR)
    states.mkdir(parents=True, exist_ok=True)
    shutil.copy(args.state, states / ("%s.01.p2s" % serial))
    pine, kb = drive.Pine(slot=args.slot), drive.Keyboard()
    if not drive.set_paused(pine, kb, False):
        sys.exit("could not run the VM before the load")
    pine.loadstate(1)
    time.sleep(0.4)
    if not drive.set_paused(pine, kb, True):
        sys.exit("could not pause the VM on the loaded frame")
    # The game's own `Aspect Ratio` option (`DAT_00284fe8`, camera.md) is 4:3 on a card that never set it. The presented picture trails the
    # write by some frames (docs/tools/compare-page.md), so run well past that before the grab.
    pine.write32(WIDESCREEN_OPTION, 1)
    if not drive.advance_frames(pine, kb, ZONE_SETTLE_FRAMES):
        sys.exit("could not advance the frames after the Aspect Ratio write")
    # the presented picture trails the RAM, so the state the pose and camera are read from is saved that many frames before the grab
    src = states / ("%s.02.p2s" % serial)
    src.unlink(missing_ok=True)
    pine.savestate(2)
    wait_state_written(src)
    shutil.copy(src, out / "state-grab.p2s")
    frame0 = pine.read32(drive.FRAME_COUNTER)
    if not drive.advance_frames(pine, kb, ZONE_PRESENTED_LAG - 1):
        sys.exit("could not advance from the saved state to the frame before the grab")
    before = drive.newest_snapshot()
    kb.focus()
    kb.down("F8")
    time.sleep(0.15)
    kb.up("F8")
    time.sleep(0.4)
    pair.check("the paused VM holds the screenshot request until a frame is presented", drive.newest_snapshot() == before,
               "no file after F8 on a paused VM")
    kb.tap("F7", hold=0.05, after=0.3)
    raw = out / "theirs-gs.png"
    deadline = time.monotonic() + 15.0
    while time.monotonic() < deadline:
        latest = drive.newest_snapshot()
        if latest and latest != before and os.path.getsize(latest) > 0:
            drive._wait_until_written(latest)
            shutil.move(latest, raw)
            break
        time.sleep(0.05)
    else:
        sys.exit("no GS screenshot after the frame advance")
    frame1 = pine.read32(drive.FRAME_COUNTER)
    pair.check("the grab is %d frames after the saved state" % ZONE_PRESENTED_LAG, frame1 - frame0 == ZONE_PRESENTED_LAG,
               "frame counter %d -> %d" % (frame0, frame1))
    (out / "zone-capture.json").write_text(json.dumps({
        "state": str(args.state), "frame_counter_at_state": frame0, "frame_counter_at_grab": frame1,
        "gs_screenshot_size": ce.image_size(raw), "serial": serial}, indent=2) + "\n")
    print("wrote %s and %s: read the zone, score, speed and shield off the HUD, then run with --zone" % (raw, out / "state-grab.p2s"))
    print("capture checks: %s" % ("ok" if not pair.failed() else "MISMATCH " + "; ".join(c["name"] for c in pair.failed())))


def captured_build(args, pair, plat, out, image):
    """A moving frame, phase 2 (`--zone` or `--race-hud`): ours at tick 0 on the grabbed frame's pose and camera, with the HUD's
    readouts written into the race (`--hud-state`) as read off the original's frame."""
    race = args.race_hud is not None
    src = (args.zone_from or out).resolve()
    state = src / "state-grab.p2s"
    raw = src / "theirs-gs.png"
    if not state.exists() or not raw.exists():
        sys.exit("--zone and --race-hud need the --zone-capture output (state-grab.p2s, theirs-gs.png) in %s" % src)
    if src != out:
        for name in ("state-grab.p2s", "theirs-gs.png", "zone-capture.json"):
            shutil.copy(src / name, out / name)
    shown = [float(x) for x in (args.race_hud or args.zone).split(",")]
    if race:
        place, lap, lap_s, kmh, shield = int(shown[0]), int(shown[1]), shown[2], shown[3], shown[4]
        mode, slot = "single_race", "read off the HUD"
        hud_rec = {"place": place, "lap": lap, "lap_s": lap_s, "kmh": kmh, "shield_percent": shield}
    else:
        zone, score = int(shown[0]), int(shown[1])
        kmh = shown[2] if len(shown) > 2 else 0.0
        shield = shown[3] if len(shown) > 3 else 100.0
        mode, slot = "zone", "1 of 1 (Zone has no opponents)"
        hud_rec = {"zone": zone, "score": score, "kmh": kmh, "shield_percent": shield}
    capture = json.loads((src / "zone-capture.json").read_text())
    pair.rec["original"]["state"] = {"file": str(args.state), "mode": mode, "player_slot": slot,
                                     "class": "venom (assumed)" if race else "read off the HUD",
                                     "grab_state": "state-grab.p2s (saved with the VM paused, before the screenshot's frame by the presented lag)"}
    pair.rec["original"]["capture"] = capture
    pair.rec["original"]["hud"] = dict(hud_rec, source="read off the original's frame by eye")
    found = pcsx2_state.player_craft(state, cache_tolerance=ZONE_CACHE_TOLERANCE)
    if found is None:
        pair.check("player craft", False, "no craft with a camera rig in %s" % state)
        pair.finish()
    craft, body, pos = found
    pair.rec["original"]["gs_screenshot_size"] = ce.image_size(raw)
    w, h = plat["output"]
    gs_aspect = pair.rec["original"]["gs_screenshot_size"]
    pair.check("GS screenshot aspect equals the output aspect", abs(gs_aspect[0] / gs_aspect[1] - w / h) < 0.01,
               "%dx%d against %dx%d" % (gs_aspect[0], gs_aspect[1], w, h))
    ram = zipfile.ZipFile(state).read("eeMemory.bin")
    vec = lambda a: struct.unpack_from("<3f", ram, a)
    right, up, fwd = vec(body), vec(body + 0x10), vec(body + 0x20)
    cam = pcsx2_state.camera(state, pos)
    if cam is None:
        pair.check("camera", False, "no camera object (fov, perspective and world matrix agreeing, within 25 units of the craft) in the state")
        pair.finish()
    pair.rec["original"]["camera"] = {k: (list(v) if isinstance(v, tuple) else v) for k, v in cam.items()}
    pair.rec["original"]["camera"]["source"] = "grab state EE RAM, camera object at %#x" % cam["address"]
    wide = ce.PS2_WIDE_PROJECTION
    pair.check("the state's game option is Aspect Ratio 16:9 (projection aspect 10/7 * 4/3)", abs(cam["aspect"] - wide) < 0.01,
               "projection aspect %.4f, the 4:3 option reads %.4f, 16:9 reads %.4f" % (cam["aspect"], 10 / 7, wide))
    if pair.failed():
        pair.finish()
    ce.ps2_race_picture(raw, out / "theirs.png", cam["aspect"], (w, h), pair.rec)
    pair.check_size("original", out / "theirs.png")
    row = {"dt": 0.02, "grounded": 1, "speed": 0.0}
    for name, v in (("right", right), ("up", up), ("fwd", fwd), ("pos", pos)):
        for a, x in zip("xyz", v):
            row["%s_%s" % (name, a)] = x
    axes = (cam["right"], cam["up"], cam["back"])
    for r, name in enumerate(("right", "up", "fwd")):
        for c, a in enumerate("xyz"):
            row["cam_%s_%s" % (name, a)] = axes[c][r]
    for i, a in enumerate("xyz"):
        row["cam_pos_" + a] = cam["eye"][i]
    to_craft = [p - e for p, e in zip(pos, cam["eye"])]
    look = [-x for x in cam["back"]]
    cosine = sum(a * b for a, b in zip(to_craft, look)) / math.hypot(*to_craft)
    pair.check("the camera's look direction (minus its backward axis) points at the craft", cosine > 0.97,
               "cosine %.4f, eye %.2f units from the craft" % (cosine, math.hypot(*to_craft)))
    csv = out / "state-row.csv"
    ce.write_trace_row(csv, row)
    theirs = {"pos": list(pos), "fwd": list(fwd), "vel": [0, 0, 0]}
    pair.rec["original"]["craft"] = hex(craft)
    cp.build(pair, args, "scenery" if race else "zone", "savestate_restore", str(args.state),
             {"value": ZONE_PRESENTED_LAG, "unit": "frames", "basis": "measured",
              "what": "the state is saved that many frames before the screenshot's frame, since the picture trails the RAM "
                      "(docs/tools/compare-page.md, the Zone pair)"})
    pair.caveat("the original's frame is PCSX2's GS screenshot of one paused, frame-advanced frame and its pose and camera come from a state "
                "saved %d frames before it. The craft is at speed, so ours (a posed capture runs no tick) has no velocity: its exhaust "
                "and trail are not the original's" % ZONE_PRESENTED_LAG)
    scratch = Path(os.environ["XDG_CONFIG_HOME"]).parent
    ce.write_ours_settings(plat, scratch)
    flags = ce.ours_flags(plat) + ["--mode", mode, "--class", "venom" if race else args.zone_class]
    world = pcsx2_state.world_clock(state)
    pair.check("the world meshes' animation clock (g_ingame + 0x40) was read", world is not None, "%s" % (world,))
    if world is not None:
        pair.rec["original"]["world_clock_s"] = world
        pair.rec["ours"]["world_clock_offset_s"] = world
        flags += ["--world-clock-offset", "%.3f" % world]
    team = args.team or "Assegai"
    flags += ["--team", team]
    entry = "Data\\Environments\\%s\\track%s.vex" % (args.track, "_reversed" if args.reversed else "")
    if race:
        hud = "%d,%d,%.2f,%.2f,%.1f,%.2f" % (place, lap, lap_s, lap_s, kmh, shield)
        flags += ["--pose-boost", "10", "--pose-intensity", "1.0", "--pose-speed", "%.2f" % (kmh / 3.6)]
        pair.caveat("the opponents are not placed (none is in view on the original's frame), and the music marquee is not matched")
    else:
        hud = "1,1,0,0,%.1f,%.2f,0,%d,%d,%.2f" % (kmh, shield, zone, score, args.zone_seconds)
    flags = ce.ps2_refresh_flags(pair.rec, flags)
    base = [args.oag_game, image, "--race", "--track", entry, "--pose-from", csv, "--pose-tick", 0, "--camera-fov", "%.4f" % cam["fov_deg"],
            "--hud-state", hud] + flags
    if args.zone_stage is not None and not race:
        base += ["--zone-stage", args.zone_stage]
    pair.rec["ours"].update({"mode": mode, "class": "venom" if race else args.zone_class, "team": team, "layout": "reversed" if args.reversed else "forward",
                             "ticks": 0, "flags": [str(c) for c in base[2:]] + ["--ticks", 0],
                             "camera": "the original's own eye, orientation and field (grab state RAM)"})
    run(base + ["--ticks", 0, "--screenshot", out / "ours.png"], stdout=subprocess.DEVNULL)
    ours_csv = out / "ours-trace.csv"
    run(base + ["--ticks", 1, "--trace-out", ours_csv], stdout=subprocess.DEVNULL)
    got, bad = ce.read_back(plat, scratch)
    pair.rec["ours"]["settings_readback"] = got
    for b in bad:
        pair.check("ours settings", False, b)
    pair.check("ours settings read back", not bad, "%d keys equal the profile" % (len(got) - len(bad)))
    pair.check_pose(theirs, ce.pose_of(ce.csv_row(ours_csv, 0)))
    pair.check_size("ours", out / "ours.png")
    run(["magick", "montage", out / "theirs.png", out / "ours.png", "-tile", "2x1", "-geometry", "+2+2", out / "side.png"])
    if args.meta:
        pair.rec["meta"] = json.loads(args.meta)
    ce.ps2_widened_note(pair.rec)
    pair.finish()
    print("wrote", out / "side.png")


def tour_build(args, pair, plat, out, image):
    """A tour place (`pcsx2-tour.py`), craft at rest in Time Trial: ours at the HUD clock of the grabbed state, on its pose
    and camera, held there, with the original's readouts (lap 1, its shield, speed 0, the Turbo when its icon is up)."""
    src = args.tour_from.resolve()
    state, raw = src / "state-grab.p2s", src / "theirs-gs.png"
    capture = json.loads((src / "tour-capture.json").read_text())
    shutil.copy(raw, out / "theirs-gs.png")
    pair.rec["original"]["state"] = {"file": str(args.state), "sidecar_circuit": capture["circuit"], "mode": "time_trial",
                                     "player_slot": "1 of 1 (Time Trial)", "class": "venom",
                                     "grab_state": "saved with the VM paused, before the screenshot's frame by the presented lag"}
    pair.rec["original"]["capture"] = capture
    found = pcsx2_state.player_craft(state)
    if found is None:
        pair.check("player craft", False, "no craft with a camera rig in the grab state")
        pair.finish()
    craft, body, pos = found
    pair.check("the craft in the grab state is the circuit state's", hex(craft) == capture["craft"],
               "%#x against %s" % (craft, capture["craft"]))
    pair.rec["original"]["gs_screenshot_size"] = ce.image_size(raw)
    w, h = plat["output"]
    size = pair.rec["original"]["gs_screenshot_size"]
    pair.check("GS screenshot aspect equals the output aspect", abs(size[0] / size[1] - w / h) < 0.01,
               "%dx%d against %dx%d" % (size[0], size[1], w, h))
    ram = zipfile.ZipFile(state).read("eeMemory.bin")
    vec = lambda a: struct.unpack_from("<3f", ram, a)
    right, up, fwd = vec(body), vec(body + 0x10), vec(body + 0x20)
    cam = pcsx2_state.camera(state, pos)
    if cam is None:
        pair.check("camera", False, "no camera object near the craft in the grab state")
        pair.finish()
    pair.rec["original"]["camera"] = {k: (list(v) if isinstance(v, tuple) else v) for k, v in cam.items()}
    pair.rec["original"]["camera"]["source"] = "grab state EE RAM, camera object at %#x" % cam["address"]
    wide = ce.PS2_WIDE_PROJECTION
    pair.check("the state's game option is Aspect Ratio 16:9 (projection aspect 10/7 * 4/3)", abs(cam["aspect"] - wide) < 0.01,
               "projection aspect %.4f, 16:9 reads %.4f" % (cam["aspect"], wide))
    if pair.failed():
        pair.finish()
    ce.ps2_race_picture(out / "theirs-gs.png", out / "theirs.png", cam["aspect"], (w, h), pair.rec)
    pair.check_size("original", out / "theirs.png")
    row = {"dt": 0.02, "grounded": 1, "speed": 0.0}
    for name, v in (("right", right), ("up", up), ("fwd", fwd), ("pos", pos)):
        for a, x in zip("xyz", v):
            row["%s_%s" % (name, a)] = x
    axes = (cam["right"], cam["up"], cam["back"])
    for r, name in enumerate(("right", "up", "fwd")):
        for c, a in enumerate("xyz"):
            row["cam_%s_%s" % (name, a)] = axes[c][r]
    for i, a in enumerate("xyz"):
        row["cam_pos_" + a] = cam["eye"][i]
    to_craft = [p - e for p, e in zip(pos, cam["eye"])]
    cosine = sum(a * -b for a, b in zip(to_craft, cam["back"])) / math.hypot(*to_craft)
    pair.check("the camera's look direction points at the craft", cosine > 0.9,
               "cosine %.4f, eye %.2f units from the craft" % (cosine, math.hypot(*to_craft)))
    csv = out / "state-row.csv"
    ce.write_trace_row(csv, row)
    theirs = {"pos": list(pos), "fwd": list(fwd), "vel": [0, 0, 0]}
    pair.rec["original"]["craft"] = hex(craft)
    pair.rec["original"]["placed"] = capture["placed"]
    # the picture is older than the grabbed state by the presented lag, in 50 Hz frames
    lag_s = ZONE_PRESENTED_LAG / 50.0
    hud = capture["hud_clock_s"] - lag_s
    ticks = GO_TICK + round(hud * 60)
    pair.rec["original"]["presented_lag_s"] = lag_s
    pair.rec["original"]["race_clock_s"] = capture["race_clock_ram_s"] - lag_s
    pair.rec["ours"].update({"ticks": ticks, "race_clock_s": (ticks - GO_TICK) / 60})
    pair.check("race clock phase", abs((ticks - GO_TICK) / 60 - hud) <= CLOCK_TOLERANCE_S,
               "original HUD %.2f s, ours %.2f s (ticks %d)" % (hud, (ticks - GO_TICK) / 60, ticks))
    cp.build(pair, args, "scenery", "savestate_restore", str(args.state),
             {"value": ZONE_PRESENTED_LAG, "unit": "frames", "basis": "measured",
              "what": "the state is saved that many frames before the screenshot's frame; the craft rests"})
    scratch = Path(os.environ["XDG_CONFIG_HOME"]).parent
    ce.write_ours_settings(plat, scratch)
    flags = ce.ours_flags(plat) + ["--mode", "time_trial", "--class", "venom", "--team", args.team]
    world = pcsx2_state.world_clock(state)
    pair.check("the world meshes' animation clock (g_ingame + 0x40) was read", world is not None, "%s" % (world,))
    if world is not None:
        offset = pcsx2_state.ours_world_clock_offset(world - lag_s, 0.0, 0.0, ticks)
        pair.rec["original"]["world_clock_s"] = world
        pair.rec["ours"]["world_clock_offset_s"] = offset
        flags += ["--world-clock-offset", "%.3f" % offset]
    flags += ["--hud-state", "1,1,%.4f,%.4f,0.0000,%.4f,0.0000" % (hud, hud, capture["shield_percent"])]
    if capture["pickup_shown"]:
        flags += ["--hud-pickup", "Turbo"]
    flags = ce.ps2_refresh_flags(pair.rec, flags)
    entry = "Data\\Environments\\%s\\track%s.vex" % (args.track, "_reversed" if args.reversed else "")
    base = [args.oag_game, image, "--race", "--track", entry, "--pose-from", csv, "--pose-tick", 0,
            "--camera-fov", "%.4f" % cam["fov_deg"], "--pose-hold"] + flags
    weather_flags = ps2_weather.apply(ram, args.weather, pair) if args.weather else []
    pair.rec["ours"].update({"mode": "time_trial", "class": "venom", "team": args.team,
                             "layout": "reversed" if args.reversed else "forward",
                             "flags": [str(c) for c in base[2:]] + ["--ticks", ticks] + weather_flags,
                             "camera": "the original's own eye, orientation and field (grab state RAM)"})
    run(base + ["--ticks", ticks] + weather_flags + ["--screenshot", out / "ours.png"], stdout=subprocess.DEVNULL)
    ours_csv = out / "ours-trace.csv"
    run(base + ["--ticks", ticks, "--trace-out", ours_csv], stdout=subprocess.DEVNULL)
    got, bad = ce.read_back(plat, scratch)
    pair.rec["ours"]["settings_readback"] = got
    for b in bad:
        pair.check("ours settings", False, b)
    pair.check("ours settings read back", not bad, "%d keys equal the profile" % (len(got) - len(bad)))
    pair.check_pose(theirs, ce.pose_of(ce.csv_row(ours_csv, ticks)))
    pair.check_size("ours", out / "ours.png")
    run(["magick", "montage", out / "theirs.png", out / "ours.png", "-tile", "2x1", "-geometry", "+2+2", out / "side.png"])
    if args.meta:
        pair.rec["meta"] = json.loads(args.meta)
    ce.ps2_widened_note(pair.rec)
    pair.finish()
    print("wrote", out / "side.png")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--slot", type=int, required=True, help="the instance's PINE slot")
    ap.add_argument("--state", type=Path, required=True)
    ap.add_argument("--track", required=True, help="circuit directory, e.g. 03_Track")
    ap.add_argument("--reversed", action="store_true")
    ap.add_argument("--team")
    ap.add_argument("--weather", choices=("off", "read"),
                    help="with --tour-from, on a circuit with weather: `read` hands ours the grab state's mist and a dry "
                         "lens; `off` takes a grab made with the weather written off and renders ours with --weather-off "
                         "(docs/tools/compare-page.md, \"Weather in a pair\")")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--platform", default="pulse-ps2")
    ap.add_argument("--oag-game", default=str(ROOT / "target/debug/oag-game"))
    ap.add_argument("--serial", default="SCES-54748 (F8AE6FF2)",
                    help="the state file name's game part in PCSX2's sstates directory")
    ap.add_argument("--layout-tolerance-deg", type=float, default=5.0,
                    help="how far the state's heading may be from the layout file's own start (the player sits in grid slot 8 "
                         "and a grid that bends puts slot 8 off the first slot's heading); the other layout must still be worse")
    ap.add_argument("--meta", default="")
    ap.add_argument("--zone-capture", action="store_true",
                    help="a Zone frame, phase 1: load --state, pause on the loaded frame, save a state, take PCSX2's GS screenshot a few "
                         "paused frames later (F8 then one frame advance) and stop. Read the HUD off theirs-gs.png")
    ap.add_argument("--zone", metavar="ZONE,SCORE[,KMH[,SHIELD_PCT]]",
                    help="a Zone frame, phase 2: ours at tick 0 on the grabbed frame's pose and camera with the HUD's zone, score, speed "
                         "and shield as read off the original's frame by eye (Pulse PS2's Zone counters are not located in RAM). "
                         "Needs --zone-from DIR, the --zone-capture output directory (default: --out)")
    ap.add_argument("--race-hud", metavar="PLACE,LAP,LAP_S,KMH,SHIELD_PCT",
                    help="a moving race frame, phase 2: --zone-capture grabbed it (any mode), ours is posed on it with these HUD readouts")
    ap.add_argument("--zone-from", type=Path, help="with --zone or --race-hud: the directory --zone-capture wrote (default --out)")
    ap.add_argument("--zone-class", default="venom", help="with --zone: the `--class` ours is run with (the Zone HUD's class name is the zone's)")
    ap.add_argument("--zone-seconds", type=float, default=0.0, help="with --zone: seconds into the zone for ours' Zone clock (not readable off the frame)")
    ap.add_argument("--zone-stage", type=int, help="with --zone: pin ours' Zone colour grade to this stage (default: the engine's own for the zone)")
    ap.add_argument("--tour-from", type=Path, help="a tour place: the directory pcsx2-tour.py grabbed (state-grab.p2s, "
                                                   "theirs-gs.png, tour-capture.json)")
    cp.add_arguments(ap)
    args = ap.parse_args()
    data = os.environ.get("OAG_PCSX2_DATA")
    if not data or "OAG_PCSX2_DISPLAY" not in os.environ:
        sys.exit("source the lane's own env: OAG_PCSX2_DATA and OAG_PCSX2_DISPLAY must be set")
    if os.environ.get("OAG_COMPARE_PLATFORM") != args.platform:
        sys.exit("start PCSX2 with OAG_COMPARE_PLATFORM=%s so its ini carries the profile's settings" % args.platform)
    if not os.environ.get("XDG_CONFIG_HOME", "").startswith(str(ce.MAIN / "data" / "scratch")):
        sys.exit("XDG_CONFIG_HOME must be under data/scratch/<lane>/ (oag-game writes its profile there)")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    pair = ce.Pair(args.platform, out)
    plat = pair.plat
    image = ce.MAIN / plat["image"]
    emu = plat["emulator"]
    ini = Path(data) / "PCSX2" / "inis" / "PCSX2.ini"
    text = ini.read_text()
    for key, want in (("upscale_multiplier", emu["upscale_multiplier"]), ("ScreenshotSize", emu["screenshot_size"]),
                      ("AspectRatio", emu.get("aspect_ratio", "Stretch"))):
        line = next((ln for ln in text.splitlines() if ln.startswith(key)), "")
        got = line.split("=")[-1].strip()
        pair.check("PCSX2 %s" % key, got == str(want), "ini says %r, profile %r" % (got, want))
    pair.rec["original"]["emulator"] = dict(emu)
    pair.rec["ours"]["binary"] = ce.binary_record(args.oag_game)
    sidecar = pcsx2_state.read_sidecar(args.state) or {}
    pair.rec["original"]["state"] = {"file": str(args.state), "sidecar_circuit": sidecar.get("circuit"),
                                     "mode": "single_race", "player_slot": "8 of 8 (sidecar)", "class": "venom (assumed)"}

    if args.tour_from:
        tour_build(args, pair, plat, out, image)
        return
    if args.zone_capture:
        zone_capture(args, pair, out)
        return
    if args.zone or args.race_hud:
        captured_build(args, pair, plat, out, image)
        return
    found = pcsx2_state.player_craft(args.state)
    if found is None:
        pair.check("player craft", False, "no craft with a camera rig in %s" % args.state)
        pair.finish()
    craft, body, pos = found
    # the race clock's address moves with the heap layout of each boot (`pcsx2_state.race_clock_address`)
    clock_address = pcsx2_state.sidecar_race_clock(args.state, craft)
    if clock_address is None:
        pair.check("race clock located", False, "neither the sidecar's address nor a single word 3.9 to 4.45 s above its HUD partner below craft %#x" % craft)
        pair.finish()
    pair.rec["original"]["race_clock_address"] = hex(clock_address)

    states = Path(data) / "PCSX2" / "sstates"
    states.mkdir(parents=True, exist_ok=True)
    shutil.copy(args.state, states / ("%s.01.p2s" % args.serial))
    uv = ["uv", "run", "--with", "python-xlib", "python3"]
    drive = uv + [HERE / "pcsx2-drive.py", "--slot", args.slot]
    resume(args.slot)
    run(drive + ["state", "load", "1"])
    time.sleep(1.5)
    # The VM runs after the load (about a third of real time under Xvfb), so the grab is a few tenths of a second
    # past the state's frame: read the clock before and after it, and let ours run to what the picture shows.
    pine = pcsx2_pine.Pine(slot=args.slot)
    raw = out / "theirs-gs.png"
    live_before, live_after = grab_with_clock(args.slot, raw, clock_address)
    pair.rec["original"]["gs_screenshot_size"] = ce.image_size(raw)
    w, h = plat["output"]
    gs_aspect = pair.rec["original"]["gs_screenshot_size"]
    pair.check("GS screenshot aspect equals the output aspect", abs(gs_aspect[0] / gs_aspect[1] - w / h) < 0.01,
               "%dx%d against %dx%d" % (gs_aspect[0], gs_aspect[1], w, h))

    ram = zipfile.ZipFile(args.state).read("eeMemory.bin")
    vec = lambda a: struct.unpack_from("<3f", ram, a)
    right, up, fwd = vec(body), vec(body + 0x10), vec(body + 0x20)
    cam = pcsx2_state.camera(args.state, pos)
    if cam is None:
        pair.check("camera", False, "no camera object (fov, perspective and world matrix agreeing, within 25 units of the craft) in the state")
        pair.finish()
    pair.rec["original"]["camera"] = {k: (list(v) if isinstance(v, tuple) else v) for k, v in cam.items()}
    pair.rec["original"]["camera"]["source"] = "state EE RAM, camera object at %#x" % cam["address"]
    wide = ce.PS2_WIDE_PROJECTION
    pair.check("the state's game option is Aspect Ratio 16:9 (projection aspect 10/7 * 4/3)", abs(cam["aspect"] - wide) < 0.01,
               "projection aspect %.4f, the 4:3 option reads %.4f, 16:9 reads %.4f" % (cam["aspect"], 10 / 7, wide))
    if pair.failed():
        pair.finish()
    ce.ps2_race_picture(raw, out / "theirs.png", cam["aspect"], (w, h), pair.rec)
    pair.check_size("original", out / "theirs.png")
    clock = struct.unpack_from("<f", ram, clock_address)[0]
    if not 0.0 <= clock <= 3600.0:
        pair.check("race clock", False, "%r at %#x is not a clock" % (clock, clock_address))
        pair.finish()
    row = {"dt": 0.02, "grounded": 1, "speed": 0.0}
    for name, v in (("right", right), ("up", up), ("fwd", fwd), ("pos", pos)):
        for a, x in zip("xyz", v):
            row["%s_%s" % (name, a)] = x
    # The trace's camera columns are the VIEW matrix's rows (columns = the camera's axes, `camera_orientation_of`:
    # right = column 0, up = column 1, backward = column 2); the camera object holds those axes as rows.
    axes = (cam["right"], cam["up"], cam["back"])
    for r, name in enumerate(("right", "up", "fwd")):
        for c, a in enumerate("xyz"):
            row["cam_%s_%s" % (name, a)] = axes[c][r]
    for i, a in enumerate("xyz"):
        row["cam_pos_" + a] = cam["eye"][i]
    to_craft = [p - e for p, e in zip(pos, cam["eye"])]
    look = [-x for x in cam["back"]]
    cosine = sum(a * b for a, b in zip(to_craft, look)) / math.hypot(*to_craft)
    pair.check("the camera's look direction (minus its backward axis) points at the craft", cosine > 0.97,
               "cosine %.4f, eye %.2f units from the craft" % (cosine, math.hypot(*to_craft)))
    csv = out / "state-row.csv"
    ce.write_trace_row(csv, row)
    theirs = {"pos": list(pos), "fwd": list(fwd), "vel": [0, 0, 0]}
    pair.rec["original"]["pose"] = theirs
    pair.rec["original"]["race_clock_s"] = clock
    pair.rec["original"]["craft"] = hex(craft)

    grab_clock = (live_before + live_after) / 2
    pair.rec["original"]["presented_lag"] = {"hud_clock_offset_s": CLOCK_HUD_OFFSET_S, "grab_bracket_s": [live_before, live_after],
                                              "note": "ours runs to the bracket's mean less the HUD offset; the craft rests, so its pose needs no lag"}
    cp.build(pair, args, "scenery", "savestate_restore", str(args.state),
             {"value": CLOCK_HUD_OFFSET_S, "unit": "seconds", "basis": "measured", "what": "HUD lap clock is the RAM race clock less this; the craft rests"})
    pair.rec["original"]["race_clock_live_s"] = {"before_grab": live_before, "after_grab": live_after, "state_file": clock}
    pair.check("the grab is of a running VM near the state's frame", 0.0 <= grab_clock - clock <= 3.0,
               "RAM clock %.2f s before and %.2f s after the grab, %.2f s in the state file" % (live_before, live_after, clock))
    pair.caveat("the original's frame is the GS screenshot of the VM running a moment after the load (race clock %.2f to %.2f s, "
                "the state file's is %.2f s), so its HUD clock and any animated surface are a few tenths of a second "
                "past the state; ours is rendered at the grab's clock" % (live_before, live_after, clock))
    shown = grab_clock - CLOCK_HUD_OFFSET_S
    ticks = GO_TICK + round(shown * 60)
    pair.rec["ours"].update({"ticks": ticks, "race_clock_s": (ticks - GO_TICK) / 60})
    pair.check("race clock phase", abs((ticks - GO_TICK) / 60 - shown) <= CLOCK_TOLERANCE_S,
               "original HUD %.2f s (RAM %.2f s), ours %.2f s (ticks %d)" % (shown, clock, (ticks - GO_TICK) / 60, ticks))

    scratch = Path(os.environ["XDG_CONFIG_HOME"]).parent
    ce.write_ours_settings(plat, scratch)
    flags = ce.ours_flags(plat) + ["--mode", "single_race", "--class", "venom"]
    world = pcsx2_state.world_clock(args.state)
    pair.check("the world meshes' animation clock (g_ingame + 0x40) was read", world is not None, "%s" % (world,))
    if world is not None:
        world_offset = pcsx2_state.ours_world_clock_offset(world, clock, grab_clock, ticks)
        pair.rec["original"]["world_clock_s"] = world
        pair.rec["original"]["world_clock_offset_s"] = world - clock
        pair.rec["original"]["world_clock_note"] = ("`*(g_ingame + 0x40)` in the state file, the clock the neon strips' texture animation runs on, "
                                                    "less the RAM race clock; ours' clock is its ticks over 60 plus the flag")
        pair.rec["ours"]["world_clock_offset_s"] = world_offset
        flags += ["--world-clock-offset", "%.3f" % world_offset]
    if args.team:
        flags += ["--team", args.team]
    entry = "Data\\Environments\\%s\\track%s.vex" % (args.track, "_reversed" if args.reversed else "")
    # `--pose-hold`: the original's pose has already turned for the clock it was read at (a resting craft turns, in
    # the original as in ours, docs/physics/grid-state.md), so the frame and the last trace row put ours back on it.
    flags = ce.ps2_refresh_flags(pair.rec, flags)
    base = [args.oag_game, image, "--race", "--track", entry, "--pose-from", csv, "--pose-tick", 0, "--camera-fov", "%.4f" % cam["fov_deg"], "--pose-hold"] + flags
    pair.rec["ours"].update({"mode": "single_race", "class": "venom", "layout": "reversed" if args.reversed else "forward",
                             "flags": [str(c) for c in base[2:]], "camera": "the original's own eye, orientation and field (state RAM)"})
    probe = {}
    for layout, name in (("forward", "track.vex"), ("reversed", "track_reversed.vex")):
        probe_csv = out / ("layout-%s.csv" % layout)
        run([args.oag_game, image, "--race", "--track", "Data\\Environments\\%s\\%s" % (args.track, name),
             "--ticks", 1, "--trace-out", probe_csv] + flags, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        ours_start = ce.pose_of(ce.csv_row(probe_csv, 0))
        probe[layout] = {"heading_deg": ce.vec_angle(ours_start["fwd"], list(fwd)),
                         "start_distance": math.dist(ours_start["pos"], list(pos))}
    pair.rec["ours"]["layout_probe"] = probe
    pair.rec["ours"]["layout_tolerance_deg"] = args.layout_tolerance_deg
    best = min(probe, key=lambda k: probe[k]["heading_deg"])
    pair.check("layout file by start heading", best == pair.rec["ours"]["layout"] and probe[best]["heading_deg"] <= args.layout_tolerance_deg,
               "heading to the grid: %s (the player's slot differs from ours, so the distance is not used)" % ", ".join(
                   "%s %.1f deg, %.1f units" % (k, v["heading_deg"], v["start_distance"]) for k, v in probe.items()))
    if pair.failed():
        pair.finish()
    run(base + ["--ticks", ticks, "--screenshot", out / "ours.png"], stdout=subprocess.DEVNULL)
    ours_csv = out / "ours-trace.csv"
    run(base + ["--ticks", ticks, "--trace-out", ours_csv], stdout=subprocess.DEVNULL)
    got, bad = ce.read_back(plat, scratch)
    pair.rec["ours"]["settings_readback"] = got
    for b in bad:
        pair.check("ours settings", False, b)
    pair.check("ours settings read back", not bad, "%d keys equal the profile" % (len(got) - len(bad)))
    pair.check_pose(theirs, ce.pose_of(ce.csv_row(ours_csv, ticks)))
    pair.check_size("ours", out / "ours.png")
    run(["magick", "montage", out / "theirs.png", out / "ours.png", "-tile", "2x1", "-geometry", "+2+2", out / "side.png"])
    if args.meta:
        pair.rec["meta"] = json.loads(args.meta)
    ce.ps2_widened_note(pair.rec)
    pair.finish()
    print("wrote", out / "side.png")


if __name__ == "__main__":
    main()
