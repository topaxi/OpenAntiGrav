---
status: ready-to-wire
titles: [2048, hd, pulse, pure, omega]
updated: 2026-12-24
summary: "Compare page: a sub page per circuit with the start grid plus five places along the lap; 2048 first, then HD and Pulse PSP"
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

- 2048: `scripts/vita-2048-pair.py --place` exists; no batch over places, no list of places, no pages.
- HD and Pulse PSP: `scripts/rpcs3_place.py` and `scripts/psp-drive.py place` move the craft, but
  `rpcs3-hd-pair.py` and `psp-pulse-pair.py` do not use them.
- Pure, Pulse PS2 and Omega: no tool that moves the craft was found.
- About 450 pairs and 2 GB at N = 5 over the circuits that have a grid pair: check the private
  repository's large file quota before the HD and Omega sets are pushed.

## Next Steps

1. The list of places, `compare-page.py`'s circuit pages, and 2048 complete: 14 circuits, five places each.
2. HD/Fury and Pulse PSP: the craft's placement in their pair scripts, then their sets.
3. Pure, Pulse PS2, Omega: find the placement, then their sets.
4. One command that re-renders ours for every tour and lists the places that got worse.
