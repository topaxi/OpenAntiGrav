---
status: re-first
titles: [2048, omega]
updated: 2026-12-11
summary: "2048 Zone against Vita3K: near road paint, hull, outline, pad, washed-out scenery on two HD-port pairs"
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
| 2 | Native circuits: the near and mid road is flat dark red or purple; the original's is a lit stage-coloured gradient | deck 20-23 | the surface under the craft is a `Zone_ColourN` one, not `fc01_dummy`; `Track Paint` has no consumer | read (xrefs of the `Track Paint` schema strings in `/2048/eboot-vita-2048-eu-v104.elf` to the uniform upload) |
| 4 | Hull: ours is dark and follows the stage light; the original stays white at every stage, with lit cyan side cells | hull 8-11 HD-port, 6 native | body: the livery art is white and `ZoneShip01` #12 is the plain ship IBL law, so the frame's `ibl`/`probeOffsetAndDiffuse` (`0x6b`) in Zone is the term; HD's hull probe tint moves 0 pixels (`2048-zone-frame.md`, "The Zone hull"). Cells: `DG_zonelights1` `.gxp` unread | the probes loader `FUN_81030dde` loads `trackZonek%s.probes` (stray `k`, no such file ships) when `FUN_8100188e` holds (track `Zone_1..4`/`WV_Zone_1..4`, or the game mode's `+400 == 0`), so a native Zone race has no probe slot (`LightProbes_AllocSlot` `0x8102064c` returns -1, `ModelInstance_Setup_q` `0x8102c4b4` clears flag `0x40`: Ambient hull); whether the HD-campaign Vineta K event loads probes is unread. Read live 2026-12-11: the HD-campaign Vineta K Zone loads the circuit's own `track.probes` (750 nodes), slot 0 in use, cube mean 0.31 (`2048-zone-frame.md`, "The Zone hull ..."). Still unread: whether the hull draw binds that slot, and what ours binds there |
| 11 | HD-port circuits: the near road is dark and flat; with music, ours lights yellow-green cells the original's road never shows | deck | measured 2026-12-11 (`2048-zone-frame.md`, "The original's own levels do not settle the law"): held levels and palette are read and the strip's RGB matches ours (its smooth-slot alpha follows the level, ours writes 255, HD's too); neither glow law reproduces the box (4 and 5 of 20 frames within 10), because with **zero** levels the original's road is already about 23 grey above ours. Not wire-ready | read first which files fill `0x815d2d48` (the array the bake reads; the general set is alpha 255, which would light nothing), then in `/2048/eboot-vita-2048-eu-v104.elf` and the DLC1 road `.gxp` (#38 of `diffuse_normal_specular_emmissive`): the non-glow term `(zoneTex * zoneEffect + rim) * constantAmbientColour` (what ours feeds for each), and the vertex program that writes `d` in `max(0, N.y * abs(1 - d))` |
| 1 | HD-port circuits: the road is still darker and flatter than the original's, and z2 and dlc z5 wash out their scenery | z2 upper 56.6 to 70.4 | HD's `lit_by_stage_alone`, inherited, is the term; 2048's own Zone frame arm and the DLC road's `.gxp` Zone variant (`zoneEffectInner`) are unread | read |
| 6 | Native circuits: no outline on edges (hull panel lines included) | thin, but defines the look | stage `Edge Colour` has no consumer; the pass is unread | read (the `Edge Colour` key to its shader), then a post pass |
| 3 | Native circuit stage 5: the original sky reads green-grey `(22, 39, 38)`, the stage's keys are dark violet | upper | may be fogged scenery, one reading | a second run at stage 5 |
| 8 | Speed pad on an HD-port circuit: plate near white with dull tiles; original mid grey with saturated glowing cyan | under 1 | ours' Zone-plain pad is HD's inherited rule; 2048's differs by eye | read the pad's `.gxp` |
| 9 | Small white lamp glyphs along the walls and beside the hull (they show in a Time Trial too) | under 0.5 | not Zone specific; the original's Zone frame shows none | census the chunk at the z6 pose |
| 5 | The sweep is shorter: ours is gone in about 70 ticks, the original's in about 2 s | not measurable on a still | HD's `ZONE_TRANSITION`, inherited; 2048's rate unread | read |
| ~~1~~ | ~~HD-port frame dark~~ | | wired 2026-12-11: HD's `ZONE_FRAME` inherited; the residue is row 1 above | |
| ~~2~~ | ~~Native far road~~ | | wired 2026-12-11: the stage's `Track Fog` on the road, `Environment Fog` on the rest | |
| ~~3~~ | ~~Native day sky, clouds, sun, flare~~ | | wired 2026-12-11: the stage's gradient dome | |
| ~~5~~ | ~~No sweep at a stage change~~ | | wired 2026-12-11: HD's `ZONE_TRANSITION` inherited | |
| ~~7~~ | ~~No medal badge from zone 8~~ | | wired 2026-12-11: `RaceMedalImage` | |
| ~~10~~ | ~~Zone 0 draws no class name or `0`~~ | | wired 2026-12-11 | |

Not findings (the posed still cannot show them): the exhaust jet, white speed streaks and contact sparks,
the HUD's fade at a zone-up.

Also open:

- A native 2048 Zone **event** (base campaign, rank gated): its ladder, HUD and look are unmeasured; every
  Altima frame here is a substituted HD cell. Its HUD's `RaceMedal` (`HUD_medals.xml`, `Post_Race_Medals`
  cells) is not drawn.
- Vineta K was booted once: rows 1, 4 and 8 are seen once there.
- Omega: the inherited frame and sweep (they reach its HD-lineage circuits; its Vineta K z5 palette is wrong
  first), its three `ZoneGoldMedal`-style widgets, Zone 0's class and counter (`FUN_0126b030`'s gate unread);
  its 2048-lineage circuits' `trackZone` is passed over.
- Folded from other threads: Zone livery on 2048-native craft, HD pads' Track fog.

## Next Steps

1. Row 11: read what fills `0x815d2d48` (loader `Environment_LoadHDFuryContent` `0x8102493c`), then the road program's non-glow term and the `d` vertex source (static, then wire both with the glow law as one change).
2. Row 4: compare the probe cube ours binds at the pose in `2048-zone-frame.md` with the live one, then read which `ibl` the hull draw binds.
3. Row 6: the outline is eboot gxp #39 (`wo_composite_zone`, `zoneEdgeColour`): a post pass, its own lane.
4. Rows 2 (native near road), 8 and 1.
