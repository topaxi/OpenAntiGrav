#!/usr/bin/env python3
"""Drives a PSP over USB through PSPLINK, and refuses what is known to hang it (README.md, "Tests over USB").

usb.py check FILE               is FILE a finished build?
usb.py status                   does PSPLINK answer, and what runs?
usb.py start NAME FILE [WORDS]  starts the build in the folder NAME, WORDS go to its quick.txt
usb.py press NAME WORD...       cross, l+r, down:0.5 (seconds held), wait:2
usb.py snap OUT.bmp             a picture of the screen
usb.py free                     ends a wait for the Media Engine that never ends by itself
usb.py stop                     back to an idle PSPLINK

PSPSH is the path of `pspsh`, PSPHOST the folder `usbhostfs_pc` serves. FILE is an EBOOT.PBP or a .prx."""
import fcntl, os, pathlib, shutil, struct, subprocess, sys, time

PROGRAM, MIXER, ENGINE = "oag_race", "sceSAScore", "SceMediaEngineRpcWait"
# In a build with `--features test-words` alone (race/src/main.rs).
TEST_MARK = b"test words: taken"
BUTTONS = dict(select=1, start=8, up=0x10, right=0x20, down=0x40, left=0x80, l=0x100, r=0x200,
               triangle=0x1000, circle=0x2000, cross=0x4000, square=0x8000)


def host():
    return pathlib.Path(os.environ["PSPHOST"])


def shell(command, seconds=8):
    """PSPLINK's answer, or None if there is none: a hung PSP keeps its USB link up."""
    try:
        done = subprocess.run([os.environ.get("PSPSH", "pspsh"), "-e", command],
                              capture_output=True, timeout=seconds)
    except subprocess.TimeoutExpired:
        return None
    return done.stdout.decode("latin-1")


def modules():
    listed = shell("modlist") if "PSPLink" in (shell("ver") or "") else None
    if listed is None:
        sys.exit("PSPLINK does not answer. Hold the power switch for ten seconds, start PSPLINK again.")
    return listed


def finished(path):
    """The program in `path`. Exits if `fix-prx.py` has not been over it: the PSP hangs on such a file."""
    data = path.read_bytes()
    if data[:4] == b"\0PBP":
        offsets = struct.unpack_from("<8I", data, 8)
        data = data[offsets[6]:offsets[7]]
    if data[:4] != b"\x7fELF":
        sys.exit(f"{path}: no program in it")
    phoff, shoff = struct.unpack_from("<II", data, 28)
    size, count, names = struct.unpack_from("<HHH", data, 46)
    if shoff + size * count > len(data):
        sys.exit(f"{path}: cut off")
    _, start, _, info = struct.unpack_from("<4I", data, phoff)
    text = struct.unpack_from("<10I", data, shoff + names * size)[4]
    for section in range(count):
        name, kind, flags, address, offset = struct.unpack_from("<5I", data, shoff + section * size)
        if not flags & 2 or kind == 8:
            continue
        if offset != start + address:
            sys.exit(f"{path}: not a finished build, fix-prx.py has not run")
        module = data[text + name:].startswith(b".rodata.sceModuleInfo\0")
        if module and info & 0x7FFFFFFF != offset:
            sys.exit(f"{path}: not a finished build, its module info is elsewhere")
    return data


def put(pad, bits):
    with open(pad, "r+b" if pad.exists() else "wb") as file:
        file.write(bits.to_bytes(4, "little") + b"\x80\x80")


def start(name, path, *words):
    data = finished(pathlib.Path(path))
    if TEST_MARK not in data:
        sys.exit(f"{path}: a player's build takes no words and hangs the PSP over USB; "
                 "build it with `./build-race.sh --features test-words`")
    listed = modules()
    for module in (PROGRAM, MIXER):
        if module in listed:
            sys.exit(f"{module} is loaded: usb.py stop first")
    folder = host() / name
    folder.mkdir(exist_ok=True)
    (folder / "new.prx").write_bytes(data)
    (folder / "new.prx").replace(folder / "psp-race.prx")
    put(folder / "pad.bin", 0)
    (folder / "quick.txt").unlink(missing_ok=True)
    if words:
        (folder / "quick.txt").write_text(" ".join(words) + "\n")
    answer = shell(f"ldstart host0:/{name}/psp-race.prx", 20)
    if answer is None or "UID" not in answer:
        sys.exit(f"it did not start: {answer}")
    print(answer.strip())


def press(name, *words):
    pad = host() / name / "pad.bin"
    if not pad.exists():
        sys.exit(f"{pad}: nothing was started there")
    try:
        for word in words:
            keys, _, seconds = word.partition(":")
            if keys == "wait":
                time.sleep(float(seconds or 1))
                continue
            put(pad, sum(BUTTONS[key] for key in keys.split("+")))
            time.sleep(float(seconds or 0.12))
            put(pad, 0)
            time.sleep(0.12)
    finally:
        put(pad, 0)


def snap(out):
    modules()
    shot = host() / "snap.bmp"
    shot.unlink(missing_ok=True)
    shell("scrshot host0:/snap.bmp", 20)
    if not shot.exists():
        sys.exit("no picture")
    shutil.move(shot, out)


def waits_for_engine():
    return "NumWaitThreads: 0x00000000" not in (shell(f"evinfo @{ENGINE}") or "NumWaitThreads: 0x00000000")


def status():
    listed = modules()
    print("PSPLINK answers;", "the race program is loaded" if PROGRAM in listed else "idle")
    if MIXER in listed:
        print("the firmware's mixer is loaded: do not reset")
    if waits_for_engine():
        print("a thread waits for the Media Engine: usb.py free")


def free():
    modules()
    if waits_for_engine():
        shell(f"evset @{ENGINE} 1")
    status()


def stop():
    if MIXER in modules():
        sys.exit(f"{MIXER} is loaded, and a reset may hang. usb.py free, leave the race by its own menu, then again.")
    shell("reset")
    for _ in range(10):
        time.sleep(2)
        if "PSPLink" in (shell("ver", 4) or ""):
            return print("PSPLINK is idle")
    sys.exit("PSPLINK did not come back. Hold the power switch for ten seconds, start PSPLINK again.")


if __name__ == "__main__":
    commands = dict(check=lambda path: finished(pathlib.Path(path)) and print("finished"), status=status,
                    start=start, press=press, snap=snap, free=free, stop=stop)
    if len(sys.argv) < 2 or sys.argv[1] not in commands:
        sys.exit(__doc__)
    if sys.argv[1] not in ("check", "press"):
        # One command at a time: PSPLINK has one shell. A press only writes a file.
        lock = open(host() / ".usb.lock", "w")
        fcntl.flock(lock, fcntl.LOCK_EX)
    commands[sys.argv[1]](*sys.argv[2:])
