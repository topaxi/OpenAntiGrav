"""Pulse's and Pure's weather (PSP, USA) at a pair's stop: read it for ours, or write it off.

The mist's pattern and the lens's drops are random held state, so two frames only match when ours is told the
original's (`--weather-mist`, `--weather-lens-dry`), or when neither draws any (`--weather-off` here, the
overlay's opacity and the rain, snow and lens draw index written in the original).
`docs/tools/compare-page.md`, "Weather in a pair"; Pulse's offsets are
`docs/ghidra/functions/psp-pulse-usa/weather.md`, Pure's `docs/rendering/pure-weather.md`, "The node".
"""

import collections

#: `update` is the title's `Weather_Update`, called once a frame on a circuit that authors weather, with the
#: node in register `node_register`. The other fields are offsets on the node, but `overlay_shift`: what
#: Pure's overlay adds to Pulse's field offsets.
Layout = collections.namedtuple("Layout", "update node_register overlay lens env opacity target overlay_shift")
LAYOUTS = {
    "pulse": Layout(0x088F1E58, "a0", 0x90, 0x84, 0x88, 0x450, 0x454, 0),
    "pure": Layout(0x089382A0, "a0", 0x94, 0x88, 0x8C, 0x454, 0x450, 4),
}
#: A particle instance's resource, that resource's draw index, and an index nothing draws.
INSTANCE_RESOURCE, DRAW_INDEX, DRAW_NOTHING = 0x20, 0xB8, 9
#: A particle instance's live particle count and flags (bit 0: emitting).
POOL_COUNT, FLAGS = 0x140, 0x160
#: Updates run after the writes and before a grab of the window, so the frame on screen was drawn with them.
SETTLE_UPDATES = 4


def stop_at_update(dbg, layout, timeout=20.0):
    """Runs on to the next `Weather_Update` and returns the node, or `None` when it is never called."""
    dbg.brk()
    dbg.add_breakpoint(layout.update)
    dbg.pending = []
    try:
        dbg.call("cpu.resume")
        dbg.wait_for_break(layout.update, timeout=timeout)
    except TimeoutError:
        dbg.brk()
        return None
    finally:
        dbg.remove_breakpoint(layout.update)
    regs = dbg.call("cpu.getAllRegs")
    gpr = next(c for c in regs["categories"] if c["name"] == "GPR")
    return dict(zip(gpr["registerNames"], gpr["uintValues"]))[layout.node_register]


def read(dbg, node, layout):
    """The node, its overlay layers and its lens."""
    f, u = dbg.read_f32, dbg.read_u32
    overlay, lens = u(node + layout.overlay), u(node + layout.lens)
    state = {"node": node, "opacity": f(node + layout.opacity), "target": f(node + layout.target)}
    if overlay:
        at = overlay + layout.overlay_shift
        state["layers"] = [{"phase": f(at + 0x44 + 12 * n),
                            "scroll": [f(at + 0x3C + 12 * n), f(at + 0x40 + 12 * n)],
                            "turn": [f(at + 0x54 + 8 * n), f(at + 0x58 + 8 * n)],
                            "offset": [f(at + 0x64 + 8 * n), f(at + 0x68 + 8 * n)]} for n in range(2)]
    if lens:
        state["lens"] = {"pool": u(lens + POOL_COUNT), "emitting": bool(u(lens + FLAGS) & 1)}
    return state


def switch_off(dbg, node, layout):
    """Writes the mist opacity and target to 0 and stops the rain, snow and lens draws. Returns what was written."""
    dbg.write_f32s(node + layout.opacity, (0.0,))
    dbg.write_f32s(node + layout.target, (0.0,))
    wrote = ["weather node +%#x/+%#x (mist opacity and target)=0:weather off on both sides" % (layout.opacity, layout.target)]
    for name, offset in (("lens", layout.lens), ("rain or snow", layout.env)):
        instance = dbg.read_u32(node + offset)
        if not instance:
            continue
        resource = dbg.read_u32(instance + INSTANCE_RESOURCE)
        dbg.write_u32(resource + DRAW_INDEX, DRAW_NOTHING)
        wrote.append("%s effect resource +%#x (draw index)=%d:draws nothing, weather off on both sides"
                     % (name, DRAW_INDEX, DRAW_NOTHING))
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


def apply(port, title, mode, pair, ram_writes, settle=0):
    """At the pair's stop: read the weather (`read`), or read and switch it off (`off`), then run `settle` more
    updates. Returns ours' flags."""
    from ppsspp_debugger import Debugger
    layout, dbg = LAYOUTS[title], Debugger(port)
    node = stop_at_update(dbg, layout)
    if node is None:
        pair.check("the circuit runs Weather_Update", False, "no call at %#x" % layout.update)
        return []
    state = read(dbg, node, layout)
    if mode == "off":
        ram_writes += switch_off(dbg, node, layout)
        pair.caveat("weather off on both sides: the original's mist opacity and rain, snow and lens draws are written "
                    "off in RAM, ours draws with --weather-off")
    else:
        pair.caveat("weather on: ours draws the mist in the state read out of the original (--weather-mist) and, where "
                    "the original's lens is dry, none of its own drops; the drops and rain or snow are random and differ")
    for _ in range(settle):
        stop_at_update(dbg, layout)
    if settle and mode == "read":
        state = read(dbg, node, layout)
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
