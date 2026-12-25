---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "07's route line runs into the ring bridge; capture what an original opponent does there before any line of ours"
size: M (40)
difficulty: medium (40)
---

# Outpost 7's route runs into the ring's bridge

2026-10-31, lane `route-coverage`. Mechanism, numbers and the probe commands are in `docs/gameplay/ai.md`,
"Where each undriven route fails its verification". In short: Pulse `07_Track`'s route (path 1, a lower road)
has the ring's bridge structure standing on its authored line (racing-line offset 0). At the ramp foot (route
samples 196-208) the magstrip hold, fed the route's own lower-road sample, pulls the craft 3.89 units down
through the ramp (mismatch 3.97 under the 5.0 limit). Inside, `wall::pre_integration_clip` holds it at the
wedge at route 264 at full speed with no contact and no stall, until the verification's 25,728-tick cap. This
happens at every class, both ways. Past it, the far wedge (713-724) and the descending ramp's foot (756-791)
fail too.

## Open

- **The original's driver drives this road since 2026-12-25**, on the lane band the road's own points
  author (`docs/gameplay/ai.md`, "Who is offered which route"). What is left is our driver, which still
  parks on the line's middle and is not offered the road. The band is the disc's own answer to where the
  structure stands: hold our line clear of it before inventing an offset.
- **Is the original's opponent on this road at all, and where across it?** The original locates an AI craft
  with its excluded path (path 0 here), so its hold reads the same lower-road section and would snap it the
  same way if it rides the ramp foot. Nobody has watched an original opponent take Outpost 7's lower road.
  A PPSSPP capture (Outpost 7, an opponent that drew path 1, its lateral offset through route 190-800) settles
  whether a line beside the structure is faithful or only ours. Not Ghidra.
- **The verification cannot see a craft parked at speed.** The stall test reads forward velocity and the
  progress test is off (`NEVER_STUCK`). A no-progress limit on route plans only (learning and
  verification) would end 07's parked runs early and change no verdict, since a parked run never laps.
  Do not extend it to ring plans: `01_Track` PHANTOM's note on `Run::best` says why.

- **Outpost 7 reversed, the original's field (2026-12-25):** a craft that misses the bridge's ramp lands on
  the lower road and now re-commits onto it and drives on (`stuck_census`,
  `a_craft_under_outpost_7s_bridge_takes_the_lower_road`). It used to steer at the bridge from under it.

## Next Steps

1. Capture first: PPSSPP, Outpost 7 forward, an original opponent that drew path 1. Record its lateral offset
   and height over route 190-800 (`docs/reverse-engineering/emulator-recipes.md`; player input, not
   Autopilot). That shows whether the original rides the ramp foot, goes beside the structure, or parks, and
   so whether our hold or locate differs there (the `ai.md` hypothesis, confidence 35).
2. Try the authored band first (`SplinePt` `+0x5c`/`+0x5d`): our route line held outside it. Only where that
   is not enough, build a line of ours (chosen) with a lateral offset clear of the structure wherever
   a non-floor surface stands within the hull's reach of the line point. Map with
   `OAG_ROUTE_PROBE_FLOOR=2400..3030 OAG_ROUTE_PROBE_ACROSS=1` on `route_verify_probe` (offsets -30..+30;
   ramp foot -8..+4 at 196-208, wedges -10..+8 and -14..+4, descending foot -2..+8 at 784-792, isolated walls at
   +10, +14 and -8). Before building, census the same condition over every line on every title; if only 07 and
   07-rev hit, the prediction is every other plan bit-identical.
3. Measure: `route_verify_probe` on `pulse/07_Track,pulse/07_Track-rev` at four classes (target: lap `Some`,
   0 failures), then the no-regression board (`route-plans-cost-a-whole-lap-each.md`, Next Steps 1-3), plus
   `route_original_probe` for the far wedge at 715.
