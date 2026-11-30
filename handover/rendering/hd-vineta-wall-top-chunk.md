---
status: measure
titles: [hd, 2048, omega]
updated: 2026-11-30
summary: "Vineta K wall-top cull: open are the EdgeGeom frustum part and short counts, two exceptions, and 2048's extra mesh"
difficulty: medium (40)
---

# Vineta K's wall-top warm pool: the original culls the slab's back faces

Evidence and numbers: `docs/ghidra/functions/ps3-hdfury-eu/chunk-cull.md` and `docs/rendering/hd-track-tone.md`, "Resolved: the original
culls back faces per triangle" and "Wired per material".

## Open

- The survivor count is `3 x` the front-facing in-frustum triangles for 1,139 of 1,523 culling surfaces; 349 draw a few triangles
  fewer (the SPU `EdgeGeom` cull's own frustum test, unread: `chunk-cull.md`, "What is not explained").
- Open exceptions: the Amphiseum's additive `lightbarrierpanel_new_additive` (chunk 573) is absent with triangles in view; weapon pads
  (chunk 829, Talon's) are predicted drawn and absent.
- HD's chunk 1556 counterpart on 2048 is chunk 47 and faces the eye at HD's pose, so the 2048 and Omega
  cull still draws it. The maintainer's "extra meshes in 2048 Vineta K" is something else: locate it on a
  2048 frame.

## Next Steps

1. The per-triangle frustum part (18 of the 30 census exceptions are boxes inside the frustum whose triangles all lie outside it):
   only worth wiring if a pair shows it; a GPU frustum clips them anyway.
2. Read the `EdgeGeom` SPU cull (`data/extracted/ps3/spu-jobs/edgegeom-0x007f6d80.dis`) for the 349 short counts.
3. Find the extra 2048 Vineta K mesh the maintainer sees (not culled by bit 4).
