---
status: ready-to-wire
titles: [hd, pulse, pure, omega]
updated: 2026-12-25
summary: "Compare page circuit tours: all of 2048 landed; HD and Pulse PSP sets next"
---

# The compare page gets a page per circuit, with places along the lap

Decided 2026-12-24. Today a circuit has its start grid pair only (`docs/tools/compare-page.md`), so a fault
further round the lap, such as 2048's flat water, shows up in play first.

## The design

- **Places.** N = 5 beside the start grid shot, at `k / (N + 1)` of the lap along the circuit's line, so a
  later N = 11 keeps the first five. The pose is the line's own: position at ride height, heading along the
  tangent. A place is named by its share of the lap, never by its index. One list per title and circuit holds
  them, and hand-picked named places can be added (Altima's ford). Where a circuit has routes, the main one.
- **A pair.** Time Trial, no opponents, the craft put at the place, held at rest and grabbed once the chase
  camera has settled; ours drawn from the same pose, camera and world clock through the existing pair flow
  (provenance, environment checks, presented lag). At rest it shows no blur, boost, trail or field: the race
  shots cover those.
- **Ships rotate.** Most race pairs today show one ship per game, so a fault on another hull, livery or
  exhaust is never compared. Each circuit's tour flies its own ship: go through the teams in roster order, then
  through their variants and classes, until every team of the title is on the page at least once. One ship for
  all places of a circuit, the start grid included (a change means walking the original into a new race), and
  always the same ship in the original and ours. The ship is recorded with the list of places, so a re-render
  keeps it, and the circuit's tile names it. A ship the original's save has not unlocked is skipped and named.
- **Pages.** The front page lists the games and their circuits as tiles, each with a small picture and its worst
  place's difference. A circuit page holds its places in lap order, a small map of the line with the points, the
  existing views and keys, and links to the same circuit in other games. Menu, Zone and Detonator pairs keep
  sections of their own. Images load when shown, not all at once.
- **Publishing** stays a person's pick: the tours are local until they are added to the curated set.

## Open

2048 has its list, batch and pages (`docs/tools/compare-page.md`, "Circuit tours").

- HD and Pulse PSP: `scripts/rpcs3_place.py` and `scripts/psp-drive.py place` move the craft, but
  `rpcs3-hd-pair.py` and `psp-pulse-pair.py` do not use them.
- Pure, Pulse PS2 and Omega: no tool that moves the craft was found.
- About 450 pairs and 2 GB at N = 5 over the circuits that have a grid pair: check the private
  repository's large file quota before the HD and Omega sets are pushed.
- 2048: Queens Mall at 67 % of the lap has no pair; the original returns a craft held there to the grid about
  every 4 s (`docs/tools/compare-page.md`, "Circuit tours"). `lap-63` stands beside it. Why that pose is refused
  is not read.
- 2048 native circuits: their grid and places are a campaign race with the rivals held off the track, so
  the original shows POS out of 8, an XP counter and sometimes a rival gap readout, which ours does not.
- 2048: ours' Time Trial HUD draws no held-pickup icon where the original holds a Turbo, and ours has no pin
  for a medal target time.

What 2048 taught, for the next titles:

- Read the race and scenery clocks beside the grab, not after the RAM scans; `tour_rerender.py` fits them for
  pairs already taken.
- Draw places with ours' own chase camera, not a rigid rig computed from the chase block.
- Draw ours in the mode the original ran: the mode changes the HUD and the track's pads.
- Keep the walk resumable and retry a boot: Vita3K hung on the publisher card in a good share of boots.
- A circuit list entry needs the craft id the running game reports, not the one the menu suggests.
- Match the event's rules in ours too: weapons on against a NO WEAPONS event drew pads that read as a fault.
- Vita3K stalls (the Sony card, a load stuck at 56 %) follow the machine's load: above about 20 most boots of
  a long evening failed, under 20 they passed.

## Next Steps

1. HD/Fury and Pulse PSP: a `tour-places-<title>.json`, the craft's placement in their pair scripts, a tour
   script each, the title in `compare_circuits.TOUR_TITLES`, and the HUD boxes per title.
2. Pure, Pulse PS2, Omega: find the placement, then their sets.
3. One command that re-renders ours for every tour and lists the places that got worse.
