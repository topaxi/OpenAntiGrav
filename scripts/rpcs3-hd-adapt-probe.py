#!/usr/bin/env python3
"""One pause on an attached HD race: the adaptation's readback, the screenshot and the scene target.

    OAG_RPCS3_ATTACH=1 uv run --with evdev python3 scripts/rpcs3-hd-adapt-probe.py OUT STEM \\
        --scene-addr 0xC1920000 [--pin-width]

Writes `OUT/STEM-probe.json` (`FunkLayer + 0x25c` the frame's luma, `+0x254` the adapted value, `+0x240` the
reduction's last texel, the drawn width level), `STEM-screen.png` and `STEM-scene.bin` (pitch `0x2000`, 1080 rows,
bytes A R G B). `scripts/hd-adapt-ladder.py OUT STEM` reads them.

`--scene-addr` is the scene target of this boot: the colour offset of the `0x148` surface that takes most of the
frame's draws (`scripts/hd-draw-dump.py`, `scripts/rsx-draw-list.py`), plus `0xC0000000` for local memory
(context `0xfeed0000`). It is read through the GDB stub: RSX local memory reads as zeros through `/proc/<pid>/mem`.
The read takes about three minutes. `--pin-width` clears `0x00c81da4`, a RAM write that holds the scene at
1920 wide (`docs/ghidra/functions/ps3-hdfury-eu/scene-width-throttle.md`).
"""

import argparse
import importlib.util
import json
import os
import struct
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
spec = importlib.util.spec_from_file_location("rpcs3_drive", HERE / "rpcs3-drive.py")
drive = importlib.util.module_from_spec(spec)
spec.loader.exec_module(drive)
from rpcs3_debugger import Debugger  # noqa: E402

GUEST_BASE = 0x300000000
FUNK_LAYER = 0x00C50EE0
WIDTH_LEVEL = 0x00C81B08
THROTTLE_ENABLED = 0x00C81DA4
PITCH = 0x2000
ROWS = 1080


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("out", type=Path)
    parser.add_argument("stem")
    parser.add_argument("--scene-addr", required=True, type=lambda s: int(s, 0))
    parser.add_argument("--pin-width", action="store_true")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)

    mem = drive.RemoteMem(drive.read_session()["socket"])

    def read(addr, n):
        mem.seek(GUEST_BASE + addr)
        return mem.read(n)

    def floats(addr, n):
        return list(struct.unpack(">%df" % n, read(addr, 4 * n)))

    def funk():
        return {
            "luma_25c": floats(FUNK_LAYER + 0x25C, 1)[0],
            "adapted_254": floats(FUNK_LAYER + 0x254, 1)[0],
            "mean_240": floats(FUNK_LAYER + 0x240, 4),
            "width_level": struct.unpack(">I", read(WIDTH_LEVEL, 4))[0],
            "throttle_enabled": read(THROTTLE_ENABLED, 1)[0],
        }

    record = {"ram_writes": [], "scene": {"addr": hex(args.scene_addr), "pitch": PITCH, "height": ROWS}}
    if args.pin_width:
        mem.seek(GUEST_BASE + THROTTLE_ENABLED)
        mem.write(b"\x00")
        record["ram_writes"].append("0x00c81da4 byte = 0 (scene width pinned at 1920)")
        time.sleep(4.0)

    host, port = os.environ["OAG_RPCS3_GDB"].split(":")
    with Debugger(port=int(port), host=host, timeout=300.0) as gdb:
        gdb.pause()
        time.sleep(3.0)
        record["at_pause"] = funk()
        record["screen"], _ = drive.grab_with_clock(str(args.out / (args.stem + "-screen.png")))
        (args.out / (args.stem + "-scene.bin")).write_bytes(gdb.read(args.scene_addr, PITCH * ROWS))
        gdb.resume()
    (args.out / (args.stem + "-probe.json")).write_text(json.dumps(record, indent=1) + "\n")
    print(json.dumps(record, indent=1))


if __name__ == "__main__":
    main()
