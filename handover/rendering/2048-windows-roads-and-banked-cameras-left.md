---
status: re-first
titles: [2048]
updated: 2026-12-27
summary: "2048 window and decal-road leftovers: streaked Chenghou towers, road variants, banked-pose camera offset"
categories: [rendering]
---

# 2048 windows, decal roads and banked-pose pictures: what is left

## Open

- Chenghou Project's background towers draw as vertical streaks, before and after the window law;
  the original shows floors (`docs/formats/2048-material-params.md`, "The reflective windows").
- Vineta K's liner slats come out darker than the original's.
- `pb_glass_2nduv_reflect_specular1_glow`'s mapped specular and every window's normal map are not drawn.
- Metropia lap 17 %: walls less gold than the original, and the red sign letters draw cream
  (material not identified).
- `fc17_..._lerp_alpha`, `fc18_blend_tracksurface_decal_lerp` and `fc20_blend_tracksurface_decal`
  draw no sun highlight (same page, "The decal road's sun highlight").
- Places on banked road sit several pixels off the original's (`docs/tools/compare-page.md`,
  "2048 tour places on banked road").
- Subway and Sol lap 33 %: blue sparks and dark wisps beside the craft in the original, none in
  ours. Both are magstrip floor, so the likely effect is `WO_MAGSTRIP_SPARKS`, triggered by the
  craft being over a magstrip and already wired (`oag_raceplay::magstrip_wake`); not confirmed.
  Ours' compare shots are taken at tick 0; one Sol render at 120 ticks showed none either.
- Omega ships the window and decal-road names; its programs are unread.

## Next Steps

1. Chenghou: find which coordinate pair the tower draw samples against the vertex program's inputs.
2. Banked pose: read both cameras at one banked place (Moa Therma lap 33 %) and compare pitch and height.
3. Road variants: read `SpecTint` and the alpha mix from their programs, then extend `psp2::decal_lerp`.
