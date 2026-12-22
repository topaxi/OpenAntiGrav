"""Pads per race mode (docs/formats/track-file.md, "Pads per race mode"): a pad's set,
`[pads.<mode>]` and the checks a track author can act on. No `bpy`."""

from .model import PadRule

MODES = (
    "time_trial",
    "speed_lap",
    "zone",
    "single_race",
    "eliminator",
    "tournament",
    "head_to_head",
    "detonator",
    "zone_battle",
)
MAX_WEAPON_SETS = 15
# `(oag set name, _OAG_PAD_SET code, label)`: 1 offensive, 2 defensive, +4 an elimination pad.
SETS = (
    ("none", 0, "no set (always armed)"),
    ("offensive", 1, "offensive"),
    ("defensive", 2, "defensive"),
    ("elim", 4, "elimination, no class (always armed)"),
    ("elim_offensive", 5, "elimination offensive"),
    ("elim_defensive", 6, "elimination defensive"),
)
SET_CODES = {name: code for name, code, _ in SETS}
SET_NAMES = {code: name for name, code, _ in SETS}
# `(weapon_sets bit, the set it switches on)`.
BITS = (("offensive", 1), ("defensive", 2), ("elim_offensive", 4), ("elim_defensive", 8))


class PadError(Exception):
    """A pad set or mode table the format cannot hold."""


def set_code(value):
    """An `_OAG_PAD_SET` value as one of the six codes."""
    if value not in SET_NAMES:
        raise PadError(f"_OAG_PAD_SET {value} is no pad set")
    return int(value)


def check_rules(rules):
    for mode, rule in rules.items():
        if mode not in MODES:
            raise PadError(f"pads.{mode} names no race mode")
        mask = rule.weapon_sets
        if mask is not None and (type(mask) is not int or not 0 <= mask <= MAX_WEAPON_SETS):
            raise PadError(f"pads.{mode}.weapon_sets {mask!r} is not a mask from 0 to {MAX_WEAPON_SETS}")
        if rule.speed is not None and type(rule.speed) is not bool:
            raise PadError(f"pads.{mode}.speed {rule.speed!r} is not true or false")


def manifest_lines(rules):
    lines = []
    for mode in sorted(rules):
        rule = rules[mode]
        lines += ["", f"[pads.{mode}]"]
        if rule.weapon_sets is not None:
            lines.append(f"weapon_sets = {rule.weapon_sets}")
        if rule.speed is not None:
            lines.append(f"speed = {'true' if rule.speed else 'false'}")
    return lines


def from_manifest(tables):
    rules = {mode: PadRule(t.get("weapon_sets"), t.get("speed")) for mode, t in (tables or {}).items()}
    check_rules(rules)
    return rules


def warnings(rules, weapon_pads):
    """What a mode table says that does nothing, or less than it reads: legal, so a warning."""
    present = {SET_NAMES[p.set] for p in weapon_pads}
    out = []
    for mode in sorted(rules):
        mask = rules[mode].weapon_sets
        if mask is None:
            continue
        if mode == "detonator":
            out.append("pads.detonator: weapon_sets does nothing there, Detonator replaces its weapon pads")
            continue
        empty = [name for name, bit in BITS if mask & bit and name not in present]
        if empty:
            out.append(f"pads.{mode} switches on {', '.join(empty)}, but no weapon pad is in that set")
    return out
