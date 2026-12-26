"""Wipeout Pulse PSP (USA)'s weather at a pair's stop: read it for ours, or write it off.

The mist's pattern and the lens's drops are random held state, so two frames only match when ours is told the
original's (`--weather-mist`, `--weather-lens-dry`), or when neither draws any (`--weather-off` here, the
overlay's opacity and the rain, snow and lens draw index written in the original).
`docs/tools/compare-page.md`, "Weather in a pair"; the node and overlay offsets are
`docs/ghidra/functions/psp-pulse-usa/weather.md`.
"""

#: `Weather_Update`, `a0` the weather node; called once a frame on a circuit that authors weather.
WEATHER_UPDATE = 0x088F1E58
#: The node's mist overlay, lens and rain/snow instances, opacity and opacity target.
OVERLAY, LENS, ENV, OPACITY, TARGET = 0x90, 0x84, 0x88, 0x450, 0x454
#: A particle instance's resource, that resource's draw index, and an index nothing draws.
INSTANCE_RESOURCE, DRAW_INDEX, DRAW_NOTHING = 0x20, 0xB8, 9
#: A particle instance's live particle count and flags (bit 0: emitting).
POOL_COUNT, FLAGS = 0x140, 0x160


def stop_at_update(port, timeout=20.0):
    """Runs on to the next `Weather_Update` and returns (debugger, node), or `None` when it is never called."""
    from ppsspp_debugger import Debugger
    dbg = Debugger(port)
    dbg.brk()
    dbg.add_breakpoint(WEATHER_UPDATE)
    dbg.pending = []
    try:
        dbg.call("cpu.resume")
        dbg.wait_for_break(WEATHER_UPDATE, timeout=timeout)
    except TimeoutError:
        dbg.brk()
        return None
    finally:
        dbg.remove_breakpoint(WEATHER_UPDATE)
    regs = dbg.call("cpu.getAllRegs")
    gpr = next(c for c in regs["categories"] if c["name"] == "GPR")
    return dbg, dict(zip(gpr["registerNames"], gpr["uintValues"]))["a0"]


def read(dbg, node):
    """The node, its overlay layers and its lens."""
    f, u = dbg.read_f32, dbg.read_u32
    overlay, lens = u(node + OVERLAY), u(node + LENS)
    state = {"node": node, "section": u(0x08AB10A0), "opacity": f(node + OPACITY), "target": f(node + TARGET)}
    if overlay:
        state["layers"] = [{"phase": f(overlay + 0x44 + 12 * n),
                            "scroll": [f(overlay + 0x3C + 12 * n), f(overlay + 0x40 + 12 * n)],
                            "turn": [f(overlay + 0x54 + 8 * n), f(overlay + 0x58 + 8 * n)],
                            "offset": [f(overlay + 0x64 + 8 * n), f(overlay + 0x68 + 8 * n)]} for n in range(2)]
    if lens:
        state["lens"] = {"pool": u(lens + POOL_COUNT), "emitting": bool(u(lens + FLAGS) & 1)}
    return state


def switch_off(dbg, node):
    """Writes the mist opacity and target to 0 and stops the rain, snow and lens draws. Returns what was written."""
    dbg.write_f32s(node + OPACITY, (0.0, 0.0))
    wrote = ["weather node +0x450/+0x454 (mist opacity and target)=0:weather off on both sides"]
    for name, offset in (("lens", LENS), ("rain or snow", ENV)):
        instance = dbg.read_u32(node + offset)
        if not instance:
            continue
        resource = dbg.read_u32(instance + INSTANCE_RESOURCE)
        dbg.write_u32(resource + DRAW_INDEX, DRAW_NOTHING)
        wrote.append("%s effect resource +0xb8 (draw index)=%d:draws nothing, weather off on both sides" % (name, DRAW_NOTHING))
    return wrote


def mist_flag(state):
    """`--weather-mist`'s value: the opacity, then each layer's phase, scroll, turn and offset."""
    values = [state["opacity"]]
    for layer in state["layers"]:
        values += [layer["phase"], *layer["scroll"], *layer["turn"], *layer["offset"]]
    return ",".join("%.7g" % v for v in values)


def ours_flags(state, mode):
    """Ours' flags for a frame read as `state`, `mode` being `off` or `read`."""
    if mode == "off":
        return ["--weather-off"]
    flags = ["--weather-mist", mist_flag(state)] if "layers" in state else []
    lens = state.get("lens")
    if lens and not lens["pool"] and not lens["emitting"]:
        flags += ["--weather-lens-dry"]
    return flags


def apply(port, mode, pair, ram_writes):
    """At the pair's stop: read the weather (`read`), or read and switch it off (`off`). Returns ours' flags."""
    stopped = stop_at_update(port)
    if stopped is None:
        pair.check("the circuit runs Weather_Update", False, "no call at %#x" % WEATHER_UPDATE)
        return []
    dbg, node = stopped
    state = read(dbg, node)
    if mode == "off":
        ram_writes += switch_off(dbg, node)
        pair.caveat("weather off on both sides: the original's mist opacity and rain, snow and lens draws are written "
                    "off in RAM, ours draws with --weather-off")
    else:
        pair.caveat("weather on: ours draws the mist in the state read out of the original (--weather-mist) and, where "
                    "the original's lens is dry, none of its own drops; the drops and rain or snow are random and differ")
    pair.rec["original"]["weather"] = {"mode": mode, **state}
    return ours_flags(state, mode)


def selftest():
    state = {"opacity": 0.3, "layers": [{"phase": 0.25, "scroll": [1.0, 2.0], "turn": [3.0, 4.0], "offset": [0.5, 0.6]},
                                        {"phase": 0.75, "scroll": [5.0, 6.0], "turn": [7.0, 8.0], "offset": [0.1, 0.2]}],
             "lens": {"pool": 0, "emitting": False}}
    assert ours_flags(state, "off") == ["--weather-off"]
    assert ours_flags(state, "read") == [
        "--weather-mist", "0.3,0.25,1,2,3,4,0.5,0.6,0.75,5,6,7,8,0.1,0.2", "--weather-lens-dry"]
    state["lens"] = {"pool": 12, "emitting": True}
    assert ours_flags(state, "read") == ["--weather-mist", "0.3,0.25,1,2,3,4,0.5,0.6,0.75,5,6,7,8,0.1,0.2"]


if __name__ == "__main__":
    selftest()
    print("ok")
