---
status: blocked-maintainer
titles: [2048, omega]
updated: 2026-12-22
summary: "Piranha's prototype turns on its airbrakes under our AI but misses 5 of 52 VENOM runs; drawing it is undecided"
size: S (50)
difficulty: medium (40)
categories: [gameplay]
---

# Our AI on Piranha's 2048 prototype

## Open

- **Draw it or not.** It is still in `prototypes_not_drawn` (`crates/2048/src/race.rs`). Unfinished:
  `Chenghou_Project` and `Sol_2` (both seeds) and `cathedral` seed 0 at VENOM, 5 of 52, against 0 for
  craft `1`; mean place 3.0 against 5.6, none unfinished at FLASH or RAPIER on eight circuits
  ([AI](../../docs/gameplay/ai.md), "A craft that turns on its airbrakes"). AG Systems' prototype is drawn
  with 4 of 52 unfinished.
- The corners it fails are about radius 50 to 125 and its yaw plus slide do not fit them at any speed tried;
  a wider line there or a sideshift off the wall are untried.
- One lone Chenghou variant froze at one position at speed, not explained.
- AG Systems' prototype sticks in four of 52 runs (`square`, `tower`, `cathedral`, `altima`), cause unknown.
- The Feisar and Auricom prototypes finish but usually place last (6.4 and 6.7 of 7 at VENOM); not tuned.
- On `sol` the Feisar, Qirex and Auricom craft `1` do not finish either (about 160 respawns): the driver's
  problem there, not the prototypes'.
- **Unread:** the update rate of 2048's race, which sets how far its airbrake hunts around `10`, and
  whether `auto_thrust` really stalls every start there (65, inferred; it does here). The
  [page's](../../docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md) "Unread" has the live
  recipe for the first; for the second, read `craft+0x58e0` (the launch grade, `1` is a stall) a second
  after the start with Piranha's prototype.

## Next Steps

1. Decide whether to draw it with 5 of 52 unfinished. If yes: empty `prototypes_not_drawn`, correct its
   comment, and turn `every_prototype_is_drawn_but_piranhas`
   (`crates/raceplay/src/load/family/tests.rs`) into a test that all five are drawn.
