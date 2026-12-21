---
status: measure
titles: [2048]
updated: 2026-12-21
summary: "2048 Zone census: cubes, start wave wired; lambert-emissive windows, streaks and the EQ sidecar left"
---

# What still does not move in a 2048 Zone race, ranked

Census of the ten native circuits' `trackZone.rcsmodel` (altima, arena, bridge, cathedral, mall, park, sol,
square, subway, tower) against what the docs already wire. Taken elsewhere, not ranked here: the shell fins
(`zone-fins-2048`), the `fc07` 5x5 flipbook (`zone-still-materials-2048`). Note: `fc02_effects_uscroll`
scanlines match no trackZone model at all, so that lane does not touch a Zone race.

## Open

Ranked by how much a player would notice. Each has an estimate, not a measurement, unless marked read.

1. ~~Pixel cube field: `zonefc07_cube_animation_1`.~~ Wired 2026-12-21: the hidden ones stay hidden (read,
   confidence 88), the visible ones take the stage's ramp and emissive
   (`docs/ghidra/functions/vita-2048-eu-v104/zone-paint.md`, "The cube field's colour"), and Tower's 100
   blinking nodes play on the clip. No original frame compared. Unread: the ramp texture's height and filter.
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
6. ~~Pit-bot clip `trackpart_startgridanims` in a Zone event.~~ Read 2026-12-21: never in a Zone event
   (confidence 85; it loads for Elimination and Speed Lap events only, `track-animation.md`, "The pit bots
   never load in a Zone event"). Nothing to wire for Zone.
7. **`zonefc06_lambert_emissive_scalar_1/2/3`** (`Zone_WindowGradient`): static or time-driven, unread. Low.
10. ~~Race-start `ZONE_Wave` and wave.~~ Wired 2026-12-21 (`docs/rendering/2048-zone-growing.md`, "When the
   front runs"): the first-race reading, on race ticks. Its timing is not measured; a live load would settle
   it and whether the cue is heard under the loading card (`zone-paint.md`, "The race start", watch list).
8. **Speed streaks and contact sparks** beside the craft: unread, not a material. Low; not measurable on a still.
9. **EQ `.fft` sidecar**: the track's 12 bands, with the analyser standing in. Moves differently, not absent. Low.

## Next Steps

1. Item 7 (`Zone_WindowGradient`), static or time-driven.
2. If a live Zone load is reachable: confirm the hidden cubes stay hidden on a native frame, and time the
   race-start `ZONE_Wave` (`zone-paint.md`, "The race start", watch list).
