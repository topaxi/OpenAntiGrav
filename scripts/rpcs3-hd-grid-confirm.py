#!/usr/bin/env python3
"""Log which front-end cues Wipeout HD / Fury plays for each press on a flyer screen (RPCS3).

`Grid Selection` is a `FlyerSelection` screen. This reads, around every press:

- the cue calls: breakpoints on `Sound_PlayBankCue` (`0x002ffa58`, cue name in `r5`) and on
  `Sound_PlayNamedCue` (`0x0062c500`, the play routine every bank cue ends in);
- the screen object, taken from `r3` of its update (`0x002308a0`): the pager index
  `+0x128`, and the flags word `+0x34` of its `flyer redirect` (`+0x13c`) and
  `Flyer Pad Lock` (`+0x110`) widgets.

Attach to a running `rpcs3-drive.py --interpreter serve` (`OAG_RPCS3_ATTACH=1`) that sits on
the flyer screen or on `Campaign Selection`. Presses are given as `label:button`, for example
`move:right locked:cross`. Writes `<out>/grid-confirm.json` and one `<label>.png` per press.
"""
import argparse
import importlib.util
import json
import struct
import sys
import threading
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent
sys.path.insert(0, str(REPO))
_spec = importlib.util.spec_from_file_location("rpcs3_drive", REPO / "rpcs3-drive.py")
drive = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(drive)
from rpcs3_debugger import REG_GPR, REG_LR, REG_PC, Debugger  # noqa: E402

SCREEN_UPDATE = 0x002308A0
CUE_BY_NAME = 0x002FFA58
CUE_PLAY = 0x0062C500


def gpr(regs, i):
    return int.from_bytes(regs[REG_GPR + i * 8:REG_GPR + i * 8 + 8], "big") & 0xFFFFFFFF


def u32(dbg, addr):
    return struct.unpack(">I", dbg.read(addr, 4))[0]


def cstr(dbg, addr):
    try:
        return dbg.read(addr, 32).split(b"\0")[0].decode("ascii", "replace")
    except Exception:
        return None


def parked(dbg, addresses):
    for tid in dbg.threads():
        regs = dbg.registers(tid)
        if regs is None:
            continue
        pc = int.from_bytes(regs[REG_PC:REG_PC + 8], "big")
        if pc in addresses:
            return tid, pc, regs
    return None


def run_slice(dbg, seconds):
    """Run for `seconds` or until the stub reports a stop, and leave the target stopped."""
    dbg.resume()
    if dbg.wait_for_stop(seconds) is None:
        dbg.pause()
    dbg.drain(0.1)


def step_over(dbg, tid, address):
    dbg.remove_breakpoint(address)
    dbg.step(tid)
    dbg.pause()
    dbg.add_breakpoint(address)


def find_screen(dbg, seconds=20.0):
    dbg.add_breakpoint(SCREEN_UPDATE)
    try:
        deadline = time.time() + seconds
        while time.time() < deadline:
            run_slice(dbg, 0.2)
            hit = parked(dbg, {SCREEN_UPDATE})
            if hit:
                return gpr(hit[2], 3)
    finally:
        dbg.remove_breakpoint(SCREEN_UPDATE)
    return None


def state(dbg, screen):
    redirect = u32(dbg, screen + 0x13C)
    padlock = u32(dbg, screen + 0x110)
    return {
        "screen": hex(screen),
        "index_128": u32(dbg, screen + 0x128),
        "redirect_flags": hex(u32(dbg, redirect + 0x34)),
        "padlock_flags": hex(u32(dbg, padlock + 0x34)),
    }


def press(session, dbg, button, seconds):
    """Press `button` with the cue breakpoints armed and collect every hit for `seconds`."""
    calls = []
    addresses = {CUE_BY_NAME, CUE_PLAY}
    for address in addresses:
        dbg.add_breakpoint(address)
    thread = threading.Thread(target=lambda: session.pad.press(button, 0.5))
    try:
        started = False
        deadline = time.time() + seconds
        while time.time() < deadline:
            if not started:
                thread.start()
                started = True
            run_slice(dbg, 0.15)
            while True:
                hit = parked(dbg, addresses)
                if not hit:
                    break
                tid, pc, regs = hit
                lr = int.from_bytes(regs[REG_LR:REG_LR + 8], "big")
                call = {"t": round(time.time() - (deadline - seconds), 2), "at": hex(pc), "lr": hex(lr)}
                if pc == CUE_BY_NAME:
                    call["cue"] = cstr(dbg, gpr(regs, 5))
                else:
                    call["args"] = [hex(gpr(regs, i)) for i in (3, 4, 5)]
                calls.append(call)
                step_over(dbg, tid, pc)
        thread.join()
    finally:
        for address in addresses:
            dbg.remove_breakpoint(address)
    return calls


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--image", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--seconds", type=float, default=8.0)
    ap.add_argument("steps", nargs="+", help="label:button")
    args = ap.parse_args()
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    port = int(drive.GDB_SERVER.rsplit(":", 1)[1])
    log = []
    with drive.Session(args.image, str(out / "logs"), interpreter=True) as session:
        if session.guard is not None:
            session.guard.stage("capture:grid-confirm", limit=900)
        dbg = Debugger(port=port)
        try:
            for step in args.steps:
                label, button = step.split(":")
                dbg.pause()
                entry = {"label": label, "button": button, "screen_before": drive.current_screen()}
                screen = find_screen(dbg) if entry["screen_before"].startswith("Grid Selection") else None
                if screen:
                    entry["before"] = state(dbg, screen)
                entry["calls"] = press(session, dbg, button, args.seconds)
                entry["screen_after"] = drive.current_screen()
                if screen and entry["screen_after"].startswith("Grid Selection"):
                    entry["after"] = state(dbg, screen)
                dbg.resume()
                time.sleep(3.0)
                drive.screenshot(out / (label + ".png"), trim=True)
                log.append(entry)
                print(json.dumps(entry), flush=True)
                (out / "grid-confirm.json").write_text(json.dumps(log, indent=1) + "\n")
        finally:
            try:
                dbg.resume()
            except Exception:
                pass
            dbg.close()


if __name__ == "__main__":
    main()
