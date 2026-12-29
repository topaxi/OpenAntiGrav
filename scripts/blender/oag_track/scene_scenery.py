"""Blender scene <-> what a track places for the picture beside its meshes
(docs/tools/blender.md, "Cameras, a screen, effects and sections").

- A mesh's `oag_glow`, `oag_shine` (an image), `oag_water`, `oag_scroll` and `oag_section` are
  custom properties of its object, `oag_screen` marks the one that shows the running race and
  `oag_start_board` the one the start is counted down on.
- A trackside camera is a Camera object with a Track To constraint on an Empty: the camera is
  the `eye`, the Empty the `aim`.
- An effect is an Empty with `oag_effect` (its name): its place, and its local +Z as `up`.
  `oag_bursts` and `oag_light` are JSON.
- The visibility table is the scene's `oag_sections`, JSON in the format's axes.
"""

import json

import bpy
from mathutils import Vector

from . import f32
from .artfile import ArtError
from .model import Camera, PlacedEffect, Section


def _place(obj, to_format):
    return tuple(f32.r(c) for c in to_format(obj.matrix_world.translation))


def _json(owner, key, what):
    try:
        return json.loads(owner[key])
    except (TypeError, ValueError) as e:
        raise ArtError(f"{what}: {key} is not JSON: {e}") from e


def tag_meshes(obj, meshes, textures):
    """Puts what the object's custom properties say on the art meshes it became."""
    shine = obj.get("oag_shine")
    if shine is not None and not isinstance(shine, bpy.types.Image):
        raise ArtError(f"{obj.name}: oag_shine is not an image")
    scroll, water = obj.get("oag_scroll"), obj.get("oag_water")
    for m in meshes:
        m.glow = obj.get("oag_glow")
        m.shine = None if shine is None else textures.index_of(shine)
        m.water = False if water is None else water
        m.scroll = None if scroll is None else tuple(f32.r(c) for c in scroll)
        m.section = obj.get("oag_section")


def tag_object(obj, mesh, images):
    """The custom properties of the object an imported art mesh becomes."""
    for key, value in (("oag_glow", mesh.glow), ("oag_section", mesh.section)):
        if value is not None:
            obj[key] = value
    if mesh.shine is not None:
        obj["oag_shine"] = images[mesh.shine]
    if mesh.water:
        obj["oag_water"] = mesh.water
    if mesh.scroll is not None:
        obj["oag_scroll"] = list(mesh.scroll)


def _aim(camera):
    return next((c.target for c in camera.constraints if c.type == "TRACK_TO" and c.target is not None), None)


def _the_one(objs, key, what):
    marked = [o for o in objs if o.get(key)]
    if len(marked) > 1:
        raise ArtError(f"several {what} ({', '.join(o.name for o in marked)}): a track has one")
    return (marked[0].get("oag_name") or marked[0].name) if marked else None


def collect(scene, objs, order, to_format, direction):
    """The cameras, the screen's and the start board's mesh names, the effects and the sections the
    scene authors."""
    placed = sorted((o for o in scene.objects if not o.hide_render), key=order)
    cameras = [
        Camera(_place(o, to_format), _place(_aim(o), to_format))
        for o in placed
        if o.type == "CAMERA" and _aim(o) is not None
    ]
    screen, start_board = _the_one(objs, "oag_screen", "screens"), _the_one(objs, "oag_start_board", "start boards")
    effects = []
    for o in placed:
        name = o.get("oag_effect")
        if name is None:
            continue
        bursts = _json(o, "oag_bursts", o.name) if o.get("oag_bursts") else {}
        light = _json(o, "oag_light", o.name) if o.get("oag_light") else None
        try:
            effects.append(
                PlacedEffect(
                    name,
                    _place(o, to_format),
                    direction(o),
                    bursts.get("every"),
                    [tuple(b) for b in bursts.get("at", [])],
                    None if light is None else (tuple(light["colour"]), light["inner"], light["outer"]),
                )
            )
        except (AttributeError, KeyError, TypeError) as e:
            raise ArtError(f"{o.name}: oag_bursts or oag_light lacks a part: {e}") from e
    sections = []
    if scene.get("oag_sections"):
        try:
            sections = [
                Section(s["id"], tuple(s["min"]), tuple(s["max"]), list(s["sees"]))
                for s in _json(scene, "oag_sections", "scene")
            ]
        except (KeyError, TypeError) as e:
            raise ArtError(f"scene: oag_sections lacks a part: {e}") from e
    return cameras, screen, start_board, effects, sections


def populate(context, art, objs, link, to_blender):
    """Objects and scene properties for what `collect` reads."""
    scene = context.scene
    for n, c in enumerate(art.cameras):
        aim = bpy.data.objects.new(f"oag/camera/{n}/aim", None)
        aim.location = to_blender(c.aim)
        camera = bpy.data.objects.new(f"oag/camera/{n}", bpy.data.cameras.new(f"oag/camera/{n}"))
        camera.location = to_blender(c.eye)
        track = camera.constraints.new("TRACK_TO")
        track.target, track.track_axis, track.up_axis = aim, "TRACK_NEGATIVE_Z", "UP_Y"
        link(scene, aim)
        link(scene, camera)
    for obj, mesh in zip(objs, art.meshes):
        if art.screen is not None and mesh.name == art.screen:
            obj["oag_screen"] = True
        if art.start_board is not None and mesh.name == art.start_board:
            obj["oag_start_board"] = True
    for n, e in enumerate(art.effects):
        obj = bpy.data.objects.new(f"oag/effect/{n}", None)
        obj.empty_display_type = "SINGLE_ARROW"
        obj.empty_display_size = 10.0
        obj.location = to_blender(e.position)
        obj.rotation_mode = "QUATERNION"
        obj.rotation_quaternion = Vector(to_blender(e.up)).to_track_quat("Z", "Y")
        obj["oag_effect"] = e.name
        if e.every is not None:
            obj["oag_bursts"] = json.dumps({"every": e.every, "at": [list(b) for b in e.at]})
        if e.light is not None:
            colour, inner, outer = e.light
            obj["oag_light"] = json.dumps({"colour": list(colour), "inner": inner, "outer": outer})
        link(scene, obj)
        context.view_layer.update()
        obj["oag_direction"] = list(e.up)
        obj["oag_matrix_at"] = [obj.matrix_world[r][c] for r in range(4) for c in range(4)]
    if art.sections:
        scene["oag_sections"] = json.dumps(
            [{"id": s.id, "min": list(s.min), "max": list(s.max), "sees": list(s.sees)} for s in art.sections]
        )
