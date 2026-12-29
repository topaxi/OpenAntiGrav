"""Blender keyframes <-> the art's motion (ADR-0076 decision 10; docs/tools/blender.md, "Motion").

**Export samples, it does not copy keys.** An art object or the sun lamp whose
own action (or an ancestor's) moves it is evaluated at every whole frame from the
scene's `frame_start` to the end of the latest action in its chain, and its world
matrix is decomposed into translation, rotation and scale. That is what the
player sees whatever drove it (Bezier easing, constraints, a parent, drivers),
and the race clock's zero is `frame_start`: a key at frame `f` is at
`(f - frame_start) / fps` seconds, `fps` being `render.fps / render.fps_base`.
Keys are `LINEAR`. A translation or scale key that lies on the line between its
neighbours is dropped, and so is a rotation key inside a run of equal ones; a
property that never changes is left to the rest pose. A turning rotation keeps
every frame: Blender blends quaternion curves component-wise, so a dropped key
would not come back on a re-import.

One glTF animation per `oag_anim` name (the object's name when unset), so the
art meshes of one object's material slots, and objects that share a name, share
an animation and its `oag_loop` (`loop` or `clamp`). A loop wraps on the
animation's last key: make the last frame the first pose again for a seamless
cycle.

The moving object's vertices are written in its own space and its pose at
`frame_start` is the node's rest pose. A sun lamp only turns (its location and
scale do not travel); `[art.sun] direction` stays its direction at `frame_start`.
"""

import math

import bpy
from bpy_extras import anim_utils
from mathutils import Quaternion, Vector

from . import f32
from .model import GIVES_WAY, Animation, Channel

TOLERANCE = 1e-5


def _actions(obj):
    out = []
    while obj is not None:
        ad = obj.animation_data
        if ad is not None and ad.action is not None:
            out.append(ad.action)
        obj = obj.parent
    return out


def owner(obj):
    """The object whose keyframes move `obj`: itself or its nearest ancestor with some."""
    while obj.parent is not None and (obj.animation_data is None or obj.animation_data.action is None):
        obj = obj.parent
    return obj


def candidates(objs):
    """The objects whose chain carries an action, with the last frame it reaches."""
    out = {}
    for o in objs:
        acts = _actions(o)
        if acts:
            out[o] = max(a.frame_range[1] for a in acts)
    return out


def to_format_trs(m):
    """A Blender world matrix as (translation, rotation xyzw, scale) in the format's Y-up axes.

    The axis change (x, y, z) -> (x, z, -y) is a rotation, so a node matrix M becomes
    C M C^-1: the translation turns, the quaternion's vector part turns with it and
    the per-axis scale is permuted.
    """
    loc, q, sc = m.decompose()
    t = tuple(f32.r(c) for c in (loc.x, loc.z, -loc.y))
    q.normalize()
    r = (q.x, q.z, -q.y, q.w)
    s = tuple(f32.r(c) for c in (sc.x, sc.z, sc.y))
    return t, r, s


def to_blender_trs(trs):
    t, r, s = trs
    return (
        Vector((t[0], -t[2], t[1])),
        Quaternion((r[3], r[0], -r[2], r[1])),
        Vector((s[0], s[2], s[1])),
    )


def _r4(q):
    return tuple(f32.r(c) for c in q)


def _close(a, b):
    return all(abs(x - y) <= TOLERANCE for x, y in zip(a, b))


def _reduce(times, values):
    """Drops the keys inside a run of equal keys."""
    keep_t, keep_v = [times[0]], [values[0]]
    for i in range(1, len(times) - 1):
        if not values[i] == keep_v[-1] == values[i + 1]:
            keep_t.append(times[i])
            keep_v.append(values[i])
    if len(times) > 1:
        keep_t.append(times[-1])
        keep_v.append(values[-1])
    return keep_t, keep_v


def sample(scene, objs):
    """Each moving object's per-frame poses (format axes): {obj: (times, [trs])}.

    Leaves the scene at `frame_start`; the caller restores the frame it had.
    """
    ends = candidates(objs)
    poses = {o: ([], []) for o in ends}
    if ends:
        fps = scene.render.fps / scene.render.fps_base
        start = scene.frame_start
        last = int(math.ceil(max(ends.values())))
        for f in range(start, last + 1):
            scene.frame_set(f)
            t = f32.r((f - start) / fps)
            for o, end in ends.items():
                if f <= math.ceil(end):
                    poses[o][0].append(t)
                    poses[o][1].append(to_format_trs(o.matrix_world))
    scene.frame_set(scene.frame_start)
    out = {}
    for o, (times, trs) in poses.items():
        # One rotation, two quaternions: keep each on the side of its predecessor.
        rots = []
        for _, r, _ in trs:
            if rots and sum(a * b for a, b in zip(rots[-1], r)) < 0:
                r = tuple(-c for c in r)
            rots.append(r)
        trs = [(t, _r4(r), s) for (t, _, s), r in zip(trs, rots)]
        if len(times) > 1 and any(not _close([*p[0], *p[1], *p[2]], [*trs[0][0], *trs[0][1], *trs[0][2]]) for p in trs):
            out[o] = (times, trs)
    return out


def channels(target, times, trs, paths=("translation", "rotation", "scale")):
    """The channels of one target's poses; a property that never changes has none."""
    out = []
    for k, path in enumerate(("translation", "rotation", "scale")):
        if path not in paths:
            continue
        values = [p[k] for p in trs]
        # Decomposing a turning matrix leaves last-bit noise in a scale that never changed.
        if all(_close(v, values[0]) for v in values):
            continue
        t, v = _reduce(times, values)
        out.append(Channel(target, path, t, v))
    return out


def anim_name(obj):
    return obj.get("oag_anim") or obj.name


class SettingError(ValueError):
    """A setting on an object that the export cannot write."""


def event_value(obj, key):
    """The object's `key` as a float, None when empty; refused when not a finite number."""
    text = getattr(obj, key).strip()
    if not text:
        return None
    try:
        value = float(text)
    except ValueError:
        value = float("nan")
    if not math.isfinite(value):
        raise SettingError(f"{obj.name!r}: {key} {text!r} is not a finite number")
    return value


def back(obj):
    """(channel, value, seconds until it gives way) of what plays the object's animation backwards,
    None for nothing."""
    channel, value = obj.oag_off.strip(), event_value(obj, "oag_off_value")
    if not channel and value is not None:
        raise SettingError(f"{obj.name!r}: oag_off_value needs an oag_off")
    return (channel, value, round(obj.oag_gives_way, 3)) if channel else None


def clock(obj):
    """(name, repeat, on, on_value, back) of the animation the settings on `obj` describe."""
    return anim_name(obj), obj.oag_loop, obj.oag_on.strip() or None, event_value(obj, "oag_on_value"), back(obj)


def build(groups):
    """Animations from [((name, repeat, on, on_value, back), [Channel])] in first-seen order, merged
    by name."""
    out, by_name = [], {}
    for (name, repeat, on, on_value, back), chans in groups:
        if not chans:
            continue
        anim = by_name.get(name)
        if anim is None:
            anim = by_name[name] = Animation(name, [], repeat, on, on_value, back)
            out.append(anim)
        elif anim.repeat != repeat:
            raise ValueError(f"animation {name!r}: objects disagree on oag_loop")
        elif anim.on != on:
            raise ValueError(f"animation {name!r}: objects disagree on oag_on")
        elif anim.on_value != on_value:
            raise ValueError(f"animation {name!r}: objects disagree on oag_on_value")
        elif anim.back != back:
            raise ValueError(f"animation {name!r}: objects disagree on oag_off, oag_off_value or oag_gives_way")
        anim.channels += chans
    return out


RATES = (24, 25, 30, 48, 50, 60, 120)


def fit_fps(times):
    """The first common frame rate every key time lands on a whole frame at, else None."""
    for fps in RATES:
        if all(abs(t * fps - round(t * fps)) < 1e-3 for t in times):
            return fps
    return None


def set_rate(scene, track):
    """The frame rate the file's keys land on whole frames at, so an export samples them where they
    are; a file whose keys fit no common rate keeps the scene's. And frames enough for them."""
    art = [] if track.art is None else track.art.animations
    times = [t for a in art for c in a.channels for t in c.times]
    times += [k[0] for m in track.movers for p in m.parts for k in (*p.moves, *p.turns)]
    if not times:
        return
    fps = fit_fps(times)
    if fps is not None:
        scene.render.fps, scene.render.fps_base = fps, 1.0
    fps = scene.render.fps / scene.render.fps_base
    scene.frame_end = max(scene.frame_end, scene.frame_start + int(math.ceil(max(times) * fps)))


class Keyed:
    """Puts a file's keys on imported objects."""

    PROPS = {"translation": "location", "rotation": "rotation_quaternion", "scale": "scale"}

    def __init__(self, scene):
        self.scene = scene
        self.fps = scene.render.fps / scene.render.fps_base
        self.blends = {}
        self.objects = {}

    def rest(self, obj, trs):
        obj.rotation_mode = "QUATERNION"
        obj.location, obj.rotation_quaternion, obj.scale = to_blender_trs(trs)

    def settings(self, obj, anim):
        obj["oag_anim"] = anim.name
        obj.oag_loop = anim.repeat
        obj.oag_on = anim.on or ""
        obj.oag_on_value = "" if anim.on_value is None else repr(anim.on_value)
        off, off_value, obj.oag_gives_way = anim.back or ("", None, GIVES_WAY)
        obj.oag_off = off
        obj.oag_off_value = "" if off_value is None else repr(off_value)

    def keys(self, obj, path, times, values, interpolation="LINEAR"):
        obj.rotation_mode = "QUATERNION"
        prop = self.PROPS[path]
        for t, v in zip(times, values):
            if path == "translation":
                value = to_blender_trs((v, (0, 0, 0, 1), (1, 1, 1)))[0]
            elif path == "rotation":
                value = to_blender_trs(((0, 0, 0), v, (1, 1, 1)))[1]
            else:
                value = to_blender_trs(((0, 0, 0), (0, 0, 0, 1), v))[2]
            setattr(obj, prop, value)
            frame = self.scene.frame_start + t * self.fps
            # An f32 time a hair off a whole frame lands on it, so a re-export samples the key.
            if abs(frame - round(frame)) < 1e-4:
                frame = round(frame)
            obj.keyframe_insert(prop, frame=frame)
        self.blends[(obj.name, prop)] = "CONSTANT" if interpolation == "STEP" else "LINEAR"
        self.objects[obj.name] = obj

    def finish(self):
        # Keys come in as Bezier whatever the preference says: set each curve's blend as the file's.
        for obj in self.objects.values():
            ad = obj.animation_data
            for fc in anim_utils.action_get_channelbag_for_slot(ad.action, ad.action_slot).fcurves:
                kind = self.blends.get((obj.name, fc.data_path))
                if kind is not None:
                    for k in fc.keyframe_points:
                        k.interpolation = kind
        self.scene.frame_set(self.scene.frame_start)


def apply(context, art, objs, sun_obj):
    """Keyframes on the imported objects (`objs[n]` is art mesh n's) for `art`'s motion."""
    if not art.animations:
        return
    keyed = Keyed(context.scene)
    for n, m in enumerate(art.meshes):
        if m.transform is not None:
            keyed.rest(objs[n], m.transform)
    if art.sun_rotation is not None and sun_obj is not None:
        sun_obj.rotation_mode = "QUATERNION"
        sun_obj.rotation_quaternion = to_blender_trs(((0, 0, 0), art.sun_rotation, (1, 1, 1)))[1]
        context.view_layer.update()
        sun_obj["oag_matrix_at"] = [sun_obj.matrix_world[r][c] for r in range(4) for c in range(4)]
    for anim in art.animations:
        for ch in anim.channels:
            o = sun_obj if ch.target == "sun" else objs[ch.target]
            if o is None:
                continue
            keyed.settings(o, anim)
            keyed.keys(o, ch.path, ch.times, ch.values, ch.interpolation)
    keyed.finish()
