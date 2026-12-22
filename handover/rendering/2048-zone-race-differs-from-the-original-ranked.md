---
status: re-first
titles: [2048, omega]
updated: 2026-12-22
summary: "2048 Zone against Vita3K: HD-port walls close in red and green; sky, blue, road grid, hull light, pads, cues open"
size: M (50)
difficulty: hard (50)
---

# 2048's Zone race differs from the original, ranked

Maintainer request 2026-12-10: improve 2048's Zone effects and visuals. Measurements, method, what is wired
and the Omega answers: [2048-zone-frame.md](../../docs/rendering/2048-zone-frame.md). Pairs (ids
`2048-vita-zone-vineta-k-z{2,3,6,8,12}`, `2048-vita-zone-altima-z{0,2,7}`).

"Share" is a region's part of the whole-frame mean absolute difference (0-255), `area x error`, as first
ranked. Regions on the 960x544 frame: **upper** rows 0-200, **deck** rows 200-544 less the hull box, **hull**
`x 370..590, y 260..544`, HUD text left out. Camera framing adds error everywhere: the original's sprung eye
sits higher at speed than ours' posed rest rig.

## Open

| # | Difference | Share (whole) | Cause, and what is known | Lead |
| --- | --- | --- | --- | --- |
| 17 | HD-port circuits: sky 73 against 89 at dlc z5 (20, 10); wall blue short by up to 37 at dlc z5 (940, 10); z12 upper right (880, 120) `86 4 22` against `125 23 17` | upper | measured 2026-12-22 (`zone-surface-light.md`, "The picture"); blue may be bloom off a differently framed line, not shown | read the scene target at dlc z5 (940, 10) and (20, 10); identify the z12 slab's chunk |
| 4 | HD-port circuits: the hull is dark and follows the stage light; the original stays white, with lit cyan side cells | hull 8-11 | native circuits are done (no probes, `2048-zone-composite.md`, "The hull's light"); the HD-campaign Vineta K Zone loads its own `track.probes`, slot 0 in use, cube mean 0.31. Unread: whether the hull draw binds that slot, and what ours binds there | compare the probe cube ours binds at the pose in `2048-zone-frame.md` with the live one |
| 11 | HD-port circuits: the near road is dark and flat; with music, ours lights yellow-green cells the original's road never shows | deck | measured 2026-12-11 (`2048-zone-frame.md`, "The original's own levels do not settle the law"): held levels and palette are read and the strip's RGB matches ours (its smooth-slot alpha follows the level, ours writes 255, HD's too); neither glow law reproduces the box (4 and 5 of 20 frames within 10), because with **zero** levels the original's road is already about 23 grey above ours. Not wire-ready. 2026-12-22: with the surface light wired the original's road shows a tile grid (z8, z12) ours does not; the ambient scale does not answer it, and which program and texture the road chunk binds is not checked | read first which files fill `0x815d2d48` (the array the bake reads; the general set is alpha 255, which would light nothing), then in `/2048/eboot-vita-2048-eu-v104.elf` and the DLC1 road `.gxp` (#38 of `diffuse_normal_specular_emmissive`): the non-glow term `(zoneTex * zoneEffect + rim) * constantAmbientColour` (what ours feeds for each), and the vertex program that writes `d` in `max(0, N.y * abs(1 - d))` |
| 1 | HD-port circuits: the road is still darker and flatter than the original's | deck | the walls and scenery half is wired 2026-12-22 (`zone-surface-light.md`); what is left is row 11's grid, and the plain chunks' own programs are unread | with row 11 |
| 3 | Native circuit stage 5: the original sky reads green-grey `(22, 39, 38)`, the stage's keys are dark violet | upper | may be fogged scenery, one reading | a second run at stage 5 |
| 8 | Speed pad on an HD-port circuit: plate near white with dull tiles; original mid grey with saturated glowing cyan | under 1 | ours' Zone-plain pad is HD's inherited rule; 2048's differs by eye | read the pad's `.gxp` |
| 9 | Small white lamp glyphs along the walls and beside the hull (they show in a Time Trial too) | under 0.5 | not Zone specific; the original's Zone frame shows none | census the chunk at the z6 pose |
| 5 | HD-port circuits: the sweep is shorter: ours is gone in about 70 ticks, the original's in about 2 s | not measurable on a still | HD's `ZONE_TRANSITION`, inherited there; a native circuit runs 2048's own (9.9 s) | read |
| 14 | `ZONE_Wave` and `ZONE_Pulse` do not sound | - | cue names and moments read (`Zone_UpdateStage`) | audio |
| 15 | Native circuits, stage 5: hills brighter than the original's, `178 20 49` against `123 11 47` | upper | unread | the scenery program's fog order |
| ~~12~~ | ~~HD-port circuits end in their own composite~~ | | wired 2026-12-22 (`2048-zone-composite.md`, "The HD lineage's composite"); it shows the scene values, which row 16 ranks | |
| ~~16~~ | ~~HD-port circuits: walls and scenery too bright~~ (red and green; blue and one z12 slab are row 17) | | wired 2026-12-22: half the stage ambient, no sun (`docs/ghidra/functions/vita-2048-eu-v104/zone-surface-light.md`) | |
| ~~13~~ | ~~Native fins run chosen front parameters~~ | | wired 2026-12-21: the read amplitude 50 (flat through a wave), tent at `r - 100` (`2048-zone-growing.md`, "The fins"). No original frame to set beside them | |
| ~~16~~ | ~~Native circuits: nothing reacts to the music~~ | | wired 2026-12-19: the bar-meter windows (`zonefc09_EQ_Gradient`) light to the live analyser's 16 bands (`docs/ghidra/functions/vita-2048-eu-v104/zone-equaliser.md`). Open edges: the track's `.fft` row (12 bands, columns 12 to 15 dark) and the original's noise with no sidecar are stood in for by the analyser; Omega's writer unread | read Omega's `eboot.bin` writer; wire the sidecar in a race |
| ~~2, 6~~ | ~~Native near road paint; outlines~~ | | wired 2026-12-16 with the hull light, the composite, the native HUD and the player's own craft | |
| ~~1~~ | ~~HD-port frame dark~~ | | wired 2026-12-11: HD's `ZONE_FRAME` inherited; the residue is row 1 above | |
| ~~2~~ | ~~Native far road~~ | | wired 2026-12-11: the stage's `Track Fog` on the road, `Environment Fog` on the rest | |
| ~~3~~ | ~~Native day sky, clouds, sun, flare~~ | | wired 2026-12-11: the stage's gradient dome | |
| ~~5~~ | ~~No sweep at a stage change~~ | | wired 2026-12-11: HD's `ZONE_TRANSITION` inherited | |
| ~~7~~ | ~~No medal badge from zone 8~~ | | wired 2026-12-11: `RaceMedalImage` | |
| ~~10~~ | ~~Zone 0 draws no class name or `0`~~ | | wired 2026-12-11 | |

Not findings (the posed still cannot show them): the exhaust jet, white speed streaks and contact sparks,
the HUD's fade at a zone-up.

Also open:

- A native 2048 Zone **event** has not been seen racing: every Altima frame is a substituted HD cell, and the
  load stops at 56 % (`2048-zone-composite.md`, "Reaching a native Zone event in Vita3K"). Its HUD, craft and
  composite are static reads. Its HUD's `RaceMedal` (`HUD_medals.xml`, `Post_Race_Medals` cells) is not drawn.
- Vineta K was booted once: rows 1, 4 and 8 are seen once there.
- Omega: the inherited frame and sweep (they reach its HD-lineage circuits; its Vineta K z5 palette is wrong
  first), its three `ZoneGoldMedal`-style widgets, Zone 0's class and counter (`FUN_0126b030`'s gate unread);
  its 2048-lineage circuits' `trackZone` is passed over.
- Folded from other threads: Zone livery on 2048-native craft, HD pads' Track fog.

## Next Steps

1. Row 11: read what fills `0x815d2d48` (loader `Environment_LoadHDFuryContent` `0x8102493c`), then the road program's non-glow term and the `d` vertex source (static, then wire both with the glow law as one change).
2. Row 4: compare the probe cube ours binds at the pose in `2048-zone-frame.md` with the live one, then read which `ibl` the hull draw binds.
3. Row 12, then 14.
4. Rows 8 and 1.
5. Omega's Zone surface programs: do they drop the sun too (`zone-surface-light.md`, "Omega")?
