---
status: re-first
titles: [2048]
updated: 2026-12-27
summary: "2048 window and decal-road leftovers: road variants, sparks, drifted captures"
categories: [rendering]
---

# 2048 windows, decal roads and drifted captures: what is left

## Open

- The reordered sky map has half the disc map's vertical resolution
  (`docs/formats/2048-material-params.md`, "The reflective windows").
- Vineta K's liner slats come out darker than the original's.
- `pb_glass_2nduv_reflect_specular1_glow`'s mapped specular and every window's normal map are not drawn.
- Metropia lap 17 %: the hexagon mesh over the road's pit is purple in ours, brown in the original. Start grid: the countdown boards
  are dim and the green neon sign over the road is missing. Materials not identified.
- Colour-only materials left: `dc_metallic_noref`'s specular, `fc05_colour_phong`, `temp_glass`
  (`docs/formats/rcsmaterial.md`, "2048's signs without a picture").
- `fc17_..._lerp_alpha`, `fc18_blend_tracksurface_decal_lerp` and `fc20_blend_tracksurface_decal`
  draw no sun highlight (same page, "The decal road's sun highlight").
- Places where the original's craft drifted off the pose during the grab sit several pixels off
  (`docs/tools/compare-page.md`, "2048 tour places whose craft drifted during the grab").
- **What three high tour numbers are made of** (2026-12-27; the pictures as captured). They are not materials:
  - `capital-reach/lap-83` (rmse 0.122) and `rockway-stadium/lap-83` (0.131): each block of 32 pixels moved by up to 8 pixels to its best
    match takes them to 0.070 and 0.074, so two thirds of the squared error is the craft's pose. No single shift does it (the best whole one is
    0). Ours is also sharper: 1.18 and 1.31 times the fine detail, worth 0.004 to 0.009 once aligned.
  - `anulpha-pass/lap-33` (0.169): 83 % of the squared error is the wall animation, caught at another phase; the rest of the frame is 0.079.
  - The term the first two share is the pose drift, so a tighter pose write lowers more places than any program would.
- Subway and Sol lap 33 %: blue sparks and dark wisps beside the craft in the original, none in
  ours. Effect and trigger not identified; `WO_MAGSTRIP_SPARKS` (wired,
  `oag_raceplay::magstrip_wake`) is a guess and the floor type there is unchecked.
- Omega ships the window and decal-road names; its programs are unread.

## Next Steps

1. Drifted captures: re-take Moa Therma lap 33 % with a tighter pose write and see if the shift goes.
2. Road variants: read `SpecTint` and the alpha mix from their programs, then extend `psp2::decal_lerp`.
