#!/usr/bin/env python3
"""Hold the `wipeout_pc` Omega port with two players, one command per FIFO line, for menu measurements.

    python3 scripts/wipeout-pc-omega-pair.py prepare-game --game data/scratch/<lane>/game
    OAG_PAD_SEAT=N python3 scripts/wipeout-pc-omega-split.py data/scratch/<lane>/game data/scratch/<lane>/split

Both players are the port's `GOW3_PAD_FILE` (tokens after `p2` are player 2's, and user 2 stays logged in), so
no virtual pad is made; the seat's SDL filter keeps other agents' pads away. Commands into `<out>/cmd.fifo`:
`p1 BUTTON [settle]`, `p2 BUTTON [settle]`, `shot NAME` (`grim`), `wait SECONDS`, `quit`. The port reports no screen
name, so each result is read from the shot. The port runs in its own headless `sway`.
"""
import importlib.util
import json
import os
import sys
import time
from pathlib import Path

scripts = Path(__file__).resolve().parent
game, out = sys.argv[1], Path(sys.argv[2])
sys.path.insert(0, str(scripts))
spec = importlib.util.spec_from_file_location("omega_pair", scripts / "wipeout-pc-omega-pair.py")
op = importlib.util.module_from_spec(spec)
spec.loader.exec_module(op)

out.mkdir(parents=True, exist_ok=True)
fifo = out / "cmd.fifo"
if fifo.exists():
    fifo.unlink()
os.mkfifo(fifo)
padfile = out / "padfile"
padfile.write_text("p2\n")


def log(**record):
    record["t"] = time.strftime("%H:%M:%S")
    with open(out / "log.jsonl", "a") as handle:
        handle.write(json.dumps(record) + "\n")
    print(json.dumps(record), flush=True)


rig = op.Rig(out / "rig", game, op.ce.MAIN / "data/tools/wipeout_pc", out.resolve().parent.name)
rig.env["GOW3_PAD_FILE"] = str(padfile)
try:
    rig.start_sway()
    rig.write_ini()
    rig.start_port()
    log(event="ready", pids=rig.pids)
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
                    button = words[1]
                    padfile.write_text(("%s p2\n" % button) if words[0] == "p1" else ("p2 %s\n" % button))
                    time.sleep(0.25)
                    padfile.write_text("p2\n")
                    time.sleep(float(words[2]) if len(words) > 2 else 3.0)
                    log(pad=words[0], button=button)
                elif words[0] == "shot":
                    rig.grab(out / (words[1] + ".png"))
                    log(shot=words[1])
                elif words[0] == "wait":
                    time.sleep(float(words[1]))
                    log(waited=words[1])
                elif words[0] == "quit":
                    running = False
                    break
            except Exception as error:
                log(error=repr(error), line=line)
        log(event="batch done")
finally:
    rig.stop()
    log(event="stopped")
