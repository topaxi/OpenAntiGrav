#!/usr/bin/env python3
"""One original-vs-ours pair of Wipeout 2048 (Vita, EU) on the start grid before GO, environment-checked.

    export HOME=<scratch>/vhome SDL_AUDIODRIVER=dummy OAG_VITA3K_CACHE=<scratch>/vc OAG_VITA3K_CONFIG=<scratch>/vc/config.yml
    OAG_VITA3K_DISPLAY=91 XDG_CONFIG_HOME=<scratch>/profile/cfg \\
    python3 scripts/vita-2048-pair.py --out <scratch>/pairs/mall --event "2048 - Event 2" --walk

The 2048 counterpart of `psp-pure-pair.py`, built on `vita3k-drive.py`'s display, launcher and input. Vita3K gives no
per-tick state channel (see that script's docstring), so the walk waits on what is on screen instead of a fixed sleep:
each step grabs a frame, reduces it to a few numbers and goes on when the numbers say the next screen is up.

    --walk      boot Vita3K (if none of this session's is up), pass the title and the PSN prompt, open the Single Player
                Campaign and tap the event's node, then the play and confirm buttons, wait out the load on the loading
                bar, skip the ship flyby, and stop on the HUD. Without it Vita3K is assumed to be on a race already.
    always      pause, Retry, and grab a burst of frames every ~0.15 s while the countdown stands; the HUD's first
                frame stands for tick 0 of ours' countdown and the frame ~3 s later is the grid before GO.

The node tap is a screen coordinate on THIS SAVE'S campaign map (`--node`, default Queens Mall, "2048 - Event 2"): the
map's pan and which nodes are open depend on the profile's progress, so a different save needs its own `--node`.

What this pair pins down and what it does not, in the pair's own checks: the circuit and the craft are the event's (ours
runs `--event`), the grid slot is read off both HUDs' place by eye, the frame is the countdown's settled camera (the
original's camera sweeps in for ~0.5 s after the HUD appears). The phase inside the countdown is wall-clock: the
race clock reads zero for the whole countdown, so no clock can tell the tick, and `--grid-seconds` is the offset
after the HUD appears at the grab; ours renders `round(60 * offset)` ticks (the grab's own spacing, 0.15 s, is the
phase uncertainty). No pose is read: ours spawns the same grid slot the original does.

    --walk also patches the original's drawn-hull shake out, the way `rpcs3-hd-pair.py` does on RPCS3 (`rpcs3-hd-no-hull-shake.py`):
    2048's ship carries the same random B-spline shake as HD's (`HullShake_Update` at `0x811b51bc`, `HullShake_Apply` at
    `0x811b5500`, `docs/ghidra/functions/ps3-hdfury-eu/hull-shake.md`, "Cross-title"), ours is drawn with `--no-hull-shake`, and
    the shake moves the hull a few px between frames. Vita3K has no patch mechanism and its GDB stub halts the guest (see
    `patch_hull_shake`), so the two `bl HullShake_Apply` calls of the drawn hull are overwritten with `nop`s in the process's
    memory (`/proc/<pid>/mem`) right after the launch, which needs Vita3K to be this script's own child. `--no-patch-hull-shake`
    keeps the stock game; a Vita3K that was already running is not patched, and the pair records that.

    --game-mode fury, --node-template, --node-pick, --hop and --load-wait reach an authored node of the HD or Fury Campaign by tapping it
    on the map, with no track name written in the guest's memory (`docs/tools/compare-page.md`, "Real events for the substituted 2048 pairs").

    --read-pose (with --walk) reads the original's grid pose out of the same memory before the Retry (the drawn hull matrix nearest ours' slot),
    records it against ours' (`original.pose_read`, `pose_delta`) and renders a second ours on the original's pose, `ours-original-pose.png`
    (`--pose-ours-height` for an HD-derived hull, whose node sits above ours' craft position). `docs/tools/compare-page.md`, "The hull shake and
    the grid pose", has the method and the numbers.
"""

import argparse
import importlib.util
import json
import os
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
import compare_env as ce  # noqa: E402
import compare_provenance as cp  # noqa: E402

#: The EU v1.04 package ours races from: an extracted `PCSF00007` (`just` recipes in docs/formats/vita-package.md).
SOURCE = "data/extracted/vita/PCSF00007"
TITLE = "PCSF00007"

#: Touch coordinates in the 960x544 game window (`vita3k-capture.md`'s walk-in table, re-measured 2026-10-22).
GAME_MODE_SINGLE_PLAYER = (295, 162)
#: The HD Campaign tile beside it (the DLC's own campaign, `vita3k-capture.md`'s walk-in table).
GAME_MODE_HD_CAMPAIGN = (477, 162)
#: The Fury Campaign tile (DLC2) right of it.
GAME_MODE_FURY_CAMPAIGN = (659, 162)
GAME_MODES = {"single": GAME_MODE_SINGLE_PLAYER, "hd": GAME_MODE_HD_CAMPAIGN, "fury": GAME_MODE_FURY_CAMPAIGN}
CONFIRM = (882, 480)
#: The craft button left of the event card's Close and Play buttons (HD Campaign).
HD_SELECT_TEAM = (622, 480)
PAUSE_RETRY = (750, 480)
#: The cross on an event card: back to the campaign map.
CARD_CLOSE = (752, 480)
RETRY_YES = (402, 312)
#: The campaign map's first open node of a save that has finished "2048 - Event 1": Queens Mall.
DEFAULT_NODE = (270, 68)



#: The two `bl HullShake_Apply` of the drawn hull in the EU v1.04 `eboot.bin` (Thumb-2, `bl 0x811b5500`): `0x812cb010` in the drawn
#: hull matrix function (`0x812caf1c`, the only caller is `0x812cb4da`) and `0x811c15a0`; both load the hull scale (`DAT_8151fdd0`
#: / `DAT_8151fdf4`) right after. The third caller, `0x811be926`, shakes the ship's "internal tripod" (the camera node, `ship+0x5650`)
#: with `r2 = 1`, which also turns the node into the view matrix: a `nop` there blanks the camera (the HUD never came up, 2026-10-26),
#: so it is left alone. `HullShake_Update` keeps running, so `rand` is drawn exactly as before.
HULL_SHAKE_APPLY = 0x811B5500
HULL_SHAKE_SITES = (0x812CB010, 0x811C15A0)
NOP_NOP = bytes.fromhex("00bf00bf")
#: Where Vita3K maps the guest's 4 GiB: guest address `a` is at `GUEST_BASE + a` in the process (read off `/proc/<pid>/maps` and
#: confirmed by the bytes at the call sites; the scan below finds it again if a build moves it).
GUEST_BASE = 0x400000000
HOST_WINDOW = (0x400000000, 0x500000000)


def bl_bytes(site, target):
    """The Thumb-2 `bl target` at `site`, encoded (so a patch site is checked against what it must be, not trusted)."""
    off = target - (site + 4)
    s, i1, i2 = (off >> 24) & 1, (off >> 23) & 1, (off >> 22) & 1
    j1, j2 = (~(i1 ^ s)) & 1, (~(i2 ^ s)) & 1
    hw1 = 0xF000 | (s << 10) | ((off >> 12) & 0x3FF)
    hw2 = 0xD000 | (j1 << 13) | (j2 << 11) | ((off >> 1) & 0x7FF)
    return hw1.to_bytes(2, "little") + hw2.to_bytes(2, "little")


def quick_base(mem, probe_site, probe_bytes):
    """`GUEST_BASE` when the probe bytes are there (the guest's code is mapped), else None."""
    try:
        mem.seek(GUEST_BASE + probe_site)
        return GUEST_BASE if mem.read(len(probe_bytes)) == probe_bytes else None
    except OSError:
        return None


def scan_base(mem, pid, probe_site, probe_bytes):
    """The host address of guest address 0 found by scanning the readable mappings of the guest window for the probe bytes
    (they must be found exactly once): for a build that maps the guest elsewhere than `GUEST_BASE`."""
    found = []
    for line in open("/proc/%d/maps" % pid):
        span, perms = line.split()[:2]
        lo, hi = (int(x, 16) for x in span.split("-"))
        if not perms.startswith("r") or lo < HOST_WINDOW[0] or lo >= HOST_WINDOW[1]:
            continue
        try:
            mem.seek(lo)
            data = mem.read(hi - lo)
        except OSError:
            continue
        at = data.find(probe_bytes)
        while at >= 0:
            found.append(lo + at - probe_site)
            at = data.find(probe_bytes, at + 1)
    if len(found) != 1:
        sys.exit("the eboot's call site bytes were found %d times in Vita3K's memory (want exactly 1): nothing patched" % len(found))
    return found[0]


def patch_hull_shake(pid, timeout=120.0):
    """Overwrite the drawn hull's `bl HullShake_Apply` calls with `nop`s in the running Vita3K `pid` (a child of this process: Yama's
    `ptrace_scope` 1 refuses `/proc/<pid>/mem` to anything else), before the guest has run the code. Returns what was read back.

    Vita3K's GDB stub is not usable for this: it halts the guest at the connect, and the game then never got past the
    "Sony Computer Entertainment presents" screen or hung at 56 % of the first load (four boots, 2026-10-26), where the same
    config with `gdbstub: false` boots in about 30 s."""
    probe_site = HULL_SHAKE_SITES[0]
    probe = bl_bytes(probe_site, HULL_SHAKE_APPLY)
    sites = list(HULL_SHAKE_SITES)
    try:
        mem = open("/proc/%d/mem" % pid, "r+b", 0)
    except OSError as e:
        sys.exit("cannot open /proc/%d/mem (%s): Vita3K must be this script's own child" % (pid, e))
    end = time.monotonic() + timeout
    base = quick_base(mem, probe_site, probe)
    while base is None and time.monotonic() < end:
        time.sleep(0.5)
        base = quick_base(mem, probe_site, probe)
    if base is None:
        base = scan_base(mem, pid, probe_site, probe)
    record = {"method": "write to /proc/<pid>/mem of two Thumb nops over each `bl 0x811b5500`, before the guest ran the code", "host_base": hex(base),
              "sites": {}}
    for site in sites:
        want = bl_bytes(site, HULL_SHAKE_APPLY)
        mem.seek(base + site)
        before = mem.read(4)
        if before != want:
            sys.exit("%#x holds %s, not `bl %#x`: this is not the EU v1.04 eboot, nothing more patched" % (site, before.hex(), HULL_SHAKE_APPLY))
        mem.seek(base + site)
        mem.write(NOP_NOP)
        mem.seek(base + site)
        after = mem.read(4)
        if after != NOP_NOP:
            sys.exit("%#x reads %s after the write" % (site, after.hex()))
        record["sites"]["%#x" % site] = {"before": before.hex(), "after": after.hex()}
    mem.close()
    return record


def scan_original_pose(pid, near, tol=6.0):
    """The original's grid pose, read out of Vita3K's guest memory: the drawn hull's matrix (rows left, up, forward, scaled by the hull
    scale `0.75`, then the position) nearest `near`, the position of ours' craft at the same tick. The renderer keeps a copy per draw, so the
    best match is the one found most often. Returns `[(count, position, rows)]`, most frequent first; needs numpy and a Vita3K that is this
    process's child."""
    import numpy as np
    mem = open("/proc/%d/mem" % pid, "rb", 0)
    found = {}
    for line in open("/proc/%d/maps" % pid):
        span, perms = line.split()[:2]
        lo, hi = (int(v, 16) for v in span.split("-"))
        if not perms.startswith("rw") or not HOST_WINDOW[0] <= lo < HOST_WINDOW[1]:
            continue
        try:
            mem.seek(lo)
            data = mem.read(hi - lo)
        except OSError:
            continue
        f = np.frombuffer(data[: len(data) // 4 * 4], dtype="<f4")
        if len(f) < 16:
            continue
        with np.errstate(invalid="ignore"):
            hit = np.where((abs(f[12:-2] - near[0]) < tol) & (abs(f[13:-1] - near[1]) < tol) & (abs(f[14:] - near[2]) < tol))[0] + 12
        for i in hit:
            rows = f[i - 12:i].reshape(3, 4)
            lengths = np.linalg.norm(rows[:, :3], axis=1)
            if np.any(abs(rows[:, 3]) > 1e-6) or np.any(abs(lengths - 0.75) > 0.06) or np.any(abs(lengths - lengths[0]) > 1e-3):
                continue
            key = (tuple(round(float(v), 4) for v in f[i:i + 3]), tuple(round(float(v), 4) for v in rows[:, :3].ravel()))
            found[key] = found.get(key, 0) + 1
    return sorted(((n, pos, rows) for (pos, rows), n in found.items()), reverse=True)


def scan_hull_matrices(pid):
    """Every drawn-hull matrix in Vita3K's guest memory (rows left, up, forward scaled by the hull scale `0.75`, a zero fourth column, then the
    position), wherever the craft is: `scan_original_pose` needs ours' position to look near, a mid-race Zone frame has none. Returns
    `[(count, position, rows)]`, most frequent first (the renderer keeps a copy per draw, so the current frame's copies outnumber a stale one);
    a candidate is orthonormal up to the scale. Needs numpy and a Vita3K that is this process's child; the caller stops the process first."""
    import numpy as np
    mem = open("/proc/%d/mem" % pid, "rb", 0)
    found = {}
    chunk = 1 << 24
    for line in open("/proc/%d/maps" % pid):
        span, perms = line.split()[:2]
        lo, hi = (int(v, 16) for v in span.split("-"))
        if not perms.startswith("rw") or not HOST_WINDOW[0] <= lo < HOST_WINDOW[1]:
            continue
        for start in range(lo, hi, chunk * 4 - 64):
            try:
                mem.seek(start)
                data = mem.read(min(chunk * 4, hi - start))
            except OSError:
                continue
            f = np.frombuffer(data[: len(data) // 4 * 4], dtype="<f4")
            if len(f) < 32:
                continue
            with np.errstate(invalid="ignore", over="ignore"):
                sq = f * f
                n0 = sq[:-2] + sq[1:-1] + sq[2:]
                m_len = len(f) - 15
                cand = np.where((abs(n0[:m_len] - 0.5625) < 0.09) & (f[3:3 + m_len] == 0.0) & (f[7:7 + m_len] == 0.0)
                                & (f[11:11 + m_len] == 0.0))[0]
            for i in cand:
                m = f[i:i + 15]
                rows = m[:12].reshape(3, 4)
                pos = m[12:15]
                if not np.all(np.isfinite(m)) or np.any(abs(pos) > 20000):
                    continue
                lengths = np.linalg.norm(rows[:, :3], axis=1)
                if np.any(abs(lengths - 0.75) > 0.06) or np.any(abs(lengths - lengths[0]) > 1e-3):
                    continue
                unit = rows[:, :3] / lengths[:, None]
                if np.any(abs(unit @ unit.T - np.eye(3)) > 0.02):
                    continue
                key = (tuple(round(float(v), 4) for v in pos), tuple(round(float(v), 4) for v in rows[:, :3].ravel()))
                found[key] = found.get(key, 0) + 1
    return sorted(((n, pos, rows) for (pos, rows), n in found.items()), reverse=True)


#: The Feisar HD chase blocks (`data/art/published/hdships/feisar/handlingstats.xml`, `<ExternalCameraClose pos_height 3.7 pos_length -11
#: lookat_height -4 lookat_length 25>` and `<ExternalCameraFar pos_height 4 pos_length -15 lookat_height 0 lookat_length 25>`) times the craft
#: scale 0.75 (`docs/formats/handling-stats.md`, "The two `ExternalCamera` blocks across titles"). The spring (only the eye is sprung) is not
#: applied. Which one the original draws is its profile's `CameraP1`, which is not readable off the save
#: (`docs/reverse-engineering/vita3k-capture.md`), so `--chase` states it.
CHASE_BLOCKS = {
    "close": {"eye_up": 2.775, "eye_back": 8.25, "look_up": -3.0, "look_ahead": 18.75, "fov": 60.0},
    "far": {"eye_up": 3.0, "eye_back": 11.25, "look_up": 0.0, "look_ahead": 18.75, "fov": 60.0},
}


def rigid_chase_camera(pos, rows, block="close"):
    """`--camera-pose` numbers (eye, forward, up) and the fov of the `block` chase camera at rest behind a craft at `pos` with `rows` (left, up,
    forward, any scale): the original's camera follows the body, which ours' `--pose-from` frame does not (its camera follows the spline)."""
    def unit(v):
        n = sum(x * x for x in v) ** 0.5
        return [x / n for x in v]
    up, fwd = unit(rows[3:6]), unit(rows[6:9])
    c = CHASE_BLOCKS[block]
    eye = [p + u * c["eye_up"] - f * c["eye_back"] for p, u, f in zip(pos, up, fwd)]
    aim = [p + u * c["look_up"] + f * c["look_ahead"] for p, u, f in zip(pos, up, fwd)]
    look = unit([a - e for a, e in zip(aim, eye)])
    return eye + look + up, c["fov"]


def zone_hud_up(path):
    """A Zone race's HUD is on screen: the white SCORE caption at the top centre (a Zone race draws no LAP or TOTAL block)."""
    if mean_luma(path) > 0.55:
        # A white stage (Sub-Rapier on) reads past the luma gate and washes out the caption box: read the `ZONE` label bottom left, which
        # stands over the dark road, white glyphs on dark pixels (a white loading screen has no dark ones).
        label = crop_bytes(path, "70x22+135+415")
        return sum(1 for v in label if v >= 235) >= 80 and sum(1 for v in label if v <= 140) >= 200
    return sum(1 for v in crop_bytes(path, "300x80+330+15") if v >= 235) >= 120


#: The Zone visualiser's own numbers in the EU v1.04 image (`docs/ghidra/functions/vita-2048-eu-v104/zone-glow-bake.md`): the
#: sixteen held levels `Zone_WriteVisualiserPalette` draws, the sixteen raw ones and the stage's gain.
ZONE_BANDS_HELD = 0x8151C0A8
ZONE_BANDS_RAW = 0x8151C0E8
ZONE_BANDS_GAIN = 0x8151C064
#: The pointer to the light probe object (`.../hull-colour.md`): `+0x1c` the loaded file's node count, `+0x20 + s` slot `s` in use,
#: `+0xa8 + s * 0x30` its six-face `half4` cube, eight slots.
LIGHT_PROBES = 0x8151C580
#: The stage whose art the material binder takes as current and as previous (`FUN_813b53f8`, `.../zone-glow-bake.md`).
ZONE_ART_STAGE = 0x8151C04C
ZONE_ART_PREVIOUS = 0x8151C050
#: The visualiser's three 256x32 palette textures (`.../zone-glow-bake.md`): `SceGxmTexture` records `0x14` apart, rotated through
#: the index word.
ZONE_PALETTES = 0x815D2D8C
ZONE_PALETTE_INDEX = 0x815D2D84


def read_zone_levels(pid):
    """The visualiser levels, the first row of its three palette textures and the light probe object's state, read with the guest stopped by
    the caller."""
    import math
    import struct
    with open("/proc/%d/mem" % pid, "rb", 0) as mem:
        def raw(addr, n):
            mem.seek(GUEST_BASE + addr)
            return mem.read(n)
        out = {"held": list(struct.unpack("<16f", raw(ZONE_BANDS_HELD, 64))), "raw": list(struct.unpack("<16f", raw(ZONE_BANDS_RAW, 64))),
               "gain": struct.unpack("<f", raw(ZONE_BANDS_GAIN, 4))[0]}
        out["art_stage"], out["art_previous"] = (struct.unpack("<i", raw(a, 4))[0] for a in (ZONE_ART_STAGE, ZONE_ART_PREVIOUS))
        out["palette_index"] = struct.unpack("<I", raw(ZONE_PALETTE_INDEX, 4))[0]
        out["palettes"] = []
        for i in range(3):
            words = struct.unpack("<4I", raw(ZONE_PALETTES + i * 0x14, 16))
            data = words[2] & ~3
            out["palettes"].append({"control": list(words), "row0": raw(data, 1024).hex() if data else None})
        probes = struct.unpack("<I", raw(LIGHT_PROBES, 4))[0]
        out["probes"] = {"object": probes}
        if probes:
            out["probes"]["nodes"] = struct.unpack("<I", raw(probes + 0x1C, 4))[0]
            out["probes"]["in_use"] = list(raw(probes + 0x20, 8))
            cubes = [[round(v, 4) if math.isfinite(v) else None for v in struct.unpack("<24e", raw(probes + 0xA8 + s * 0x30, 0x30))]
                     for s in range(8)]
            out["probes"]["slot_cubes"] = cubes
    return out


def zone_capture(s, pid, out, seconds, interval):
    """Frozen samples of a Zone race in flight: every `interval` seconds the guest is stopped (SIGSTOP), the window grabbed and the hull
    matrices and the visualiser levels (`read_zone_levels`) read in the same stop, then it is continued. Returns the sample records, one `zone-frames/NNN.png` + `NNN.json` each.
    A stop is a jump in the host clock the guest reads, so the game's own clock runs slower than the wall clock; the frames' zone numbers are
    read off the frames, never off the time."""
    import signal
    frames = out / "zone-frames"
    frames.mkdir(parents=True, exist_ok=True)
    t0 = time.monotonic()
    samples = []
    i = 0
    while time.monotonic() - t0 < seconds:
        os.kill(pid, signal.SIGSTOP)
        t_stop = time.monotonic()
        try:
            png = s.drive.screenshot(s.display, s.wid, frames / ("%03d.png" % i))
            hulls = scan_hull_matrices(pid)
            levels = read_zone_levels(pid)
        finally:
            os.kill(pid, signal.SIGCONT)
        rec = {"index": i, "wall_s": round(t_stop - t0, 2), "frozen_s": round(time.monotonic() - t_stop, 2),
               "hulls": [{"count": n, "position": list(pos), "rows_left_up_forward_scaled": list(rows)} for n, pos, rows in hulls[:12]],
               "hulls_found": len(hulls), "levels": levels}
        (frames / ("%03d.json" % i)).write_text(json.dumps(rec, indent=1))
        print("zone sample %d at %.1f s: %d hull matrices, frozen %.1f s%s" % (
            i, rec["wall_s"], len(hulls), rec["frozen_s"], ", top at %s x%d" % (hulls[0][1], hulls[0][0]) if hulls else ""), file=sys.stderr)
        samples.append(rec)
        i += 1
        time.sleep(interval)
    return samples


def pose_delta(ours_pos, ours_rows, theirs_pos, theirs_rows):
    """Original minus ours: position (units), heading (degrees, + is left turn seen from above) and pitch (degrees, + nose up) of the
    forward row. Rows are (left, up, forward), any scale."""
    import math

    def heading_pitch(fwd):
        n = math.sqrt(sum(v * v for v in fwd))
        x, y, z = (v / n for v in fwd)
        return math.degrees(math.atan2(-x, -z)), math.degrees(math.asin(max(-1.0, min(1.0, y))))

    (h0, p0), (h1, p1) = heading_pitch(ours_rows[6:9]), heading_pitch(theirs_rows[6:9])
    wrap = (h1 - h0 + 180.0) % 360.0 - 180.0
    return {"position": [round(t - o, 4) for t, o in zip(theirs_pos, ours_pos)], "heading_deg": round(wrap, 3), "pitch_deg": round(p1 - p0, 3),
            "ours": {"heading_deg": round(h0, 3), "pitch_deg": round(p0, 3)}, "original": {"heading_deg": round(h1, 3), "pitch_deg": round(p1, 3)}}


def write_pose_csv(trace_csv, pose, path):
    """A one-row trace for `oag-game --pose-from`: ours' last row with the pose columns replaced by the original's. The trace's `right_*`
    columns hold row 0, the craft's LEFT (`Basis::LeftUpForward`)."""
    import csv
    rows = list(csv.DictReader(open(trace_csv)))
    row = rows[-1]
    pos, mat = pose
    for k, vec in (("right", mat[0:3]), ("up", mat[3:6]), ("fwd", mat[6:9]), ("pos", pos)):
        n = (sum(v * v for v in vec) ** 0.5) if k != "pos" else 1.0
        for axis, v in zip("xyz", vec):
            row["%s_%s" % (k, axis)] = repr(v / n)
    row["tick"] = "0"
    writer = csv.DictWriter(open(path, "w", newline=""), fieldnames=list(rows[0].keys()))
    writer.writeheader()
    writer.writerow(row)


def read_trace_pose(trace_csv):
    """Ours' position and (left, up, forward) rows from the last row of a `--trace-out` file; its `right_*` columns hold the true right here."""
    import csv
    row = list(csv.DictReader(open(trace_csv)))[-1]
    g = lambda k: [float(row[k + a]) for a in ("_x", "_y", "_z")]
    right, up, fwd = g("right"), g("up"), g("fwd")
    return g("pos"), [-v for v in right] + up + fwd


def load_mem_tool():
    spec = importlib.util.spec_from_file_location("vita3k_mem", HERE / "vita3k-mem.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def load_drive():
    spec = importlib.util.spec_from_file_location("vita3k_drive", HERE / "vita3k-drive.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def small(path, size="96x54!"):
    """A frame reduced to bytes: 8-bit grey at `size`, the thing every screen predicate reads."""
    return subprocess.run(["magick", str(path), "-colorspace", "Gray", "-resize", size, "-depth", "8", "gray:-"],
                          capture_output=True, check=True).stdout


def crop_bytes(path, geometry):
    return subprocess.run(["magick", str(path), "-colorspace", "Gray", "-crop", geometry, "+repage", "-depth", "8", "gray:-"],
                          capture_output=True, check=True).stdout


def mean_luma(path):
    data = small(path)
    return sum(data) / len(data) / 255.0


def hud_up(path):
    """The race HUD is on screen: white "LAP" and "TOTAL" text at the top left of a dark frame. Loading screens and the
    pause menu are light, the ship flyby has a check mark and no text there."""
    if mean_luma(path) > 0.55:
        return False
    white = sum(1 for v in crop_bytes(path, "150x70+10+8") if v >= 235)
    return white >= 150


class Session:
    def __init__(self, display, frames):
        self.drive = load_drive()
        self.display = display
        self.frames = Path(frames)
        self.frames.mkdir(parents=True, exist_ok=True)
        self.wid = None

    def window(self, timeout=90.0):
        self.wid = self.drive.find_window(self.display, timeout=timeout)
        if self.wid is None:
            sys.exit("no Vita3K game window on :%d" % self.display)
        return self.wid

    def shot(self, name):
        return self.drive.screenshot(self.display, self.wid, self.frames / name)

    def tap(self, point, hold=0.3):
        self.drive.tap(self.display, point[0], point[1], hold_seconds=hold)

    def key(self, *keys, delay=400):
        self.drive.press(self.display, self.wid, *keys, delay=delay)

    def wait(self, what, predicate, timeout, every=1.5, name="wait.png"):
        """Grab frames until `predicate(frame)`; stop with the last frame kept when it never comes."""
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            frame = self.shot(name)
            if predicate(frame):
                return frame
            time.sleep(every)
        sys.exit("STALLED waiting for %s (%.0f s); last frame %s" % (what, timeout, self.frames / name))


def pixel(path, x, y):
    # A black frame (the window before the first draw) comes back from ImageMagick as one grey value, not three.
    v = tuple(int(v) for v in subprocess.run(["magick", str(path), "-crop", "1x1+%d+%d" % (x, y), "+repage", "-depth", "8", "txt:-"],
                                             capture_output=True, text=True, check=True).stdout.splitlines()[-1].split("(")[1].split(")")[0].split(",")[:3])
    return v * 3 if len(v) == 1 else v


def on_game_mode(path):
    """The Game Mode grid, no dialog over it: navy tiles at the top (Single Player, HD, Fury; the selected one orange) on a near white ground."""
    r, g, b = pixel(path, 150, 300)
    if min(r, g, b) < 200:
        return False
    tiles = [pixel(path, x, 110) for x in (270, 450, 630)]
    navy = sum(1 for r, g, b in tiles if r < 60 and g < 70 and b < 120)
    orange = sum(1 for r, g, b in tiles if r > 190 and g < 130 and b < 60)
    return navy + orange == 3 and navy >= 2


def tile_highlighted(path, tile):
    """The Game Mode tile at `tile` is drawn orange (selected, the grid still up): its centre pixel is orange rather than the navy tile or a map."""
    r, g, b = subprocess.run(["magick", str(path), "-crop", "1x1+%d+%d" % (tile[0] - 30, tile[1] - 40), "+repage", "-depth", "8", "txt:-"],
                             capture_output=True, text=True, check=True).stdout.splitlines()[-1].split("(")[1].split(")")[0].split(",")[:3]
    return int(r) > 190 and int(g) < 130 and int(b) < 60


def card_up(path):
    """An event card is open on the campaign map: its three navy buttons stand along the bottom."""
    return all(r < 60 and g < 70 and 70 < b < 130 for r, g, b in (pixel(path, x, 445) for x in (580, 710, 840)))


def popup_up(path):
    """The map's orange tutorial box ("NEW RANK - SCORE XP TO RANK UP ...", top right, a few seconds after the HD map first draws) is on
    screen; a tap while it is up only dismisses it, so a node tapped under it was never opened (the first Zone walk, 2026-11-16)."""
    r, g, b = pixel(path, 600, 100)
    return r > 190 and 60 < g < 130 and b < 60


def welcome_up(path):
    """The Single Player Campaign's welcome card ("It's the year 2048 ...", a navy panel over most of the screen, a check mark at the bottom
    right a few seconds later) is on screen: it stands over the map until its check mark is tapped (seen on every boot of 2026-12-10)."""
    def navy(xy):
        r, g, b = pixel(path, *xy)
        return r < 50 and g < 70 and 70 < b < 120
    return navy((100, 300)) and navy((850, 380))


def dismiss_popup(s):
    for _ in range(4):
        frame = s.shot("walk-popup.png")
        if welcome_up(frame):
            time.sleep(2.0)
            s.tap(CONFIRM)
            time.sleep(6.0)  # the map pans in and draws its nodes for a few seconds after the card closes
            continue
        if not popup_up(frame):
            return
        s.tap((150, 150))
        time.sleep(1.5)


#: Where the map puts the selected node once its card is closed again (Fury Talons Junction, Modesto Heights; HD Anulpha Pass: 533, 330 to 335).
RECENTRED_NODE = (533, 333)
#: The campaign map's home square, and the Team tile of the Home screen it opens.
HOME_BUTTON = (38, 38)
TEAM_TILE = (155, 260)
#: `ShipModelData_IsUnlocked` of the EU v1.04 eboot, its prologue, and `movs r0, #1; bx lr`
#: (`docs/ghidra/functions/vita-2048-eu-v104/campaign-unlocks.md`; host = guest + 0x400000000).
IS_UNLOCKED = 0x812D16F6
IS_UNLOCKED_BYTES = bytes.fromhex("2de9f043")
RETURN_TRUE = bytes.fromhex("01207047")


def find_node(s, args, near=None):
    """The tap point of the event's node: `--node`, or, with `--node-template`, the `--node-pick`th match (0 = leftmost) of that icon in a frame taken now
    (the Fury map, and the HD map past its first grid, re-centres on a node each time a card closes, so a remembered point lands on
    its neighbour: a Speed Lap card where the Race card was; `docs/tools/compare-page.md`, "Real events for the substituted 2048 pairs")."""
    if not args.node_template:
        return tuple(args.node_recentred) if near is not None and args.node_recentred else tuple(args.node)
    shot = s.shot("walk-map.png")
    out = subprocess.run(["python3", str(HERE / "vita-2048-map-node.py"), str(shot), str(args.node_template), "--peaks", "4"],
                         capture_output=True, text=True, check=True).stdout.split("\n")
    found = [tuple(float(v) for v in line.split()) for line in out if line.strip()]
    found = [f for f in found if f[2] >= 0.85]
    if not found:
        sys.exit("--node-template %s matches nothing in %s (best scores: %s)" % (args.node_template, shot, ", ".join(out)))
    found.sort()
    if near is not None:
        x, y, _ = min(found, key=lambda f: (f[0] - near[0]) ** 2 + (f[1] - near[1]) ** 2)
        print("node icon at (%d, %d) in %s (nearest the re-centred node)" % (x, y, shot), file=sys.stderr)
        return (int(x), int(y))
    if args.node_pick >= len(found):
        sys.exit("--node-pick %d but only %d match(es) of %s in %s" % (args.node_pick, len(found), args.node_template, shot))
    x, y, _ = found[args.node_pick]
    print("node icon at (%d, %d) in %s" % (x, y, shot), file=sys.stderr)
    return (int(x), int(y))


def hop_to_grid(s, hops):
    """Walk the campaign map to a later grid: tap each point of `hops` (a node of the next grid, drawn at the screen's edge), then
    cancel its card. The map re-centres on the node last opened, so the next grid is on screen; every tap point is read off a frame
    of the same cold boot (the layout after each close repeats from boot to boot)."""
    for x, y in hops:
        s.tap((x, y))
        time.sleep(4.0)
        s.tap(CARD_CLOSE)
        time.sleep(6.0)
    s.shot("walk-hopped.png")


#: Mean luma above which a boot frame is the white "Sony Computer Entertainment presents" card (about 0.97), which no live menu is.
SONY_CARD_LUMA = 0.93


def boot_stalled(args, where, frame):
    """Give up on a boot that never reached `where`: say which stall it was and kill the Vita3K this run launched, so the next run
    boots a fresh one instead of attaching to a hung one unpatched (`docs/reverse-engineering/vita3k-capture.md`, "A boot that
    stalls")."""
    kind = "the 'Sony presents' card (the emulator hung: relaunch)" if mean_luma(frame) > SONY_CARD_LUMA else "a screen that is not that card (read the frame)"
    pid = getattr(args, "vita_pid", None)
    if pid is not None:
        os.kill(pid, signal.SIGKILL)
    sys.exit("STALLED %s, on %s; last frame %s%s" % (where, kind, frame, "" if pid is None else "; killed Vita3K %d" % pid))


def open_every_craft(pid):
    """Answer `ShipModelData_IsUnlocked` with yes in the running Vita3K `pid` (a child of this process), so Select Team opens all
    twenty native craft. The save is not written by this; returns what was read back."""
    with open("/proc/%d/mem" % pid, "r+b", 0) as mem:
        mem.seek(0x400000000 + IS_UNLOCKED)
        before = mem.read(4)
        if before != IS_UNLOCKED_BYTES:
            sys.exit("%#x holds %s: this is not the EU v1.04 eboot, nothing patched" % (IS_UNLOCKED, before.hex()))
        mem.seek(0x400000000 + IS_UNLOCKED)
        mem.write(RETURN_TRUE)
    return {"address": hex(IS_UNLOCKED), "name": "ShipModelData_IsUnlocked", "before": before.hex(), "after": RETURN_TRUE.hex()}


def boot_and_walk(s, args):
    d = s.drive
    d.bring_up_display(args.display, args.socket)
    if d.vita3k_alive() is None:
        pid = d.launch_vita3k(TITLE, args.display)
        args.vita_pid = pid
        if args.patch_hull_shake:
            args.hull_shake = patch_hull_shake(pid)
    elif args.patch_hull_shake:
        print("WARNING: Vita3K was already running, so it cannot be patched: the original's hull shake is ON", file=sys.stderr)
    s.window(args.boot_timeout)
    # The title: Return starts the intro, then presses of cross reach the Game Mode grid with the PSN prompt gone. The count of presses
    # depends on how fast the machine loads the front end, so the walk looks at the frame instead of counting (a hung guest, a frame that
    # never leaves the intro, stops it: the caller retries the boot).
    time.sleep(8.0)
    s.key("Return")
    end = time.monotonic() + args.boot_timeout
    while True:
        time.sleep(4.0)
        if on_game_mode(s.shot("walk-title.png")):
            break
        if time.monotonic() > end:
            boot_stalled(args, "on the way to the Game Mode grid (%.0f s)" % args.boot_timeout, s.frames / "walk-title.png")
        s.key("x")
    time.sleep(2.0)
    if args.craft_tap:
        args.craft_unlock = open_every_craft(args.vita_pid)
    tile = GAME_MODES[args.game_mode]
    s.tap(tile)  # one tap opens the mode (measured 2026-10-26, frontend-campaign-map.md); a second would land on the map
    time.sleep(3.0)
    # ... unless the tap only highlighted the tile (orange, still the Game Mode grid; seen on a loaded machine, 2026-11-12): then once more
    for _ in range(3):
        if not tile_highlighted(s.shot("walk-tile.png"), tile):
            break
        s.tap(tile)
        time.sleep(3.0)
    if args.rename_track:
        # The grid cell records of every campaign are in the guest's memory from the boot on (`FUN_810bbfce`, `Track` at +0xea): the
        # open first node then races the circuit written there, in its own mode, laps and class, with no unlock.
        old, new = args.rename_track
        written = load_mem_tool().rename_cells(args.vita_pid, old, new)
        args.track_rename = {"from": old, "to": new, "records": len(written)}
        print("renamed %d cell record(s) %s -> %s" % (len(written), old, new), file=sys.stderr)
        if not written:
            sys.exit("no grid cell record races %r in the guest's memory: nothing renamed" % old)
    time.sleep(3.0)
    hop_to_grid(s, args.hop)
    if args.game_mode in ("hd", "fury") or args.dismiss_popup:
        time.sleep(3.0)
        dismiss_popup(s)
    if args.craft_tap:
        # Home, Team, the craft's cell, then the two confirm ticks back to the map; the pick is what the next event races.
        for point in (HOME_BUTTON, TEAM_TILE, tuple(args.craft_tap), CONFIRM, CONFIRM):
            s.tap(point)
            time.sleep(4.0)
        s.shot("walk-craft.png")
    s.tap(find_node(s, args))
    time.sleep(3.0)
    if args.game_mode in ("hd", "fury"):
        # The HD Campaign's load stalls at 56 to 75 percent unless the craft was confirmed on Select Team first (four cold boots,
        # 2026-10-26): the wrench opens it on the default craft (Feisar HD), its check mark returns to the map, the node again.
        s.tap(HD_SELECT_TEAM)
        time.sleep(3.0)
        for point in args.team_taps:
            s.tap(point)
            time.sleep(1.5)
        s.shot("walk-team.png")
        s.tap(CONFIRM)
        time.sleep(3.0)
        dismiss_popup(s)
        s.tap(find_node(s, args, near=RECENTRED_NODE))
        time.sleep(3.0)
    # A node tapped while the map still pans in opens nothing, and Play's point is then the map's own mode button: tap until the card is up.
    for _ in range(3):
        if card_up(s.shot("walk-node.png")):
            break
        s.tap(find_node(s, args, near=RECENTRED_NODE if args.game_mode in ("hd", "fury") else None))
        time.sleep(3.0)
    s.shot("walk-node.png")
    s.tap(CONFIRM)  # Play
    time.sleep(3.0)
    s.shot("walk-play.png")
    s.tap(CONFIRM)  # the mode card
    # The menus are light (0.7-0.9 mean luma), the loading screen 0.9, the flyby and the race dark (0.2-0.4).
    # The HD Campaign's event card is a blurred picture of the circuit behind a white panel (mean luma under 0.55 long before
    # the load), so the load is not told by luma there: wait it out blind (about 6 s once the craft is confirmed), then the
    # tap loop below waits for the HUD itself.
    if args.game_mode == "single":
        s.wait("the load to finish (a dark frame after the light menus and loading screen)", lambda f: mean_luma(f) < 0.55,
               args.load_timeout, every=2.0, name="walk-load.png")
    else:
        time.sleep(args.load_wait)
    # The ship flyby holds a check mark at the bottom right until it is tapped; the first tap may land on the load's tail.
    for _ in range(6):
        s.tap(CONFIRM)
        time.sleep(1.5)
        frame = s.shot("walk-hud.png")
        if hud_up(frame) or (args.zone_capture and zone_hud_up(frame)):
            return
    boot_stalled(args, "waiting for the HUD after the flyby", s.frames / "walk-hud.png")


#: A scenery node of 2048 keeps its running time twice, 0x40 apart (`node + 0x80` and `node + 0xc0` in the nodes read, Vita3K, 2026-11-18): the clock
#: is the value that about a thousand such pairs share (`docs/ghidra/functions/vita-2048-eu-v104/world-clock.md`).
CLOCK_PAIR_STRIDE = 0x40
#: How many nodes of the dominant group a cache keeps, as on HD (`rpcs3_hd_field.CLOCK_SAMPLE`).
CLOCK_SAMPLE = 24
#: The fewest pairs a value must head to be taken for the clock (the race load has some 1000; constants repeat in tens).
CLOCK_MIN_NODES = 200


def scan_scenery_clock(pid, exclude=()):
    """The guest addresses of the scenery nodes' running time and its value: every float of 1 to 100000 that is not a whole number and is
    repeated bit for bit 0x40 bytes on, counted by value across the guest's read-write memory; the most common value is the clock (a
    constant repeats in tens of nodes, the clock in about a thousand; the values in `exclude`, float bit patterns of clocks of freed nodes,
    are left out). `groups` lists every value that heads at least `CLOCK_MIN_NODES` pairs. Returns `{"time_s", "nodes", "total", "addresses"}` or None. Needs numpy
    and a Vita3K that is this process's child (reads `/proc/<pid>/mem`, 2 to 10 s)."""
    import numpy as np
    from collections import Counter
    mem = open("/proc/%d/mem" % pid, "rb", 0)
    counts = Counter()
    where = {}
    chunk = 1 << 24
    for line in open("/proc/%d/maps" % pid):
        span, perms = line.split()[:2]
        lo, hi = (int(v, 16) for v in span.split("-"))
        if not perms.startswith("rw") or not HOST_WINDOW[0] <= lo < HOST_WINDOW[1]:
            continue
        for start in range(lo, hi, chunk):
            try:
                mem.seek(start)
                data = mem.read(min(chunk + CLOCK_PAIR_STRIDE, hi - start))
            except OSError:
                continue
            u = np.frombuffer(data[: len(data) // 4 * 4], dtype="<u4")
            n = len(u) - CLOCK_PAIR_STRIDE // 4
            if n <= 0:
                continue
            f = u.view("<f4")[:n]
            with np.errstate(all="ignore"):
                m = (u[:n] == u[CLOCK_PAIR_STRIDE // 4:CLOCK_PAIR_STRIDE // 4 + n]) & np.isfinite(f) & (f > 1.0) & (f < 1e5) & (f != np.floor(f))
            idx = np.nonzero(m)[0]
            if not len(idx):
                continue
            vals, cnt = np.unique(u[idx], return_counts=True)
            for v, c in zip(vals.tolist(), cnt.tolist()):
                counts[v] += c
            for i in idx[:4096].tolist():
                bucket = where.setdefault(int(u[i]), [])
                if len(bucket) < CLOCK_SAMPLE:
                    bucket.append(start + 4 * i - HOST_WINDOW[0])
    if not counts:
        return None
    for bits in exclude:
        counts.pop(bits, None)
    if not counts:
        return None
    value, n = counts.most_common(1)[0]
    if n < CLOCK_MIN_NODES:
        return None
    import struct
    return {"time_s": struct.unpack("<f", struct.pack("<I", value))[0], "nodes": n, "total": sum(counts.values()), "addresses": where.get(value, []),
            "groups": sorted(v for v, c in counts.items() if c >= CLOCK_MIN_NODES),
            "group_addresses": {v: where.get(v, []) for v, c in counts.items() if c >= CLOCK_MIN_NODES}}


def median_step(second, first):
    """The median of the per-node moves between two reads, None when a group has no node to read (a group whose addresses were not kept)."""
    steps = sorted(b - c for b, c in zip(second, first))
    return steps[len(steps) // 2] if steps else None


def pick_advancing_clock(pid, found, wait=0.6):
    """The group of `found["group_addresses"]` whose value advances with the wall clock, as `found` shape (`time_s`, `addresses`, `nodes`), or None.
    The most common value is not always the clock: a group the race load leaves behind (a freed scene's nodes, a constant 2.0039 s on every
    boot) heads the count and never moves. Two reads `wait` seconds apart; the clock moves by about `wait` (the guest runs at wall rate in a race)."""
    import struct

    def read(addresses):
        with open("/proc/%d/mem" % pid, "rb", 0) as mem:
            vals = []
            for a in addresses:
                mem.seek(HOST_WINDOW[0] + a)
                vals.append(struct.unpack("<f", mem.read(4))[0])
        return vals

    groups = found.get("group_addresses") or {}
    first = {v: read(a) for v, a in groups.items()}
    t0 = time.monotonic()
    time.sleep(wait)
    second = {v: read(a) for v, a in groups.items()}
    dt = time.monotonic() - t0
    best = None
    for v, a in groups.items():
        steps = sorted(b - c for b, c in zip(second[v], first[v]))
        move = steps[len(steps) // 2] if steps else 0.0
        if 0.5 * dt <= move <= 1.5 * dt and (best is None or len(a) > len(best[1])):
            best = (v, a, move, second[v][len(second[v]) // 2])
    found["advancing"] = [{"bits": v, "median_step_s": median_step(second[v], first[v]), "value_s": second[v][len(second[v]) // 2] if second[v] else None}
                          for v in groups]
    found["advancing_wall_s"] = dt
    if best is None:
        return None
    return {**found, "time_s": best[3], "addresses": best[1], "advancing_group_bits": best[0], "advancing_median_step_s": best[2]}


def read_scenery_clock(pid, cache, rescan=True):
    """The scenery clock now, from the nodes `scan_scenery_clock` found (`cache`: a dict the caller keeps; `cache["stale"]` the bit patterns of the
    clocks that were running before a Retry): re-reads their `CLOCK_SAMPLE` addresses (milliseconds). A Retry frees the old race's nodes, whose
    last time stays in memory and still agrees, and loads a new scene whose clock starts again, so the clock to read is the group that is not
    in `stale`. Without nodes that agree (none found yet, or freed) and with `rescan`, the nodes are scanned for again (seconds; at most 8
    scans). Returns the time or None."""
    import struct
    from collections import Counter

    def reread():
        if not cache.get("addresses"):
            return None
        with open("/proc/%d/mem" % pid, "rb", 0) as mem:
            vals = []
            for a in cache["addresses"]:
                mem.seek(HOST_WINDOW[0] + a)
                vals.append(mem.read(4))
                mem.seek(HOST_WINDOW[0] + a + CLOCK_PAIR_STRIDE)
                vals.append(mem.read(4))
        (raw, n), = Counter(vals).most_common(1)
        t = struct.unpack("<f", raw)[0]
        return t if n >= 0.8 * len(vals) and t > 0.0 else None

    t = reread()
    if t is None and rescan and cache.get("scans", 0) < 8:
        found = scan_scenery_clock(pid, cache.get("stale", ()))
        cache["scans"] = cache.get("scans", 0) + 1
        cache.pop("addresses", None)
        if found:
            cache.update(found)
        t = reread()
    return t


def parse_ram_reads(items):
    """`--ram-read NAME=ADDR:TYPE` into `[(name, address, type)]`. TYPE is `f32`, `u32`, `u8` or `hexN` (N bytes as hex); ADDR is a hex
    guest address, or `[PTR]+OFF` for OFF bytes past the u32 stored at PTR."""
    reads = []
    for item in items:
        name, _, rest = item.partition("=")
        addr, _, kind = rest.rpartition(":")
        if not name or not (kind in ("f32", "u32", "u8") or (kind.startswith("hex") and kind[3:].isdigit())):
            sys.exit("--ram-read wants NAME=ADDR:f32|u32|u8|hexN, got %r" % item)
        reads.append((name, parse_guest_address(addr), kind))
    return reads


def read_guest(pid, reads):
    """One sample of every `--ram-read`, read out of Vita3K's guest memory (`/proc/<pid>/mem`, guest + `HOST_WINDOW[0]`); needs a Vita3K
    that is this process's child. Returns `{name: value}`."""
    import struct
    got = {}
    with open("/proc/%d/mem" % pid, "rb", 0) as mem:
        def raw(addr, n):
            mem.seek(HOST_WINDOW[0] + addr)
            return mem.read(n)
        if os.environ.get("OAG_SCAN_LIGHT_UPLOAD") and not LIGHT_SCAN["done"] and struct.unpack("<I", raw(0x816AEEE0, 4))[0] >= 7:
            LIGHT_SCAN["done"] = True
            got["light_scan"] = scan_light_upload(pid)
        for name, addr, kind in reads:
            if isinstance(addr, tuple):
                addr = struct.unpack("<I", raw(addr[0], 4))[0] + addr[1]
            if kind.startswith("hex"):
                got[name] = raw(addr, int(kind[3:])).hex()
                continue
            b = raw(addr, 1 if kind == "u8" else 4)
            got[name] = {"f32": lambda b: struct.unpack("<f", b)[0], "u32": lambda b: struct.unpack("<I", b)[0], "u8": lambda b: b[0]}[kind](b)
    return got


#: `--scan-light-upload`: once, on the first sample that finds the candidate list holding seven or more records (count at guest
#: 0x816aeee0), every place in the guest window holding the grid engine light's uploaded colour (three f16, `3.0, 0.5, 0.1`, then a zero
#: half) or its record's colour (three f32); a hit's 32 bytes either side come back as hex, with its guest address.
LIGHT_SCAN = {"done": False}


def scan_light_upload(pid):
    import struct
    pats = {"f16_colour": bytes.fromhex("00420038662e0000"), "f32_colour": struct.pack("<3f", 3.0, 0.5, 0.1)}
    found = {}
    with open("/proc/%d/maps" % pid) as maps, open("/proc/%d/mem" % pid, "rb", 0) as mem:
        regions = []
        for line in maps:
            f = line.split()
            a, b = [int(x, 16) for x in f[0].split("-")]
            if f[1].startswith("rw") and HOST_WINDOW[0] <= a < HOST_WINDOW[1]:
                regions.append((a, min(b, HOST_WINDOW[1])))
        for name, pat in pats.items():
            hits = []
            for a, b in regions:
                pos = a
                while pos < b:
                    n = min(b - pos, 32 << 20)
                    try:
                        mem.seek(pos)
                        buf = mem.read(n)
                    except OSError:
                        break
                    i = buf.find(pat)
                    while i >= 0:
                        lo = max(0, i - 32)
                        hits.append({"guest": "%#x" % (pos + i - HOST_WINDOW[0]), "context_from": "%#x" % (pos + lo - HOST_WINDOW[0]), "hex": buf[lo:i + len(pat) + 32].hex()})
                        i = buf.find(pat, i + 1)
                    pos += n
            found[name] = hits[:60]
            found[name + "_count"] = len(hits)
    return found


def parse_guest_address(text):
    """A hex guest address, or `[PTR]+OFF` for OFF bytes past the u32 stored at PTR (resolved when it is used)."""
    if text.startswith("["):
        ptr, _, off = text[1:].partition("]")
        return int(ptr, 16), int(off.lstrip("+") or "0", 16)
    return int(text, 16)


def parse_ram_pokes(items, fills):
    """`--ram-poke ADDR=VALUE:f32[@FROM]` and `--ram-fill ADDR=BYTE:STEP:COUNT[@FROM]` into `[(address, kind, payload, from_grab)]`."""
    pokes = []
    for item in items:
        addr, _, rest = item.partition("=")
        rest, _, start = rest.partition("@")
        value, _, kind = rest.partition(":")
        if kind != "f32":
            sys.exit("--ram-poke wants ADDR=VALUE:f32[@FROM], got %r" % item)
        pokes.append((parse_guest_address(addr), "f32", float(value), int(start or 0)))
    for item in fills:
        addr, _, rest = item.partition("=")
        rest, _, start = rest.partition("@")
        parts = rest.split(":")
        if len(parts) != 3:
            sys.exit("--ram-fill wants ADDR=BYTE:STEP:COUNT[@FROM], got %r" % item)
        pokes.append((parse_guest_address(addr), "fill", tuple(int(v, 0) for v in parts), int(start or 0)))
    return pokes


def poke_guest(pid, pokes, grab):
    """Write every `--ram-poke`/`--ram-fill` whose first grab is at or before `grab` into Vita3K's guest memory; needs a Vita3K that is
    this process's child. Returns `{address: value}` of what was written."""
    import struct
    done = {}
    with open("/proc/%d/mem" % pid, "r+b", 0) as mem:
        for addr, kind, payload, start in pokes:
            if grab < start:
                continue
            if isinstance(addr, tuple):
                mem.seek(HOST_WINDOW[0] + addr[0])
                addr = struct.unpack("<I", mem.read(4))[0] + addr[1]
            if kind == "f32":
                mem.seek(HOST_WINDOW[0] + addr)
                mem.write(struct.pack("<f", payload))
            else:
                byte, step, count = payload
                mem.seek(HOST_WINDOW[0] + addr)
                span = bytearray(mem.read(step * count))
                span[::step] = bytes([byte]) * count
                mem.seek(HOST_WINDOW[0] + addr)
                mem.write(span)
            done["%#x" % addr] = payload
    return done


class ZeroHold:
    """`--ram-hold-zero ADDR:LEN`: a thread that keeps LEN bytes at a guest address zero for as long as it runs, polling as fast as Python
    reads `/proc/<pid>/mem`. A list the game rebuilds every frame is written back non-zero by its producers each time; `rewrites` counts
    the polls that found it non-zero (a hold that never saw one proves nothing), `polls` all of them."""

    def __init__(self, pid, addr, length):
        import threading
        self.pid, self.addr, self.length = pid, addr, length
        self.rewrites = self.polls = 0
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self.run, daemon=True)

    def run(self):
        zero = bytes(self.length)
        with open("/proc/%d/mem" % self.pid, "r+b", 0) as mem:
            while not self.stop.is_set():
                mem.seek(HOST_WINDOW[0] + self.addr)
                if mem.read(self.length) != zero:
                    mem.seek(HOST_WINDOW[0] + self.addr)
                    mem.write(zero)
                    self.rewrites += 1
                self.polls += 1


def restart_and_burst(s, count, tag, sample=None, state=None):
    """Pause, Retry, and grab `count` frames back to back; returns `[(t, path)]`, t seconds from the confirm tap. `sample`, when given, is
    called with the grab's index before each grab and its result is returned as a third element, `[(t, path, sample(i))]`. `state`, a dict, gets
    `hud_seen` before each call, so a sample can tell the card and the countdown from the race's own HUD."""
    s.key("Return")
    time.sleep(1.5)
    s.tap(PAUSE_RETRY)
    time.sleep(1.2)
    s.tap(RETRY_YES)
    t0 = time.monotonic()
    s.burst_t0 = t0
    out = []
    hud_seen = False
    last_tap = t0
    for i in range(count):
        path = s.frames / ("%s%03d.png" % (tag, i))
        if state is not None:
            state["hud_seen"] = hud_seen
        got = sample(i) if sample else None
        s.drive.screenshot(s.display, s.wid, path)
        out.append((time.monotonic() - t0, path) + ((got,) if sample else ()))
        # The HD Campaign's event shows its mode card again on a Retry and holds the countdown until the check mark is tapped
        # (seen 2026-11-12, 7 s of card on every frame); tap it until the HUD is up, then stop touching the screen.
        hud_seen = hud_seen or hud_up(path)
        now = time.monotonic()
        if not hud_seen and now - t0 > 1.5 and now - last_tap > 2.0:
            s.tap(CONFIRM)
            last_tap = time.monotonic()
    return out


def pick_grid_frame(burst, offset):
    """The first frame with the HUD up is tick 0 of the countdown; the frame `offset` seconds later is the grid.
    Returns `(index_of_hud, index_picked, t_hud, t_picked)` or None."""
    hud = None
    for i, b in enumerate(burst):
        if hud_up(b[1]):
            hud = i
            break
    if hud is None:
        return None
    t_hud = burst[hud][0]
    picked = min(range(hud, len(burst)), key=lambda i: abs(burst[i][0] - (t_hud + offset)))
    return hud, picked, t_hud, burst[picked][0]


def yellow_hull(path, width=960, height=544):
    """The Feisar hull's yellow livery in the bottom 60% of the frame, columns 150 to 750: `(count, cx, cy, x0, x1, y0, y1)` over the pixels
    that are saturated yellow (r > 0.7, g > 0.55, b < 0.4). The hull is the only large yellow thing there; the HUD is white."""
    top, left, wide = int(height * 0.4), 150, 600
    raw = subprocess.run(["magick", str(path), "-crop", "%dx%d+%d+%d" % (wide, height - top, left, top), "+repage", "-depth", "8", "rgb:-"],
                         capture_output=True, check=True).stdout
    n = cx = cy = 0
    x0, x1, y0, y1 = width, 0, height, 0
    for i in range(0, len(raw), 3):
        r, g, b = raw[i], raw[i + 1], raw[i + 2]
        if r > 178 and g > 140 and b < 102:
            px, py = (i // 3) % wide + left, (i // 3) // wide + top
            n += 1
            cx += px
            cy += py
            x0, x1, y0, y1 = min(x0, px), max(x1, px), min(y0, py), max(y1, py)
    if not n:
        return None
    return {"count": n, "cx": cx / n, "cy": cy / n, "x0": x0, "x1": x1, "y0": y0, "y1": y1}


def craft_offset(theirs, ours):
    """Where the original's hull sits against ours': the offset of the two yellow-livery centroids in px (`dx`, `dy`:
    how far the original's is right of and below ours'), the width and height ratios of their bounding boxes (original
    over ours: above 1 means the original's hull is drawn larger, a nearer camera or a bigger field of view), and the
    pixel counts. Edge correlation is not used: the two hulls differ in shading and a few degrees of yaw, and a
    correlation over mismatched shapes reads near zero whether or not the hulls sit in the same place."""
    a, b = yellow_hull(theirs), yellow_hull(ours)
    if a is None or b is None:
        return {"error": "no yellow hull found in %s" % ("the original" if a is None else "ours")}
    return {"dx": a["cx"] - b["cx"], "dy": a["cy"] - b["cy"],
            "width_ratio": (a["x1"] - a["x0"]) / max(1, b["x1"] - b["x0"]),
            "height_ratio": (a["y1"] - a["y0"]) / max(1, b["y1"] - b["y0"]),
            "original": a, "ours": b}


def run(cmd, **kw):
    print("+", " ".join(str(c) for c in cmd), file=sys.stderr)
    return subprocess.run([str(c) for c in cmd], check=True, **kw)


#: The craft array of 2048's race (eight pointers, `ship+0x7060` the local slot: 0 on the player, `0xffffffff` on the others) and the player's
#: body, `*(ship+0x5f84)`: basis rows at `+0x08`, `+0x18`, `+0x28` (right, up, forward; w 0), position at `+0x38` (w 1), the transpose at `+0x48`,
#: `+0x58`, `+0x68`, linear velocity at `+0x90` (`docs/ghidra/functions/vita-2048-eu-v104/player-body.md`).
CRAFT_ARRAY = 0x818A6BF8
SHIP_BODY = 0x5F84
SHIP_ROLE = 0x7060
SHIP_AI_FLAG = 0x5578
PLACE_PULL_PERIOD_S = 8.0
BODY_BASIS = 0x08
BODY_POS = 0x38
BODY_VEL = 0x90


def read_guest_at(mem, addr, n):
    mem.seek(GUEST_BASE + addr)
    return mem.read(n)


def craft_census(pid):
    """One row per craft-array slot: the ship pointer, its role word, the body pointer, the body's basis row norms and position."""
    import struct
    rows = []
    with open("/proc/%d/mem" % pid, "rb", 0) as mem:
        for slot, ship in enumerate(struct.unpack("<8I", read_guest_at(mem, CRAFT_ARRAY, 32))):
            row = {"slot": slot, "ship": ship}
            if ship:
                row["role"] = struct.unpack("<I", read_guest_at(mem, ship + SHIP_ROLE, 4))[0]
                row["ai_flag"] = struct.unpack("<I", read_guest_at(mem, ship + SHIP_AI_FLAG, 4))[0]
                body = struct.unpack("<I", read_guest_at(mem, ship + SHIP_BODY, 4))[0]
                row["body"] = body
                if body:
                    f = struct.unpack("<12f", read_guest_at(mem, body + BODY_BASIS, 48))
                    row["norms"] = [round(sum(v * v for v in f[i * 4:i * 4 + 3]), 3) for i in range(3)]
                    row["pos"] = [round(v, 1) for v in struct.unpack("<3f", read_guest_at(mem, body + BODY_POS, 12))]
            rows.append(row)
    return rows


def dump_ships(pid, path, size=0x8000):
    """The first `size` bytes of every craft in the array and 0x400 of each body, back to back, to `path` (one record: ship pointer, body pointer, then the bytes)."""
    import struct
    with open("/proc/%d/mem" % pid, "rb", 0) as mem, open(path, "wb") as out:
        for ship in struct.unpack("<8I", read_guest_at(mem, CRAFT_ARRAY, 32)):
            body = struct.unpack("<I", read_guest_at(mem, ship + SHIP_BODY, 4))[0] if ship else 0
            out.write(struct.pack("<II", ship, body))
            out.write(read_guest_at(mem, ship, size) if ship else bytes(size))
            out.write(read_guest_at(mem, body, 0x400) if body else bytes(0x400))


def find_player_body(pid):
    """`(ship, body, census)` of the player's craft, read out of the guest (`/proc/<pid>/mem`, Vita3K this process's child). The player is the one craft
    whose `ship+0x5578` word is 0 (1 on the seven AI craft) and whose body's basis is three unit rows (so a stale array does not pass for the race's).
    The role word `ship+0x7060` is 0 on the player and 0xffffffff on the others on some boots and 0 on all eight on others (Empire Climb and Queens
    Mall, campaign, no Retry), so it is a cross-check only: when it does single out one craft, that craft must be the same one
    (`docs/reverse-engineering/vita3k-capture.md`, "The teleport that works"). Raises RuntimeError when there is not exactly one."""
    census = craft_census(pid)
    found = [r for r in census if r.get("body") and r.get("ai_flag") == 0 and all(abs(n - 1.0) < 0.01 for n in r.get("norms", ()))]
    if len(found) != 1:
        raise RuntimeError("%d craft with ai flag 0 and a unit basis in the array at %#x: %s" % (len(found), CRAFT_ARRAY, json.dumps(census)))
    roles = [r for r in census if r.get("role") == 0]
    if len(roles) == 1 and roles[0]["slot"] != found[0]["slot"]:
        raise RuntimeError("the role word singles out slot %d, the AI flag slot %d: %s" % (roles[0]["slot"], found[0]["slot"], json.dumps(census)))
    return found[0]["ship"], found[0]["body"], census


def body_pose_blob(pos, rows):
    """The bytes of body `+0x08..+0x78` for `pos` and the basis `rows` (right, up, forward, unit): the rows, the position with w 1, the transpose."""
    import struct
    basis = b"".join(struct.pack("<4f", *r, 0.0) for r in rows)
    cols = [tuple(rows[r][c] for r in range(3)) for c in range(3)]
    return basis + struct.pack("<4f", *pos, 1.0) + b"".join(struct.pack("<4f", *c, 0.0) for c in cols)


def read_body_pose(pid, body):
    """`(position, rows, velocity)` of the body now."""
    import struct
    with open("/proc/%d/mem" % pid, "rb", 0) as mem:
        raw = read_guest_at(mem, body + BODY_BASIS, 0x70)
        vel = struct.unpack("<3f", read_guest_at(mem, body + BODY_VEL, 12))
    f = struct.unpack("<28f", raw)
    return f[12:15], [f[0:3], f[4:7], f[8:11]], vel


#: A held pose is "at rest" when one guest tick moves the body less than this, in world units.
REST_TOL = 0.02
#: How long `guest_step` waits for the guest's next tick to move the body (several frames of a slow boot).
REST_TICK_WAIT_S = 0.3
#: A step past this is the guest putting the craft back somewhere (a pull), not the height it keeps: the pose is left alone.
REST_LIMIT = 5.0


def guest_step(pid, body, pos, rows):
    """Writes the pose once and returns how far one guest tick then moves the body (`[dx, dy, dz]`, zero when nothing moved in
    `REST_TICK_WAIT_S`). 2048 sets a craft's height over its floor outright in one tick, so the pose a held body can keep is
    not always the one written (`docs/reverse-engineering/vita3k-capture.md`, "The guest sets the height of a held craft")."""
    import struct
    with open("/proc/%d/mem" % pid, "r+b", 0) as mem:
        mem.seek(GUEST_BASE + body + BODY_BASIS)
        mem.write(body_pose_blob(pos, rows))
        mem.seek(GUEST_BASE + body + BODY_VEL)
        mem.write(bytes(12))
        until = time.monotonic() + REST_TICK_WAIT_S
        while True:
            mem.seek(GUEST_BASE + body + BODY_POS)
            now = struct.unpack("<3f", mem.read(12))
            step = [a - b for a, b in zip(now, pos)]
            if max(map(abs, step)) > REST_TOL / 2 or time.monotonic() > until:
                return step


def rest_pose(pid, body, pos, rows, rows_at, tries=6):
    """The pose near `pos` the guest keeps: `(pos, rows, steps)`. Each try moves the pose by the step one tick made (the median of
    three probes), until a step is under `REST_TOL`; `rows_at(pos)` gives the attitude at the moved pose. Stops after `tries`
    with the last pose, which the hold's own drift check then refuses if it still moves."""
    import statistics
    steps = []
    for _ in range(tries):
        probes = [guest_step(pid, body, pos, rows) for _ in range(3)]
        step = [statistics.median(p[i] for p in probes) for i in range(3)]
        steps.append(step)
        if not REST_TOL <= max(map(abs, step)) < REST_LIMIT:
            break
        pos = tuple(a + b for a, b in zip(pos, step))
        rows = rows_at(pos)
    return pos, rows, steps


#: How far under the player's pose `--hide-rivals` holds the AI craft.
RIVAL_DROP = 3000.0


class PoseHold:
    """Writes a pose into the player's body every few milliseconds on a thread of its own, with the velocity zeroed, so the craft neither falls
    nor flies on while the guest runs (the guest recomputes every world-space copy of the craft, the camera's follow target included, from the
    body on its next tick: `place` at `docs/reverse-engineering/vita3k-capture.md`). `max_drift` is the largest distance, from the second write on (the first read is the jump itself), between
    the position the body held just before a write and the position written (what the guest's own physics moved it by in one interval)."""

    def __init__(self, pid, body, pos, rows, interval=0.004):
        import threading
        self.pid, self.body, self.interval = pid, body, interval
        self.blob = body_pose_blob(pos, rows)
        self.pos = tuple(pos)
        self.stop_flag = threading.Event()
        self.writes = 0
        self.max_drift = 0.0
        self.window_drift = 0.0
        self.pulled = []
        self.pulled_to = []
        self.t0 = time.monotonic()
        self.thread = threading.Thread(target=self.run, daemon=True)

    def mark(self):
        """Starts the window `window_drift` is measured over (the grabs, once the settle is over)."""
        self.window_drift = 0.0

    def run(self):
        import struct
        zero = bytes(12)
        with open("/proc/%d/mem" % self.pid, "r+b", 0) as mem:
            while not self.stop_flag.is_set():
                mem.seek(GUEST_BASE + self.body + BODY_POS)
                now = struct.unpack("<3f", mem.read(12))
                if self.writes:
                    d = sum((a - b) ** 2 for a, b in zip(now, self.pos)) ** 0.5
                    self.max_drift = max(self.max_drift, d)
                    self.window_drift = max(self.window_drift, d)
                    if d > 2.0:
                        self.pulled.append(round(time.monotonic() - self.t0, 2))
                        self.pulled_to.append([round(v, 1) for v in now])
                mem.seek(GUEST_BASE + self.body + BODY_BASIS)
                mem.write(self.blob)
                mem.seek(GUEST_BASE + self.body + BODY_VEL)
                mem.write(zero)
                self.writes += 1
                time.sleep(self.interval)

    def start(self):
        self.thread.start()
        return self

    def stop(self):
        self.stop_flag.set()
        self.thread.join()



def field_stops(s, pid, count, every, clock_cache):
    """`count` stops of the guest `every` seconds apart: in each, a frame, every craft (`vita_2048_field.field_rows`), the race
    manager's time and the scenery clock, then a second frame. The two frames are byte-compared: equal means the picture
    stood still for the reads."""
    import hashlib
    import signal
    import vita_2048_field as vf
    out = []
    for i in range(count):
        os.kill(pid, signal.SIGSTOP)
        try:
            frame = s.shot("field%d.png" % i)
            with open("/proc/%d/mem" % pid, "rb", 0) as mem:
                m = vf.Mem(mem)
                rows = vf.field_rows(m)
                race_time = vf.race_time(m)
            world = read_scenery_clock(pid, clock_cache, rescan=False) if clock_cache else None
            attach_drawn_hulls(rows, scan_hull_matrices(pid))
            after = s.shot("field%d-after.png" % i)
        finally:
            os.kill(pid, signal.SIGCONT)
        same = hashlib.sha256(Path(frame).read_bytes()).digest() == hashlib.sha256(Path(after).read_bytes()).digest()
        out.append({"frame": frame, "rows": rows, "race_time_s": race_time, "world_clock_s": world, "frame_still": same,
                    "t": time.monotonic()})
        print("field stop %d: race time %s, places %s, still %s" % (i, race_time, [r["place"] for r in rows], same), file=sys.stderr, flush=True)
        time.sleep(every)
    return out


def attach_drawn_hulls(rows, hulls, around=8.0):
    """Gives each field row every distinct drawn-hull matrix within `around` units of its body (`copies`: position, unit rows left/up/forward,
    how many copies, how far back along the craft's velocity in seconds): the renderer keeps one per frame in flight, so the frame on screen
    is among them (`vita_2048_field.frame_pose`)."""
    import math
    for r in rows:
        speed = math.sqrt(sum(v * v for v in r["vel"])) or 1.0
        r["copies"] = [{"pos": list(h[1]), "rows": [[v / 0.75 for v in h[2][k * 3:k * 3 + 3]] for k in range(3)], "count": h[0],
                        "back_s": -sum((a - b) * v for a, b, v in zip(h[1], r["pos"], r["vel"])) / speed / speed}
                       for h in hulls if math.dist(h[1], r["pos"]) < around]


def in_view(cam, pos, max_dist=160.0, half_fov=40.0):
    """Whether a craft at `pos` is inside the camera's cone (`cam` is `--camera-pose`'s eye, forward, up)."""
    import math
    d = [p - e for p, e in zip(pos, cam[0:3])]
    dist = math.sqrt(sum(x * x for x in d))
    return 3.0 <= dist <= max_dist and sum(a * b for a, b in zip(d, cam[3:6])) / dist >= math.cos(math.radians(half_fov))


def pick_field_stop(pair, stops, cam, pose):
    """The stop to pair: among those whose frame stood still and whose player is at the held pose, the one with the most rivals
    in view (the latest of a tie). Records every stop's summary."""
    import math
    summary = []
    best, best_key = None, None
    for i, st in enumerate(stops):
        player = [r for r in st["rows"] if r["player"]]
        others = [r for r in st["rows"] if not r["player"]]
        seen = [r["slot"] for r in others if in_view(cam, r["pos"])]
        held = len(player) == 1 and math.dist(player[0]["pos"], pose) < 0.05
        summary.append({"stop": i, "race_time_s": st["race_time_s"], "frame_still": st["frame_still"], "player_held": held,
                        "rivals_in_view": seen, "places": [r["place"] for r in st["rows"]]})
        if held and st["frame_still"]:
            key = (len(seen), i)
            if best_key is None or key > best_key:
                best, best_key = i, key
    pair.rec["original"]["field_stops"] = summary
    pair.check("a stop with the frame still and the player held", best is not None, json.dumps(summary))
    if best is None:
        pair.finish()
    return best


def field_flags(pair, out, stop, team):
    """`field.csv` off one stop and ours' flags for it: `--field-from` (the player as slot 0, the others in racer-table order) and
    `--hud-state` with the place, lap and clocks the player's row holds (`vita_2048_field.hud_numbers`)."""
    import vita_2048_field as vf
    rows = []
    for r in stop["rows"]:
        pos, basis, how = vf.frame_pose(r)
        r["frame_pose"] = {"pos": pos, "rows": basis, "from": how}
        rows.append({"slot": r["slot"], "player": r["player"], "team": r["team"] or "", "left": basis[0], "up": basis[1],
                     "fwd": basis[2], "pos": pos, "vel": r["vel"]})
    teams = ce.write_field_csv(out / "field.csv", rows, with_player=True)
    player = next(r for r in stop["rows"] if r["player"])
    hud = vf.hud_numbers(player)
    start = pair.rec["original"].get("field_health_at_hold")
    shield = 100.0 * player["health"] / start if start else 100.0
    pair.rec["original"]["field"] = [{k: r.get(k) for k in ("slot", "player", "ai_flag", "place", "location", "team", "pos", "vel", "crossings",
                                                             "next_lap_at", "clock", "clock_at_line", "health", "frame_pose", "copies")} for r in stop["rows"]]
    pair.rec["original"]["race_time_s"] = stop["race_time_s"]
    pair.rec["original"]["hud_from_ram"] = {**hud, "shield_pct": shield}
    pair.check_equal("original field size", len(stop["rows"]), 8)
    pair.check("every craft's modellocation maps to a team id", all(r["team"] for r in stop["rows"]),
               ", ".join("%s=%s" % (r["slot"], r["location"]) for r in stop["rows"]))
    pair.check("the player pointer and the AI flag name the same craft", sum(1 for r in stop["rows"] if r["player"]) == 1 and player["ai_flag"] == 0,
               json.dumps([[r["slot"], r["player"], r["ai_flag"]] for r in stop["rows"]]))
    pair.check("the places are 1..N once each", sorted(r["place"] for r in stop["rows"]) == list(range(1, len(stop["rows"]) + 1)),
               str([r["place"] for r in stop["rows"]]))
    if team:
        pair.check_equal("the player's craft (RAM) is the team ours draws", (player["team"] or "").lower(), team.lower())
    pair.rec["ours"]["field_teams"] = teams
    own = [] if team else ["--team", player["team"]]
    lag = vf.HUD_LAG_S
    pair.rec["original"]["hud_lag_s"] = {"value": lag, "basis": "the TOTAL the frame prints against the race clock read in the same stop, "
                                         "0.103 to 0.110 s on ten stops of two Queens Mall boots (race-field.md)"}
    return own + ["--field-from", str(out / "field.csv"), "--field-warmup", "--hud-state", "%d,%d,%.4f,%.4f,%.1f,%.1f" % (
        hud["place"], hud["lap"], max(0.0, hud["lap_s"] - lag), max(0.0, hud["race_s"] - lag), 0.0, shield)]


def place_main(args, out, pair, plat, profile_dir, which, env, s=None):
    """The placed pair: the original is walked into a race, its player's body is written to `--place X,Y,Z,YAW` (ours' `--pose` numbers: the craft's
    position and its yaw off the spline) and held there while the chase camera settles, a frame is grabbed with the clock beside it, and ours is
    drawn at the same pose with `--pose-hold`, the close chase camera rigidly behind it and the original's scenery clock. The original is
    not driven: its race runs (the others fly off the grid) and only the player's craft is held."""
    import math
    import signal
    if args.pilot_assist:
        pair.rec["original"]["pilot_assist"] = args.pilot_assist
        pair.plat = plat = ce.recorded_pilot_assist(pair.rec, plat)
    import rpcs3_place
    if not (args.walk and args.track):
        sys.exit("--place needs --walk (the guest's memory is only open to a Vita3K this script launched) and --track (ours' circuit)")
    if args.place_settle + 1.5 >= PLACE_PULL_PERIOD_S and not args.allow_long_settle:
        sys.exit("--place-settle %g would put the grabs past the guest's periodic pull of the held body (every ~%g s from the hold's start, observed on "
                 "Empire Climb; `docs/reverse-engineering/vita3k-capture.md`, 'The teleport that works'): pass --allow-long-settle to try anyway" % (args.place_settle, PLACE_PULL_PERIOD_S))
    x, y, z, yaw = (float(v) for v in args.place.split(","))
    scratch = out / "ours-profile"
    for sub in ("cfg", "data", "state"):
        (scratch / "profile" / sub).mkdir(parents=True, exist_ok=True)
    def rows_at(at):
        fwd, up = rpcs3_place.our_attitude(args.oag_game, args.source, args.track, [*at, yaw], scratch)
        return rpcs3_place.basis_rows(fwd, up)

    pos = (x, y, z)
    rows = rows_at(pos)
    if s is None:
        s = Session(args.display, out / "frames")
        boot_and_walk(s, args)
    else:
        s.frames = out / "frames"
        s.frames.mkdir(parents=True, exist_ok=True)
    pid = args.vita_pid
    if args.census_seconds:
        t0 = time.monotonic()
        dumped = set()
        while time.monotonic() - t0 < args.census_seconds:
            now = time.monotonic() - t0
            print("census %.1f s: %s" % (now, json.dumps(craft_census(pid))), file=sys.stderr, flush=True)
            for mark in (0.0, 3.0, 8.0):
                if now >= mark and mark not in dumped:
                    dumped.add(mark)
                    dump_ships(pid, out / ("ships-%gs.bin" % mark))
            time.sleep(0.5)
    ship, body, census = find_player_body(pid)
    before = read_body_pose(pid, body)
    if args.field:
        import vita_2048_field as vf
        with open("/proc/%d/mem" % pid, "rb", 0) as mem:
            pair.rec["original"]["field_health_at_hold"] = next(r["health"] for r in vf.field_rows(vf.Mem(mem)) if r["player"])
    print("player ship %#x body %#x at %s before the write" % (ship, body, ["%.1f" % v for v in before[0]]), file=sys.stderr, flush=True)
    hold = PoseHold(pid, body, pos, rows).start()
    hidden = [PoseHold(pid, r["body"], (x, y - RIVAL_DROP, z), rows, interval=0.02).start()
              for r in census if args.hide_rivals and r.get("body") and r.get("ai_flag") == 1]
    try:
        time.sleep(args.place_settle)
        # The guest sets the height itself, so the pose is moved to where it keeps the craft and held there again.
        requested = pos
        hold.stop()
        pulled_before = bool(hold.pulled)
        pos, rows, steps = rest_pose(pid, body, pos, rows, rows_at)
        x, y, z = pos
        hold = PoseHold(pid, body, pos, rows).start()
        if pos != requested:
            print("rested the pose %s by %s" % (["%.2f" % v for v in requested], ["%.3f" % (a - b) for a, b in zip(pos, requested)]), file=sys.stderr, flush=True)
            time.sleep(args.place_settle)
        found = scan_scenery_clock(pid)
        clock_cache = pick_advancing_clock(pid, found) if found else None
        if pulled_before or hold.pulled:
            # The guest puts some poses back on a period (`PLACE_PULL_PERIOD_S`): grab just after one, once the camera is back.
            seen = len(hold.pulled)
            until = time.monotonic() + PLACE_PULL_PERIOD_S + 1.0
            while len(hold.pulled) == seen and time.monotonic() < until:
                time.sleep(0.05)
            time.sleep(1.5)
        hold.mark()
        frames = []
        clock_series = []
        stops = []
        race_series = []
        if args.field:
            stops = field_stops(s, pid, args.field_stops, args.field_every, clock_cache)
            frames = [st["frame"] for st in stops]
            clock_series = [st["world_clock_s"] for st in stops]
        else:
            for i in range(3):
                frames.append(s.shot("place%d.png" % i))
                if args.place_hud:
                    # Read beside the grab: the clock runs on while the pose is held.
                    import vita_2048_field as vf
                    with open("/proc/%d/mem" % pid, "rb", 0) as mem:
                        race_series.append(vf.race_time(vf.Mem(mem)))
                clock_series.append(read_scenery_clock(pid, clock_cache, rescan=False) if clock_cache else None)
                time.sleep(0.3)
        world_clock = clock_series[-1]
        pair.rec["original"]["world_clock"] = {
            "method": "the scan's groups (value shared by >= %d node pairs 0x40 apart) re-read 0.6 s apart: the one that advances by about the wall time; "
                      "its cached addresses re-read right after each grab" % CLOCK_MIN_NODES,
            "groups": (found or {}).get("advancing"), "advancing_group_bits": (clock_cache or {}).get("advancing_group_bits"),
            "series_after_grabs_s": clock_series}
        os.kill(pid, signal.SIGSTOP)
        try:
            held = read_body_pose(pid, body)
            hulls = scan_hull_matrices(pid)
        finally:
            os.kill(pid, signal.SIGCONT)
    finally:
        hold.stop()
        for rival in hidden:
            rival.stop()
    near = [h for h in hulls if math.dist(h[1], pos) < 1.0]
    # With --field the read is the last stop's own, inside its SIGSTOP: the read after the stops can land past the guest's periodic pull.
    read_back = next(r["pos"] for r in stops[-1]["rows"] if r["player"]) if args.field else held[0]
    pair.check("the player's body was written and read back at the pose", math.dist(read_back, pos) < 0.05,
               "read back %s against %s" % (["%.2f" % v for v in read_back], ["%.2f" % v for v in pos]))
    pair.check("the hold kept the body at the pose (largest move the guest made between two writes)", hold.window_drift < 0.05,
               "%.3f units over the grabs; %.3f over all %d writes; %d reads pulled off the pose, the last at %s s of %.1f s" % (
                   hold.window_drift, hold.max_drift, hold.writes, len(hold.pulled), hold.pulled[-1] if hold.pulled else "-", time.monotonic() - hold.t0))
    pair.check("a drawn-hull matrix of the frame's stop is at the pose (the camera and hull follow the body)", bool(near),
               "%d matrices at the pose, the most seen %d times" % (len(near), near[0][0] if near else 0))
    cam, fov = rigid_chase_camera(pos, [v * 0.75 for r in rows for v in r], args.chase)
    chosen = None
    if args.field:
        chosen = pick_field_stop(pair, stops, cam, pos)
        frames = frames[:chosen + 1]
        world_clock = clock_series[chosen]
    shutil.copyfile(frames[-1], out / "theirs.png")
    pair.rec["original"]["emulator"] = dict(plat["emulator"])
    pair.rec["original"]["hull_shake"] = {"state": "patched out", "camera_tripod_shake": "on", **args.hull_shake} if args.hull_shake else "on"
    if args.craft_unlock:
        pair.rec["original"]["craft_unlock"] = args.craft_unlock
    if args.track_rename:
        pair.rec["original"]["track_rename"] = {**args.track_rename, "method": "write to /proc/<pid>/mem of the 0x18-byte track name of each grid cell "
                                                "record (Locked byte at -1, NUL padded, `FUN_810bbfce` +0xea) before the first node was tapped"}
    if hidden:
        pair.rec["original"]["rivals_hidden"] = {"count": len(hidden), "method": "each AI craft's body (the ship whose +0x5578 word is 1) held "
                                                 "%g units under the player's pose, velocity zeroed, for the settle and the grabs" % RIVAL_DROP}
    pair.rec["original"]["placed"] = {
        "pose": {"position": list(pos), "yaw_deg": yaw, "rows_right_up_forward": [list(r) for r in rows]},
        "pose_requested": list(requested), "rest_steps": steps,
        "player": {"ship": ship, "body": body, "slot": next(r["slot"] for r in census if r["ship"] == ship),
                   "census_at_read": census, "role_words_at_read": [r.get("role") for r in census], "ai_flags_at_read": [r.get("ai_flag") for r in census], "before": {"position": list(before[0]), "velocity": list(before[2])},
                   "held": {"position": list(held[0]), "velocity": list(held[2])}},
        "method": "the player's body (*(ship+0x5f84), the ship whose +0x5578 word is 0 while the seven others' is 1) written every %g ms from a thread through /proc/<pid>/mem: basis, position, "
                  "transpose, velocity zeroed; %g s before the first of three grabs 0.3 s apart" % (hold.interval * 1000, args.place_settle),
        "writes": hold.writes, "max_drift": hold.max_drift, "window_drift": hold.window_drift, "pulled_off_pose_at_s": hold.pulled[-20:], "pulled_off_pose_to": hold.pulled_to[-20:], "hull_matrices_at_pose": len(near), "attitude": "ours' --pose rule (spline plus yaw)"}
    pair.rec["original"]["world_clock_s"] = world_clock
    pair.check("the scenery clock was read at the grab", world_clock is not None, "world clock %s" % world_clock)
    race_time = None
    if args.place_hud:
        import vita_2048_field as vf
        if race_series:
            race_time = race_series[-1]
        else:
            with open("/proc/%d/mem" % pid, "rb", 0) as mem:
                race_time = vf.race_time(vf.Mem(mem))
        pair.rec["original"]["race_time_s"] = race_time
    cp.build(pair, args, "scenery", "cold_boot", None,
             {"value": 0, "unit": "ticks", "basis": "not measured on Vita3K: the pose is held, so the picture agrees with the body to the guest's frame",
              "what": "picture against the held body"})
    base = [args.oag_game, args.source, "--race"] + which + ["--ticks", 0] + ce.ours_flags(plat)
    rig = [] if args.place_camera == "chase" else ["--camera-pose=" + ",".join("%.5f" % v for v in cam), "--camera-fov", "%g" % fov]
    flags = ["--pose=%.4f,%.4f,%.4f,%.4f" % (x, y, z, yaw), "--pose-hold"] + rig
    if args.field:
        flags = ["--pose-hold", "--camera-pose=" + ",".join("%.5f" % v for v in cam), "--camera-fov", "%g" % fov]
        flags += field_flags(pair, out, stops[chosen], args.team)
    if race_time is not None:
        import vita_2048_field as vf
        shown = max(0.0, race_time - vf.HUD_LAG_S)
        flags += ["--hud-state", "1,1,%.4f,%.4f,0.0,100.0" % (shown, shown)]
    if world_clock is not None:
        flags += ["--world-clock-offset", "%.3f" % world_clock]
        pair.rec["ours"]["world_clock_offset_s"] = world_clock
    pair.rec["ours"]["flags"] = [str(c) for c in base[2:] + flags]
    pair.rec["ours"]["ticks"] = 0
    pair.rec["ours"]["event"] = args.track
    pair.rec["ours"]["binary"] = ce.binary_record(args.oag_game)
    pair.rec["ours"]["camera"] = {"kind": "ours' own chase camera at tick 0 behind the posed craft" if args.place_camera == "chase" else
                                  "rigid %s chase camera behind the posed craft" % args.chase, "chase": args.chase, **CHASE_BLOCKS[args.chase],
                                  "note": "the original's camera is not read; its eye is sprung, held still for the settle"}
    run(base + flags + ["--screenshot", out / "ours.png"], stdout=subprocess.DEVNULL, env=env)
    got, bad = ce.read_back(plat, profile_dir)
    pair.rec["ours"]["settings_readback"] = got
    for b in bad:
        pair.check("ours settings", False, b)
    pair.check("ours settings read back", not bad, "%d keys equal the profile" % (len(got) - len(bad)))
    pair.check_size("ours", out / "ours.png")
    pair.check_equal("original window size", ce.image_size(out / "theirs.png"), list(plat["output"]))
    if args.place_hud:
        pair.caveat("HUD only: ours is given the original's race clock, place 1 and lap 1; a campaign event's target time and a held pickup's "
                    "icon on the original are not drawn by ours")
    if not args.field and not args.place_hud:
        pair.caveat("the original's HUD shows a running race (clock, lap, position); ours draws none here. The original's AI race on, so another craft "
                    "may be in view")
    run(["magick", "montage", out / "theirs.png", out / "ours.png", "-tile", "2x1", "-geometry", "+2+2", out / "side.png"])
    if args.meta:
        pair.rec["meta"] = json.loads(args.meta)
    pair.finish()
    print("wrote", out / "side.png")


def zone_main(args, out, pair, plat, profile_dir, which, env):
    """The Zone pair: the original is walked into a Zone race and flown (it needs no input), sampled in flight (`zone_capture`), and ours is
    drawn at tick 0 on the original's hull matrix with `--hud-state ...,ZONE,SCORE,...` and `--zone-stage`, the way `rpcs3-hd-pair.py --zone`
    does. Two invocations: `--zone-capture SECONDS` (with `--walk`) leaves `zone-frames/`; the frame with the zone wanted is read by eye, and
    `--zone ZONE,SCORE,STAGE --zone-frame N` (with `--zone-from DIR` to reuse a capture) builds the pair from it. A sample that
    carries `levels` hands the original's visualiser levels to ours as `--zone-bands`/`--zone-bands-raw`."""
    if not args.track:
        sys.exit("a Zone pair needs --track (ours races the circuit the original's Zone event is on)")
    src = (args.zone_from or out).resolve()
    meta_path = src / "zone-capture.json"
    if args.zone_capture:
        if not args.walk:
            sys.exit("--zone-capture needs --walk: the guest's memory is only open to a Vita3K this script launched")
        s = Session(args.display, out / "frames")
        boot_and_walk(s, args)
        samples = zone_capture(s, args.vita_pid, out, args.zone_capture, args.zone_interval)
        meta_path = out / "zone-capture.json"
        meta_path.write_text(json.dumps({"hull_shake": args.hull_shake, "track_rename": args.track_rename, "craft_unlock": args.craft_unlock, "samples": len(samples), "game_mode": args.game_mode, "node": list(args.node),
                                         "emulator": dict(plat["emulator"])}, indent=1))
        print("wrote %d samples under %s; read them, then rerun with --zone ZONE,SCORE,STAGE --zone-frame N --zone-from %s" % (
            len(samples), out / "zone-frames", out), file=sys.stderr)
        if not args.zone:
            return
        src = out
    if args.zone_frame is None:
        sys.exit("--zone wants --zone-frame N (the sample under zone-frames/ whose HUD shows the zone)")
    cap = json.loads(meta_path.read_text()) if meta_path.exists() else {}
    zbits = args.zone.split(",")
    zone_n, zone_score = int(zbits[0]), int(zbits[1])
    if len(zbits) < 3:
        sys.exit("--zone wants ZONE,SCORE,STAGE: at tick 0 an unpinned stage is the sweep's commit frame (a white-out)")
    stage = zbits[2]
    sample = json.loads((src / "zone-frames" / ("%03d.json" % args.zone_frame)).read_text())
    if not sample["hulls"]:
        sys.exit("sample %03d has no hull matrix: pick another" % args.zone_frame)
    # the guest's memory also holds hull matrices that never move (a parked model, a menu craft) and show up at the same place in every
    # sample: the craft is the most frequent candidate that no other sample repeats
    seen = {}
    for other in sorted((src / "zone-frames").glob("*.json")):
        if other.name != "%03d.json" % args.zone_frame:
            for c in json.loads(other.read_text())["hulls"]:
                seen[tuple(round(v, 1) for v in c["position"])] = seen.get(tuple(round(v, 1) for v in c["position"]), 0) + 1
    moving = [c for c in sample["hulls"] if not seen.get(tuple(round(v, 1) for v in c["position"]))]
    if args.zone_hull is not None:
        hull = sample["hulls"][args.zone_hull]
    elif moving:
        hull = moving[0]
    else:
        sys.exit("every hull candidate of sample %03d repeats in another sample (static): pick another sample" % args.zone_frame)
    shutil.copyfile(src / "zone-frames" / ("%03d.png" % args.zone_frame), out / "theirs.png")
    pair.rec["original"]["emulator"] = dict(plat["emulator"])
    pair.rec["original"]["hull_shake"] = (
        {"state": "patched out", "camera_tripod_shake": "on", **cap["hull_shake"]} if cap.get("hull_shake") else "on")
    if cap.get("craft_unlock"):
        pair.rec["original"]["craft_unlock"] = cap.get("craft_unlock")
    if cap.get("track_rename"):
        pair.rec["original"]["track_rename"] = {**cap["track_rename"], "method": "write to /proc/<pid>/mem of the 0x18-byte track name of each grid cell "
                                                "record (Locked byte at -1, NUL padded, `FUN_810bbfce` +0xea) before the first node was tapped; the "
                                                "event is a substituted one: the HD Campaign's Vineta K Zone cell, flown on the circuit written there"}
    pair.rec["original"]["zone"] = {
        "zone": zone_n, "score": zone_score, "stage_pinned": stage, "sample": args.zone_frame,
        "source": "read off the original's own HUD in the grabbed frame (2048's Zone counters are not located in RAM)"}
    pair.rec["original"]["pose_read"] = {
        "position": hull["position"], "rows_left_up_forward_scaled": hull["rows_left_up_forward_scaled"], "copies": hull["count"],
        "other_candidates": sample["hulls"][1:], "hulls_found": sample["hulls_found"], "wall_s": sample["wall_s"],
        "method": "the guest stopped (SIGSTOP) for the grab and the scan of its memory (/proc/<pid>/mem) for drawn-hull matrices "
                  "(orthonormal rows scaled 0.75, a zero fourth column, then the position); the most frequent is used"}
    pair.rec["original"]["frozen_s"] = sample["frozen_s"]
    pair.check("a hull matrix was read in the grabbed frame's stop", True, "%d candidates, the top one seen %d times" % (sample["hulls_found"], hull["count"]))
    pair.check("the frame shows a Zone race's HUD (the SCORE caption)", zone_hud_up(out / "theirs.png"), "white pixels in the caption box")
    pair.check_equal("original window size", ce.image_size(out / "theirs.png"), list(plat["output"]))
    pair.caveat("Zone state read off the original's HUD by eye (zone %d, score %d), not from RAM; ours runs no ticks, so every effect that needs "
                "history (exhaust, trail) starts cold and the speed readout shows 0; the "
                "original's camera is not read; the guest was stopped for the grab, so its own clock lags the wall clock" % (zone_n, zone_score))
    if args.zone_camera == "chase":
        pair.caveat("ours' camera is its own chase camera at its rest position behind the posed craft; the original's camera is not read and is sprung")
    pair.caveat("Pilot Assist's indicator is drawn on neither frame although the profile pins it on: the original's setting was not read for this pair")
    cp.build(pair, args, "zone", "cold_boot",  None,
             {"value": 0, "unit": "ticks", "basis": "not measured on Vita3K: the guest is stopped at the grab and the matrix read in the same stop, "
              "so the pose is the one the last submitted frame was drawn from; the picture on the glass may be one frame older",
              "what": "picture against the hull matrix"})
    ours_trace = out / "ours-trace.csv"
    run([args.oag_game, args.source, "--race"] + which + ["--ticks", 1, "--no-audio", "--no-hull-shake", "--trace-out", ours_trace],
        stdout=subprocess.DEVNULL, env=env)
    pose_csv = out / "original-pose.csv"
    write_pose_csv(ours_trace, (hull["position"], hull["rows_left_up_forward_scaled"]), pose_csv)
    pair.rec["ours"]["ticks"] = 0
    pair.rec["ours"]["event"] = args.track
    pair.rec["ours"]["binary"] = ce.binary_record(args.oag_game)
    base = [args.oag_game, args.source, "--race"] + which + ["--ticks", 0] + ce.ours_flags(plat)
    hud = ["--hud-state", "1,1,0,0,0,%g,0,%d,%d,0" % (args.zone_shield, zone_n, zone_score)]
    hud += ["--zone-stage", stage]
    levels = sample.get("levels")
    if levels:
        pair.rec["original"]["zone_levels"] = {**{k: levels[k] for k in ("held", "raw", "gain")},
                                               "method": "16 f32 at %#x and %#x, the gain at %#x, in the grab's own stop; the picture may be a frame "
                                                         "older than the levels (held decays 0.1 a frame)" % (ZONE_BANDS_HELD, ZONE_BANDS_RAW, ZONE_BANDS_GAIN)}
        hud += ["--zone-bands", ",".join("%.6g" % max(0.0, v) for v in levels["held"]),
                "--zone-bands-raw", ",".join("%.6g" % max(0.0, v) for v in levels["raw"])]
    if args.zone_camera == "rigid":
        import math
        import rpcs3_place
        pos, rows = hull["position"], hull["rows_left_up_forward_scaled"]
        theirs_fwd = [v / math.dist(rows[6:9], (0, 0, 0)) for v in rows[6:9]]
        theirs_up = [v / math.dist(rows[3:6], (0, 0, 0)) for v in rows[3:6]]
        # `--pose x,y,z,yaw` takes its attitude from the nearest spline sample plus the yaw, so the original's pitch and roll off the spline are
        # not carried; the yaw is solved against ours' own attitude there, the way `rpcs3-hd-pair.py` does
        track = args.track
        scratch = out / "ours-profile"
        (scratch / "profile").mkdir(parents=True, exist_ok=True)
        for sub in ("cfg", "data", "state"):
            (scratch / "profile" / sub).mkdir(exist_ok=True)
        spline_fwd, spline_up = rpcs3_place.our_attitude(args.oag_game, args.source, track, list(pos), scratch)
        cross = (spline_fwd[1] * theirs_fwd[2] - spline_fwd[2] * theirs_fwd[1], spline_fwd[2] * theirs_fwd[0] - spline_fwd[0] * theirs_fwd[2],
                 spline_fwd[0] * theirs_fwd[1] - spline_fwd[1] * theirs_fwd[0])
        yaw0 = math.degrees(math.atan2(sum(a * b for a, b in zip(spline_up, cross)), sum(a * b for a, b in zip(spline_fwd, theirs_fwd))))
        best = None
        for cand in (yaw0, -yaw0):
            fwd, up = rpcs3_place.our_attitude(args.oag_game, args.source, track, list(pos) + [cand], scratch)
            agree = sum(a * b for a, b in zip(fwd, theirs_fwd))
            if best is None or agree > best[1]:
                best = (cand, agree, up)
        yaw, agree, our_up = best
        tilt = math.degrees(math.acos(max(-1.0, min(1.0, sum(a * b for a, b in zip(theirs_up, our_up))))))
        pair.rec["ours"]["yaw_deg"] = yaw
        pair.rec["ours"]["forward_agreement"] = agree
        pair.rec["ours"]["uncarried_tilt_deg"] = tilt
        print("yaw %.3f deg, forward agreement %.6f, uncarried tilt %.2f deg" % (yaw, agree, tilt), file=sys.stderr)
        pair.check("ours' hull points along the original's (forward agreement)", agree > 0.99, "dot %.5f, yaw %.2f deg" % (agree, yaw))
        cam, fov = rigid_chase_camera(pos, rows, args.chase)
        flags = ["--pose=%.4f,%.4f,%.4f,%.4f" % (pos[0], pos[1], pos[2], yaw), "--camera-pose=" + ",".join("%.5f" % v for v in cam),
                 "--camera-fov", "%g" % fov] + hud
        pair.rec["ours"]["camera"] = {"kind": "rigid %s chase camera derived from the hull matrix" % args.chase, "chase": args.chase, **CHASE_BLOCKS[args.chase],
                                      "note": "the original's camera is not read; the spring is not applied"}
        c = CHASE_BLOCKS[args.chase]
        pair.caveat("ours' camera is the %s chase rig placed rigidly behind the original's hull (eye %g up and %g back, look-at %g up and %g ahead, "
                    "fov %g), not the original's own camera, which is not read: the original's eye is sprung; the hull's pitch and roll off the "
                    "spline are not carried (%.1f degrees between the two ups)" % (args.chase, c["eye_up"], c["eye_back"], c["look_up"], c["look_ahead"],
                                                                                   c["fov"], tilt))
    else:
        flags = ["--pose-from", pose_csv, "--pose-hold"] + hud
    pair.rec["ours"]["flags"] = [str(c) for c in base[2:] + flags]
    run(base + flags + ["--screenshot", out / "ours.png"], stdout=subprocess.DEVNULL, env=env)
    got, bad = ce.read_back(plat, profile_dir)
    pair.rec["ours"]["settings_readback"] = got
    for b in bad:
        pair.check("ours settings", False, b)
    pair.check("ours settings read back", not bad, "%d keys equal the profile" % (len(got) - len(bad)))
    pair.check_size("ours", out / "ours.png")
    run(["magick", "montage", out / "theirs.png", out / "ours.png", "-tile", "2x1", "-geometry", "+2+2", out / "side.png"])
    if args.meta:
        pair.rec["meta"] = json.loads(args.meta)
    pair.finish()
    print("wrote", out / "side.png")


def grid_main(args, out, pair, plat, profile_dir, which, env, s=None):
    """The grid pair: Retry, a burst through the countdown, and ours at the same tick."""
    ours_trace = None
    if args.read_pose:
        if not args.walk:
            sys.exit("--read-pose needs --walk: the memory can only be read of a Vita3K this script launched")
        # ours' craft at the grid tick, to know where in the original's memory to look and what to compare with
        ours_trace = out / "ours-trace.csv"
        run([args.oag_game, args.source, "--race"] + which + ["--ticks", args.ours_ticks or 179, "--no-audio", "--no-hull-shake",
                                                              "--trace-out", ours_trace], stdout=subprocess.DEVNULL, env=env)
    if s is None:
        s = Session(args.display, out / "frames")
        if args.walk:
            boot_and_walk(s, args)
        else:
            s.window(10.0)
    else:
        s.frames = out / "frames"
        s.frames.mkdir(parents=True, exist_ok=True)
    original_pose = None
    if args.read_pose:
        ours_pos, ours_rows = read_trace_pose(ours_trace)
        found = scan_original_pose(args.vita_pid, ours_pos)
        pair.check("the original's grid pose was found in its memory", bool(found),
                   "%d distinct poses within 6 units of ours' slot; the most frequent seen %d times" % (len(found), found[0][0]) if found else "none")
        if found:
            count, pos, rows = found[0]
            original_pose = {"position": list(pos), "rows_left_up_forward_scaled": list(rows), "seen": count, "others": len(found) - 1}
    reads = parse_ram_reads(args.ram_read)
    pokes = parse_ram_pokes(args.ram_poke, args.ram_fill)
    if (reads or pokes) and not args.walk:
        sys.exit("--ram-read, --ram-poke and --ram-fill need --walk: the memory is only open to a Vita3K this script launched")

    clock_cache = {}
    burst_state = {}
    if args.walk and args.vita_pid:
        # every clock running before the Retry belongs to the race that is about to be freed
        before = scan_scenery_clock(args.vita_pid)
        clock_cache["stale"] = list((before or {}).get("groups", []))
        clock_cache["before_retry_s"] = (before or {}).get("time_s")
        print("scenery clock before the Retry: %s (%d groups held back)" % (clock_cache["before_retry_s"], len(clock_cache["stale"])),
              file=sys.stderr, flush=True)

    def sample(i):
        poked = poke_guest(args.vita_pid, pokes, i) if pokes else {}
        got = {**read_guest(args.vita_pid, reads), **({"poked": poked} if pokes else {})} if reads or pokes else {}
        if args.walk and args.vita_pid:
            # before the race's HUD is up (the Retry's mode card holds the countdown) a stale read may rescan; from the HUD on, never: the
            # countdown is 3 s and a scan seconds
            got["_world_clock_s"] = read_scenery_clock(args.vita_pid, clock_cache, rescan=not burst_state.get("hud_seen"))
            print("scenery clock grab %d: %s (hud %s, scans %s, nodes %s)" % (i, got["_world_clock_s"], burst_state.get("hud_seen"),
                                                                         clock_cache.get("scans"), clock_cache.get("nodes")), file=sys.stderr, flush=True)
        return got
    hold = None
    if args.ram_hold_zero:
        if not (args.walk and args.vita_pid):
            sys.exit("--ram-hold-zero needs --walk: the memory is only open to a Vita3K this script launched")
        h_addr, _, h_len = args.ram_hold_zero.partition(":")
        hold = ZeroHold(args.vita_pid, int(h_addr, 16), int(h_len, 0))
        hold.thread.start()
    sampled = reads or pokes or (args.walk and args.vita_pid and args.clock_min_nodes is None)
    burst = restart_and_burst(s, args.burst, "burst", sample if sampled else None, burst_state)
    if hold:
        hold.stop.set()
        hold.thread.join()
        pair.rec["original"]["ram_hold_zero"] = {"addr": "%#x" % hold.addr, "len": hold.length, "polls": hold.polls, "rewrites_seen": hold.rewrites}
        print("MEASURED ram hold: %d polls, %d found non-zero at %#x" % (hold.polls, hold.rewrites, hold.addr), file=sys.stderr)
    picked = pick_grid_frame(burst, args.grid_seconds)
    pair.check("the countdown's HUD came up after Retry", picked is not None,
               "first HUD frame at %s" % (("%.2f s" % picked[2]) if picked else "none of %d frames" % len(burst)))
    if picked is None:
        pair.finish()
    hud_i, pick_i, t_hud, t_pick = picked
    frame = burst[pick_i][1]
    if reads or pokes:
        pair.rec["original"]["ram_read"] = {
            "method": "/proc/<pid>/mem at guest address + 0x400000000, written (--ram-poke) then read just before each burst grab",
            "addresses": {name: "%s:%s" % (("[%#x]+%#x" % addr) if isinstance(addr, tuple) else "%#x" % addr, kind) for name, addr, kind in reads},
            "at_grid_frame": burst[pick_i][2],
            "series": [{"t": round(b[0] - t_hud, 3), "frame": Path(b[1]).name, **b[2]} for b in burst[hud_i:]]}
        print("MEASURED ram at the grid frame: %s" % json.dumps(burst[pick_i][2]), file=sys.stderr)
    pair.check("the original's memory was only read, never written by --ram-poke, --ram-fill or --ram-hold-zero (a probe is not a reference)",
               not pokes and not hold, "%d write(s) per grab" % len(pokes))
    (out / "theirs.png").write_bytes(Path(frame).read_bytes())
    world_clock = burst[pick_i][2].get("_world_clock_s") if len(burst[pick_i]) > 2 else None
    if args.walk and args.vita_pid and args.clock_min_nodes is not None:
        found = scan_scenery_clock(args.vita_pid)
        now = pick_advancing_clock(args.vita_pid, found) if found else None
        if now:
            since = time.monotonic() - (s.burst_t0 + t_pick)
            world_clock = now["time_s"] - since
            pair.rec["original"]["world_clock"] = {"method": "the advancing group of the scan, read %.2f s after the grid grab and dated back by that; "
                                                   "a solo race's scene has too few nodes for the countdown's own reads" % since,
                                                   "read_s": now["time_s"], "back_dated_s": since, "nodes": now.get("nodes")}
        pair.check("the scenery clock was read after the burst and dated back to the grid frame", world_clock is not None,
                   "world clock %s at the grid frame" % world_clock)
    elif args.walk and args.vita_pid:
        series = [b[2].get("_world_clock_s") for b in burst[hud_i:] if len(b) > 2]
        pair.check("the scenery clock was read at the grid frame (%d nodes agree)" % (clock_cache.get("nodes") or 0),
                   world_clock is not None, "world clock %s at the grid frame" % world_clock)
        steps = [(y - x) for x, y in zip(series, series[1:]) if x is not None and y is not None]
        advanced = sum(steps)
        if advanced <= 0.5:
            pair.caveat("the scenery clock stood still (%.3f s over %d grabs) from the Retry's HUD on: the picture is at that clock" % (advanced, len(steps)))
        pair.rec["original"]["world_clock"] = {"method": "the value ~%d scenery nodes share 0x40 bytes apart, scanned from /proc/<pid>/mem and re-read each grab" % (clock_cache.get("nodes") or 0),
                                               "scans": clock_cache.get("scans"), "advanced_over_burst_s": advanced, "before_retry_s": clock_cache.get("before_retry_s"), "series_s": series}
    pair.rec["original"]["emulator"] = dict(plat["emulator"])
    pair.rec["original"]["hull_shake"] = (
        {"state": "patched out", "camera_tripod_shake": "on", **args.hull_shake} if args.hull_shake else "on")
    if args.craft_unlock:
        pair.rec["original"]["craft_unlock"] = args.craft_unlock
    if args.track_rename:
        pair.rec["original"]["track_rename"] = {**args.track_rename, "method": "write to /proc/<pid>/mem of the 0x18-byte track name of each grid cell record "
                                                "(Locked byte at -1, NUL padded, `FUN_810bbfce` +0xea) before the first node was tapped"}
    pair.rec["original"]["grab"] = {"hud_first_frame_s": t_hud, "grid_frame_s": t_pick, "burst_frames": len(burst),
                                    "burst_interval_s": (burst[-1][0] - burst[0][0]) / (len(burst) - 1),
                                    "grid_offset_s": t_pick - t_hud}
    # the grid is at rest: the frames after the camera settles (0.5 s after the HUD) agree to the animated sign boards
    settled = [b[1] for b in burst[hud_i:] if 0.6 <= b[0] - t_hud <= t_pick - t_hud + 0.01]
    first_settled = settled[0]
    drift = []
    for p in settled[1:]:
        r = subprocess.run(["compare", "-metric", "RMSE", str(first_settled), str(p), "null:"], capture_output=True, text=True)
        drift.append(float(r.stderr.split("(")[1].split(")")[0]))
    pair.rec["original"]["settled_rmse_vs_first_settled_max"] = max(drift) if drift else None
    # the original's chase camera and hull sway through the countdown: the hull's centroid over the settled frames is the
    # spread a single grab sits inside, which the offset to ours is to be read against
    cents = [h for h in (yellow_hull(p) for p in settled[::2]) if h]
    if cents:
        pair.rec["original"]["hull_centroid_range_px"] = {
            "frames": len(cents), "x": [min(h["cx"] for h in cents), max(h["cx"] for h in cents)],
            "y": [min(h["cy"] for h in cents), max(h["cy"] for h in cents)]}
    shot_size = ce.image_size(out / "theirs.png")
    pair.check_equal("original window size", shot_size, list(plat["output"]))
    pair.check("the original's picture is steady across the countdown, hull shake and sign animation only (frames from 0.6 s after the HUD to the grab)",
               bool(drift) and max(drift) < 0.15,
               "largest RMSE of %d later frames against the first settled one: %.3f" % (len(drift), max(drift) if drift else -1))
    cp.build(pair, args, "scenery", "cold_boot" if args.walk else "savestate_restore", None,
             {"value": 0, "unit": "ticks", "basis": "not measured on Vita3K; the grid is at rest, so a pose cannot lag the picture",
              "what": "picture"})

    ticks = args.ours_ticks if args.ours_ticks is not None else round(60 * (t_pick - t_hud))
    pair.rec["ours"]["ticks"] = ticks
    pair.rec["ours"]["event"] = args.track or args.event
    pair.check("ours renders before GO", ticks < ce.go_tick(plat), "tick %d, GO at tick %d" % (ticks, ce.go_tick(plat)))
    pair.rec["ours"]["binary"] = ce.binary_record(args.oag_game)
    base = [args.oag_game, args.source, "--race"] + which + ["--ticks", ticks] + ce.ours_flags(plat)
    if world_clock is not None:
        # the race clock reads zero for the whole countdown, so the world clock is its own offset; ours' clock is ticks / 60 plus the offset
        ours_offset = world_clock - ticks / 60
        base += ["--world-clock-offset", "%.3f" % ours_offset]
        pair.rec["original"]["world_clock_s"] = world_clock
        pair.rec["original"]["world_clock_offset_s"] = world_clock
        pair.rec["ours"]["world_clock_offset_s"] = ours_offset
    base = ce.hud_text_phase_flags(pair.rec, out, base)
    pair.rec["ours"]["flags"] = [str(c) for c in base[2:]]
    run(base + ["--screenshot", out / "ours.png"], stdout=subprocess.DEVNULL, env=env)
    if original_pose:
        pair.rec["original"]["pose_read"] = {
            **original_pose, "method": "float-triple scan of the guest's memory (/proc/<pid>/mem) for the drawn hull's matrix nearest ours' "
            "slot, read on the first countdown of the walk, hull scale 0.75"}
        pair.rec["pose_delta"] = pose_delta(ours_pos, ours_rows, original_pose["position"], original_pose["rows_left_up_forward_scaled"])
        print("MEASURED original minus ours: %s" % json.dumps(pair.rec["pose_delta"]), file=sys.stderr)
        pose_csv = out / "original-pose.csv"
        posed = list(original_pose["position"])
        if args.pose_ours_height:
            posed[1] = ours_pos[1]
        write_pose_csv(ours_trace, (posed, original_pose["rows_left_up_forward_scaled"]), pose_csv)
        run(base + ["--pose-from", pose_csv, "--pose-hold", "--screenshot", out / "ours-original-pose.png"], stdout=subprocess.DEVNULL, env=env)
    got, bad = ce.read_back(plat, profile_dir)
    pair.rec["ours"]["settings_readback"] = got
    for b in bad:
        pair.check("ours settings", False, b)
    pair.check("ours settings read back", not bad, "%d keys equal the profile" % (len(got) - len(bad)))
    pair.check_size("ours", out / "ours.png")
    if args.nose_original and args.nose_ours:
        dx, dy = args.nose_original[0] - args.nose_ours[0], args.nose_original[1] - args.nose_ours[1]
        pair.rec["craft_offset_px"] = {"nose_tip": {"dx": dx, "dy": dy, "original": args.nose_original, "ours": args.nose_ours,
                                                     "read": "by eye, 4x crops, +-1 px"}}
        pair.check("the hull's nose tip is read in both frames", True, "nose tip offset (%+.1f, %+.1f) px, original minus ours" % (dx, dy))
        print("MEASURED nose tip offset (%+.1f, %+.1f) px" % (dx, dy), file=sys.stderr)
        if abs(dx) > 6 or abs(dy) > 6:
            pair.caveat("the grid pose or camera is not matched: nose tip offset (%+.1f, %+.1f) px" % (dx, dy))
    elif args.skip_craft_offset:
        pair.rec["craft_offset_px"] = {"not_measured": "no yellow livery to find and no nose tip read"}
    else:
        off = craft_offset(out / "theirs.png", out / "ours.png")
        pair.rec["craft_offset_px"] = off
        found = "error" not in off
        pair.check("the livery-yellow hull is found in both frames", found, off["error"] if not found else "original %d px, ours %d px" % (
            off["original"]["count"], off["ours"]["count"]))
        if found:
            text = ("hull centroid offset (%+.1f, %+.1f) px, bounding box %.2fx wide, %.2fx high (original over ours)"
                    % (off["dx"], off["dy"], off["width_ratio"], off["height_ratio"]))
            print("MEASURED %s" % text, file=sys.stderr)
            if abs(off["dx"]) > 6 or abs(off["dy"]) > 6 or not 0.9 <= off["width_ratio"] <= 1.1:
                pair.caveat("the grid pose or camera is not matched: " + text)
    run(["magick", "montage", out / "theirs.png", out / "ours.png", "-tile", "2x1", "-geometry", "+2+2", out / "side.png"])
    if args.meta:
        pair.rec["meta"] = json.loads(args.meta)
    pair.finish()
    print("wrote", out / "side.png")


def parser():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--event", default="2048 - Event 2", help="our --event, the campaign event the original was walked into")
    ap.add_argument("--game-mode", choices=sorted(GAME_MODES), default="single",
                    help="the Game Mode tile to open: `single` (Single Player Campaign) or `hd` / `fury` (the DLC campaigns)")
    ap.add_argument("--track", default=None,
                    help="ours races this circuit (`--track <vex entry> --mode`) instead of `--event`: a circuit no campaign event of ours names, "
                         "such as a DLC one (`Data\\art\\published\\DLC1\\environments\\Vineta_K\\track.vex`)")
    ap.add_argument("--mode", default="single_race", help="ours' race mode with --track")
    ap.add_argument("--team", default=None,
                    help="ours' `--team` id; the DLC's HD Campaign flies the HD-derived roster (`Feisar`, under `hdships`), not 2048's own `feisar2048`")
    ap.add_argument("--node", type=int, nargs=2, default=DEFAULT_NODE, metavar=("X", "Y"),
                    help="the event's node on the campaign map, in the 960x544 window")
    ap.add_argument("--node-recentred", type=int, nargs=2, default=None, metavar=("X", "Y"),
                    help="with a DLC campaign and no --node-template: where the node is once the craft was confirmed and the map re-centred on it "
                         "(HD Uplift's Vineta K Zone: 527 297, read off a frame of the same boot layout)")
    ap.add_argument("--node-template", type=Path, default=None,
                    help="a crop of the node's icon (`vita-2048-map-node.py`): the node is found in a fresh frame before each tap instead of at --node")
    ap.add_argument("--load-wait", type=float, default=20.0, help="with a DLC campaign: seconds to wait out the load before the HUD taps (a loaded machine needs more)")
    ap.add_argument("--hop", type=int, nargs=2, action="append", default=[], metavar=("X", "Y"),
                    help="before the node: open the card at this map point and close it, so the map re-centres on the next grid (repeatable)")
    ap.add_argument("--node-pick", type=int, default=0, help="with --node-template: which match, counted from the left (the map shows several nodes of one icon)")
    ap.add_argument("--nose-original", type=float, nargs=2, metavar=("X", "Y"),
                    help="the hull's nose tip in the original's frame, read by eye off a 4x crop: for a craft with no yellow livery to find "
                         "(the HD Campaign's Feisar), where the centroid offset cannot be measured; needs --nose-ours")
    ap.add_argument("--nose-ours", type=float, nargs=2, metavar=("X", "Y"), help="the same in ours' frame")
    ap.add_argument("--no-patch-hull-shake", dest="patch_hull_shake", action="store_false",
                    help="keep the original's drawn-hull shake (default with --walk: patched out in the process's memory, see the docstring)")
    ap.add_argument("--read-pose", action="store_true",
                    help="with --walk (Vita3K this script launched): read the original's grid pose out of the guest's memory and record it against "
                         "ours' (`original.pose_read`, `pose_delta`), and render a second ours with the craft put on the original's pose "
                         "(`ours-original-pose.png`)")
    ap.add_argument("--pose-ours-height", action="store_true",
                    help="with --read-pose: keep ours' own height in the posed render. The drawn node of an HD-derived hull (the DLC's Feisar) "
                         "sits 1.85 units above ours' craft position (floor 33 px off if taken as is); 2048's own hulls agree to 0.05")
    ap.add_argument("--rename-track", nargs=2, metavar=("OLD", "NEW"),
                    help="with --walk: after the Game Mode tile, rewrite the track name of every grid cell record racing OLD in the guest's memory to NEW "
                         "(`Vineta_K Metropia`), so the open first node of the HD Campaign loads NEW in its own mode: the unlock-free route to a circuit "
                         "no open cell races. A pair made so is a substituted event, not an authored one (recorded as `original.track_rename`)")
    ap.add_argument("--craft-tap", type=int, nargs=2, default=None, metavar=("X", "Y"),
                    help="with --walk in the 2048 campaign: patch `ShipModelData_IsUnlocked` in the guest (every craft open, the save not written) "
                         "and pick the cell at X,Y on Select Team before the event is opened (recorded as `original.craft_unlock`)")
    ap.add_argument("--skip-craft-offset", action="store_true",
                    help="do not measure the hull offset (a craft with no yellow livery and no --nose-original): recorded as not measured")
    ap.add_argument("--zone", metavar="ZONE,SCORE,STAGE",
                    help="a Zone pair: ours renders at tick 0 on the original's hull matrix with this zone number and score read off the grabbed "
                         "frame's HUD and the colour-grade stage pinned (`--zone-stage`, unpinned a tick-0 frame is the sweep's commit); needs --zone-frame "
                         "(and --track)")
    ap.add_argument("--zone-capture", type=float, default=0.0, metavar="SECONDS",
                    help="with --walk and a Zone event: sample the race in flight for this long into `zone-frames/` (frame, hull matrices)")
    ap.add_argument("--zone-interval", type=float, default=5.0, help="seconds between two samples (the guest runs between them)")
    ap.add_argument("--zone-camera", choices=("rigid", "chase"), default="chase",
                    help="with --zone: `chase` (default) poses ours' craft on the original's exact hull matrix and keeps ours' own chase camera; `rigid` "
                         "puts the close chase rig at rest behind a craft posed by position and yaw only (the matrix's tilt off the spline is dropped); "
                         "the original's own camera is not read either way")
    ap.add_argument("--zone-shield", type=float, default=100.0, help="with --zone: the shield percent the HUD shows, read off the grabbed frame")
    ap.add_argument("--zone-hull", type=int, default=None, help="with --zone: use this candidate of the sample's list instead of the first moving one")
    ap.add_argument("--zone-frame", type=int, default=None, help="with --zone: the sample whose HUD shows the zone")
    ap.add_argument("--zone-from", type=Path, default=None, help="with --zone: reuse the samples of an earlier --zone-capture run in this directory")
    ap.add_argument("--pilot-assist", choices=("on", "off"), default=None,
                    help="with --place: the original's Pilot Assist where it differs from the profile's (the frame draws its indicator or not)")
    ap.add_argument("--chase", choices=("close", "far"), default="close",
                    help="with --place or --zone rigid: the chase camera the original's profile is on (`CameraP1`; read it off the options screen)")
    ap.add_argument("--place", metavar="X,Y,Z,YAW", default=None,
                    help="with --walk and --track: write the original's player craft to ours' `--pose` X,Y,Z,YAW, hold it there and photograph both "
                         "(`place_main`; the 2048 craft teleport)")
    ap.add_argument("--census-seconds", type=float, default=0.0, help="with --place: print the craft array's role words and bodies every 0.5 s for this long before looking for the player")
    ap.add_argument("--allow-long-settle", action="store_true", help="with --place: allow a --place-settle that reaches the guest's ~8 s pull of the held body")
    ap.add_argument("--place-settle", type=float, default=3.0, help="with --place: seconds the pose is held before the first grab (the chase camera's spring settles)")
    ap.add_argument("--field", action="store_true",
                    help="with --place: grab the frame inside a stop of the guest and read every craft (pose, velocity, team, place, lap, clocks) in "
                         "the same stop (`scripts/vita_2048_field.py`); ours draws that field (`--field-from`) and the HUD's place, lap and clocks")
    ap.add_argument("--field-stops", type=int, default=5, help="with --field: how many stops to take after the settle; the one with the most rivals in view is kept")
    ap.add_argument("--field-every", type=float, default=0.25, help="with --field: seconds the guest runs between two stops")
    ap.add_argument("--walk", action="store_true", help="boot and walk from the title to the HUD (else Vita3K is on a race already)")
    ap.add_argument("--display", type=int, default=int(os.environ.get("OAG_VITA3K_DISPLAY", 0)) or None)
    ap.add_argument("--socket", default=None, help="weston's socket name (with --walk, if the display is not up)")
    ap.add_argument("--boot-timeout", type=float, default=90.0)
    ap.add_argument("--load-timeout", type=float, default=240.0)
    ap.add_argument("--grid-seconds", type=float, default=3.0, help="seconds after the HUD's first frame the grid frame is taken")
    ap.add_argument("--burst", type=int, default=44, help="frames in the countdown burst")
    ap.add_argument("--ours-ticks", type=int, default=None, help="ticks ours renders (default round(60 * the grab's offset))")
    ap.add_argument("--platform", default="2048")
    ap.add_argument("--source", default=str(ROOT / SOURCE))
    ap.add_argument("--oag-game", default=str(ROOT / "target/debug/oag-game"))
    ap.add_argument("--ram-read", action="append", default=[], metavar="NAME=ADDR:TYPE",
                    help="with --walk: read a guest value (f32, u32, u8 or hexN bytes at a hex address, or at `[PTR]+OFF`) after every burst grab "
                         "and record the series")
    ap.add_argument("--ram-poke", action="append", default=[], metavar="ADDR=VALUE:f32[@FROM]",
                    help="with --walk: write an f32 into the guest before every burst grab from grab FROM on (default 0), recorded with the reads; "
                         "a pair made with one is a probe, not a reference")
    ap.add_argument("--ram-fill", action="append", default=[], metavar="ADDR=BYTE:STEP:COUNT[@FROM]",
                    help="with --walk: write BYTE at every STEP-th byte of COUNT, from ADDR (hex, or [PTR]+OFF), before every burst grab from "
                         "grab FROM on; a probe, like --ram-poke")
    ap.add_argument("--dismiss-popup", action="store_true", help="with --walk on a Single Player save that shows a popup (a new ship) over the map: close it before the node tap")
    ap.add_argument("--ram-hold-zero", default=None, metavar="ADDR:LEN",
                    help="with --walk: from the Retry on, a thread keeps LEN bytes at guest ADDR (hex) zero until the burst ends; a probe, like --ram-poke")
    ap.add_argument("--meta", default="", help="JSON object for the manifest: id, title, track, craft, state, note")
    ap.add_argument("--team-tap", type=int, nargs=2, action="append", default=[], dest="team_taps", metavar=("X", "Y"),
                    help="with a DLC campaign: taps on Select Team before its check mark (the tab, then the team's icon), repeatable")
    ap.add_argument("--hide-rivals", action="store_true",
                    help="with --place in a race with a field: hold every AI craft's body far under the track while the player is held, so the "
                         "frame shows the circuit alone")
    ap.add_argument("--place-hud", action="store_true",
                    help="with --place: ours draws the HUD with the original's race clock (place 1, lap 1, speed 0, full shield)")
    ap.add_argument("--clock-min-nodes", type=int, default=None, metavar="N",
                    help="a solo race's scene: the fewest node pairs a scenery-clock value may head (default %d), the advancing group alone being "
                         "taken, and the grid frame's clock dated back from a read after the burst" % CLOCK_MIN_NODES)
    ap.add_argument("--place-camera", choices=("rigid", "chase"), default="rigid",
                    help="with --place: ours draws the rigid chase rig behind the posed craft, or its own chase camera at tick 0 (which puts the hull "
                         "where the original's settled camera does, `docs/tools/compare-page.md`, \"Circuit tours\")")
    cp.add_arguments(ap)
    return ap


def prepare(args):
    """Checks the environment and makes `--out`: `(out, pair, plat, profile_dir, which, env)` for one pair's flow."""
    if args.display is None:
        sys.exit("--display (or OAG_VITA3K_DISPLAY) must name this session's own Xwayland display")
    if "OAG_VITA3K_CACHE" not in os.environ:
        sys.exit("OAG_VITA3K_CACHE must name a directory of this session's own (the drive script's pid file and config live in it)")
    if not os.environ.get("XDG_CONFIG_HOME", "").startswith(str(ce.MAIN / "data" / "scratch")):
        sys.exit("XDG_CONFIG_HOME must be a directory under data/scratch/<lane>/: oag-game persists settings there")
    args.socket = args.socket or "wayland-oag%d" % args.display
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    pair = ce.Pair(args.platform, out)
    plat = pair.plat
    profile_dir = Path(os.environ["XDG_CONFIG_HOME"]).parent
    ce.write_ours_settings(plat, profile_dir)

    args.hull_shake = None
    args.vita_pid = None
    args.track_rename = None
    args.craft_unlock = None
    if args.clock_min_nodes is not None:
        global CLOCK_MIN_NODES
        CLOCK_MIN_NODES = args.clock_min_nodes
    if args.zone or args.zone_capture:
        if args.mode == "single_race":
            args.mode = "zone"
        if args.autopilot is None:
            args.autopilot = "off"  # a Zone race is flown by the game's own Zone rules; no Autopilot pickup is armed
    which = ["--track", args.track, "--mode", args.mode] if args.track else ["--event", args.event]
    which += ["--team", args.team] if args.team else []
    # A DLC campaign's Zone, Time Trial and Elimination races read their `_HD` HUD layouts, which ours draws only with the add-on named
    # (`docs/formats/2048-hud.md`, "The HD Campaign's other modes read different layouts").
    which += ["--add-on-campaign", {"hd": "HD", "fury": "Fury"}[args.game_mode]] if args.track and args.game_mode in ("hd", "fury") else []
    env = {**os.environ, **ce.ours_env(profile_dir)}
    return out, pair, plat, profile_dir, which, env


def main():
    args = parser().parse_args()
    out, pair, plat, profile_dir, which, env = prepare(args)
    if args.zone or args.zone_capture:
        zone_main(args, out, pair, plat, profile_dir, which, env)
        return
    if args.place:
        place_main(args, out, pair, plat, profile_dir, which, env)
        return
    grid_main(args, out, pair, plat, profile_dir, which, env)


if __name__ == "__main__":
    main()
