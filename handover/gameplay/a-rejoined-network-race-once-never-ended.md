---
status: measure
titles: [all]
updated: 2026-12-16
summary: "a rejoined client once left its race for the menus; three ways it could are closed, which one it was is unread"
size: S (60)
difficulty: easy (60)
---

# A rejoined network race once never ended

`net_rejoin_ground_truth::a_killed_game_offered_its_race_takes_the_seat_back_and_finishes`
failed once in the full `test-data` run on `3c7b6b3066`. The red state was an attract demo
(`demo` running, `humans` 0, circuit 13), so the relaunched client had left the network race
short of the finish. Three ways that could happen are fixed and tested:
[`docs/networking/server-roadmap.md`](../../docs/networking/server-roadmap.md), "A seat taken
back".

## Open

- **Which of the three it was, or whether it was another, is unread**: the log line with the
  reason was not kept.

## Next Steps

1. Nothing until the test goes red again. It now fails at once on "the network race ended
   before the finish: REASON" and prints every process's lines; start from that reason.
