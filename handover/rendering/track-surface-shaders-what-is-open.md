---
status: blocked-maintainer
titles: [all]
updated: 2026-12-28
summary: "A track file's mod shader surfaces: no switch for the shaders alone, see-through materials refused, Blender field, phones and web untried."
size: S (50)
difficulty: medium (50)
---

# A track file's surfaces through a mod's shader: what is open

The rule and its limits: [mod shaders, "A track surface"](../../docs/architecture/wasm-extensions/mod-shaders.md#a-track-surface).

## Open

- **No switch for the shaders alone.** MODS, ENABLED takes the whole mod off, track included. A row
  of its own is the maintainer's decision.
- **See-through materials** (`alpha`, `additive`, `unblended`) are left out with a report line.
  Drawing them needs an order against the craft, proved with one in front of and one behind the
  surface.
- **The Blender add-on's `oag_shader` field** has not been tried in a real Blender.
- **Phones and web** have not been looked at, and a bad shader value only on RADV.
- **No scene lighting or shadow-map shadow** falls on a surface.

## Next Steps

1. Put the switch question to the maintainer.
2. Export a mesh with the field from Blender and load it.
