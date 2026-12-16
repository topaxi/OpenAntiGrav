---
status: measure
titles: [all]
updated: 2026-12-16
summary: "once, a client that took its seat back raced on to tick 6,075 of a one-lap race and never saw the end"
size: M (45)
difficulty: medium (45)
---

# A rejoined network race once never ended

`net_rejoin_ground_truth::a_killed_game_offered_its_race_takes_the_seat_back_and_finishes`
(`oag-game`, Pulse EU, circuit 01 reversed, one lap) failed once in the full
`test-data` run on `3c7b6b3066`, at 122 s. It passes in 44 to 47 s otherwise: three
times alone on the same commit, and in five earlier logged gate runs. No engine code
differs from the last green gate (`9e858c3efe`).

## Seen

- The relaunched client took the seat back and raced, then waited 20,000 drive
  ticks for `endrace=photo`: `until endrace=photo within 20000: timed out`.
- Its last state: `stage` race, `photo` none, `sim_tick` 6,075, drive tick 21,638,
  `demo` running, `humans` 0, pickup Rocket. The craft was moving at about 150 and grounded.
- The simulation ran about 6,000 ticks in the time the drive ran 21,600, so the two
  clocks parted: drive ticks were not held to real time, or the race stalled.
- The logs of the lobby, the race process and the other client went with the test's
  scratch directory.

## Open

- **Cause unread.** Not separated: the race ended and the client missed it; the
  race went on because the rejoined craft or the other one had not finished; the
  drive's clock ran ahead of a healthy race.

## Next Steps

1. Make the test print the lobby's, the race process's and the other client's last
   lines when it fails, and repeat it under load (`--stress-count 20` with three
   other games running) with `OAG_KEEP_SCRATCH=1`.
2. If the client missed the end, fix it there: a player would sit in a race that
   never ends. If only the drive's clock ran ahead, wait on the race's own ticks.
