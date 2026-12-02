#!/usr/bin/env python3
"""Log every call to one function across a Pulse (PSP) countdown that is paused and resumed.

Restarts the race from the pause menu, waits for `ready` (`Scream_StartSound` with
bank SPEECH, cue 11), lets `--pause-at` frames of emulated time go by, presses START
(the pause screen), keeps the pause for `--paused` frames, presses CROSS (CONTINUE) and
logs for `--after` frames more. Every hit of `--bp` (a function entry, for example the
`__sceSasSetPause` stub `0x08a76c54`) is one row: frames since `ready`, the front end's
state, a0-a3. `docs/ui/photo-mode.md`, "What entering stops" is the claim it extends to
the countdown.

    DISPLAY=127.0.0.1:96 uv run --with websocket-client python3 scripts/psp-pause-voices.py \\
        --port 45296 --bp 0x08a76c54 --out hits.tsv

The race must be sitting in a Time Trial (a restored grid state is enough).
"""

import argparse
import importlib.util
import struct
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from ppsspp_debugger import Debugger  # noqa: E402

spec = importlib.util.spec_from_file_location("countdown_cues", HERE / "psp-countdown-cues.py")
cues = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cues)

CYCLES_PER_FRAME = cues.CYCLES_PER_FRAME


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--port", type=int, default=45296)
    ap.add_argument("--bp", type=lambda v: int(v, 0), required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--pause-at", type=float, default=88.0, help="frames after `ready`")
    ap.add_argument("--paused", type=float, default=180.0, help="frames spent paused")
    ap.add_argument("--after", type=float, default=240.0, help="frames logged after the resume")
    ap.add_argument("--no-restart", action="store_true")
    args = ap.parse_args()

    dbg = Debugger(args.port)
    dbg.resume()
    dbg.hold(cross=False)
    if not args.no_restart:
        cues.restart_to_description(dbg)

    dbg.brk()
    dbg.add_breakpoint(cues.START_SOUND)
    dbg.hold(cross=True)
    dbg.call("cpu.resume")
    banks = {}
    ready_cycle = None
    while ready_cycle is None:
        dbg.wait_for_break(cues.START_SOUND, timeout=120.0)
        regs = cues.gpr(dbg)
        index = struct.unpack("<i", struct.pack("<I", regs["a1"]))[0]
        if regs["a0"] not in banks:
            banks[regs["a0"]] = cues.bank_names(dbg, regs["a0"])
        bank = banks[regs["a0"]][0]
        if (bank, index) == ("SPEECH", 11):
            ready_cycle = dbg.call("cpu.status")["ticks"]
            print("ready at cycle", ready_cycle, "state", dbg.state_name(), file=sys.stderr)
        else:
            dbg.call("cpu.resume")
    dbg.remove_breakpoint(cues.START_SOUND)
    dbg.hold(cross=False)
    dbg.add_breakpoint(args.bp)
    dbg.call("cpu.resume")

    rows = []
    stage = "countdown"
    pause_cycle = resume_cycle = None
    released_at = None
    held = None

    def tap(button, now):
        """Hold a button for six frames. `input.buttons.press` gets no reply while a breakpoint
        has the CPU stopped, so the held state is set and cleared from the loop instead."""
        nonlocal held, released_at
        dbg.hold(**{button: True})
        held, released_at = button, now + 6.0
    deadline = time.time() + 240
    while time.time() < deadline:
        try:
            dbg.wait_for_break(args.bp, timeout=0.15)
            status = dbg.call("cpu.status")
            regs = cues.gpr(dbg)
            rows.append(
                (
                    (status["ticks"] - ready_cycle) / CYCLES_PER_FRAME,
                    dbg.state_name(),
                    regs["a0"],
                    regs["a1"],
                    regs["a2"],
                    regs["a3"],
                )
            )
            dbg.call("cpu.resume")
        except TimeoutError:
            pass
        now = (dbg.call("cpu.status")["ticks"] - ready_cycle) / CYCLES_PER_FRAME
        if held and now >= released_at:
            dbg.hold(**{held: False})
            held = None
        if stage == "countdown" and now >= args.pause_at:
            tap("start", now)
            stage = "pressed"
            print("start pressed at frame %.1f" % now, file=sys.stderr)
        elif stage == "pressed" and "Pause" in (dbg.state_name() or ""):
            pause_cycle = now
            stage = "paused"
            print("paused at frame %.1f (%s)" % (now, dbg.state_name()), file=sys.stderr)
        elif stage == "paused" and now >= pause_cycle + args.paused:
            tap("cross", now)
            stage = "resuming"
        elif stage == "resuming" and "Pause" not in (dbg.state_name() or ""):
            resume_cycle = now
            stage = "resumed"
            print("resumed at frame %.1f (%s)" % (now, dbg.state_name()), file=sys.stderr)
        elif stage == "resumed" and now >= resume_cycle + args.after:
            break
    dbg.brk()
    dbg.remove_breakpoint(args.bp)
    dbg.resume()
    dbg.close()
    with args.out.open("w") as f:
        f.write("frame\tstate\ta0\ta1\ta2\ta3\n")
        for frame, state, a0, a1, a2, a3 in rows:
            f.write("%.2f\t%s\t0x%08x\t0x%x\t0x%x\t0x%x\n" % (frame, state, a0, a1, a2, a3))
    print("stage %s, %d hits, pause %s resume %s" % (stage, len(rows), pause_cycle, resume_cycle),
          file=sys.stderr)


if __name__ == "__main__":
    main()
