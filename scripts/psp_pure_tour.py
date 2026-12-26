"""Wipeout Pure (PSP, USA)'s half of `psp-tour.py`'s title table: the walk that mints a circuit's state and the pair command.

A circuit's state is minted from one base state (a Time Trial on Vineta K in a Feisar, under `data/saves/pure-psp/`): load it,
quit to the Main Menu, and walk to the circuit with the dev-unlock byte written (`psp-pure-walk.py --unlock`), so Beta,
Classic and every team are listed. Loading the state first puts every menu cursor where the walk counts from. See
`docs/tools/compare-page.md`, "Pure (PSP) tours".
"""

import json
import subprocess
import time
from pathlib import Path

import compare_env as ce  # noqa: E402

HERE = Path(__file__).resolve().parent
TITLE = "pure"
PLATFORM = "pure-psp"
SERIAL = "UCUS98612_2.00"
#: Team Selection's rows with the dev-unlock byte written, top to bottom.
TEAM_ROWS = ("Feisar", "Auricom", "Qirex", "AG_Systems", "Piranha", "Assegai", "Triakis", "Harimau", "Zone", "Medievil")
#: The walk mints from this Time Trial state; it is read, never written.
BASE_STATE = ce.MAIN / "data" / "saves" / "pure-psp" / "time-trial-vineta-vector-feisar-restart.ppst"
#: A minted state is saved once the race clock passes this many seconds: past GO, the craft at rest.
MINT_CLOCK_S = 6.0
#: The craft updates a place is held for: Pure updates its craft at 30 Hz, and a craft settling onto a slope takes
#: about 5 s to stop moving.
PLACE_TICKS = 180


def wait_for_debugger(port, timeout=90.0):
    """Wait until a fresh instance answers on its debugger port."""
    from ppsspp_debugger import Debugger
    end = time.time() + timeout
    while True:
        try:
            Debugger(port).close()
            return
        except Exception:  # noqa: BLE001 - the emulator is still booting
            if time.time() > end:
                raise
        time.sleep(2.0)


def state_load(args, emu, state, slot, pair_module):
    # `psp-state.py` clicks the pause menu at its 960x544 positions, and the emulator remembers the 480x272 a pair left.
    pair_module.set_window(960, 544)
    subprocess.run(["uv", "run", "--with", "websocket-client", "python3", str(HERE / "psp-state.py"), "--port", str(args.port),
                    "--home", str(emu.home), "load", str(slot), "--file", str(state), "--serial", SERIAL], env=emu.env, check=True)


def mint(args, emu, circuit, state, work, pair_module):
    """Walk into `circuit` in its ship and save a state at rest on its grid. The pair script's own spawn check refuses a state
    on another circuit."""
    emu.start()
    wait_for_debugger(args.port)
    time.sleep(8.0)  # the pause menu `psp-state.py` clicks is drawn once the boot is past its first screen
    state_load(args, emu, BASE_STATE, 2, pair_module)
    state.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["uv", "run", "--with", "websocket-client", "python3", str(HERE / "psp-pure-walk.py"), "--port", str(args.port),
                    "--home", str(emu.home), "--unlock", "--league", str(circuit["league"]), "--track-index", str(circuit["index"]),
                    "--team-index", str(TEAM_ROWS.index(circuit["ship"])), "--wait-clock", str(MINT_CLOCK_S), "--keep", str(state)],
                   env=emu.env, check=True)
    Path(str(state) + ".json").write_text(json.dumps(
        {"circuit": circuit["id"], "mode": "time_trial", "class": "vector", "team": circuit["ship"]}) + "\n")


def pair_command(args, emu, circuit, state, out, meta, pose, hops):
    cmd = ["uv", "run", "--with", "websocket-client", "python3", str(HERE / "psp-pure-pair.py"), "--port", str(args.port),
           "--home", str(emu.home), "--out", str(out), "--track", circuit["track_dir"], "--class", "vector",
           "--team", circuit["ship"], "--state", str(state), "--oag-game", str(args.oag_game), "--meta", json.dumps(meta),
           "--emulator-binary", str(args.emulator), "--autopilot", "off"]
    if args.emulator_patch:
        cmd += ["--emulator-patch", args.emulator_patch]
    if pose is not None:
        position, forward, up = pose
        cmd += ["--place=" + ",".join(position), "--tangent=" + ",".join(forward), "--up=" + ",".join(up),
                "--place-ticks", str(args.place_ticks)]
        cmd += ["--via=" + ",".join([*p, *f, *u]) for p, f, u in hops]
    elif circuit.get("grid_hull_differs"):
        cmd += ["--hull-differs", circuit["grid_hull_differs"]]
    return cmd
