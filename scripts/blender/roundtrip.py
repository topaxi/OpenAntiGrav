"""Headless driver for the add-on (docs/tools/blender.md, `just blender-fixtures`).

    blender -b --factory-startup --python-exit-code 1 --python roundtrip.py -- loop <out-dir>
    blender -b --factory-startup --python-exit-code 1 --python roundtrip.py -- motion <out-dir>
    blender -b --factory-startup --python-exit-code 1 --python roundtrip.py -- reexport <in.track.toml> <out-dir>
    blender -b --factory-startup --python-exit-code 1 --python roundtrip.py -- pads <out-dir>
    blender -b --factory-startup --python-exit-code 1 --python roundtrip.py -- scenery <out-dir>
    blender -b --factory-startup --python-exit-code 1 --python roundtrip.py -- line <out-dir>
    blender -b --factory-startup --python-exit-code 1 --python roundtrip.py -- channels <out-dir>
    blender -b --factory-startup --python-exit-code 1 --python roundtrip.py -- textures <out-dir>
    blender -b --factory-startup --python-exit-code 1 --python roundtrip.py -- moving <out-dir>
    blender -b --factory-startup --python-exit-code 1 --python roundtrip.py -- host <out-dir>
    blender -b --factory-startup --python-exit-code 1 --python roundtrip.py -- hostreal <track.toml> <host-folder> <out-dir>

`loop` builds a track from scratch (8 control points, floor, walls, start, one pad
of each kind, and art: a canopy over the line textured with a generated checker,
a sun, a fill light, an ambient, its own sky (gradient, checker overhead), a
lens flare and a plate on each pad) and exports
`blender_loop.track.toml` with `blender_checker.png` beside it. `motion` is the
same loop with keyframed motion (ADR-0076 decision 10): an airship box that flies
and spins on a loop, and a sun that turns and holds, as `blender_motion.track.toml`.
The checker is
written here, byte for byte: never disc pixels. `reexport` imports a track
file with the add-on's importer and exports it again as `<stem>.reexport.track.toml`.
`pads` is the loop with four weapon pads in sets, a `[pads.<mode>]` table and a plate on each pad, as
`blender_pads.track.toml`, and asserts the export's warnings and refusals. `scenery` is the loop
with two trackside cameras, a screen, two effects, two sections and every mesh key beside them, as
`blender_scenery.track.toml`, and asserts the export's refusals. `line` writes no fixture: it asserts the racing-line paths (computed by default, off by
switch, the operator's editable curve, a nudged point, the import round trip).
`channels` writes no committed fixture (its `channels.track.toml` has a gate over spline point 8, well
clear of the grid, and the airship starting on the gate's channel, for a headless
screenshot pair): it asserts a trigger's `oag_emit`, an animation's
`oag_on` and the track's published channels through export, import and a re-export.
`moving` writes the example track with collision that moves, `blender_moving.track.toml`
(`moving_parts.py`), and asserts its export, import and re-export and what is refused.
The add-on is registered from this directory, never installed: nothing is written
to the Blender user directory.
"""

import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import bpy  # noqa: E402
from mathutils import Quaternion, Vector  # noqa: E402

import moving_parts  # noqa: E402
import oag_track  # noqa: E402
from oag_track import padfile, pngwrite, racing_line, scene, scene_art, scene_pads, trackfile  # noqa: E402

# Eight control points of a loop, in Blender's X/Y plane (Z up), world units.
CONTROL = [
    (-900, -300),
    (-300, -500),
    (300, -500),
    (900, -300),
    (900, 300),
    (300, 500),
    (-300, 500),
    (-900, 300),
]


def checker_png(path, size=64, cell=8):
    """A deterministic RGBA checker PNG (two greys, alpha 255 and 0 in the corner cell)."""
    px = bytearray()
    for y in range(size):
        for x in range(size):
            light = ((x // cell) + (y // cell)) % 2 == 0
            v = 200 if light else 60
            a = 0 if (x < cell and y < cell) else 255
            px += bytes((v, v, v, a))
    with open(path, "wb") as fh:
        fh.write(pngwrite.encode_rgba(size, size, px))


def add_art(ctx, out_dir):
    """A canopy over the line near (1000, 0), textured with the checker, a cutout."""
    png = os.path.join(out_dir, "blender_checker.png")
    checker_png(png)
    image = bpy.data.images.load(png)
    mat = bpy.data.materials.new("checker")
    mat.use_nodes = True
    mat.use_backface_culling = False
    tex = mat.node_tree.nodes.new("ShaderNodeTexImage")
    tex.image = image
    bsdf = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    mat.node_tree.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    clip = mat.node_tree.nodes.new("ShaderNodeMath")  # alpha clip, the Blender 4.2+ way
    clip.operation = "GREATER_THAN"
    clip.inputs[1].default_value = 0.5
    mat.node_tree.links.new(tex.outputs["Alpha"], clip.inputs[0])
    mat.node_tree.links.new(clip.outputs[0], bsdf.inputs["Alpha"])
    me = bpy.data.meshes.new("canopy")
    me.from_pydata(
        [(950.0, -60.0, 40.0), (1050.0, -60.0, 40.0), (1050.0, 60.0, 40.0), (950.0, 60.0, 40.0)],
        [],
        [(0, 1, 2, 3)],
    )
    uv = me.uv_layers.new(name="UVMap")
    for loop, (u, v) in zip(me.loops, ((0.0, 0.0), (1.0, 0.0), (1.0, 0.25), (0.0, 1.0))):
        uv.data[loop.index].uv = (u, v)
    col = me.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
    for i, c in enumerate(col.data):
        c.color = (0.25, 0.5, 1.0, 1.0)
    col.data[0].color_srgb = (0.5, 0.5, 0.5, 1.0)
    me.color_attributes.active_color = col
    me.materials.append(mat)
    obj = bpy.data.objects.new("canopy", me)
    ctx.scene.collection.objects.link(obj)
    obj.oag_shadow = "cast"
    obj.oag_layer = 2

    def sun_lamp(name, direction, colour, intensity):
        data = bpy.data.lights.new(name, "SUN")
        data.color = colour
        lamp = bpy.data.objects.new(name, data)
        ctx.scene.collection.objects.link(lamp)
        lamp.rotation_mode = "QUATERNION"
        lamp.rotation_quaternion = Vector(direction).normalized().to_track_quat("Z", "Y")
        lamp.oag_intensity = intensity
        return lamp

    sun = sun_lamp("sun", (0.0, 0.0, 1.0), (1.0, 0.9, 0.7), 1.0)
    sun.data.angle = math.radians(2.0)
    sun_lamp("fill", (0.0, 1.0, 0.0), (0.2, 0.25, 0.4), 0.5)
    ctx.scene.oag_sun = sun
    world = bpy.data.worlds.new("World")
    ctx.scene.world = world
    world.use_nodes = True
    bg = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    bg.inputs[0].default_value = (0.1, 0.12, 0.15, 1.0)
    bg.inputs[1].default_value = 1.0
    # Its own sky, so the fixture borrows nothing from a disc and runs on every
    # title: the gradient, with the checker overhead (ADR-0076 decision 14).
    ctx.scene.oag_skybox = True
    ctx.scene.oag_sky_gradient = True
    ctx.scene.oag_sky_zenith = (0.1, 0.25, 0.6)
    ctx.scene.oag_sky_horizon = (0.7, 0.75, 0.8)
    ctx.scene.oag_sky_face_2 = image
    ctx.scene.oag_lensflare = True
    ctx.scene.oag_lensflare_atlas = image


def fresh():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if hasattr(bpy.types, "OAG_OT_tag"):  # a second scene in one run: start from unregistered
        oag_track.unregister()
    oag_track.register()


def make_loop(ctx):
    """The eight-point loop's tagged spline Curve, active, in the current scene."""
    curve = bpy.data.curves.new("centre line", "CURVE")
    curve.dimensions = "3D"
    sp = curve.splines.new("BEZIER")
    sp.bezier_points.add(len(CONTROL) - 1)
    for p, (x, y) in zip(sp.bezier_points, CONTROL):
        p.co = (x, -y, 0.0)
        p.handle_left_type = p.handle_right_type = "AUTO"
    sp.use_cyclic_u = True
    obj = bpy.data.objects.new("centre line", curve)
    ctx.scene.collection.objects.link(obj)
    obj["oag_kind"] = "spline"
    obj.oag_points = 64
    ctx.view_layer.objects.active = obj
    return obj


def add_motion(ctx):
    """An airship (a box, two material slots) flying a loop over the line, and the sun turning.

    Keys at frames 1, 49 and 97 of a 30 fps scene: the airship, 60 above the first
    straight (Blender y = 500, where the start's camera looks), goes 400 units along +X
    and comes back, spinning a full turn about Z (Blender's default Bezier easing,
    sampled per frame on export), and loops; the sun tilts 30 degrees by frame 61 and
    holds (clamp).
    """
    scene = ctx.scene
    scene.render.fps, scene.render.fps_base = 30, 1.0
    scene.frame_start, scene.frame_end = 1, 97
    mats = []
    for name, colour in (("hull", (0.8, 0.2, 0.1, 1.0)), ("gondola", (0.2, 0.2, 0.25, 1.0))):
        mat = bpy.data.materials.new(name)
        mat.use_nodes = True
        bsdf = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        bsdf.inputs["Base Color"].default_value = colour
        mats.append(mat)
    s = 20.0
    verts = [(x * 2 * s, y * s, z * s) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]
    faces = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    me = bpy.data.meshes.new("airship")
    me.from_pydata(verts, [], faces)
    for m in mats:
        me.materials.append(m)
    for poly in me.polygons:
        poly.material_index = 1 if poly.index == 0 else 0
    # Baked light, dark against the sky: a red hull and a near-black gondola.
    col = me.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
    for poly in me.polygons:
        for loop in poly.loop_indices:
            col.data[loop].color = (0.05, 0.05, 0.08, 1.0) if poly.index == 0 else (0.45, 0.04, 0.02, 1.0)
    me.color_attributes.active_color = col
    obj = bpy.data.objects.new("airship", me)
    scene.collection.objects.link(obj)
    obj.oag_loop = "loop"
    for frame, x, turn in ((1, -200.0, 0.0), (49, 200.0, math.pi), (97, -200.0, 2 * math.pi)):
        obj.location = (x, 500.0, 60.0)
        obj.rotation_euler = (0.0, 0.0, turn)
        obj.keyframe_insert("location", frame=frame)
        obj.keyframe_insert("rotation_euler", frame=frame)
    sun = scene.oag_sun
    rest = sun.rotation_quaternion.copy()
    sun.keyframe_insert("rotation_quaternion", frame=1)
    sun.rotation_quaternion = Quaternion((1.0, 0.0, 0.0), math.radians(30.0)) @ rest
    sun.keyframe_insert("rotation_quaternion", frame=61)
    sun.oag_loop = "clamp"
    scene.frame_set(1)


def author_loop(out_dir, motion=False):
    """The loop (with motion, if asked) authored in the open scene, not yet exported."""
    fresh()
    ctx = bpy.context
    obj = make_loop(ctx)
    ctx.scene.oag_track_id = "blender-motion" if motion else "blender-loop"
    ctx.scene.oag_track_title = "Blender Motion" if motion else "Blender Loop"
    ctx.scene.oag_track_notes = "authored headless in Blender with the OAG add-on: 8 control points (chosen, not measured)"
    assert bpy.ops.oag.build_ribbon() == {"FINISHED"}
    assert bpy.ops.oag.add_start() == {"FINISHED"}
    ctx.scene.cursor.location = (900.0, 0.0, 0.0)
    assert bpy.ops.oag.add_pad(kind="speedup") == {"FINISHED"}
    ctx.scene.cursor.location = (-900.0, 0.0, 0.0)
    assert bpy.ops.oag.add_pad(kind="weapon") == {"FINISHED"}
    add_art(ctx, out_dir)
    assert bpy.ops.oag.add_pad_plates() == {"FINISHED"}
    obj.oag_cover_light = 96
    # Its art is a canopy and two plates, not the road: draw the collision under it.
    ctx.scene.oag_draw_collision = True
    if motion:
        add_motion(ctx)
    return ctx


def build_loop(out_dir, motion=False):
    author_loop(out_dir, motion)
    export(os.path.join(out_dir, "blender_motion.track.toml" if motion else "blender_loop.track.toml"))


def export(path):
    track = scene.write_track(bpy.context, path)
    art = len(track.art.meshes) if track.art else 0
    print(f"wrote {path}: {len(track.paths[0].points)} points, {len(track.nodes)} nodes, {art} art meshes")


def reexport(src, out_dir):
    fresh()
    track = trackfile.read(src)
    scene.populate(bpy.context, track, os.path.dirname(src))
    stem = os.path.basename(src).removesuffix(".track.toml")
    export(os.path.join(out_dir, f"{stem}.reexport.track.toml"))


def mode_row(mode, speed="host", sets=None):
    """One row of the scene's *Pads per race mode* table; `sets` None leaves the host's mask."""
    rows = bpy.context.scene.oag_pad_rules
    assert bpy.ops.oag.add_pad_rule() == {"FINISHED"}
    row = rows[len(rows) - 1]
    row.mode, row.speed, row.limit_weapons = mode, speed, sets is not None
    if sets is not None:
        for name, _ in padfile.BITS:
            setattr(row, name, name in sets)
    return row


def pad_checks(out_dir):
    """Pad sets, the mode table and plate indices (docs/tools/blender.md, "Pads per race mode"):
    writes the committed `blender_pads` fixture, then asserts what an export warns of or refuses."""
    ctx = author_loop(out_dir)
    ctx.scene.oag_track_id, ctx.scene.oag_track_title = "blender-pads", "Blender Pads"
    for x, y in ((0.0, 500.0), (0.0, -500.0), (900.0, 300.0)):
        ctx.scene.cursor.location = (x, y, 0.0)
        ctx.view_layer.objects.active = next(o for o in ctx.scene.objects if o.get("oag_kind") == "spline")
        assert bpy.ops.oag.add_pad(kind="weapon") == {"FINISHED"}
    weapons = sorted((o for o in ctx.scene.objects if o.get("oag_kind") == "weapon"), key=lambda o: o.name)
    for pad, name in zip(weapons, ("offensive", "defensive", "elim_offensive", "none")):
        pad.oag_pad_set = name
    assert bpy.ops.oag.add_pad_plates() == {"FINISHED"}
    # The export order is `oag_index`, the reverse of the plates' own order, and a renamed pad keeps
    # its plate: a plate's index is found through the link at export.
    for i, pad in enumerate(reversed(weapons)):
        pad["oag_index"] = i
    weapons[1].name = "the green pad"
    mode_row("eliminator", "off", ("elim_offensive", "elim_defensive"))
    mode_row("single_race", "host", ("offensive",))
    mode_row("time_trial", "on")
    mode_row("head_to_head", "host", ())
    mode_row("zone")
    path = os.path.join(out_dir, "blender_pads.track.toml")
    track = scene.write_track(ctx, path)
    print(f"wrote {path}: {len(track.weapon_pads)} weapon pads, {track.pad_rules}")
    assert track.warnings == [
        "pads.eliminator switches on elim_defensive, but no weapon pad is in that set"
    ], track.warnings

    def export_again():
        return scene.write_track(ctx, os.path.join(out_dir, "pads_checks.track.toml"))

    def indices(track):
        return {m.name: m.pad_index for m in track.art.meshes if m.pad == "weapon"}

    before = indices(track)
    assert sorted(before.values()) == [0, 1, 2, 3], before

    # A plate of a .blend without the pointer is found by `oag_plate_of`'s name.
    plates = sorted((o for o in ctx.scene.objects if o.oag_pad == "weapon"), key=lambda o: o.name)
    legacy = plates[0]
    pad = legacy.oag_plate_pad
    legacy.oag_plate_pad = None
    del legacy["oag_plate_linked"]
    legacy["oag_plate_of"] = pad.name
    assert indices(export_again()) == before

    # A pad duplicated with its plate: the copy shows the copy, at its own index.
    twin_plate = plates[3]
    bpy.ops.object.select_all(action="DESELECT")
    twin_plate.select_set(True)
    twin_plate.oag_plate_pad.select_set(True)
    ctx.view_layer.objects.active = twin_plate
    assert bpy.ops.object.duplicate() == {"FINISHED"}
    copies = list(ctx.selected_objects)
    plate_copy = next(o for o in copies if o.type == "MESH")
    pad_copy = next(o for o in copies if o.type == "EMPTY")
    assert plate_copy.oag_plate_pad == pad_copy, plate_copy.oag_plate_pad
    doubled = indices(export_again())
    assert doubled[twin_plate.name] != doubled[plate_copy.name], doubled
    assert sorted(doubled.values()) == [0, 1, 2, 3, 4], doubled
    for o in copies:
        bpy.data.objects.remove(o, do_unlink=True)

    # A link picked by hand (*Shows pad*) outranks a stale `oag_plate_of`, and its deleted pad is
    # reported rather than looked up again by that name.
    spare = bpy.data.objects.new("spare pad", None)
    spare["oag_kind"] = "weapon"
    ctx.scene.collection.objects.link(spare)
    by_hand = bpy.data.objects.new("hand plate", legacy.data.copy())
    ctx.scene.collection.objects.link(by_hand)
    by_hand.matrix_world = legacy.matrix_world.copy()
    by_hand.oag_pad = "weapon"
    by_hand["oag_plate_of"] = pad.name
    by_hand.oag_plate_pad = spare
    assert indices(export_again())["hand plate"] == 4
    bpy.data.objects.remove(spare, do_unlink=True)
    gone = export_again()
    assert [w for w in gone.warnings if w.startswith("hand plate") and "is gone" in w], gone.warnings
    assert indices(gone)["hand plate"] is None, indices(gone)
    bpy.data.objects.remove(by_hand, do_unlink=True)

    # A plate linked to a pad of the other kind: a warning and no index.
    scene_pads.link_plate(legacy, next(o for o in ctx.scene.objects if o.get("oag_kind") == "speedup"))
    wrong = export_again()
    assert [w for w in wrong.warnings if "not a weapon pad" in w], wrong.warnings
    assert list(indices(wrong).values()).count(None) == 1, indices(wrong)
    scene_pads.link_plate(legacy, pad)

    # A deleted pad: its plate is reported and written without an index, the others renumber.
    bpy.data.objects.remove(plates[1].oag_plate_pad, do_unlink=True)
    deleted = export_again()
    assert [w for w in deleted.warnings if "is gone" in w], deleted.warnings
    left = [i for i in indices(deleted).values() if i is not None]
    assert sorted(left) == [0, 1, 2] and len(indices(deleted)) == 4, indices(deleted)
    # Unlinked from the scene, but the datablock kept alive, is gone too.
    ctx.scene.collection.children["OAG Track"].objects.unlink(plates[2].oag_plate_pad)
    assert len([w for w in export_again().warnings if "is gone" in w]) == 2

    mode_row("zone")
    ctx.scene.oag_pad_rules[len(ctx.scene.oag_pad_rules) - 1].mode = "zone"
    try:
        export_again()
    except trackfile.TrackFileError as e:
        assert "zone is listed twice" in str(e), e
    else:
        raise AssertionError("a mode listed twice was exported")

    # A file naming no mode, or a mask past the four sets, is refused on import.
    with open(path, encoding="utf-8") as fh:
        text = fh.read()
    bad = os.path.join(out_dir, "pads_bad.track.toml")
    for old, new, want in (
        ("[pads.zone]", "[pads.arcade]", "names no race mode"),
        ("weapon_sets = 12", "weapon_sets = 16", "is not a mask from 0 to 15"),
    ):
        assert old in text, old
        with open(bad, "w", encoding="utf-8") as fh:
            fh.write(text.replace(old, new))
        try:
            trackfile.read(bad)
        except trackfile.TrackFileError as e:
            assert want in str(e), e
        else:
            raise AssertionError(f"{new} was read")
    print("pads: ok")


def scenery_checks(out_dir):
    """`blender_scenery.track.toml`, and what the export refuses about its parts."""
    author_loop(out_dir)
    ctx, scn = bpy.context, bpy.context.scene
    checker = next(i for i in bpy.data.images if i.name.startswith("blender_checker"))
    wall = quad_with(ctx, "screen", checker, 0.0)
    wall["oag_screen"] = True
    wall["oag_glow"] = 96
    wall["oag_section"] = 0
    pool = quad_with(ctx, "pool", checker, 100.0)
    pool["oag_shine"] = checker
    pool["oag_water"] = 24.5
    pool["oag_scroll"] = (0.1, -0.25)
    pool["oag_section"] = 1

    board = quad_with(ctx, "start board", checker, 200.0)
    board["oag_start_board"] = True

    def empty(name, at):
        obj = bpy.data.objects.new(name, None)
        ctx.collection.objects.link(obj)
        obj.location = at
        return obj

    for n, (eye, aim) in enumerate((((-300.0, -450.0, 30.0), (-300.0, -500.0, 0.0)), ((900.5, 0.0, 40.0), (900.0, 50.0, 0.0)))):
        cam = bpy.data.objects.new(f"trackside {n}", bpy.data.cameras.new(f"trackside {n}"))
        ctx.collection.objects.link(cam)
        cam.location = eye
        cam.constraints.new("TRACK_TO").target = empty(f"trackside {n} aim", aim)
    sparks, steam = empty("sparks", (0.0, -500.0, 60.0)), empty("steam", (300.0, -520.0, 0.0))
    sparks.rotation_euler = (math.pi, 0.0, 0.0)
    sparks["oag_effect"] = "WO_SPARKS"
    sparks["oag_bursts"] = '{"every": 5.0, "at": [[0.5, 0.2], [2.25, 0.1]]}'
    sparks["oag_light"] = '{"colour": [0.5, 0.75, 1.0], "inner": 4.0, "outer": 40.0}'
    steam["oag_effect"] = "WO_STEAM"
    scn["oag_sections"] = (
        '[{"id": 0, "min": [-950, -10, -550], "max": [0, 90, 550], "sees": [1]},'
        ' {"id": 1, "min": [0, -10, -550], "max": [950, 90, 550], "sees": [0]}]'
    )
    path = os.path.join(out_dir, "blender_scenery.track.toml")
    export(path)

    def refused(owner, key, value, why):
        kept = owner.get(key)
        owner[key] = value
        try:
            scene.write_track(ctx, os.path.join(out_dir, "refused.track.toml"))
        except Exception as e:
            assert why in str(e), f"{key}: {e}"
        else:
            raise AssertionError(f"{key} = {value!r} was written")
        if kept is None:
            del owner[key]
        else:
            owner[key] = kept

    refused(pool, "oag_screen", True, "a track has one")
    refused(pool, "oag_start_board", True, "a track has one")
    refused(board, "oag_screen", True, "a track has one")
    refused(pool, "oag_section", 7, "is no section")
    refused(steam, "oag_bursts", '{"every": 5.0, "at": [[1.0, 0.1]]}', "counted together")
    refused(steam, "oag_bursts", '{"every": 4.0, "at": [[1.0, 0.1]]}', "share one `every`")
    refused(steam, "oag_bursts", "often", "is not JSON")
    refused(steam, "oag_light", '{"colour": [1, 1, 1]}', "lacks a part")


def read_lines(path):
    return [p.racing_line for p in trackfile.read(path).paths[0].points]


def line_checks(out_dir):
    """The racing line's paths, each asserted (docs/tools/blender.md, "The racing line")."""
    fresh()
    ctx = bpy.context
    obj = make_loop(ctx)
    assert bpy.ops.oag.build_ribbon() == {"FINISHED"}
    tagged = lambda kind: [o for o in ctx.scene.objects if o.get("oag_kind") == kind]

    # 1. Default: computed, inside the corridor and off the bounds by the margin.
    auto = [p.racing_line for p in scene.collect(ctx).paths[0].points]
    path = scene.collect(ctx).paths[0].points
    assert any(abs(v) > 1.0 for v in auto), "the default line stayed on the centre"
    for p, (lo, hi) in zip(path, racing_line._box(path, racing_line.MARGIN)):
        assert lo - 1e-5 <= p.racing_line <= hi + 1e-5

    # 2. The switch: off is the centre, exactly as before.
    obj.oag_auto_racing_line = False
    assert all(p.racing_line == 0.0 for p in scene.collect(ctx).paths[0].points)
    obj.oag_auto_racing_line = True

    # 3. The operator makes one editable curve, again replaces it, and the export of
    # an untouched curve is the computed line bit for bit.
    assert bpy.ops.oag.compute_racing_line() == {"FINISHED"}
    assert bpy.ops.oag.compute_racing_line() == {"FINISHED"}
    (line,) = tagged("racing_line")
    assert [p.racing_line for p in scene.collect(ctx).paths[0].points] == auto

    # 4. A nudged point moves its offset by about the nudge, nothing else moves; a
    # nudge past the corridor stops at the margin.
    spline = line.data.splines[0]
    k, push = 20, 3.0
    lateral = scene.to_blender(path[k].lateral)
    base = tuple(spline.points[k].co)[:3]
    spline.points[k].co = (*(base[i] + push * lateral[i] for i in range(3)), 1.0)
    nudged = [p.racing_line for p in scene.collect(ctx).paths[0].points]
    top = racing_line._box(path, racing_line.MARGIN)[k][1]
    assert abs((nudged[k] - auto[k]) - push) < 0.05 or abs(nudged[k] - top) < 0.01, nudged[k]
    assert max(abs(nudged[i] - auto[i]) for i in range(len(auto)) if i != k) < 0.05
    spline.points[k].co = (*(base[i] + 500.0 * lateral[i] for i in range(3)), 1.0)
    far = [p.racing_line for p in scene.collect(ctx).paths[0].points]
    assert abs(far[k] - top) < 1e-4, far[k]
    spline.points[k].co = (*base, 1.0)

    # 5. Export, import (the importer rebuilds the curve), export again: the same bytes.
    first = os.path.join(out_dir, "line_check.track.toml")
    scene.write_track(ctx, first)
    fresh()
    track = trackfile.read(first)
    scene.populate(ctx, track, out_dir)
    assert len(tagged("racing_line")) == 1, "the importer did not rebuild the racing-line curve"
    again = os.path.join(out_dir, "line_check.reexport.track.toml")
    scene.write_track(ctx, again)
    stem = lambda path, ext: path.removesuffix(".track.toml") + ext
    assert open(stem(first, ".glb"), "rb").read() == open(stem(again, ".glb"), "rb").read(), "glb changed"
    names = lambda path: open(path).read().replace(os.path.basename(stem(path, ".glb")), "<glb>")
    assert names(first) == names(again), "the manifest changed in the round trip"

    # 6. Editing the imported curve changes the imported (baked) spline's line.
    (line,) = tagged("racing_line")
    spline = line.data.splines[0]
    before = read_lines(again)
    base = tuple(spline.points[10].co)[:3]
    lateral = scene.to_blender(track.paths[0].points[10].lateral)
    push = -2.0 if before[10] > 0 else 2.0  # towards the centre: room inside the box
    spline.points[10].co = (*(base[i] + push * lateral[i] for i in range(3)), 1.0)
    edited = os.path.join(out_dir, "line_check.edited.track.toml")
    scene.write_track(ctx, edited)
    after = read_lines(edited)
    assert abs((after[10] - before[10]) - push) < 0.05, (before[10], after[10])
    # 7. An imported (baked) spline has no computed default, but the operator works on it.
    fresh()
    oval = os.path.join(HERE, "..", "..", "crates", "trackfile", "tests", "fixtures", "oval.track.toml")
    track = trackfile.read(oval)
    assert all(p.racing_line == 0.0 for p in track.paths[0].points)
    scene.populate(ctx, track, os.path.dirname(oval))
    assert not tagged("racing_line"), "a file with the centre line everywhere gets no curve"
    (spline_obj,) = tagged("spline")
    ctx.view_layer.objects.active = spline_obj
    assert bpy.ops.oag.compute_racing_line() == {"FINISHED"}
    out = os.path.join(out_dir, "line_check.oval.track.toml")
    scene.write_track(ctx, out)
    made = trackfile.read(out).paths[0].points
    assert any(abs(p.racing_line) > 1.0 for p in made), "the operator left the imported oval on the centre"
    for p, (lo, hi) in zip(made, racing_line._box(made, racing_line.MARGIN)):
        assert lo - 1e-5 <= p.racing_line <= hi + 1e-5
    print("racing line: default, switch, operator, nudge, clamp, import round trip, imported edit, operator on an import: ok")


def effect_checks(src, out_dir):
    """A mod effect TOML into a preview and back out (docs/tools/blender.md, "Mod effects")."""
    import tomllib

    from oag_track import effectfile

    fresh()
    bpy.ops.mesh.primitive_cube_add()
    cube = bpy.context.active_object
    assert bpy.ops.oag.preview_effect(filepath=src) == {"FINISHED"}
    systems = [m for m in cube.modifiers if m.type == "PARTICLE_SYSTEM"]
    with open(src, "rb") as f:
        want = tomllib.load(f)
    assert len(systems) == len(want["emitter"]), "one particle system per emitter"
    first = systems[0].particle_system.settings
    assert first.lifetime == want["emitter"][0]["lifetime"][0] and first.frame_end > first.frame_start
    out = os.path.join(out_dir, "effect.reexport.toml")
    assert bpy.ops.oag.export_effect(filepath=out) == {"FINISHED"}
    with open(out, "rb") as f:
        got = tomllib.load(f)
    assert got == want, "export gave a different effect than import took"
    # Edited in the Text Editor, then exported again.
    block = bpy.data.texts[cube[effectfile.PROP]]
    block.clear()
    old = want["emitter"][0]["duration"]
    new = old + 2
    text = effectfile.dumps(want)
    assert f"duration = {old}" in text, "the first emitter's duration is in the text"
    block.write(text.replace(f"duration = {old}", f"duration = {new}", 1))
    assert bpy.ops.oag.export_effect(filepath=out) == {"FINISHED"}
    with open(out, "rb") as f:
        edited = tomllib.load(f)
    assert edited["emitter"][0]["duration"] == new
    # A broken one is refused and writes nothing.
    block.clear()
    block.write("not toml [")
    try:
        bpy.ops.oag.export_effect(filepath=os.path.join(out_dir, "never.toml"))
        raise AssertionError("a broken effect was exported")
    except RuntimeError:
        pass
    assert not os.path.exists(os.path.join(out_dir, "never.toml"))
    print("mod effect: preview, export equal on import, text edit, broken refused: ok")


def props_checks(out_dir):
    """`mod_*` properties on pads, the spline and the scene, trigger Empties, make-trigger,
    export, import."""
    fresh()
    ctx = bpy.context
    make_loop(ctx)
    assert bpy.ops.oag.build_ribbon() == {"FINISHED"}
    assert bpy.ops.oag.add_start() == {"FINISHED"}
    ctx.scene.cursor.location = (900.0, 0.0, 0.0)
    assert bpy.ops.oag.add_pad(kind="speedup") == {"FINISHED"}
    pad = ctx.active_object if ctx.active_object and ctx.active_object.get("oag_kind") == "speedup" else next(
        o for o in ctx.scene.objects if o.get("oag_kind") == "speedup"
    )
    pad["mod_boost"] = 1.5
    pad["mod_armed"] = True
    ctx.scene["mod_laps_bonus"] = 3.0
    next(o for o in ctx.scene.objects if o.get("oag_kind") == "spline")["mod_pit"] = True
    bpy.ops.mesh.primitive_cube_add(size=2.0, location=(10.0, 20.0, 5.0))
    box = ctx.active_object
    box.name = "gate"
    box.scale = (3.0, 4.0, 1.0)
    for o in ctx.scene.objects:
        o.select_set(False)
    box.select_set(True)
    assert bpy.ops.oag.trigger_from_mesh() == {"FINISHED"}
    trigger = bpy.data.objects["oag/triggers/gate"]
    trigger["mod_points"] = 10.0
    path = os.path.join(out_dir, "props.track.toml")
    track = scene.write_track(ctx, path)
    assert [t.name for t in track.triggers] == ["gate"]
    assert track.triggers[0].props == {"points": 10.0}
    assert track.speedup_pads[0].props == {"boost": 1.5, "armed": 1.0}
    assert track.props == {"laps_bonus": 3.0}
    assert track.paths[0].props == {"pit": 1.0}
    t = track.triggers[0]
    assert t.min == (-3.0, -1.0, -4.0) and t.max == (3.0, 1.0, 4.0), (t.min, t.max)
    again = trackfile.read(path)
    assert again.triggers[0].props == t.props and again.props == track.props
    assert again.paths[0].props == track.paths[0].props
    fresh()
    scene.populate(bpy.context, again, out_dir)
    path2 = os.path.join(out_dir, "props.reexport.track.toml")
    track2 = scene.write_track(bpy.context, path2)
    assert track2.triggers[0].props == t.props and track2.speedup_pads[0].props == track.speedup_pads[0].props
    assert track2.props == track.props
    assert track2.paths[0].props == track.paths[0].props
    same = open(path).read() == open(path2).read().replace("props.reexport.glb", "props.glb")
    assert same, "the re-export differs from the export"
    print("track props: pad, spline and scene mod_*, trigger Empty, make-trigger-from-mesh, export, import, re-export: ok")


def channel_checks(out_dir):
    """Event channels: a trigger Empty's `oag_emit`, an animation's `oag_on` and the track's
    published channels survive export, import and a re-export; a trigger naming a channel the
    track does not publish, and a malformed name, are refused by name."""
    ctx = author_loop(out_dir, motion=True)
    channel = "test.gate/open"
    bpy.data.objects["airship"].oag_on = channel
    bpy.data.objects["airship"].oag_on_value = "2"
    # A gate over spline point 8 (about 500 units on, well clear of the grid): a box 120 wide
    # either way and 80 tall, so a craft driving the road passes through it.
    ahead = scene.to_blender(scene.collect(ctx).paths[0].points[8].pos)
    # The airship flies its loop above the gate (its keys fly 400 units about x = 0, y = 500, z = 60).
    airship = bpy.data.objects["airship"]
    airship.delta_location = (ahead[0], ahead[1] - 500.0, ahead[2] + 25.0 - 60.0)
    bpy.ops.mesh.primitive_cube_add(size=2.0, location=ahead)
    box = ctx.active_object
    box.name = "gate"
    box.scale = (60.0, 60.0, 40.0)
    for o in ctx.scene.objects:
        o.select_set(False)
    box.select_set(True)
    assert bpy.ops.oag.trigger_from_mesh() == {"FINISHED"}
    trigger = bpy.data.objects["oag/triggers/gate"]
    trigger.oag_emit = channel
    path = os.path.join(out_dir, "channels.track.toml")
    try:
        scene.write_track(ctx, path)
    except trackfile.TrackFileError as e:
        assert channel in str(e) and "publishes" in str(e), str(e)
    else:
        raise AssertionError("a trigger naming an unpublished channel was written")
    ctx.scene.oag_track_channels = channel
    # What the race sends by itself: a row naming another channel, half a lap and a word among the
    # values are refused, then two rows of either kind.
    assert bpy.ops.oag.add_send() == {"FINISHED"} and bpy.ops.oag.add_send() == {"FINISHED"}
    lap, clock = ctx.scene.oag_sends
    assert lap.channel == channel and lap.on == "leader_lap" and lap.after == 1.0
    for key, wrong, says in (
        ("channel", "test.gate/other", "publishes"),
        ("after", 1.5, "whole number"),
        ("values", "1, left", "left"),
    ):
        right = getattr(lap, key)
        setattr(lap, key, wrong)
        try:
            scene.write_track(ctx, path)
        except trackfile.TrackFileError as e:
            assert "row 1" in str(e) and says in str(e), str(e)
        else:
            raise AssertionError(f"a row with {key} {wrong!r} was written")
        setattr(lap, key, right)
    lap.after, lap.every = 2.0, 3.0
    clock.on, clock.after, clock.values = "go", 0.1, "1, 2.5"
    ctx.scene.oag_track_air_seconds = 0.5
    try:
        scene.write_track(ctx, path)
    except trackfile.TrackFileError as e:
        assert "1 to 60" in str(e), str(e)
    else:
        raise AssertionError("half a second in the air was written")
    ctx.scene.oag_track_air_seconds = 6.5
    track = scene.write_track(ctx, path)
    assert [t.emits for t in track.triggers] == [channel] and track.channels == [channel]
    assert [a.on for a in track.art.animations] == [channel, None], [a.on for a in track.art.animations]
    assert [a.on_value for a in track.art.animations] == [2.0, None], [a.on_value for a in track.art.animations]
    again = trackfile.read(path)
    rows = [(s.on, s.after, s.every, s.values) for s in track.sends]
    assert rows[0] == ("leader_lap", 2.0, 3.0, []), rows
    assert rows[1] == ("go", clock.after, None, [1.0, 2.5]), rows
    assert again.sends == track.sends, again.sends
    assert [t.emits for t in again.triggers] == [channel] and again.channels == [channel]
    assert [a.on for a in again.art.animations] == [channel, None]
    assert [a.on_value for a in again.art.animations] == [2.0, None]
    fresh()
    scene.populate(bpy.context, again, out_dir)
    assert bpy.data.objects["oag/triggers/gate"].oag_emit == channel
    assert any(o.oag_on == channel for o in bpy.data.objects), "no imported object starts on the channel"
    assert any(o.oag_on_value == "2.0" for o in bpy.data.objects), "no imported object keeps its start value"
    assert bpy.context.scene.oag_track_channels == channel
    assert again.air_seconds == bpy.context.scene.oag_track_air_seconds == 6.5
    path2 = os.path.join(out_dir, "channels.reexport.track.toml")
    scene.write_track(bpy.context, path2)
    same = open(path).read() == open(path2).read().replace("channels.reexport.glb", "channels.glb")
    assert same, "the re-export differs from the export"
    bpy.data.objects["oag/triggers/gate"].oag_emit = "gate"
    try:
        scene.write_track(bpy.context, path2)
    except trackfile.TrackFileError as e:
        assert "'gate'" in str(e) and "<mod id>/<name>" in str(e), str(e)
    else:
        raise AssertionError("a malformed channel name was written")
    print("event channels: trigger oag_emit, animation oag_on, track publishes and sends, export, import, re-export: ok")


def moving_checks(out_dir):
    """Collision that moves: the example track, its settings through export, import and a
    re-export, a picture on its collider's animation, and each refusal by the object's name."""
    fresh()
    ctx = bpy.context
    spline = make_loop(ctx)
    moving_parts.author(ctx, spline)
    assert bpy.ops.oag.add_start() == {"FINISHED"}
    ctx.scene.cursor.location = (-900.0, 0.0, 0.0)
    assert bpy.ops.oag.add_pad(kind="speedup") == {"FINISHED"}
    ctx.scene.cursor.location = (-990.0, 150.0, 0.0)
    assert bpy.ops.oag.add_pad(kind="weapon") == {"FINISHED"}
    assert bpy.ops.oag.add_pad_plates() == {"FINISHED"}
    path = os.path.join(out_dir, "blender_moving.track.toml")
    export(path)

    names = lambda track: {track.nodes[p.node].name: (m.name, p.carries) for m in track.movers for p in m.parts}
    want = {"bridge": ("bridge", True), "gate": ("gate", True), "lift": ("lift", True), "lift skirt": ("lift", True)}
    assert names(trackfile.read(path)) == want, names(trackfile.read(path))

    bridge, gate, lift = (bpy.data.objects[n] for n in ("bridge", "gate", "lift"))
    bridge.oag_carries = False
    bridge.scale = (1.0, 0.98, 1.0)
    gate.oag_on, gate.oag_on_value, gate.oag_loop = "test.gate/open", "2", "clamp"
    gate.oag_off, gate.oag_off_value, gate.oag_gives_way = "test.gate/open", "3", 7.1
    ctx.scene.oag_track_trapped = "destroyed"
    path = os.path.join(out_dir, "moving.track.toml")
    track = scene.write_track(ctx, path)
    again = trackfile.read(path)
    assert again.trapped == "destroyed" and names(again)["bridge"] == ("bridge", False)
    clock = {m.name: (m.repeat, m.on, m.on_value, m.back) for m in again.movers}
    assert clock["gate"] == ("clamp", "test.gate/open", 2.0, ("test.gate/open", 3.0, 7.1)), clock
    # The picture hangs on the gate and says nothing itself: it has the gate's name and settings.
    drawn = {a.name: (a.repeat, a.on, a.on_value, a.back) for a in again.art.animations}
    assert drawn == clock, (drawn, clock)
    assert again.nodes == track.nodes and again.movers == track.movers

    fresh()
    scene.populate(bpy.context, again, out_dir)
    ctx = bpy.context
    assert ctx.scene.oag_track_trapped == "destroyed"
    path2 = os.path.join(out_dir, "moving.reexport.track.toml")
    scene.write_track(ctx, path2)
    b = trackfile.read(path2)
    assert names(b) == names(again)
    assert {m.name: (m.repeat, m.on, m.on_value, m.back) for m in b.movers} == clock
    flat = lambda t: [v for m in t.movers for p in m.parts for k in (*p.moves, *p.turns) for v in (k[0], *k[1])]
    assert len(flat(b)) == len(flat(again))
    worst = max(abs(x - y) for x, y in zip(flat(b), flat(again)))
    assert worst < 1e-4, worst
    assert [n.meshes for n in b.nodes] == [n.meshes for n in again.nodes]

    def refused(*says):
        try:
            scene.write_track(ctx, path2)
        except trackfile.TrackFileError as e:
            assert all(s in str(e) for s in says), str(e)
            return
        raise AssertionError(f"written, and should say {says}")

    by_name = lambda name: next(o for o in ctx.scene.objects if o.get("oag_name") == name)
    for name, kind, says in (("lift", "mag_floor", "ordinary floor"), ("gate", "reset", "reset surface cannot move")):
        o = by_name(name)
        was = o["oag_kind"]
        o["oag_kind"] = kind
        refused(repr(o.name), says)
        o["oag_kind"] = was
    pad = next(o for o in ctx.scene.objects if o.get("oag_kind") == "speedup")
    rest = pad.location.copy()
    pad.keyframe_insert("location", frame=1)
    pad.location.x += 5.0
    pad.keyframe_insert("location", frame=30)
    refused(repr(pad.name), "a pad cannot move")
    pad.animation_data_clear()
    pad.location = rest
    o = by_name("gate")
    for prop, value, says in (
        ("oag_loop", "loop", "a loop cannot go back"),
        ("oag_on", "", "needs an oag_on"),
        ("oag_off_value", "2.0", "one event would start it and send it back"),
        ("oag_off", "", "oag_off_value needs an oag_off"),
        ("oag_off", "gate", "<mod id>/<name>"),
        ("oag_gives_way", 0.5, "write 1 to 600 seconds"),
    ):
        # Its picture was imported with keys of its own, and has the same settings.
        same = [x for x in ctx.scene.objects if x.get("oag_anim") == "gate"]
        was = getattr(o, prop), o.oag_on_value
        for x in same:
            setattr(x, prop, value)
            if prop == "oag_on":
                x.oag_on_value = ""
        refused(says)
        for x in same:
            setattr(x, prop, was[0])
            x.oag_on_value = was[1]
    o.location.z += 60.0
    o.keyframe_insert("location", frame=10)
    refused("'gate'", "units a second", "give it more time")
    print("moving collision: the example, its settings, one animation with its picture, import, re-export, refusals: ok")


def quad_with(ctx, name, image, x):
    """A one-quad art mesh at `x` along the track whose material samples `image`."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    tex = mat.node_tree.nodes.new("ShaderNodeTexImage")
    tex.image = image
    bsdf = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    mat.node_tree.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    me = bpy.data.meshes.new(name)
    me.from_pydata([(x, -20.0, 30.0), (x + 40.0, -20.0, 30.0), (x + 40.0, 20.0, 30.0), (x, 20.0, 30.0)], [], [(0, 1, 2, 3)])
    me.uv_layers.new(name="UVMap")
    me.materials.append(mat)
    obj = bpy.data.objects.new(name, me)
    ctx.scene.collection.objects.link(obj)
    return obj


def solid_png(path, rgba, size=4):
    with open(path, "wb") as fh:
        fh.write(pngwrite.encode_rgba(size, size, bytes(rgba) * (size * size)))


def exported_bytes(path):
    """The first texel of an exported PNG, as the four bytes a game reads."""
    img = bpy.data.images.load(path, check_existing=False)
    px = img.pixels[:4]
    return tuple(int(v * 255 + 0.5) for v in px)


def texture_checks(out_dir):
    """Every own-image case an export has to survive (docs/tools/blender.md, "Textures"):
    each fails if the piece that handles it is dropped."""
    import shutil

    work = os.path.join(out_dir, "textures")
    shutil.rmtree(work, ignore_errors=True)
    os.makedirs(os.path.join(work, "a"))
    os.makedirs(os.path.join(work, "b"))
    ctx = author_loop(work)
    for o in [o for o in bpy.data.objects if o.type == "MESH" and o.get("oag_kind") is None]:
        bpy.data.objects.remove(o)
    ctx.scene.oag_lensflare = False
    ctx.scene.oag_skybox = False

    solid_png(os.path.join(work, "a", "rock.png"), (10, 20, 30, 255))
    solid_png(os.path.join(work, "b", "rock.png"), (200, 150, 100, 255))
    a = bpy.data.images.load(os.path.join(work, "a", "rock.png"))
    b = bpy.data.images.load(os.path.join(work, "b", "rock.png"))
    a.name, b.name = "rock_a", "rock_b"

    packed_src = os.path.join(work, "packed_src.png")
    solid_png(packed_src, (1, 2, 3, 255))
    packed_bytes = open(packed_src, "rb").read()
    packed = bpy.data.images.load(packed_src)
    packed.name = "packed_in_blend"
    packed.pack()
    os.remove(packed_src)  # nothing on disk: only the .blend holds it

    painted = bpy.data.images.new("painted", 4, 2)
    painted.pixels = [0.5, 0.25, 1.0, 1.0] * 8
    floaty = bpy.data.images.new("hdr", 2, 2, float_buffer=True)
    floaty.pixels = [0.214, 0.214, 0.214, 1.0] * 4
    data = bpy.data.images.new("normals", 2, 2, float_buffer=True)
    data.colorspace_settings.name = "Non-Color"
    data.pixels = [0.5, 0.5, 1.0, 1.0] * 4
    premul = bpy.data.images.new("premul", 2, 2, alpha=True, float_buffer=True)
    premul.alpha_mode = "PREMUL"
    premul.pixels = [0.5, 0.0, 0.0, 0.5] * 4  # straight linear (1, 0, 0) at alpha 0.5

    jpg_path = os.path.join(work, "photo.jpg")
    jpg = bpy.data.images.new("photo", 8, 8)
    jpg.pixels = [200 / 255, 100 / 255, 50 / 255, 1.0] * 64
    jpg.filepath_raw = jpg_path
    jpg.file_format = "JPEG"
    jpg.save()
    bpy.data.images.remove(jpg)
    jpg = bpy.data.images.load(jpg_path)
    jpg.name = "photo"
    tga_path = os.path.join(work, "skin.tga")
    tga = bpy.data.images.new("skin", 4, 4)
    tga.pixels = [0.5, 0.5, 0.5, 1.0] * 16
    tga.filepath_raw = tga_path
    tga.file_format = "TARGA"
    tga.save()
    bpy.data.images.remove(tga)
    tga = bpy.data.images.load(tga_path)
    tga.name = "skin"

    dirty_path = os.path.join(work, "dirty.png")
    solid_png(dirty_path, (255, 0, 0, 255))
    dirty = bpy.data.images.load(dirty_path)
    dirty.name = "dirty"
    dirty.pixels = [0.0, 1.0, 0.0, 1.0] * 16

    images = [a, b, packed, painted, floaty, data, jpg, tga, dirty, a, premul]
    for i, image in enumerate(images):
        quad_with(ctx, f"q{i}", image, 100.0 + 60.0 * i)
    path = os.path.join(work, "tex.track.toml")
    track = scene.write_track(ctx, path)
    rows = [t.image for t in track.art.textures]
    by_object = {m.name: rows[m.texture] for m in track.art.meshes}
    name_of = {i.name: by_object[f"q{n}"] for n, i in enumerate(images)}
    print("texture rows:", name_of)

    assert all(t.host is None for t in track.art.textures)
    assert name_of["rock_a"] == "rock.png" and name_of["rock_b"] != "rock.png", "a name collision got one name"
    assert len(set(rows)) == len(rows) == len(images) - 1, f"the image used twice is one row: {rows}"
    assert by_object["q9"] == by_object["q0"], "one image, two meshes, two rows"
    f = lambda image: os.path.join(work, name_of[image])
    assert open(f("rock_a"), "rb").read() == open(os.path.join(work, "a", "rock.png"), "rb").read(), "a file PNG is copied as it is"
    assert exported_bytes(f("rock_a")) == (10, 20, 30, 255), exported_bytes(f("rock_a"))
    assert exported_bytes(f("rock_b")) == (200, 150, 100, 255), "the second rock.png lost to the first"
    assert open(f("packed_in_blend"), "rb").read() == packed_bytes, "a packed PNG is written out as it is"
    assert exported_bytes(f("painted")) == (128, 64, 255, 255), exported_bytes(f("painted"))
    assert exported_bytes(f("hdr")) in {(127, 127, 127, 255), (128, 128, 128, 255)}, f"float is linear, a PNG is sRGB: {exported_bytes(f('hdr'))}"
    assert exported_bytes(f("normals")) in {(127, 127, 255, 255), (128, 128, 255, 255)}, "data is written raw"
    jr, jg, jb, ja = exported_bytes(f("photo"))
    assert abs(jr - 200) <= 4 and abs(jg - 100) <= 4 and abs(jb - 50) <= 4, (jr, jg, jb)
    assert exported_bytes(f("skin")) in {(127, 127, 127, 255), (128, 128, 128, 255)}, "a TGA keeps its stored values"
    assert exported_bytes(f("premul")) == (255, 0, 0, 128), f"premultiplied alpha: {exported_bytes(f('premul'))}"
    assert all(os.path.splitext(n)[1] == ".png" for n in rows)
    assert exported_bytes(f("dirty")) == (0, 255, 0, 255), "a PNG painted since it loaded was copied stale"
    for n in rows:
        assert pngwrite.is_png(open(os.path.join(work, n), "rb").read(8)), n
    again = trackfile.read(path)
    assert [t.image for t in again.art.textures] == rows

    gone = os.path.join(work, "gone.png")
    solid_png(gone, (9, 9, 9, 255))
    lost = bpy.data.images.load(gone)
    lost.name = "lost_image"
    os.remove(gone)
    quad_with(ctx, "lost_quad", lost, 900.0)
    stale = os.path.join(work, "refused.track.toml")
    try:
        scene.write_track(ctx, stale)
    except scene_art.ArtError as e:
        assert "lost_image" in str(e) and "gone.png" in str(e), str(e)
    else:
        raise AssertionError("an image whose file is gone was exported")
    assert not os.path.exists(stale), "a refused export wrote a manifest"
    print("own textures: file, packed, generated, float, data, JPG, TGA, painted, collision, reused, missing: ok")


HOST_SLUG = "wipeout-pulse"
HOST_ENTRY = "Data\\Environments\\03_Track\\track.vex"
HOST_PATH = (
    "wipeout-pulse/data/environments/03_track/track.vex/data/environments/generictracktextures/_wall6_1.png"
)  # the same literal as `host_export::tests` in oag-raceplay


# (slug, circuit entry, texture name, path under the folder): the same rows as
# `each_titles_texture_names_land_where_the_add_on_looks` in oag-raceplay. A PS3 or PS4
# material's name starts with a separator and keeps its own extension.
HOST_TITLE_PATHS = (
    (
        "wipeout-hd",
        "Data\\Environments\\03_Track\\track.vex",
        "/data/environments/03_track/hd_textures/dds/ds_speedup_cs.gtf",
        "wipeout-hd/data/environments/03_track/track.vex/data/environments/03_track/hd_textures/dds/ds_speedup_cs.png",
    ),
    (
        "wipeout-2048",
        "Data\\art\\published\\environments\\altima\\track.vex",
        "data/art/published/environments/altima/textures/jreilly_crane_da.gxt",
        "wipeout-2048/data/art/published/environments/altima/track.vex/"
        "data/art/published/environments/altima/textures/jreilly_crane_da.png",
    ),
    (
        "wipeout-omega-collection",
        "Data\\environments\\tech_de_ra\\track.vex",
        "data/environments/tech_de_ra/texturesps4/hull.gnf",
        "wipeout-omega-collection/data/environments/tech_de_ra/track.vex/"
        "data/environments/tech_de_ra/texturesps4/hull.png",
    ),
    (
        "wipeout-pure",
        "Data\\Environments\\01_Vineta_K\\track.vex",
        "Data\\Environments\\01_Vineta_K\\Textures\\ag03.tga",
        "wipeout-pure/data/environments/01_vineta_k/track.vex/data/environments/01_vineta_k/textures/ag03.png",
    ),
)


# Where else the first host image is: another platform's disc of the title.
HOST_ALSO = (("Data\\Environments\\01_Track\\track.vex", "Data\\Environments\\NewStaticAds\\a.tga"),)


def host_image(name):
    """A host reference as an import makes it: an 8 x 8 placeholder carrying its two properties."""
    image = bpy.data.images.new(name.rsplit("\\", 1)[-1], 8, 8)
    image["oag_host_entry"], image["oag_host_name"] = HOST_ENTRY, name
    return image


def packed_in(path):
    """The names of the images a .blend file holds packed. The file is compressed, so its
    bytes cannot be searched: its images are linked in and read, then dropped."""
    import shutil

    probe = path + ".probe.blend"  # the open file cannot be linked from
    shutil.copyfile(path, probe)
    with bpy.data.libraries.load(probe, link=True) as (src, dst):
        dst.images = list(src.images)
    names = sorted(i.name for i in dst.images if i.packed_file is not None)
    libs = {i.library for i in dst.images}
    bpy.data.batch_remove(dst.images)
    for lib in libs:
        bpy.data.libraries.remove(lib)
    return names


def escape_checks(work, folder):
    """Names that would leave the host folder are refused, on this side as in Rust."""
    from oag_track import images

    for entry, name in (
        (HOST_ENTRY, "..\\..\\outside.tga"),
        (HOST_ENTRY, "Data\\..\\..\\..\\outside.tga"),
        ("..", "outside.tga"),
        (HOST_ENTRY, "c:\\windows\\x.tga"),
        ("/", "/"),
        (HOST_ENTRY, "\\"),
    ):
        assert images.host_file(folder, HOST_SLUG, entry, name) is None, (entry, name)
    assert images.host_file(folder, HOST_SLUG, HOST_ENTRY, "a.b\\c.tga") is not None
    outside = os.path.join(os.path.dirname(os.path.abspath(folder)), "outside.png")
    solid_png(outside, (1, 2, 3, 255))
    traversal = host_image("..\\..\\outside.tga")
    traversal.name = "traversal"
    before = traversal.source
    linked, missing = images.link_host_images(folder, HOST_SLUG)
    assert traversal.source == before and "..\\..\\outside.tga" in missing, "a name outside the folder was linked"
    bpy.data.images.remove(traversal)
    os.remove(outside)


def host_checks(out_dir, manifest=None, folder=None):
    """Host textures linked from a folder, never packed (docs/tools/blender.md, "Host textures").
    With no `manifest` it runs on generated pictures standing in for an export of a disc;
    with one (a track file and the folder `just export-host-textures` wrote) it imports that."""
    import shutil

    from oag_track import images

    work = os.path.join(out_dir, "host")
    shutil.rmtree(work, ignore_errors=True)
    os.makedirs(work)
    names = {
        "wall": "Data\\Environments\\GenericTrackTextures\\_wall6_1.tga",
        "grass": "Data\\Environments\\03_Track\\Textures\\Grass.tga",
        "absent": "Data\\Environments\\03_Track\\Textures\\NotExported.tga",
    }
    assert os.path.relpath(images.host_file(work, HOST_SLUG, HOST_ENTRY, names["wall"]), work) == HOST_PATH
    for slug, entry, name, path in HOST_TITLE_PATHS:
        at = images.host_file(work, slug, entry, name)
        assert at is not None and os.path.relpath(at, work).replace(os.sep, "/") == path, (slug, at)
    if manifest is None:
        folder = os.path.join(work, "exported")
        colours = {"wall": (250, 10, 10, 255), "grass": (10, 250, 10, 255)}
        for key, rgba in colours.items():
            at = images.host_file(folder, HOST_SLUG, HOST_ENTRY, names[key])
            os.makedirs(os.path.dirname(at), exist_ok=True)
            solid_png(at, rgba)
        ctx = author_loop(work)
        for o in [o for o in bpy.data.objects if o.type == "MESH" and o.get("oag_kind") is None]:
            bpy.data.objects.remove(o)
        ctx.scene.oag_lensflare = False
        ctx.scene.oag_skybox = False
        ctx.scene.oag_track_host = HOST_SLUG
        for n, key in enumerate(names):
            image = host_image(names[key])
            if n == 0:
                image["oag_host_also"] = json.dumps(HOST_ALSO)
            quad_with(ctx, f"h{n}", image, 100.0 + 60.0 * n)
        manifest = os.path.join(work, "host.track.toml")
        before = scene.write_track(ctx, manifest)
        assert [t.host for t in before.art.textures] == [(HOST_ENTRY, n) for n in names.values()]
        assert before.art.textures[0].also == HOST_ALSO, "a host image's further places were not exported"
        assert all(t.also == () for t in before.art.textures[1:])
        assert not [f for f in os.listdir(work) if f.endswith(".png") and f != "blender_checker.png"], "a host image was written as a file"
    else:
        colours = None
    track = trackfile.read(manifest)
    fresh()
    scene.populate(bpy.context, track, os.path.dirname(manifest))
    assert all(i.source != "FILE" for i in bpy.data.images if i.get("oag_host_entry")), "linked with no folder set"
    again = scene.write_track(bpy.context, os.path.join(work, "again.track.toml"))
    assert [(t.host, t.also) for t in again.art.textures] == [(t.host, t.also) for t in track.art.textures], (
        "an import and an export changed the host references"
    )
    try:
        bpy.ops.oag.link_host_textures(folder="")
    except RuntimeError as e:
        assert "Host texture folder" in str(e), str(e)
    else:
        raise AssertionError("linked with no folder at all")
    assert bpy.ops.oag.link_host_textures(folder=folder) == {"FINISHED"}
    first = sorted(i.filepath for i in bpy.data.images if i.source == "FILE" and i.get("oag_host_entry"))
    fresh()
    scene.populate(bpy.context, track, os.path.dirname(manifest), folder)
    assert first == sorted(i.filepath for i in bpy.data.images if i.source == "FILE" and i.get("oag_host_entry")), (
        "the panel's link and an import's link differ"
    )
    host = [i for i in bpy.data.images if i.get("oag_host_entry")]
    assert host and all(i.packed_file is None for i in host), "an import packed a host image"
    linked = [i for i in host if i.source == "FILE"]
    unlinked = [i.get("oag_host_name") for i in host if i.source != "FILE"]
    print(f"host import: {len(linked)} of {len(host)} host image(s) linked, not linked: {unlinked}")
    for i in linked:
        assert i.filepath and os.path.isfile(bpy.path.abspath(i.filepath)), i.filepath
        assert os.path.abspath(bpy.path.abspath(i.filepath)).startswith(os.path.abspath(folder)), i.filepath
        assert colours is None or tuple(i.size) == (4, 4), f"a linked image is still the placeholder: {tuple(i.size)}"
    if colours is not None:
        assert unlinked == [names["absent"]], unlinked
        by_name = {i["oag_host_name"]: i for i in host}
        for key, rgba in colours.items():
            img = by_name[names[key]]
            assert tuple(int(v * 255 + 0.5) for v in img.pixels[:4]) == rgba, (key, tuple(img.pixels[:4]))
            assert tuple(img.size) == (4, 4)
        assert tuple(by_name[names["absent"]].size) == (8, 8), "a texture with no file lost its placeholder"
    else:
        assert not unlinked, f"host textures with no exported file: {unlinked}"

    escape_checks(work, folder)

    # A host image that lost its properties is still a host image (it is linked from the
    # folder), and one whose properties were emptied is refused: neither exports as an own texture.
    victim = next(i for i in host if i.source == "FILE")
    entry, name = victim["oag_host_entry"], victim["oag_host_name"]
    from oag_track import scene_art as art

    for state in ("deleted", "emptied"):
        if state == "deleted":
            del victim["oag_host_entry"], victim["oag_host_name"]
        else:
            victim["oag_host_entry"] = victim["oag_host_name"] = ""
        assert images.is_host(victim), f"a host image with its properties {state} became an own image"
        try:
            scene.write_track(bpy.context, os.path.join(work, f"{state}.track.toml"))
        except art.ArtError as e:
            assert victim.name in str(e), str(e)
        else:
            raise AssertionError(f"a host image with its properties {state} was exported")
        assert not os.path.exists(os.path.join(work, f"{state}.track.toml")), "a refused export wrote a manifest"
    victim["oag_host_entry"], victim["oag_host_name"] = entry, name

    solid_png(os.path.join(work, "own_file.png"), (30, 60, 90, 255))
    own = bpy.data.images.load(os.path.join(work, "own_file.png"))
    own.name = "own_painted"
    own.use_fake_user = True
    solid_png(os.path.join(work, "own_gone.png"), (90, 60, 30, 255))
    gone = bpy.data.images.load(os.path.join(work, "own_gone.png"))
    gone.name = "own_gone"
    gone.use_fake_user = True
    os.remove(os.path.join(work, "own_gone.png"))  # an external file that is missing
    # What a player can do: switch Automatically Pack on and save. Nothing is packed by hand,
    # so the packing of the own images is the save's own.
    bpy.data.use_autopack = True
    blend = os.path.join(work, "host.blend")
    bpy.ops.wm.save_as_mainfile(filepath=blend)
    assert bpy.data.use_autopack, "the save left Automatically Pack off in the session"
    bpy.ops.wm.open_mainfile(filepath=blend)
    assert bpy.data.use_autopack, "the user's Automatically Pack setting was lost by the save"
    host = [i for i in bpy.data.images if i.get("oag_host_entry")]
    assert host and all(i.packed_file is None for i in host), "a host image was saved packed"
    assert bpy.data.images["own_painted"].packed_file is not None, "an own image lost its autopack"
    assert bpy.data.images["own_gone"].packed_file is None
    hosts_by_name = {i.name for i in host}
    saved = packed_in(blend)
    assert not hosts_by_name & set(saved), f"host pixels are inside the .blend: {saved}"
    assert "own_painted" in saved and "own_gone" not in saved, saved

    # Blender's autosave and quit.blend write the session with no save_pre: a host image the
    # user packed must not stay packed in memory. Without the unpack the bytes do land in the file.
    bpy.data.use_autopack = False  # an autosave does not autopack
    img = next(i for i in host if i.source == "FILE")
    bpy.app.handlers.save_pre.remove(images.unpack_host_images)
    bpy.app.handlers.depsgraph_update_post.remove(images.unpack_on_update)
    try:
        img.pack()
        leak = os.path.join(work, "leak.blend")
        bpy.ops.wm.save_as_mainfile(filepath=leak, copy=True)
        assert img.name in packed_in(leak), "the autosave model does not write a packed image"
        assert images._tick() >= 1 and img.packed_file is None, "the timer left a host image packed"
        img.pack()
        images.unpack_hosts()
        autosave = os.path.join(work, "autosave.blend")
        bpy.ops.wm.save_as_mainfile(filepath=autosave, copy=True)
        assert img.name not in packed_in(autosave), "a packed host image reached the autosave"
    finally:
        bpy.app.handlers.save_pre.append(images.unpack_host_images)
        bpy.app.handlers.depsgraph_update_post.append(images.unpack_on_update)
        bpy.data.use_autopack = True
    img.pack()
    bpy.context.view_layer.update()
    print("depsgraph_update_post unpacks a packed host image:", img.packed_file is None)
    print("host textures: linked from the folder, never packed (pack all, autopack, save, reload): ok")

    again = os.path.join(work, "again.track.toml")
    scene.write_track(bpy.context, again)
    assert trackfile.read(again).art.textures == track.art.textures, "the host references changed on export"
    if colours is not None:
        assert not [f for f in os.listdir(work) if f.endswith(".png") and f not in ("blender_checker.png", "own_file.png")], "a host image was exported as a file"
    print("host textures: export writes the unchanged host reference: ok")


def main():
    args = sys.argv[sys.argv.index("--") + 1 :]
    if args[:1] == ["loop"]:
        build_loop(args[1])
    elif args[:1] == ["motion"]:
        build_loop(args[1], motion=True)
    elif args[:1] == ["pads"]:
        pad_checks(args[1])
    elif args[:1] == ["scenery"]:
        scenery_checks(args[1])
    elif args[:1] == ["line"]:
        line_checks(args[1])
    elif args[:1] == ["effect"]:
        effect_checks(args[1], args[2])
    elif args[:1] == ["props"]:
        props_checks(args[1])
    elif args[:1] == ["channels"]:
        channel_checks(args[1])
    elif args[:1] == ["moving"]:
        moving_checks(args[1])
    elif args[:1] == ["host"]:
        host_checks(args[1])
    elif args[:1] == ["hostreal"]:
        host_checks(args[3], args[1], args[2])
    elif args[:1] == ["textures"]:
        texture_checks(args[1])
    elif args[:1] == ["reexport"]:
        reexport(args[1], args[2])
    else:
        raise SystemExit(__doc__)


main()
