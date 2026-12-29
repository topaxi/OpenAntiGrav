"""The example track with collision that moves (docs/tools/blender.md, "Moving collision").

Driven by `roundtrip.py moving`. The eight-point loop of `roundtrip.py` with three things on it,
all this project's own geometry and dimensions:

- **the bridge**: a segment of the first straight is missing, and a floor slides from side to side
  across the gap. A reset surface lies under it, standing still.
- **the lift**: a bay in the wall beside the third side. A floor carries a craft up to a deck that
  runs along the road and drops it back onto it. Its skirt, a wall that hangs on it, keeps
  everybody out from under it while it is up. It is slow at the top, so nothing is thrown.
- **the gate**: a wall slides out across the opposite straight, waits and goes back. It is open as
  the race starts.

Each picture hangs on its collider, so one animation moves both.
"""

import bpy
from mathutils import Vector

from oag_track import scene

FPS = 30
HALF = 20.0  # the road's half width (the add-on's default)
WALL = 15.0
BRIDGE = (3.0, 34.0, 13.0)  # over the road's ends, half width, how far it slides each way
LIFT_LONG, LIFT_WIDE = 60.0, 34.0
DECK_UP = 24.0
COLOURS = {
    "road": (0.10, 0.11, 0.13, 1.0),
    "wall": (0.25, 0.27, 0.32, 1.0),
    "deck": (0.14, 0.17, 0.22, 1.0),
    "bridge": (0.06, 0.32, 0.36, 1.0),
    "lift": (0.55, 0.30, 0.03, 1.0),
    "gate": (0.55, 0.04, 0.03, 1.0),
}


class Line:
    """The track's line in Blender's axes: places on it by point and by offset."""

    def __init__(self, path):
        self.points = path.points
        self.at = [Vector(scene.to_blender(p.pos)) for p in path.points]
        self.right = [Vector(scene.to_blender(p.lateral)) for p in path.points]
        self.along = [Vector(scene.to_blender(p.tangent)) for p in path.points]

    def nearest(self, x, y):
        return min(range(len(self.at)), key=lambda i: (self.at[i].x - x) ** 2 + (self.at[i].y - y) ** 2)

    def spot(self, i, right, up=0.0):
        i %= len(self.at)
        return self.at[i] + self.right[i] * right + Vector((0.0, 0.0, up))


def mesh_object(ctx, name, verts, faces, kind=None, colour=None, origin=None, parent=None, bands=False):
    """A mesh object with its origin at `origin`; a collider when `kind`, else a picture.
    `bands`: every second face darker, which shows how fast one goes."""
    origin = Vector((0.0, 0.0, 0.0)) if origin is None else origin
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(Vector(v) - origin) for v in verts], [], faces)
    obj = bpy.data.objects.new(name, me)
    ctx.scene.collection.objects.link(obj)
    if parent is None:
        obj.location = origin
    else:
        obj.parent = parent
        obj.location = origin - parent.location
    if kind is not None:
        obj["oag_kind"] = kind
        return obj
    col = me.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
    for poly in me.polygons:
        # Lit from above, so that edges read without a light rig.
        shade = 0.45 + 0.55 * max(0.0, poly.normal.z) + 0.12 * abs(poly.normal.x)
        if bands and poly.index % 2:
            shade *= 0.6
        for loop in poly.loop_indices:
            col.data[loop].color = (*(c * shade for c in COLOURS[colour][:3]), 1.0)
    me.color_attributes.active_color = col
    return obj


def quads(rows):
    """Faces between each row of points and the next, up being up for rows from left to right."""
    wide = len(rows[0])
    verts = [v for row in rows for v in row]
    faces = []
    for r in range(len(rows) - 1):
        for c in range(wide - 1):
            a = r * wide + c
            faces.append((a, a + 1, a + wide + 1, a + wide))
    return verts, faces


def box(centre, along, right, long, wide, low, high):
    """A box `long` by `wide` round `centre`, from `low` to `high` above it, faces outwards."""
    up = Vector((0.0, 0.0, 1.0))
    v = [
        centre + along * (a * long / 2) + right * (r * wide / 2) + up * h
        for h in (low, high)
        for a, r in ((-1, -1), (-1, 1), (1, 1), (1, -1))
    ]
    return v, [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]


def key(obj, seconds, place):
    obj.location = place
    obj.keyframe_insert("location", frame=1 + round(seconds * FPS))


def sheet(ctx, name, rows, kind, colour, both=False):
    """A strip as collider and picture, standing still. `both`: seen and hit from either side."""
    verts, faces = quads(rows)
    if both:
        faces = faces + [tuple(reversed(f)) for f in faces]
    mesh_object(ctx, name, verts, faces, kind=kind)
    mesh_object(ctx, f"{name} picture", verts, faces, colour=colour)


def road(ctx, line, gap, bay):
    """The road and its walls, with `gap` missing from the floor and `bay` from the right wall."""
    n = len(line.at)
    for name, skip, row in (
        ("road", gap, lambda i: [line.spot(i, -HALF), line.spot(i, HALF)]),
        ("left wall", (), lambda i: [line.spot(i, -HALF, WALL), line.spot(i, -HALF)]),
        ("right wall", bay, lambda i: [line.spot(i, HALF), line.spot(i, HALF, WALL)]),
    ):
        kind = "floor" if name == "road" else "wall"
        verts, faces = [], []
        for i in range(n):
            if i in skip:
                continue
            k = len(verts)
            verts += [*row(i), *row(i + 1)]
            faces.append((k, k + 1, k + 3, k + 2))
        mesh_object(ctx, name, verts, faces, kind=kind)
        mesh_object(ctx, f"{name} picture", verts, faces, colour=kind if kind == "wall" else "road", bands=True)


def add_bridge(ctx, line, i):
    lap, half, slide = BRIDGE
    a, b = line.at[i], line.at[i + 1]
    along = (b - a).normalized()
    right = along.cross(Vector((0.0, 0.0, 1.0)))
    long = (b - a).length + 2 * lap
    centre = (a + b) / 2
    top = Vector((0.0, 0.0, 0.2))
    rest = centre - right * slide
    row = lambda s: [rest + along * (s * long / 2) + right * (r * half) + top for r in (-1, 1)]
    floor = mesh_object(ctx, "bridge", *quads([row(-1), row(1)]), kind="floor", origin=rest)
    mesh_object(
        ctx, "bridge picture", *box(rest, along, right, long, 2 * half, -3.0, 0.2), colour="bridge", origin=rest, parent=floor
    )
    for seconds, side in ((0, -1), (4, 1), (8, -1)):
        key(floor, seconds, centre + right * (side * slide))
    low = Vector((0.0, 0.0, -40.0))
    under = [[centre + along * (s * 80) + right * (r * 80) + low for r in (-1, 1)] for s in (-1, 1)]
    mesh_object(ctx, "under the bridge", *quads(under), kind="reset")


def add_lift(ctx, line, i, runs):
    """The lift beside segment `i`, and `runs` segments of deck from its far end."""
    a, b = line.spot(i, HALF), line.spot(i + 1, HALF)
    along = (b - a).normalized()
    right = along.cross(Vector((0.0, 0.0, 1.0)))
    long = (b - a).length
    up = Vector((0.0, 0.0, DECK_UP))
    rest = (a + b) / 2 + right * (LIFT_WIDE / 2)
    row = lambda s: [rest + along * (s * long / 2) + right * (r * LIFT_WIDE / 2) for r in (-1, 1)]
    lift = mesh_object(ctx, "lift", *quads([row(-1), row(1)]), kind="floor", origin=rest)
    mesh_object(
        ctx, "lift picture", *box(rest, along, right, long, LIFT_WIDE, -DECK_UP, 0.05), colour="lift", origin=rest, parent=lift
    )
    # Wound to be hit from the road.
    skirt = [[a - up, b - up], [a - Vector((0.0, 0.0, 0.5)), b - Vector((0.0, 0.0, 0.5))]]
    verts, faces = quads(skirt)
    mesh_object(ctx, "lift skirt", verts, faces, kind="wall", origin=rest, parent=lift)
    for seconds, height in ((0, 0), (2, 0), (5, 1), (7, 1), (10, 0)):
        key(lift, seconds, rest + up * height)
    # The shaft: behind, outside, and the end below the deck.
    tall = Vector((0.0, 0.0, DECK_UP + WALL))
    back, far = a + right * LIFT_WIDE, b + right * LIFT_WIDE
    sheet(ctx, "lift shaft", [[a, back, far], [a + tall, back + tall, far + tall]], "wall", "wall", both=True)
    sheet(ctx, "below the deck", [[far, b], [far + up, b + up]], "wall", "wall", both=True)
    # The deck runs along the road, then comes over it and ends.
    rows, inner, outer = [[b + up, far + up]], [b + up], [far + up]
    for k in range(1, runs + 1):
        over = 0.0 if k < runs else -(HALF + 6.0)
        rows.append([line.spot(i + 1 + k, HALF + over, DECK_UP), line.spot(i + 1 + k, HALF + over + LIFT_WIDE, DECK_UP)])
        inner.append(rows[-1][0])
        outer.append(rows[-1][1])
    sheet(ctx, "deck", rows, "floor", "deck")
    rail = Vector((0.0, 0.0, 10.0))
    sheet(ctx, "deck inner rail", [inner, [p + rail for p in inner]], "wall", "wall", both=True)
    sheet(ctx, "deck outer rail", [outer, [p + rail for p in outer]], "wall", "wall", both=True)


def add_gate(ctx, line, i):
    along, right = line.along[i], line.right[i]
    shut = line.at[i]
    away = right * (2 * HALF + 2.0)
    verts, faces = box(shut + away, along, right, 4.0, 2 * HALF, 0.0, WALL)
    gate = mesh_object(ctx, "gate", verts, faces, kind="wall", origin=shut + away)
    mesh_object(ctx, "gate picture", verts, faces, colour="gate", origin=shut + away, parent=gate)
    for seconds, place in ((0, away), (5, away), (6.5, away * 0), (8.5, away * 0), (10, away)):
        key(gate, seconds, shut + place)


def author(ctx, spline):
    """The whole track in the open scene, on the tagged `spline`."""
    sc = ctx.scene
    sc.render.fps, sc.render.fps_base = FPS, 1.0
    sc.frame_start, sc.frame_end = 1, 1 + 10 * FPS
    sc.oag_track_id = "moving-parts"
    sc.oag_track_title = "Moving Parts"
    sc.oag_track_notes = "example: a floor that slides over a gap, a lift to a deck, and a gate across the road"
    depsgraph = ctx.evaluated_depsgraph_get()
    line = Line(scene.path_of(spline, depsgraph, 0))
    bridge = line.nearest(0.0, 500.0)
    lift = line.nearest(990.0, 150.0)
    gate = line.nearest(-300.0, -500.0)
    road(ctx, line, (bridge,), (lift,))
    add_bridge(ctx, line, bridge)
    add_lift(ctx, line, lift, 4)
    add_gate(ctx, line, gate)
    world = bpy.data.worlds.new("World")
    sc.world = world
    sc.oag_skybox = True
    sc.oag_sky_gradient = True
    sc.oag_sky_zenith = (0.05, 0.14, 0.34)
    sc.oag_sky_horizon = (0.45, 0.55, 0.65)
    sc.frame_set(1)
