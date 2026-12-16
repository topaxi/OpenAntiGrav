#!/usr/bin/env python3
"""Wipeout 2048 (Vita3K) engine-flare probe: `vita-2048-pair.py`'s walk and burst with its guest read replaced by one that dumps every flare.

    python3 scripts/vita-2048-flare-probe.py OUT.jsonl --out DIR --walk --burst 90 --ram-read x=0x81000000:u32 --oag-game /bin/true ...

(any pair argument; one dummy `--ram-read` switches the sampling on; ours is not run, so `--oag-game /bin/true` ends in a harmless error
after the capture). From the race HUD after the Retry, before each burst grab it writes one JSON line: the eight craft pointers,
`ship+0x5560..0x5660` and the body position of each, the 672 bytes of the query object behind `g_VisQuery`, and the `0x2c0` bytes
of every flare, its node's rows, the drawing camera's rows and view scale, the camera object and each craft's speed
(`docs/ghidra/functions/vita-2048-eu-v104/engine-flare.md`, "The start delay" and "In the race"); after the grab a second line
holds the same reads again (`"after": true`). The flares are the objects with the word `0x813d774d` at `+4`. `FLARE_STOP=1` stops the guest for
each read and continues it after the grab: the guest then barely advances (about 0.002 s of game time per grab), so it freezes the
countdown rather than sampling it.

Use `FLARE_NO_RETRY=1` to grab from the walk's own first grid: the Retry reloads the circuit, and on a loaded machine that
reload has hung at 75 %. `FLARE_HOLD=1` holds accelerate for the whole burst (with `FLARE_NO_RETRY=1`; with the Retry path
it is meant to start after the confirm tap and has not been run).
"""
import importlib.util, json, os, signal, struct, sys, time
import numpy as np
from pathlib import Path

WT = Path(__file__).resolve().parent
sys.path.insert(0, str(WT))
spec = importlib.util.spec_from_file_location("pair", WT / "vita-2048-pair.py")
P = importlib.util.module_from_spec(spec); spec.loader.exec_module(P)

JSONL = Path(sys.argv[1]); sys.argv = [sys.argv[0]] + sys.argv[2:]
VT = 0x813D774D
CRAFT_ARRAY = 0x818A6BF8
VQ_PTR = 0x815249A8
CAMERA_ROWS = 0x815CBD80  # `FUN_81018768`: the drawing camera's four rows, position last
VIEW_INDEX = 0x815192B4
VIEW_SCALES = 0x818AF200  # tan(fov/2) / tan(32.5 deg), by view
CAMERA_PTR = 0x818AF6BC
state = {"objs": None, "t0": time.monotonic()}

def scan(pid):
    mem = open("/proc/%d/mem" % pid, "rb", 0)
    found = []
    for line in open("/proc/%d/maps" % pid):
        span, perms = line.split()[:2]
        lo, hi = (int(v, 16) for v in span.split("-"))
        if not perms.startswith("rw") or not P.HOST_WINDOW[0] <= lo < P.HOST_WINDOW[1]:
            continue
        for start in range(lo, hi, 1 << 24):
            try:
                mem.seek(start); data = mem.read(min(1 << 24, hi - start))
            except OSError:
                continue
            u = np.frombuffer(data[: len(data) // 4 * 4], dtype="<u4")
            for i in np.nonzero(u == VT)[0].tolist():
                found.append(start + 4 * i - 4 - P.GUEST_BASE)
    return found

def rd(mem, a, n):
    mem.seek(P.GUEST_BASE + a); return mem.read(n)

def u32(mem, a):
    return struct.unpack("<I", rd(mem, a, 4))[0]

def snapshot(pid):
    """Everything `EngineFlare_DrawSprite` reads, as raw hex, plus the state that would explain it."""
    rec = {}
    with open("/proc/%d/mem" % pid, "rb", 0) as mem:
        ships = struct.unpack("<8I", rd(mem, CRAFT_ARRAY, 32))
        rec["ships"] = [hex(s) for s in ships]
        rec["ship"] = {}
        for s in ships:
            if s:
                body = u32(mem, s + P.SHIP_BODY)
                move = u32(mem, s + 0x5F84)
                rec["ship"][hex(s)] = {"b5560": rd(mem, s + 0x5560, 0x100).hex(), "body": hex(body),
                                       "pos": rd(mem, body + 0x38, 12).hex() if body else "",
                                       "speed": rd(mem, move + 0x428, 4).hex() if move else ""}
        vq = u32(mem, VQ_PTR)
        rec["vq"] = rd(mem, vq, 672).hex() if vq else ""
        rec["cam"] = rd(mem, CAMERA_ROWS, 64).hex()
        rec["view"] = u32(mem, VIEW_INDEX)
        rec["scales"] = rd(mem, VIEW_SCALES, 16).hex()
        cam = u32(mem, CAMERA_PTR)
        if cam:
            rec["camobj"] = {"flags": u32(mem, cam + 0x30), "mode": u32(mem, cam + 0x3C), "ship": hex(u32(mem, cam + 0x1E8))}
        rec["flares"] = {hex(o): rd(mem, o, 0x2c0).hex() for o in state["objs"]}
        rec["nodes"] = {}
        for o in state["objs"]:
            node = u32(mem, o + 0x34)
            if node:
                rec["nodes"][hex(o)] = rd(mem, node + 0x20, 32).hex()
    return rec

def fake_read_guest(pid, reads):
    if not state.get("hud"):
        return {}
    t = time.monotonic() - state["t0"]
    state["pid"] = pid
    if os.environ.get("FLARE_STOP") == "1":
        os.kill(pid, signal.SIGSTOP)
        state["stopped"] = True
    if state["objs"] is None:
        t1 = time.monotonic()
        state["objs"] = scan(pid)
        print("flare scan: %d objects %s in %.1fs" % (len(state["objs"]), [hex(o) for o in state["objs"]], time.monotonic() - t1), file=sys.stderr, flush=True)
    rec = {"t": round(t, 3)}
    rec.update(snapshot(pid))
    with open(JSONL, "a") as f:
        f.write(json.dumps(rec) + "\n")
    return {"flare_t": rec["t"]}

orig_burst = P.restart_and_burst
def first_grid(s, count, tag, sample=None, st=None):
    """`FLARE_NO_RETRY=1`: grab from the walk's own first grid, with no pause and Retry (a Retry reloads the circuit)."""
    state["hud"] = True
    hold = os.environ.get("FLARE_HOLD") == "1"
    if hold:
        s.drive.hold(s.display, s.wid, "e", True)
    t0 = time.monotonic()
    out = []
    try:
        for i in range(count):
            path = s.frames / ("%s%03d.png" % (tag, i))
            got = sample(i) if sample else None
            s.drive.screenshot(s.display, s.wid, path)
            after = {"after": True, "t": round(time.monotonic() - state["t0"], 3), "frame": path.name}
            after.update(snapshot(state["pid"]))
            with open(JSONL, "a") as f:
                f.write(json.dumps(after) + "\n")
            out.append((time.monotonic() - t0, path) + ((got,) if sample else ()))
    finally:
        if hold:
            s.drive.hold(s.display, s.wid, "e", False)
    return out

def burst(s, count, tag, sample=None, st=None):
    def smp(i):
        state["hud"] = bool(st and st.get("hud_seen")) or state.get("hud")
        got = sample(i) if sample else None
        return got
    orig_shot = s.drive.screenshot
    def shot(*a, **k):
        try:
            return orig_shot(*a, **k)
        finally:
            if state.get("objs") is not None and state.get("pid"):
                try:
                    rec = {"after": True, "t": round(time.monotonic() - state["t0"], 3)}
                    rec.update(snapshot(state["pid"]))
                    with open(JSONL, "a") as f:
                        f.write(json.dumps(rec) + "\n")
                except Exception:
                    pass
            if state.get("stopped"):
                os.kill(state["pid"], signal.SIGCONT)
                state["stopped"] = False
    s.drive.screenshot = shot
    hold = os.environ.get("FLARE_HOLD") == "1"
    try:
        if hold:
            # Accelerate (R1) from before the countdown's HUD to the end of the burst.
            orig_tap = s.tap
            def tap(point, *a, **k):
                orig_tap(point, *a, **k)
                if point == P.RETRY_YES:
                    time.sleep(0.5)
                    s.drive.hold(s.display, s.wid, "e", True)
            s.tap = tap
        return orig_burst(s, count, tag, smp, st)
    finally:
        if hold:
            s.tap = orig_tap
            s.drive.hold(s.display, s.wid, "e", False)
        if state.get("stopped"):
            os.kill(state["pid"], signal.SIGCONT)
P.restart_and_burst = first_grid if os.environ.get("FLARE_NO_RETRY") == "1" else burst
P.read_guest = fake_read_guest
P.read_scenery_clock = lambda *a, **k: None
P.scan_scenery_clock = lambda *a, **k: None
state["t0"] = time.monotonic()
P.main()
