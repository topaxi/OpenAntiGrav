---
status: measure
titles: [2048]
updated: 2026-12-21
summary: "2048 Zone census: hidden cubes stay hidden (read); visible cubes want the stage gradient; Tower's blink"
---

# What still does not move in a 2048 Zone race, ranked

Census of the ten native circuits' `trackZone.rcsmodel` (altima, arena, bridge, cathedral, mall, park, sol,
square, subway, tower) against what the docs already wire. Taken elsewhere, not ranked here: the shell fins
(`zone-fins-2048`), the `fc07` 5x5 flipbook (`zone-still-materials-2048`). Note: `fc02_effects_uscroll`
scanlines match no trackZone model at all, so that lane does not touch a Zone race.

## Open

Ranked by how much a player would notice. Each has an estimate, not a measurement, unless marked read.

1. **Pixel cube field: `zonefc07_cube_animation_1`.** Read 2026-12-21 (`docs/formats/2048-animation.md`,
   "A Zone race"; `docs/ghidra/functions/vita-2048-eu-v104/track-animation.md`): the hidden ones (Altima
   2,392 with inheritance) **stay hidden in the original too** (confidence 88: the track draw skips a mesh
   whose animator bit is clear, `0x8101ca6c`). Ready to wire, two parts:
   - **The visible cubes' colour** (Sol 1,056, Tower 1,832, a few dozen to a hundred elsewhere): the
     fragment samples engine texture `Zone_CubeAnim_GradientTex_1`, a three-stop ramp of the stage's
     `Cube Animation Colour 1.Gradient 1..3`, at a `VertexColour1` coordinate, plus
     `Zone_CubeAnim_Emissive_1`, both blended by the stage blend; no clock, no music
     (`zone-paint.md`, "The cube field's colour"). No crate binds either uniform today. Medium, mostly
     Tower and Sol.
   - **Tower's blink**: 100 visible cube nodes carry their own visibility channel on the 13.3 s clip, on the
     race clock. Check ours plays clip visibility on `trackZone`. Low to medium.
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
10. **Race-start `ZONE_Wave` and wave.** Read 2026-12-21 (confidence 75,
   `docs/ghidra/functions/vita-2048-eu-v104/zone-paint.md`, "The race start"): the original posts
   `ZONE_Wave` and runs a wave from stage 0 to the grid's stage 1 at the start; ours does neither. Its timing
   is not measured: on a boot's first Zone race the wave takes 9.9 s of real time, on a later one it may snap
   in a frame, and whether the cue is heard under the loading card is unread. Where on our tick line it runs
   is a choice. Ready to wire, low to medium (one cue, one wave at the start).
8. **Speed streaks and contact sparks** beside the craft: unread, not a material. Low; not measurable on a still.
9. **EQ `.fft` sidecar**: the track's 12 bands, with the analyser standing in. Moves differently, not absent. Low.

## Next Steps

1. Wire the visible cubes' gradient and emissive (item 1), then check Tower's cube blink plays.
2. If a live Zone load is reachable: confirm the hidden cubes stay hidden on a native frame, and time the
   race-start `ZONE_Wave` (`zone-paint.md`, "The race start", watch list).
