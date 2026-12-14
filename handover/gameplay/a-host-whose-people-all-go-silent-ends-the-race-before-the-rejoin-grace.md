---
status: ready-to-wire
titles: [all]
updated: 2026-12-14
summary: "All net seats silent for 8 s ends the race as 'every person has finished', skipping the 30 s rejoin grace."
categories: [gameplay]
size: S (60)
difficulty: easy (60)
---

# A host whose people all go silent ends the race before the rejoin grace

`serve::run` (`crates/net/src/serve.rs`) retires a seat after `SILENCE` (8 s). A
retired seat is flown by the AI and is no longer `person_flown`, so
`RaceSim::finished` (`crates/raceplay/src/results.rs`, `all` over the
person-flown slots) is true over an empty set once every seat is retired. The
loop checks `Host::finished` before `Host::deserted`, so the race ends at once
with "every person has finished", and `SEAT_GRACE` (30 s,
`crates/net/src/host.rs`) never runs.

Observed 2026-12-14 on a LAN host with two seats that both stopped sending
input: the race ended at tick 1974, 474 ticks (7.9 s) after the last input, no
craft having finished (`race_mod_join_ground_truth`, whose assertion now reads
the host while both seats still step).

## Open

- Whether the grace should apply when every person is away at once (a shared
  network drop): `deserted` reads as if it should.
- With one person still seated the race goes on; only the all-away case ends.

## Next Steps

1. A `Host` test with every seat retired and nobody finished: expect no
   "finished" before `SEAT_GRACE`.
2. Make `Host::finished` false while no seat's craft is person-flown, leaving
   `deserted` to end the race.
