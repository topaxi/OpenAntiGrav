"""Pulse PS2's weather in a tour's grab state: read it for ours, or write it off.

The counterpart of `psp_weather.py` over EE RAM instead of a debugger. The node is found by shape in a
savestate's memory: the overlay by the constants it is built with, the node by the pointer to it. Offsets and
evidence: `docs/ghidra/functions/psp-pulse-usa/weather.md`, "Where PS2 keeps it in memory".
"""

import struct
import sys

import psp_weather

#: The overlay's constants at `+0x88`, and the node's fields. The overlay's own fields are Pulse PSP's.
OVERLAY_SIGNATURE, SIGNATURE_AT = struct.pack("<3f", 0.02, 1.0, 0.8), 0x88
LENS, ENV, OVERLAY, OPACITY, TARGET = 0x84, 0x88, 0x90, 0x444, 0x448
POOL_COUNT, FLAGS, RESOURCE, DRAW_INDEX, DRAW_NOTHING = 0x140, 0x160, 0x20, 0xB8, 9


def _u(ram, at):
    return struct.unpack_from("<I", ram, at)[0]


def _f(ram, at):
    return struct.unpack_from("<f", ram, at)[0]


def _instance(ram, at):
    """True when `at` is a particle instance: its resource has a draw index, never 0 for a weather effect."""
    if not 0x100000 <= at <= len(ram) - 0x200 or at % 16:
        return False
    resource = _u(ram, at + RESOURCE)
    return 0x100000 <= resource <= len(ram) - 0x200 and 0 < _u(ram, resource + DRAW_INDEX) <= DRAW_NOTHING


def find_node(ram):
    """The one weather node in EE RAM, or `None`."""
    found = set()
    hit = ram.find(OVERLAY_SIGNATURE)
    while hit >= 0:
        pointer = struct.pack("<I", hit - SIGNATURE_AT)
        at = ram.find(pointer)
        while at >= 0:
            node = at - OVERLAY
            if at % 4 == 0 and node > 0 and 0.0 <= _f(ram, node + TARGET) <= 1.0 \
                    and 0.0 <= _f(ram, node + OPACITY) <= 1.0 and _instance(ram, _u(ram, node + ENV)):
                found.add(node)
            at = ram.find(pointer, at + 4)
        hit = ram.find(OVERLAY_SIGNATURE, hit + 1)
    return found.pop() if len(found) == 1 else None


def read(ram, node):
    """The same record `psp_weather.read` makes."""
    state = {"node": node, "opacity": _f(ram, node + OPACITY), "target": _f(ram, node + TARGET)}
    overlay, lens = _u(ram, node + OVERLAY), _u(ram, node + LENS)
    if overlay:
        state["layers"] = [{"phase": _f(ram, overlay + 0x44 + 12 * n),
                            "scroll": [_f(ram, overlay + 0x3C + 12 * n), _f(ram, overlay + 0x40 + 12 * n)],
                            "turn": [_f(ram, overlay + 0x54 + 8 * n), _f(ram, overlay + 0x58 + 8 * n)],
                            "offset": [_f(ram, overlay + 0x64 + 8 * n), _f(ram, overlay + 0x68 + 8 * n)]}
                           for n in range(2)]
    if _instance(ram, lens):
        state["lens"] = {"pool": _u(ram, lens + POOL_COUNT), "emitting": bool(_u(ram, lens + FLAGS) & 1)}
    return state


def off_writes(ram, node):
    """`(address, word, what)` writes that stop the mist, the rain or snow and the lens drawing."""
    writes = [(node + OPACITY, 0, "weather node +%#x (mist opacity)=0" % OPACITY),
              (node + TARGET, 0, "weather node +%#x (mist target)=0" % TARGET)]
    for name, offset in (("lens", LENS), ("rain or snow", ENV)):
        instance = _u(ram, node + offset)
        if _instance(ram, instance):
            writes.append((_u(ram, instance + RESOURCE) + DRAW_INDEX, DRAW_NOTHING,
                           "%s effect resource +%#x (draw index)=%d" % (name, DRAW_INDEX, DRAW_NOTHING)))
    return writes


def apply(ram, mode, pair):
    """For a pair built from a grab state: check or read its weather. Returns ours' flags."""
    node = find_node(ram)
    if node is None:
        pair.check("the grab state has a weather node", False, "none found")
        return []
    state = read(ram, node)
    if mode == "off":
        pair.check("the grab state's mist is off", state["opacity"] == 0.0 and state["target"] == 0.0,
                   "opacity %g, target %g" % (state["opacity"], state["target"]))
        pair.caveat("weather off on both sides: the original's mist opacity and rain, snow and lens draws are written "
                    "off in RAM before the grab, ours draws with --weather-off")
    else:
        pair.caveat("weather on: ours is handed the mist state read out of the original (--weather-mist) but draws no "
                    "mist on the PS2 disc, which ships the texture as Mist.pct; the drops and rain or snow are random and differ")
    pair.rec["original"]["weather"] = {"mode": mode, **state}
    return psp_weather.ours_flags(state, mode)


if __name__ == "__main__":
    import pcsx2_state

    for path in sys.argv[1:]:
        ram = pcsx2_state._ram(path)
        node = find_node(ram)
        print(path, "no weather node" if node is None else read(ram, node))
