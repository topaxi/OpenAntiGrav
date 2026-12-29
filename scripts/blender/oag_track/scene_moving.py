"""Blender keyframes <-> collision that moves (docs/tools/blender.md, "Moving collision").

A floor or wall whose own keyframes, or an ancestor's, move it is exported as a moving collider:
sampled at every frame like the art (`scene_motion`), its vertices in its own space with the
object's scale in them. The object that has the keyframes also has the settings (*Motion*, *Start
on*, *Back on*), and names the animation; art that hangs on the same object is part of the same animation,
which is how a lift's picture stays on its floor.
"""

from . import f32, scene_motion
from .model import Mover, Part
from .movingfile import MovingError, never_moves

ONE = (1.0, 1.0, 1.0)


def sample(scene, tagged, kind_of):
    """The poses of what moves among the tagged objects: {object: (times, [trs])}. What may not
    move is refused by its name. Leaves the scene at the frame it was."""
    keep = scene.frame_current
    try:
        moving = scene_motion.sample(scene, tagged)
    finally:
        scene.frame_set(keep)
    for obj, (_, trs) in moving.items():
        why = never_moves(kind_of(obj))
        if why is not None:
            raise MovingError(f"{obj.name!r}: {why}")
        if any(not scene_motion._close(t[2], trs[0][2]) for t in trs):
            raise MovingError(f"{obj.name!r}: its size is animated: a collider moves and turns, and keeps its size")
    return moving


def scale_of(pose):
    """The scale a moving object's vertices take, in the format's axes; None for none."""
    scale = pose[1][0][2]
    return None if scene_motion._close(scale, ONE) else scale


def part_of(index, objs, moving):
    """The `Part` for the collision node `objs` make up, or None when it stands still."""
    poses = [moving.get(o) for o in objs]
    if all(p is None for p in poses):
        return None
    if any(p is None or p[0] != poses[0][0] or any(a[:2] != b[:2] for a, b in zip(p[1], poses[0][1])) for p in poses):
        raise MovingError(f"{objs[0].name!r}: the objects of one oag_node must move as one")
    times, trs = poses[0]
    part = Part(index, trs[0][0], trs[0][1], carries=objs[0].oag_carries or objs[0].get("oag_kind") != "floor")
    for ch in scene_motion.channels(index, times, trs, paths=("translation", "rotation")):
        keys = list(zip(ch.times, ch.values))
        if ch.path == "translation":
            part.moves = keys
        else:
            part.turns = keys
    return part


def movers(parts):
    """`[(object, Part)]` as movers: one per animation, in first-seen order."""
    out = {}
    for obj, part in parts:
        owner = scene_motion.owner(obj)
        clock = scene_motion.clock(owner)
        mover = out.get(clock[0])
        if mover is None:
            mover = out[clock[0]] = Mover(clock[0], [], *clock[1:])
        elif (mover.repeat, mover.on, mover.on_value, mover.back) != clock[1:]:
            raise MovingError(
                f"animation {clock[0]!r}: {obj.name!r} disagrees on Motion, Start on or Back on, or on their values"
            )
        mover.parts.append(part)
    return list(out.values())


def scaled(vertices, scale):
    if scale is None:
        return vertices
    return [tuple(f32.r(c * s) for c, s in zip(v, scale)) for v in vertices]


def apply(context, track, objects):
    """Keyframes on the imported collision objects; `objects[n]` are node n's."""
    keyed = scene_motion.Keyed(context.scene)
    for mover in track.movers:
        for part in mover.parts:
            for obj in objects[part.node]:
                obj.oag_carries = part.carries
                keyed.rest(obj, (part.translation, part.rotation, ONE))
                keyed.settings(obj, mover)
                for path, keys in (("translation", part.moves), ("rotation", part.turns)):
                    if keys:
                        keyed.keys(obj, path, [k[0] for k in keys], [k[1] for k in keys])
    keyed.finish()
