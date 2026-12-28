---
status: ready-to-wire
titles: [2048, pulse, pure, hd, omega]
updated: 2026-12-28
summary: "player_step's track sample, last_on_track and segment still take the nearest sample of the whole track, which on 2048's bridge can be another road"
---

# A craft is put back on the nearest road, not its own

[wrong-way.md](../../docs/gameplay/wrong-way.md), "Which road": where a circuit passes over or
beside itself the nearest sample of the whole track can be on the other road. The warning, the
kill and the rest of `RaceSim::facing_back`'s readers ask the tracked road since 2026-12-24.
`crates/raceplay/src/player_step.rs` still calls `Spline::nearest` for three physics inputs.

## Open

- `RaceSim::last_on_track`: where a respawn puts the craft. Latched on 2048's `bridge` between
  `(2626, 33, 182)` and the end of that stretch, it is a sample of the other road, facing the other
  way. No such respawn has been seen; the reach is read off the census.
- The track sample and its neighbour (the magstrip hold, `record_track_up`).
- `Ship::segment`, which nothing reads.
- The other `spline.nearest` readers in `crates/raceplay/src` (spawns, camera light, effects) ask
  about a point near a craft, not whose road it is; not audited.

- The driver side is separate and done (`docs/gameplay/ai.md`, "A craft put down on a
  route"): `RaceSim::route_under` names the route under a position. It asks only which arm a
  given position is on, so it does not answer this thread. It leaves every ring position alone,
  so a ring stretch over or under another ring stretch still takes the ring's nearest sample.
- A craft that falls to another road is a different fault, and done: its place, its driver and
  its crumbs move there on touchdown (`docs/gameplay/lap-counting.md`, "A craft that lands on
  another road"). It does not answer this thread. The three `player_step` inputs ask the nearest
  sample of the whole track, which is right for a craft that has landed below and wrong for one
  flying its own road near another. A tracked lookup would fix the second and would still be
  right for the first, now that the place follows the craft down.

## Next Steps

1. Add a tracked sample lookup beside `Course::travel_direction`: the `Spline` index of the
   `Course` fix (a ring point or a route sample). `Course::tracked_point` and
   `RaceSim::sample_at` (`crates/raceplay/src/landed.rs`) are that lookup.
2. A test on `bridge` that drops a craft off the road inside that stretch and reads which way it
   faces when put back.
3. It moves physics on every circuit the two lookups differ on, so `race_ground_truth`, `fx` and
   `landing_2048` decide whether it lands.
