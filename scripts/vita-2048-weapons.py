#!/usr/bin/env python3
"""A long-lived Wipeout 2048 race in Vita3K that takes commands: the weapon pairs' original side.

    . <private env: HOME, OAG_VITA3K_CACHE, OAG_VITA3K_CONFIG, SDL_AUDIODRIVER=dummy>
    python3 scripts/vita-2048-weapons.py serve --display 94 --socket wayland-oag94 &
    python3 scripts/vita-2048-weapons.py run 'print(shot("a.png"))'     # any python, in the daemon
    python3 scripts/vita-2048-weapons.py run -f probe.py
    python3 scripts/vita-2048-weapons.py quit                          # kills the Vita3K it launched

`/proc/<pid>/mem` is readable only by the launcher (`ptrace_scope` 1), and a boot hangs about every second time, so one
process boots once (hull shake patched out), waits for the game window and keeps the guest open; the walk to a race
is then driven by `run` code. `run` code sees `s` (the `vita-2048-pair.py` `Session`), `pair` (that module), `pid`, `frames`,
`rd(addr, n)`, `wr(addr, data)`, `u32(addr)`, `stop()`, `cont()` and `shot(name)`.
"""

import argparse
import contextlib
import importlib.util
import io
import json
import os
import signal
import socket
import struct
import sys
import time
import traceback
from pathlib import Path

HERE = Path(__file__).resolve().parent


def sock_path():
    path = os.environ.get("OAG_VITA3K_CACHE")
    if not path:
        sys.exit("set OAG_VITA3K_CACHE to a directory of this session's own")
    return Path(path) / "weapons.sock"


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, HERE / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def namespace(pair, session, pid):
    def rd(addr, n):
        with open("/proc/%d/mem" % pid, "rb", 0) as mem:
            return pair.read_guest_at(mem, addr, n)

    def wr(addr, data):
        with open("/proc/%d/mem" % pid, "r+b", 0) as mem:
            mem.seek(pair.GUEST_BASE + addr)
            mem.write(data)

    return {
        "pair": pair,
        "s": session,
        "pid": pid,
        "frames": session.frames,
        "rd": rd,
        "wr": wr,
        "u32": lambda addr: struct.unpack("<I", rd(addr, 4))[0],
        "stop": lambda: os.kill(pid, signal.SIGSTOP),
        "cont": lambda: os.kill(pid, signal.SIGCONT),
        "shot": lambda name: str(session.shot(name)),
        "os": os,
        "time": time,
        "struct": struct,
        "json": json,
    }


def serve(args):
    pair = load("vita_2048_pair", "vita-2048-pair.py")
    frames = Path(os.environ["OAG_VITA3K_CACHE"]) / "frames"
    session = pair.Session(args.display, frames)
    drive = session.drive
    drive.bring_up_display(args.display, args.socket)
    pid = drive.launch_vita3k(pair.TITLE, args.display)
    pair.patch_hull_shake(pid)
    session.window(args.boot_timeout)
    env = namespace(pair, session, pid)
    path = sock_path()
    path.unlink(missing_ok=True)
    server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    server.bind(str(path))
    server.listen(4)
    print("ready, vita3k pid %d" % pid, flush=True)
    while True:
        conn, _ = server.accept()
        with conn:
            request = json.loads(conn.makefile().readline())
            if request["op"] == "quit":
                os.kill(pid, signal.SIGKILL)
                conn.sendall(b'{"out": "killed"}\n')
                return
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                try:
                    exec(compile(request["code"], "<run>", "exec"), env)
                except BaseException:
                    print(traceback.format_exc())
            conn.sendall((json.dumps({"out": out.getvalue()}) + "\n").encode())


def ask(request):
    client = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    client.connect(str(sock_path()))
    client.sendall((json.dumps(request) + "\n").encode())
    print(json.loads(client.makefile().readline())["out"], end="")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="op", required=True)
    p = sub.add_parser("serve")
    p.add_argument("--display", type=int, required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--boot-timeout", type=float, default=150.0)
    r = sub.add_parser("run")
    r.add_argument("code", nargs="?")
    r.add_argument("-f", "--file", type=Path)
    sub.add_parser("quit")
    args = ap.parse_args()
    if args.op == "serve":
        serve(args)
    elif args.op == "quit":
        ask({"op": "quit"})
    else:
        ask({"op": "run", "code": args.file.read_text() if args.file else args.code})


if __name__ == "__main__":
    main()
