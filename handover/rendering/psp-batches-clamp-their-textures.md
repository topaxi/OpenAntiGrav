---
status: ready-to-wire
titles: [pure, pulse]
updated: 2026-12-27
summary: "PSP circuit batches ask to clamp a texture axis and ours repeats: a dark hairline down Sol 2's road"
---

# A PSP batch's own texture clamp is not drawn

**What a player sees.** On Sol 2, a third of the way round the lap, a thin dark line runs along the middle of the road in
ours and not in the original (`pure/sol-2/lap-33` and `lap-67` of the circuit tours). Another crosses the road there.

## What is known

- The law is read: `Gfx_BuildBatchStateList` programs `Gu_TexWrap` from the batch, `pass_mask & 0x04` clamping U and
  `& 0x08` V (`docs/ghidra/functions/psp-pulse-usa/mesh-draw.md`, "`Gfx_BuildBatchStateList` decoded").
- The original does it on a road: Sebenco Climb a third of the way round, the road PRIM (index 73 of the frame's
  list) draws with `TEXWRAP` `0x100`, repeat U and clamp V.
- Ours clamps a whole `.vex` sky only (`Model::clamp_textures`); every other `.vex` texture repeats, so the opposite edge's
  texels are blended in along the seam.
- Census, batches of the circuit files: Pure USA 2,856 of 22,800 clamp an axis, 2,802 of them with a vertex on the seam and
  21 with coordinates outside 0 to 1. Pulse USA 5,508 of 63,375, 4,477 and 49.
- **Not proven**: that the hairline is this and not the texture's own dark edge at another level. No Sol 2 frame's
  `TEXWRAP` was read at that pixel. Read it first.

## Open

- One texture is used by batches with different wraps, so a slot cannot hold the wrap as it stands.
- PS2 batches: which bits they use for `CLAMP_1` is unread.

## Next Steps

1. Dump Sol 2 at `lap-33` (`scripts/psp-ge-dump.py`) and read `TEXWRAP` of the road PRIM under the line.
2. Give a draw its two wrap bits in `oag_mesh::mesh::build`, and a second texture slot where one texture is drawn both ways
   (`shine_pass::masked_slot` is the pattern). A slot already has its own sampler on both binding paths
   (`mesh_render::bindless::Material::sampler`, 16 distinct ones), so no shader and no surface program changes.
3. Mind what finds a slot by its texture's name: adverts, player skins, texture files. They must reach both slots.
4. `crates/mesh-render/tests/clamp_textures.rs` is the test to extend; score all Pure and Pulse PSP tour places.
