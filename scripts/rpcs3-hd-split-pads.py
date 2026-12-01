#!/usr/bin/env python3
"""Hold HD/Fury on RPCS3 with two virtual pads and take one command at a time from a FIFO.

    source data/scratch/<lane>/env.sh   # scripts/emu-env.sh, with OAG_PAD_SEAT=N
    uv run --with evdev python3 scripts/rpcs3-hd-split-pads.py <image> <out dir>

The input profile (`<XDG_CONFIG_HOME>/rpcs3/input_configs/global/oag.yml`) needs a `Player 1 Input` block naming
the seat's pad and a `Player 2 Input` block naming the same with a `b` appended; the script creates both pads.
Commands, one per line into `<out>/cmd.fifo`: `p1 BUTTON [settle]`, `p2 BUTTON [settle]`, `shot NAME`
(`grab_with_clock`), `leave`, `wait SECONDS`, `quit`. Results are appended to `<out>/log.jsonl`, with the screen HD
last switched to (`TTY.log`) before and after each press. A fresh PPU cache needs `OAG_EMU_STALL=600`.
"""
import importlib
import json
import os
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
drive = importlib.import_module("rpcs3-drive")
import rpcs3_pad  # noqa: E402

image, out = sys.argv[1], Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
fifo = out / "cmd.fifo"
if fifo.exists():
    fifo.unlink()
os.mkfifo(fifo)


def log(**record):
    record["t"] = time.strftime("%H:%M:%S")
    with open(out / "log.jsonl", "a") as handle:
        handle.write(json.dumps(record) + "\n")
    print(json.dumps(record), flush=True)


pad2 = rpcs3_pad.Pad(name=rpcs3_pad.DEVICE_NAME + "b")
with drive.Session(image, out / "session") as session:
    log(event="started", rpcs3_pid=session.proc.pid, script_pid=os.getpid())
    if not session.wait_for_screen_pressing("Main Menu", 300):
        log(event="no main menu", screen=drive.current_screen())
        sys.exit(1)
    log(event="ready", screen=drive.current_screen())
    running = True
    while running:
        with open(fifo) as handle:
            lines = handle.read().splitlines()
        for line in lines:
            words = line.split()
            if not words:
                continue
            try:
                if words[0] in ("p1", "p2"):
                    pad = session.pad if words[0] == "p1" else pad2
                    was = drive.current_screen()
                    pad.press(words[1], 0.15)
                    time.sleep(float(words[2]) if len(words) > 2 else 3.5)
                    log(pad=words[0], button=words[1], was=was, now=drive.current_screen())
                elif words[0] == "shot":
                    path, clock = drive.grab_with_clock(out / (words[1] + ".png"), trim=True)
                    log(shot=str(path), screen=drive.current_screen())
                elif words[0] == "leave":
                    session.leave_race()
                    time.sleep(4)
                    log(left=True, screen=drive.current_screen())
                elif words[0] == "wait":
                    time.sleep(float(words[1]))
                    log(waited=words[1], screen=drive.current_screen())
                elif words[0] == "quit":
                    running = False
                    break
            except Exception as error:
                log(error=repr(error), line=line)
        log(event="batch done", screen=drive.current_screen())
pad2.close()
log(event="stopped")
