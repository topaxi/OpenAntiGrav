---
status: ready-to-wire
titles: [all]
updated: 2026-12-25
summary: "Track format left: rcsmodel art for HD/2048/Omega, HD hull lighting from the file, export losses, Blender add-on follow-ups"
difficulty: medium (30)
categories: [tooling, rendering]
---

# The own track format: what is left

The format, the importers, the disc exporter, the CUSTOM picker and the Blender add-on exist:
[track-file.md](../../docs/formats/track-file.md), [blender.md](../../docs/tools/blender.md),
[ADR-0063](../../docs/architecture/adr/0063-the-own-track-format-is-glb-plus-a-toml-manifest.md),
[ADR-0076](../../docs/architecture/adr/0076-a-track-file-carries-its-art-as-an-optional-section.md).

## Open

- **Art for HD, 2048 and Omega** is not exported: their circuits draw from the `.rcsmodel`, whose
  shader table, lightmaps and blend factors the art material has no field for. One lane serves 2048
  and Omega.
- **HD-family hosts are not fed the file's sun** (`Light::authored`); Pulse and Pure PSP are.
- **Export losses** ([track-file.md](../../docs/formats/track-file.md)): texture animation, `Anim Transform`
  motion (written at time zero), LOD tiers, list B's per-frame depth order, the glow stamp, the shine
  pass, point lights, the gantry panel. Absent records: fog, clouds, emitters, PVS, Zone.
- HD, 2048 and Omega physics hosts have not raced a track file.
- Add-on: banking and per-point width, multi-path authoring, a *Bake lighting* operator
  ([blender.md](../../docs/tools/blender.md), "Open").
- The picker has no preview, and custom tracks race only from RACE REMIX.

## Next Steps

1. The `rcsmodel` art lane: decide what the art material carries for those materials first.
