---
status: ready-to-wire
titles: [all]
updated: 2026-12-13
summary: "The Blender add-on drops a track's pad sets, [pads.<mode>] table and plate indices on re-export."
size: M (60)
difficulty: medium (60)
---

# The Blender add-on cannot author a track's pads per race mode

The format and the race wiring are in place: [`docs/formats/track-file.md`, "Pads per race
mode"](../../docs/formats/track-file.md#pads-per-race-mode) (`[pads.<mode>]`, `_OAG_PAD_SET`,
`oag_pad_index`). The add-on writes none of them, so a re-export drops them.

## Open

- No set picker on pad empties, no mode table on the scene, no `oag_pad_index` on the plates it
  places (`oag_plate_of` already links a plate to its pad in Blender).

## Next Steps

1. Set picker on pad empties, the mode table on the scene, `oag_pad_index` from `oag_plate_of`, all
   round-tripped; update the fixtures and `crates/trackfile/tests/blender.rs`. Then
   `docs/formats/track-file.md`, `docs/tools/blender.md` and
   `assets/mods/examples/.claude/skills/oag-mod-author/SKILL.md` in the same change (submodule).

Later, not planned here: art meshes and triggers that react to the mode (gates, shortcuts,
decoration), reusing the same mode names.
