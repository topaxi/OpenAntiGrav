"""Hold the player's craft at a place of a running HD race while RPCS3 keeps running.

The body is written through `/proc/<pid>/mem` (`serve`'s, when attached), with no GDB pause, from a thread
that is stopped before every pause of the capture. The hold is the one `psp-tour.py` needs: the craft keeps the
game's own distance along the surface normal (there is no ground under a jump, so it is put back past
`HOLD_SINK`), its slide along the surface is undone, and the velocity across the surface is zeroed. The basis
rows are written once, at the teleport, and after that the game tilts the hull to the track itself; ours takes
the attitude the original ended with (`docs/tools/compare-page.md`, "HD tours").
"""

import math
import struct
import threading
import time

import rpcs3_place

#: How far along the surface normal the craft may sit off the place before it is put back, units (chosen).
HOLD_SINK = 2.0
#: The front end's frame-luma object; `+0x254` is the adapted luma the exposure follows.
FUNK_LAYER = 0x00C50EE0
ADAPTED_OFFSET = 0x254
#: `ship+0x7014`, the craft's running lap clock, seconds.
LAP_CLOCK_OFFSET = 0x7014


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def hold_step(at, target, up):
    """Where to put a craft that drifted to `at`: `target` with the drift along `up` kept, unless it is too large."""
    off = [a - t for a, t in zip(at, target)]
    along = dot(off, up)
    if abs(along) > HOLD_SINK:
        return tuple(target)
    return tuple(t + along * u for t, u in zip(target, up))


def keep_normal(vel, up):
    """`vel` with everything across the surface removed."""
    along = dot(vel, up)
    return tuple(along * u for u in up)


class Holder:
    """One thread writing the body at about `rate` Hz until `stop`."""

    def __init__(self, open_mem, body, target, up, rate=100.0):
        self.open_mem, self.body, self.target, self.up = open_mem, body, tuple(target), tuple(up)
        self.period = 1.0 / rate
        self.writes = 0
        self.error = None
        self._stop = threading.Event()
        self._thread = None

    def step(self, mem):
        pos = struct.unpack(">3f", mem.rd(self.body + rpcs3_place.B_POS, 12))
        vel = struct.unpack(">3f", mem.rd(self.body + rpcs3_place.B_VELOCITY, 12))
        held = hold_step(pos, self.target, self.up)
        mem.wr(self.body + rpcs3_place.B_POS, struct.pack(">3f", *held))
        mem.wr(self.body + rpcs3_place.B_VELOCITY, struct.pack(">3f", *keep_normal(vel, self.up)))
        self.writes += 1

    def _run(self):
        try:
            mem = self.open_mem()
            while not self._stop.is_set():
                self.step(mem)
                self._stop.wait(self.period)
        except Exception as error:  # noqa: BLE001 - reported to the caller by `stop`
            self.error = error

    def start(self):
        self._stop.clear()
        self._thread = threading.Thread(target=self._run, daemon=True)
        self._thread.start()

    def stop(self):
        self._stop.set()
        if self._thread is not None:
            self._thread.join(timeout=30)
            self._thread = None
        if self.error is not None:
            raise RuntimeError("the hold thread failed: %s" % self.error)


def settle(mem, ship, seconds, timeout_s=240.0, sample_every=0.5):
    """Wait until the race has run `seconds` game seconds and the adapted luma has stopped moving.

    Returns `{"game_s", "wall_s", "adapted": [...], "steady": bool}`. Steady is a change under half a percent
    over the last game second."""
    start_clock = mem.f32(ship + LAP_CLOCK_OFFSET)
    started = time.monotonic()
    samples = []
    while True:
        clock = mem.f32(ship + LAP_CLOCK_OFFSET) - start_clock
        luma = mem.f32(FUNK_LAYER + ADAPTED_OFFSET)
        samples.append((clock, luma))
        older = [l for c, l in samples if c <= clock - 1.0]
        steady = bool(older) and luma > 0 and abs(luma - older[-1]) / luma < 0.005
        if clock >= seconds and steady:
            break
        if time.monotonic() - started > timeout_s:
            break
        time.sleep(sample_every)
    return {"game_s": clock, "wall_s": time.monotonic() - started, "steady": steady,
            "adapted": [round(l, 6) for _, l in samples[-8:]]}


def selftest():
    up = (0.0, 1.0, 0.0)
    assert hold_step((13.0, 6.0, 2.0), (10.0, 5.0, 0.0), up) == (10.0, 6.0, 0.0), "the slide undone, the height kept"
    assert hold_step((10.0, 5.0 - HOLD_SINK - 1.0, 0.0), (10.0, 5.0, 0.0), up) == (10.0, 5.0, 0.0), "a fall is put back"
    assert keep_normal((3.0, -2.0, 1.0), up) == (0.0, -2.0, 0.0)
    tilted = (math.sin(0.5), math.cos(0.5), 0.0)
    off = keep_normal((1.0, 0.0, 0.0), tilted)
    assert abs(dot(off, tilted) - math.sin(0.5)) < 1e-9, "only the normal part stays"
    print("rpcs3_hd_hold selftest: ok")


if __name__ == "__main__":
    import sys
    if sys.argv[1:] != ["selftest"]:
        sys.exit(__doc__)
    selftest()
