---
status: measure
titles: [2048]
updated: 2026-12-21
summary: "2048 Zone census: pixel cube field (2,406 submeshes) never shows; Zone screens lit not unlit; pit-bot clip unproven"
---

# What still does not move in a 2048 Zone race, ranked

Census of the ten native circuits' `trackZone.rcsmodel` (altima, arena, bridge, cathedral, mall, park, sol,
square, subway, tower) against what the docs already wire. Taken elsewhere, not ranked here: the shell fins
(`zone-fins-2048`), the `fc07` 5x5 flipbook (`zone-still-materials-2048`). Note: `fc02_effects_uscroll`
scanlines match no trackZone model at all, so that lane does not touch a Zone race.

## Open

Ranked by how much a player would notice. Each has an estimate, not a measurement, unless marked read.

1. **Pixel cube field: `zonefc07_cube_animation_1`.** Altima's trackZone carries 2,406 node-bound submeshes of
   it. 2,302 hidden at bind, none shown by the 7-track clip (`docs/formats/2048-material-params.md`, "What a
   Zone circuit is made of"). What shows them in the original is unread. High if they show, nothing if not.
   Measure: a native Zone frame (blocked, the load stops at 56 %) or a read of the visibility writer in
   `vita-2048-eu-v104`.
2. **Zone screens are lit, not unlit (read in code).** `is_vita_unlit_emissive`
   (`crates/mesh/src/mesh/rcs/psp2/vita_slots.rs`) matches the file name exactly. The Zone screen is
   `zonematerials/zonefc01_video_emissive.rcsmaterial`, so it misses and takes ambient and sun. Brightness,
   not absence. Medium. Measure: `oag-game --race` with `--autopilot` at Mall tick 900 and Tower tick 1500,
   before and after a suffix match; compare with the original's screen (`docs/formats/2048-material-params.md`,
   "The video screens' brightness").
3. **`zonefc09_pixelated`** (six circuits, two more as `pixelatedracification`). Unread; a sibling of the
   EQ gradient that now reads the analyser. Medium if music-driven. Measure: uniform names against `ZoneEQ_*`.
4. **Zone scroll families.** `fc01`/`fc06`/`fc02` `vscroll` glow strips and the `fc17` water edge are in
   trackZone. Whether the Zone technique (`ZoneScene2048`, `fc01_dummy`) overrides their programs is unread.
   Medium. Measure: two `--autopilot` ticks on altima, diff the scroll pixels. The glow test pins the race
   model, not trackZone (`crates/mesh-render/tests/psp2_glow_ground_truth.rs`).
5. **`zonefc06_start_line`** (eight circuits): its animation is unread. Low to medium.
6. **Pit-bot clip `trackpart_startgridanims` in a Zone event.** No evidence it plays; no evidence it does not.
   Neither race model names the pit-bot material. The exe holds its load strings in the Zone-era string run
   (proximity only). The one Altima Zone frame shows no pit bots, but it is an HD-cell scene, so it settles
   nothing. Low to medium if it plays. Next: name the xref caller of the exe string (read only).
7. **`zonefc06_lambert_emissive_scalar_1/2/3`** (`Zone_WindowGradient`): static or time-driven, unread. Low.
8. **Speed streaks and contact sparks** beside the craft: unread, not a material. Low; not measurable on a still.
9. **EQ `.fft` sidecar**: the track's 12 bands, with the analyser standing in. Moves differently, not absent. Low.

## Next Steps

1. Run the Ghidra xref read for the pit-bot strings (`0x425dd8`, `0x425e00` in `eboot.elf`): name the caller
   and check its Zone gate. A few minutes, read only.
2. Fix the screen-material match (item 2) in a wire lane, with the before and after frames at Mall 900 and Tower 1500.
3. Find the visibility writer for `zone_trackpart_animations` pixel nodes (item 1), then judge the cubes on a native frame when the Zone load is reachable.
