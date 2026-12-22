"""Pads per race mode in the scene (docs/tools/blender.md, "Pads per race mode"): a weapon
pad Empty's set, the scene's mode table, and which pad a plate shows.

A plate links to its pad by the Object pointer `oag_plate_pad`, which survives a rename and
follows a duplicated pair. `oag_plate_of` marks the plates *Place Pad Plates* owns and replaces,
and is the link of a .blend saved without the pointer.
"""

import bpy
from bpy.props import BoolProperty, CollectionProperty, EnumProperty, IntProperty, PointerProperty
from bpy.types import Operator, Panel, PropertyGroup

from . import padfile
from .model import PadRule
from .trackfile import TrackFileError

# Set on a plate once it is linked, so a pad deleted afterwards is reported.
LINKED = "oag_plate_linked"

SPEED_ITEMS = [
    ("host", "host's rule", "Leave the speed pads to the host title's mode default"),
    ("on", "on", ""),
    ("off", "off", ""),
]


class OAG_PadModeRule(PropertyGroup):
    mode: EnumProperty(name="Mode", items=[(m, m, "") for m in padfile.MODES], default="single_race")
    limit_weapons: BoolProperty(
        name="Choose weapon sets",
        description="Arm only the ticked weapon pad sets in this mode (a pad of no set is always armed). "
        "Off: the host title's rule",
        default=False,
    )
    offensive: BoolProperty(name="Offensive", default=True)
    defensive: BoolProperty(name="Defensive", default=True)
    elim_offensive: BoolProperty(name="Elimination offensive", default=False)
    elim_defensive: BoolProperty(name="Elimination defensive", default=False)
    speed: EnumProperty(name="Speed pads", items=SPEED_ITEMS, default="host")


def collect_rules(scene):
    """The scene's table as the model holds it."""
    rules = {}
    for row in scene.oag_pad_rules:
        if row.mode in rules:
            raise TrackFileError(f"pads per race mode: {row.mode} is listed twice")
        mask = sum(bit for name, bit in padfile.BITS if getattr(row, name)) if row.limit_weapons else None
        rules[row.mode] = PadRule(mask, {"host": None, "on": True, "off": False}[row.speed])
    return rules


def populate_rules(scene, rules):
    scene.oag_pad_rules.clear()
    for mode in sorted(rules):
        rule = rules[mode]
        row = scene.oag_pad_rules.add()
        row.mode = mode
        row.limit_weapons = rule.weapon_sets is not None
        if rule.weapon_sets is not None:
            for name, bit in padfile.BITS:
                setattr(row, name, bool(rule.weapon_sets & bit))
        row.speed = "host" if rule.speed is None else ("on" if rule.speed else "off")


def link_plate(plate, pad):
    plate.oag_plate_pad = pad


def _mark_linked(plate, _context):
    """However the link is made, the panel's picker included."""
    if plate.oag_plate_pad is not None:
        plate[LINKED] = True


def plate_index(scene, plate, pad_objects, warnings):
    """The position in `pad_objects[kind]` (the order the pads are written in) of the pad
    `plate` shows, or None for a plate that names none."""
    kind = plate.oag_pad
    if kind == "none":
        return None
    pad = plate.oag_plate_pad
    if pad is None and LINKED not in plate:
        name = plate.get("oag_plate_of")
        if name is None:
            return None
        pad = scene.objects.get(name)
    if pad is None or scene.objects.get(pad.name) != pad:
        warnings.append(
            f"{plate.name}: the pad this plate showed is gone, so it is exported without oag_pad_index "
            "and stays drawn; delete the plate or pick another pad"
        )
        return None
    if pad not in pad_objects[kind]:
        warnings.append(
            f"{plate.name}: a {kind} plate linked to {pad.name}, which is not a {kind} pad, "
            "so it is exported without oag_pad_index"
        )
        return None
    return pad_objects[kind].index(pad)


class OAG_OT_add_pad_rule(Operator):
    bl_idname = "oag.add_pad_rule"
    bl_label = "Add Mode"
    bl_description = "Say which pads one race mode arms ([pads.<mode>])"
    bl_options = {"UNDO"}

    def execute(self, context):
        rows = context.scene.oag_pad_rules
        free = [m for m in padfile.MODES if m not in {r.mode for r in rows}]
        if not free:
            self.report({"ERROR"}, "every race mode is listed already")
            return {"CANCELLED"}
        rows.add().mode = free[0]
        return {"FINISHED"}


class OAG_OT_remove_pad_rule(Operator):
    bl_idname = "oag.remove_pad_rule"
    bl_label = "Remove Mode"
    bl_options = {"UNDO"}

    index: IntProperty()

    def execute(self, context):
        context.scene.oag_pad_rules.remove(self.index)
        return {"FINISHED"}


class OAG_PT_pad_modes(Panel):
    bl_label = "Pads per race mode"
    bl_idname = "OAG_PT_pad_modes"
    bl_space_type = "VIEW_3D"
    bl_region_type = "UI"
    bl_category = "OAG"
    bl_options = {"DEFAULT_CLOSED"}

    def draw(self, context):
        layout = self.layout
        for i, row in enumerate(context.scene.oag_pad_rules):
            box = layout.box()
            head = box.row(align=True)
            head.prop(row, "mode", text="")
            head.operator("oag.remove_pad_rule", text="", icon="X").index = i
            box.prop(row, "limit_weapons")
            if row.limit_weapons:
                col = box.column(align=True)
                for name, _ in padfile.BITS:
                    col.prop(row, name)
            box.prop(row, "speed")
        layout.operator("oag.add_pad_rule", icon="ADD")


CLASSES = (OAG_PadModeRule, OAG_OT_add_pad_rule, OAG_OT_remove_pad_rule, OAG_PT_pad_modes)


def register_props():
    """After `CLASSES` are registered: the collection needs its row type."""
    bpy.types.Scene.oag_pad_rules = CollectionProperty(type=OAG_PadModeRule)
    bpy.types.Object.oag_pad_set = EnumProperty(
        name="Pad set",
        description="Which set a weapon pad belongs to; a race mode switches sets on and off",
        items=[(name, label, "", code) for name, code, label in padfile.SETS],
        default="none",
    )
    bpy.types.Object.oag_plate_pad = PointerProperty(
        name="Shows pad",
        type=bpy.types.Object,
        description="The pad this plate shows: a plate whose pad a race leaves out is not drawn",
        poll=lambda self, o: o.get("oag_kind") == self.oag_pad,
        update=_mark_linked,
    )


def unregister_props():
    del bpy.types.Scene.oag_pad_rules
    del bpy.types.Object.oag_pad_set
    del bpy.types.Object.oag_plate_pad
