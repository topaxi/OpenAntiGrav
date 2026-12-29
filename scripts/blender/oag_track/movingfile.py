"""Collision that moves in a track file (docs/formats/track-file.md, "Moving collision"), no Blender.

The reader of record is `oag_trackfile` (`crates/trackfile/src/moving.rs`): `check` refuses what it
refuses, so that an author hears of it at the export. One glTF animation drives colliders and art
together; `motionfile` has the art's half.
"""

import math
import struct

from . import motionfile
from .model import GIVES_WAY_RANGE, Mover, Part

FASTEST = 120.0
LONGEST = 120.0
MOST_PARTS = 64
ROUNDING = 1.001
LOOP_GAP = 0.05
TRAPPED = ("put_back", "destroyed")
MOVES = ("floor", "wall", "track_wall")
NEVER = {
    "mag_floor": "a mag floor cannot move: take the animation off it, or make the part that moves an ordinary floor",
    "reset": "a reset surface cannot move: take the animation off it, and let it stand under the whole way of what does move",
    "speedup": "a pad cannot move: take the animation off it, and put the pad on road that stands still",
    "weapon": "a pad cannot move: take the animation off it, and put the pad on road that stands still",
    "trigger": "a trigger cannot move: take the animation off it",
    "start": "the start cannot move: take the animation off it",
    "spline": "the line the race follows cannot move: take the animation off it",
    "racing_line": "the racing line cannot move: take the animation off it",
}
NEVER_OTHER = "it cannot move: take the animation off it, or tag it floor or wall"


class MovingError(Exception):
    """Moving collision the format cannot hold."""


def never_moves(kind):
    """Why this kind may not move, with what to do about it; None for one that may."""
    return None if kind in MOVES else NEVER.get(kind, NEVER_OTHER)


def _sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def _add(a, b):
    return tuple(x + y for x, y in zip(a, b))


def _cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def _turned(q, v):
    twice = tuple(2.0 * c for c in _cross(q[:3], v))
    return _add(_add(v, tuple(q[3] * c for c in twice)), _cross(q[:3], twice))


def _segment(keys, second):
    last = None
    for key in keys:
        if key[0] > second:
            return None if last is None else (last, key)
        last = key
    return None


def _hull_box(vertices):
    lo = [min(v[i] for v in vertices) for i in range(3)]
    hi = [max(v[i] for v in vertices) for i in range(3)]
    return [(x, y, z) for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])]


def _turning_pace(vertices, along, a, b, seconds):
    dot = sum(x * y for x, y in zip(a, b))
    side = -1.0 if dot < 0.0 else 1.0
    b = tuple(side * c for c in b)
    axis = _sub(_sub([a[3] * c for c in b[:3]], [b[3] * c for c in a[:3]]), _cross(b[:3], a[:3]))
    sine = math.hypot(*axis)
    if sine <= 0.0:
        return math.hypot(*along)
    quarter = sine / (1.0 + dot * side)
    spin = tuple(4.0 * quarter / seconds / sine * c for c in axis)
    steps = 1 + int(quarter * 32.0)
    fastest = 0.0
    for step in range(steps + 1):
        q = [x + (y - x) * step / steps for x, y in zip(a, b)]
        n = math.sqrt(sum(c * c for c in q))
        q = tuple(c / n for c in q)
        fastest = max([fastest, *(math.hypot(*_add(along, _cross(spin, _turned(q, v)))) for v in vertices)])
    return fastest


def pace(part, vertices):
    """(speed, from, to): the fastest any point goes, and between which seconds."""
    seconds = sorted({k[0] for k in part.moves} | {k[0] for k in part.turns})
    fastest = (0.0, 0.0, 0.0)
    for start, end in zip(seconds, seconds[1:]):
        along = (0.0, 0.0, 0.0)
        move = _segment(part.moves, start)
        if move is not None:
            (t0, a), (t1, b) = move
            along = tuple((y - x) / (t1 - t0) for x, y in zip(a, b))
        speed = math.hypot(*along)
        turn = _segment(part.turns, start)
        if turn is not None:
            (t0, a), (t1, b) = turn
            speed = max(speed, _turning_pace(vertices, along, a, b, t1 - t0))
        if speed > fastest[0]:
            fastest = (speed, start, end)
    return fastest


def gap(part, vertices):
    """The most a point is from its place at the start when the last key is reached."""
    at, end_at = (part.moves[0][1], part.moves[-1][1]) if part.moves else (part.translation,) * 2
    turn, end_turn = (part.turns[0][1], part.turns[-1][1]) if part.turns else (part.rotation,) * 2
    return max(
        math.hypot(*_sub(_add(_turned(turn, v), at), _add(_turned(end_turn, v), end_at))) for v in vertices
    )


def _check_part(what, part, node, repeat):
    why = never_moves(node.kind)
    if why is not None:
        raise MovingError(f"{what}: {why}")
    if not part.carries and node.kind != "floor":
        raise MovingError(f"{what}: oag_carries is for a floor that moves: take it off")
    if not part.moves and not part.turns:
        raise MovingError(f"{what}: no keys")
    vertices = [v for mesh in node.meshes for v in mesh.vertices]
    speed, start, end = pace(part, vertices)
    if speed > FASTEST * ROUNDING:
        raise MovingError(
            f"{what}: it goes {speed:.0f} units a second between {start:.2f} s and {end:.2f} s, and "
            f"{FASTEST:g} is the most: give it more time or a shorter way"
        )
    if repeat == "loop" and gap(part, vertices) > LOOP_GAP:
        raise MovingError(
            f"{what}: its loop ends {gap(part, vertices):.1f} units from where it began, so it would jump: make "
            'the last key the first pose again, or let it hold its last key (oag_loop "clamp")'
        )


def called(track, index):
    name = track.nodes[index].name
    return f"oag/collision/{index}" if name is None else f"{name!r} (oag/collision/{index})"


def _check_back(what, mover):
    if mover.back is None:
        return
    channel, value, gives_way = mover.back
    least, most = GIVES_WAY_RANGE
    if gives_way != 0.0 and not least <= gives_way <= most:
        raise MovingError(
            f"{what}: oag_gives_way is {gives_way:g}: write {least:g} to {most:g} seconds, or 0 for a gate that never "
            "opens by itself"
        )
    if mover.on is None:
        raise MovingError(f"{what}: oag_off needs an oag_on: say what starts it too")
    if mover.repeat == "loop":
        raise MovingError(
            f'{what}: a loop cannot go back: let it hold its last key (oag_loop "clamp"), or take oag_off away'
        )
    if channel == mover.on and (value is None or mover.on_value is None or value == mover.on_value):
        raise MovingError(
            f"{what}: one event would start it and send it back: give oag_off another channel than oag_on, or each "
            "its own value"
        )


def check(track):
    """The checks `oag_trackfile::moving::check` makes."""
    if track.trapped not in TRAPPED:
        raise MovingError(f"track.trapped is {track.trapped!r}; write \"put_back\" or \"destroyed\"")
    moved, names = set(), set()
    art = [] if track.art is None else track.art.animations
    for mover in track.movers:
        what = f"animation {mover.name!r}"
        drawn = [a for a in art if a.name == mover.name]
        if mover.name in names or len(drawn) > 1:
            raise MovingError(f"{what}: two animations have this name and one of them moves collision: give each its own")
        names.add(mover.name)
        clock = (mover.repeat, mover.on, mover.on_value, mover.back)
        if any((a.repeat, a.on, a.on_value, a.back) != clock for a in drawn):
            raise MovingError(
                f"{what}: its art and its collision disagree on oag_loop, oag_on or oag_off, or on their values"
            )
        _check_back(what, mover)
        for part in mover.parts:
            if part.node in moved:
                raise MovingError(f"{called(track, part.node)}: two animations move it: put its keys into one")
            moved.add(part.node)
            _check_part(called(track, part.node), part, track.nodes[part.node], mover.repeat)
        ends = [keys[-1][0] for part in mover.parts for keys in (part.moves, part.turns) if keys]
        ends += [channel.times[-1] for a in drawn for channel in a.channels]
        if max(ends) > LONGEST:
            raise MovingError(
                f"{what}: it is {max(ends):.1f} s long, and {LONGEST:g} is the most: put the last key of what it "
                "moves earlier, its picture's too"
            )
    if len(moved) > MOST_PARTS:
        raise MovingError(f"{len(moved)} collision objects move, {MOST_PARTS} may: join the ones that move together")


def write(b, movers, nodes, collision_nodes, animations):
    """Rest poses on the glTF `nodes`, and each mover's channels: on the art's animation of its
    name in `animations`, or in one of its own. `collision_nodes[n]` is collision node n's."""
    by_name = {a["name"]: a for a in animations}
    for mover in movers:
        anim = by_name.get(mover.name)
        if anim is None:
            anim = motionfile.entry(mover)
            animations.append(anim)
        for part in mover.parts:
            node = collision_nodes[part.node]
            motionfile.set_trs(nodes[node], (part.translation, part.rotation, (1.0, 1.0, 1.0)))
            if not part.carries:
                nodes[node]["extras"]["oag_carries"] = False
            for path, keys, ty in (("translation", part.moves, "VEC3"), ("rotation", part.turns, "VEC4")):
                if keys:
                    motionfile.add_channel(b, anim, node, path, [k[0] for k in keys], [k[1] for k in keys], ty)


def split(animations, rests):
    """`animations` as `motionfile.read` returns them with `("collision", n)` among the targets,
    parted into (the art's, the movers). `rests[n]` is collision node n's (node dict, extras)."""
    art, movers = [], []
    for anim in animations:
        parts, kept = {}, []
        for ch in anim.channels:
            if not isinstance(ch.target, tuple):
                kept.append(ch)
                continue
            n = ch.target[1]
            node, extras = rests[n]
            what = f"oag/collision/{n}"
            if ch.path == "scale" or ch.interpolation != "LINEAR":
                raise MovingError(f"{what}: a collider moves and turns by LINEAR keys, and keeps its size")
            if n not in parts:
                t, r, s = motionfile.trs_of(node) or motionfile.IDENTITY
                if s != motionfile.IDENTITY[2]:
                    raise MovingError(f"{what}: it moves and its node has a scale: apply the scale to its mesh")
                parts[n] = Part(n, t, r, carries=extras.get("oag_carries", True))
            keys = list(zip(ch.times, ch.values))
            if ch.path == "translation":
                parts[n].moves = keys
            else:
                parts[n].turns = keys
        if parts:
            movers.append(Mover(anim.name, list(parts.values()), anim.repeat, anim.on, anim.on_value, anim.back))
        if kept or not parts:
            anim.channels = kept
            art.append(anim)
    return art, movers
