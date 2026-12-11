---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-11
summary: "2048 Zone against Vita3K: dark HD-port frame, native road, sky and outline, hull, zone-up sweep, medal, pad"
size: L (50)
difficulty: medium (45)
---

# 2048's Zone race differs from the original, ranked

Maintainer request 2026-12-10: improve 2048's Zone effects and visuals. Measurements, method and the
Omega answers: [2048-zone-frame.md](../../docs/rendering/2048-zone-frame.md). Pairs (ids
`2048-vita-zone-vineta-k-z{2,3,6,8,12}`, `2048-vita-zone-altima-z{0,2,7}`; z0 is the race start,
share 38 whole, and shows rows 2, 3, 6 and 10).

"Share" is a region's part of the whole-frame mean absolute difference (0-255), `area x error`. Regions on
the 960x544 frame: **upper** rows 0-200 (sky and buildings, 33 %), **deck** rows 200-544 less the hull box
(45 %), **hull** `x 370..590, y 260..544` (12 %), HUD text left out. Camera framing adds error everywhere:
the original's sprung eye sits higher at speed than ours' posed rest rig.

## Open

| # | Difference | Share (whole) | Cause, and what is known | Lead |
| --- | --- | --- | --- | --- |
| 1 | HD-port circuits (what the HD and Fury campaigns race): the whole frame is dark; the road is near black or blue where the original's is grey and lit, distant scenery is unfogged | deck 19-33, upper 12-29 (50-76) | 2048 sets `zone_frame: None`. A/B with HD's `ZONE_FRAME` inherited: z3 -8.8, z6 -12.2, z8 -24.6, z2 +1.4, z12 -1.7 grey. Helps, is not all of it (z8's deck stays blue, hull unchanged). Stage ladder ruled out | wire as inherited from HD, then read 2048's own Zone frame arm and the DLC road's `.gxp` Zone variant (`zoneEffectInner`) |
| 2 | Native circuits: the road is flat dark red or purple; the original's is a lit stage-coloured gradient | deck 20-23 (41-65) | ours binds `fc01_dummy`'s `fogColour` to the circuit's fog once at load; the original's far road is the stage's `Fog.Track Fog Colour` (two stages), never parsed. Near road (paint colour) unread | far half: wire. Near half: read (xrefs of the `Fog.Track Fog Colour` and `Track Paint` schema strings in `/2048/eboot-vita-2048-eu-v104.elf` to the uniform upload) |
| 3 | Native circuits: ours draws the circuit's day sky, clouds, sun and flare | upper 12-29 | original sky is flat stage colour. `Sky.Horizon/Zenith Colour` are parsed; only HD's dome consumes them | wire (check stage 5 against a second run) |
| 4 | Hull: ours is dark and follows the stage light; the original stays white at every stage, with lit cyan side cells | hull 8-11 HD-port (box Y 95-137 original, 21-86 ours), 6 native | cells: `damage_lights` binds only from an RSX material variant, 2048's `DG_zonelights1` is `.gxp`, never bound. Body light unread; HD's probe tint did not move it | read the `.gxp` of `DG_zonelights1` and the hull paint |
| 5 | No sweep at a stage change: a white front carries the new palette along the track | full screen for about 2 s at each change; not measurable on a still | `zone_transition: None`. HD's law is recovered and ported | wire HD's `ZONE_TRANSITION` as inherited, judge live against run frames; the front's whiteness may need its own term |
| 6 | Native circuits: no outline on edges (hull panel lines included) | thin, but defines the look | stage `Edge Colour` has no consumer; the pass is unread | read (the `Edge Colour` key to its shader), then a post pass |
| 7 | No medal badge top right from zone 8 | 1-2 | cell targets and widget are known (`RaceMedalImage`) | wire (also named in the 2048 HUD thread, `RaceMedal`) |
| 8 | Speed pad on an HD-port circuit: plate near white with dull tiles; original mid grey with saturated glowing cyan | under 1 | ours' Zone-plain pad is HD's inherited rule; 2048's differs by eye | read the pad's `.gxp` |
| 9 | Small white lamp glyphs along the walls and beside the hull (they show in a Time Trial too) | under 0.5 | not Zone specific; the original's Zone frame shows none | census the chunk at the z6 pose |
| 10 | Zone 0: ours draws neither class name nor `0`; the original writes `SUB-VENOM` and `0` | under 1 | the executable has no zone gate (`zone-speed-class-text.md`) | wire (also the 2048 HUD thread's zone 0) |

Traps for the wire lanes:

- **Row 5**: with `ZONE_TRANSITION` set, a posed still is the commit frame and shows the previous stage
  or a white-out (z2 mean grey 56 to 117, z12 49 to 141). The pair render must draw with the sweep settled,
  or every 2048 Zone pair regresses the moment it is wired.
- **Row 1**: the A/B ran on Vineta K only, but `zone_frame` is title-wide, so native circuits change too.
  Re-render the Altima pairs before and after, and judge each pair from its images, not the mean.

Not findings (the posed still cannot show them): the exhaust jet, white speed streaks and contact sparks,
the HUD's fade at a zone-up. Their live state in ours is unchecked.

Also open:

- A native 2048 Zone **event** (base campaign, rank gated): its ladder, HUD and look are unmeasured; every
  Altima frame here is a substituted HD cell.
- Vineta K was booted once: rows 1, 4, 5 and 8 are seen once there.
- Folded from other threads: Zone livery on 2048-native craft, HD pads' Track fog.

## Next Steps

1. Wire rows 2 (far half), 3, 7 and 10: data and keys are known.
2. Wire rows 1 and 5 as inherited from HD, with the pairs re-rendered before and after.
3. One `oag-re` lane for rows 2 (near), 4 and 6.
