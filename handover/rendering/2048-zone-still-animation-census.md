---
status: measure
titles: [2048]
updated: 2026-12-21
summary: "2048 Zone census: pixel cube field (2,406 submeshes) never shows; pit-bot clip unproven"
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
2. ~~Zone screens are lit, not unlit.~~ Fixed 2026-12-21 (`docs/formats/2048-material-params.md`, "The Zone
   screens"). Left: no original Zone frame to compare. Omega applies, not wired (the match is
   gated off on PS4 and ours skips its `trackZone`; other PS4 lighting paths unchecked).
3. ~~`zonefc09_pixelated`.~~ Drawn by its program 2026-12-21 (`docs/formats/2048-material-params.md`,
   "The pixelated surfaces"). It is **not music-driven** and nothing scrolls: the stage's colours
   move it. Left: no original frame compared; whether `Zone_Background`'s stage index is
   `blend.current` or `wavefront.previous` (differs only during a fade); Omega applies, not wired.
4. ~~Zone scroll families.~~ Wired 2026-12-21 (`docs/formats/2048-material-params.md`, "The vertex
   clocks"). Left: whether the Zone technique overrides their programs is unread.
5. ~~`zonefc06_start_line` animation.~~ Read 2026-12-21, none (confidence 85): programs `#1` and
   `#3` of the material declare only `constantAmbientColour`, `fogColour` and sun uniforms, no
   time, no `UV` attribute, and compute a constant colour from literals
   (`scripts/vita-usse.py disasm <data2.psarc>:zonefc06_start_line 1`). Altima's two submeshes have no
   node, so nothing moves it there. What we draw for it today was not checked against that constant.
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
2. Find the visibility writer for `zone_trackpart_animations` pixel nodes (item 1), then judge the cubes on a native frame when the Zone load is reachable.
