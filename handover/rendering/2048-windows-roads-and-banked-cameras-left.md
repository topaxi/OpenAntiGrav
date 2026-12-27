---
status: re-first
titles: [2048]
updated: 2026-12-27
summary: "2048 window and decal-road leftovers: streaked Chenghou towers, road variants, sparks, drifted captures"
categories: [rendering]
---

# 2048 windows, decal roads and drifted captures: what is left

## Open

- Chenghou Project's background towers draw as vertical streaks, before and after the window law;
  the original shows floors (`docs/formats/2048-material-params.md`, "The reflective windows").
- The reordered sky map has half the disc map's vertical resolution
  (`docs/formats/2048-material-params.md`, "The reflective windows").
- Vineta K's liner slats come out darker than the original's.
- `pb_glass_2nduv_reflect_specular1_glow`'s mapped specular and every window's normal map are not drawn.
- Metropia lap 17 %: walls less gold than the original, and the red sign letters draw cream
  (material not identified).
- `fc17_..._lerp_alpha`, `fc18_blend_tracksurface_decal_lerp` and `fc20_blend_tracksurface_decal`
  draw no sun highlight (same page, "The decal road's sun highlight").
- Places where the original's craft drifted off the pose during the grab sit several pixels off
  (`docs/tools/compare-page.md`, "2048 tour places whose craft drifted during the grab").
- Subway and Sol lap 33 %: blue sparks and dark wisps beside the craft in the original, none in
  ours. Effect and trigger not identified; `WO_MAGSTRIP_SPARKS` (wired,
  `oag_raceplay::magstrip_wake`) is a guess and the floor type there is unchecked.
- Omega ships the window and decal-road names; its programs are unread.

## Next Steps

1. Chenghou: find which coordinate pair the tower draw samples against the vertex program's inputs.
2. Drifted captures: re-take Moa Therma lap 33 % with a tighter pose write and see if the shift goes.
3. Road variants: read `SpecTint` and the alpha mix from their programs, then extend `psp2::decal_lerp`.
