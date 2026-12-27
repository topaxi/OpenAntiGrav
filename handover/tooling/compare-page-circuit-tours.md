---
status: ready-to-wire
titles: [hd, pulse, pure, omega]
updated: 2026-12-27
summary: "Compare page circuit tours: 2048, both Pulses, HD/Fury and Pure have pairs; Omega next, Zone circuits open"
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

- Pulse PSP has its list, batch and pages (`docs/tools/compare-page.md`, "Pulse (PSP) tours").
- HD/Fury has all 144 pairs (`docs/tools/compare-page.md`, "HD/Fury tours"), whose rendering faults are tabled there
  and are open. Its four Zone circuits have no pair: Track Select offers them in Zone mode only. The set's "ours" comes
  from two builds until the pairs rendered first are rendered again with the later one (`scripts/tour_rerender.py`).
- Pure has its list, tool and 72 pairs (`docs/tools/compare-page.md`, "Pure (PSP) tours"). Its four Zone circuits and the
  Zone craft have none.
- Omega: no tool that moves the craft was found.
- Pure, seen in the set, not fixed: water caustics on Vineta K's tunnel glass and walls that the original does not draw (33 and
  67 %). The hairlines on Sol 2's road are `handover/rendering/psp-batches-clamp-their-textures.md`. Sol 2's engine glow is a
  flicker phase: over the 72 pairs ours is larger in 36 and smaller in 36, with bright pixels 14,154 to the original's 14,493.
  The road at Sebenco Climb 33 % is about 5 % lighter in ours at the left and centre and equal at the right
  (before and after the shadow and reflection work); bloom and the reflection pass do not move it. Next: compare the
  road prim's texture level (`TEXLEVEL` `0x180002`, slope mode, bias 1.5) with the level ours samples there.
- About 450 pairs and 2 GB at N = 5 over the circuits that have a grid pair: check the private
  repository's large file quota before the HD and Omega sets are pushed.
- 2048: Queens Mall at 67 % of the lap has no pair; the original returns a craft held there to the grid about
  every 4 s (`docs/tools/compare-page.md`, "Circuit tours"). `lap-63` stands beside it. Why that pose is refused
  is not read.
- 2048 native circuits: their grid and places are a campaign race with the rivals held off the track, so
  the original shows POS out of 8, an XP counter and sometimes a rival gap readout, which ours does not.
- 2048: ours' Time Trial HUD draws no held-pickup icon where the original holds a Turbo, and ours has no pin
  for a medal target time.

What HD taught, for the next titles:

- Check the emulator build and its profile against the published pairs first: a newer RPCS3 exposes HD frames about
  twice as bright-scaled, and a profile not set at boot puts an overlay popup in the frame.
- Ask the original what it holds. A teleported craft has crossed the line and holds a Time Trial's free Turbo; read it
  from RAM and tell ours' HUD (`--hud-state` with `--hud-pickup`).
- Watch the port range of a proxied debug stub: `rpcs3-drive.py serve` puts the stub on the public port plus 1000,
  `OAG_RPCS3_STUB_OFFSET` moves it.
- On a loaded machine the main menu is still assembling when the harness reports it (`OAG_HD_MENU_WAIT`).

- Pulse PS2 has its list, tool and pages (`docs/tools/compare-page.md`, "Pulse (PS2) tours"). The original's
  set shows the PS2's fog haze (strongest on Talon's Junction), and a weaker
  engine-nozzle core in ours, its cause not read. Our placement fails on Outpost 7 White at `lap-33`; ours shows "wrong
  way" at Platinum Rush White 17 %.
- PNGs are in LFS in the private repository; the PS2 set adds about 0.8 GB (`side*.png` is ignored).

What Pulse PS2 taught, for the next titles:

- PINE alone can hold a craft: batch writes while the VM runs are fast enough, no breakpoint is needed.
- A RAM clock is ahead of the picture by the presented lag; compare the HUD's printed digits, not the two RAM
  values.
- A translucent HUD icon is matched by its white shape, not its colour.

What Pure taught, for the next titles:

- Read each team's camera from the disc before writing the eye check: one team differed.
- Set the sink limit from the title's hover height, not ours, and refuse a craft that is not at rest.
- Look at the view again after the hold: a long hop can switch the camera.
- Set the emulator window size before loading a state: a remembered 480x272 window left the load never stopping.

What Pulse PSP taught, for the next titles:

- Check the emulator's renderer against upstream before a batch: a skipped alpha test cost a second full take.
- Refuse any camera view but the tour's own.
- Hand ours the HUD's clocks, not the RAM race clock.
- Hold the craft through the settle, keep the game's own value along the surface normal, and put it back when
  it sinks past 2 units: a jump has no ground, and a held craft fell at 46 units/s with the shield hit.
- One long jump can be thrown back by the game (about 480 units); hop along the line first.
- Refuse a place with the craft not at rest, and any emulator notification over the frame.
- A tool that opens a DLC circuit from a `race::Options` needs `resolve_dlc` (`circuit_places.rs`).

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

Seen in the Pulse PSP set, in our engine, not fixed:

- Outpost 7 White 17 %: the original's road and walls are hazier and lighter; ours draws a darker shadow under the craft.
- Outpost 7 Black 50 %: the arrow board's glow is whiter and wider in the original (animation phase not excluded).
- The speed pad on Talon's Junction White 17 % needs ours' scenery clock 0.25 to 0.5 s later to match.
- PSP Vostok Reef White 67 %, Black 17/33/83 %: not the caustic web's phase (`caustic-pass.md`, "The web's phase");
  cause unknown. Next: a GE dump at white 67 %, compare the caustic draw's texture, UVs and vertex colour with ours.
- Pulse PS2 Edgewinter White grid: the original's green gantry board has faint vertical light streaks, ours is flat
  green. Next: a GS dump from the grid's grab state, read the draws over the board's quad (additive ones first).
- Basilico Black grid (craft brighter in ours): phase or a real difference, not told apart.
- Not explained in the tool: a state or a load coming up in the cockpit view or at 14.5 units.

## Next Steps

1. Omega: find the placement, then a `tour-places-omega.json`, the title in `compare_circuits.TOUR_TITLES` and `HUD_BOXES`,
   and a tour script.
2. The Zone circuits of Pure and HD/Fury.
3. Stage the other tours' pairs as `rpcs3-hd-tour.py` does (`tour_places.commit`): `vita-2048-tour.py`, `psp-tour.py`
   and `pcsx2-tour.py` still remove a place's pair and write into `--tours` directly, so a run that dies leaves a circuit
   half replaced.
4. `compare-rerender-ours.py`'s closing "per title" summary names a tour's pairs by their circuit folder, not by title;
   `--regressions` groups them correctly, so fold the older summary into it.
