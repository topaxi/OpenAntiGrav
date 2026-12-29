"""What the race sends by itself, in the scene (docs/tools/blender.md, "What the race sends by
itself"): the scene's list and its panel."""

import bpy
from bpy.props import CollectionProperty, EnumProperty, FloatProperty, IntProperty, StringProperty
from bpy.types import Operator, Panel, PropertyGroup

from . import sendfile
from .model import Send
from .trackfile import TrackFileError


class OAG_Send(PropertyGroup):
    channel: StringProperty(name="Channel", description="One of the channels the track publishes")
    on: EnumProperty(name="On", items=list(sendfile.ON), default="leader_lap")
    after: FloatProperty(
        name="After",
        description="Laps completed, or seconds after GO",
        default=1.0,
        min=0.0,
        max=float(sendfile.MOST_SECONDS),
    )
    every: FloatProperty(
        name="Again every",
        description="And again every so many laps or seconds; 0 sends it once",
        default=0.0,
        min=0.0,
        max=float(sendfile.MOST_SECONDS),
    )
    values: StringProperty(
        name="Values",
        description="Comma-separated numbers: the race picks one each time, the same on every machine. Empty sends 1",
    )


def collect(scene):
    sends = []
    for n, row in enumerate(scene.oag_sends, 1):
        try:
            values = [float(v) for v in row.values.split(",") if v.strip()]
        except ValueError as e:
            raise TrackFileError(f"channels.send row {n} ({row.channel}): values: {e}") from e
        sends.append(Send(row.channel.strip(), row.on, row.after, row.every or None, values))
    return sends


def populate(scene, sends):
    scene.oag_sends.clear()
    for s in sends:
        row = scene.oag_sends.add()
        row.channel, row.on, row.after, row.every = s.channel, s.on, s.after, s.every or 0.0
        row.values = ", ".join(f"{v:g}" if float(f"{v:g}") == v else repr(v) for v in s.values)


class OAG_OT_add_send(Operator):
    bl_idname = "oag.add_send"
    bl_label = "Add"
    bl_description = "Have the race send one of the track's channels by itself ([[channels.send]])"
    bl_options = {"UNDO"}

    def execute(self, context):
        scene = context.scene
        published = [n.strip() for n in scene.oag_track_channels.split(",") if n.strip()]
        scene.oag_sends.add().channel = published[0] if published else ""
        return {"FINISHED"}


class OAG_OT_remove_send(Operator):
    bl_idname = "oag.remove_send"
    bl_label = "Remove"
    bl_options = {"UNDO"}

    index: IntProperty()

    def execute(self, context):
        context.scene.oag_sends.remove(self.index)
        return {"FINISHED"}


class OAG_PT_sends(Panel):
    bl_label = "Sent by lap and by the clock"
    bl_idname = "OAG_PT_sends"
    bl_space_type = "VIEW_3D"
    bl_region_type = "UI"
    bl_category = "OAG"
    bl_options = {"DEFAULT_CLOSED"}

    def draw(self, context):
        layout = self.layout
        for i, row in enumerate(context.scene.oag_sends):
            box = layout.box()
            head = box.row(align=True)
            head.prop(row, "channel", text="")
            head.operator("oag.remove_send", text="", icon="X").index = i
            box.prop(row, "on", text="")
            col = box.column(align=True)
            col.prop(row, "after")
            col.prop(row, "every")
            box.prop(row, "values")
        layout.operator("oag.add_send", icon="ADD")


CLASSES = (OAG_Send, OAG_OT_add_send, OAG_OT_remove_send, OAG_PT_sends)


def register_props():
    """After `CLASSES` are registered: the collection needs its row type."""
    bpy.types.Scene.oag_sends = CollectionProperty(type=OAG_Send)


def unregister_props():
    del bpy.types.Scene.oag_sends
