---
status: blocked-maintainer
titles: [pulse]
updated: 2026-12-24
summary: "On the original's driver the Eliminator now matches the original; our own driver never finishes one at Novice"
---

# A parked-player Eliminator: the original's driver matches, ours stalls at Novice

Evidence: `docs/gameplay/race-modes.md`, "The chain from pad to kill, against the original"
(the table), "Who is credited with a kill", "Steering for weapon pads" and "Firing on the
original's law"; `docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`. Guarded by
`crates/raceplay/tests/eliminator_finish_ground_truth.rs`.

The "85 s" this thread chased for months was one early reading. Whole races logged on PPSSPP
take two to five minutes, so the target was wrong, not the mode.

## Open

- **This project's own driver finishes no Eliminator at Novice** (0 of 48 seeds in six
  minutes). `oag_ai::Difficulty::aggression` is zero there, so its Mines, Bombs and Cannon are
  never spent, the slot stays full and no craft takes another pad. The original's driver had
  the same fault on Easy and is fixed (46 of 48 seeds finish). **Decision needed**: may a
  Novice pilot of ours spend those three in an Eliminator? A player who starts that mode on the
  lowest difficulty and does not score five alone waits for nothing today.
- **Pad steering and the leader tether were fitted for our driver while a hit still damaged
  bystanders.** Neither acts on the original's driver now. Not re-fitted; without the tether our
  driver leaves 26 of 48 Medium races unfinished.
- **`05_Track` and `07_Track` are slow on our driver** (medians 216 s and 207 s in October):
  the field is starved of pickups. Not re-measured.
- **The Cannon's held byte is heap history.** The share wired is PPSSPP's; a real PSP is unread.
- **The Bomb and Mine `+0x4c` term and the Quake's coin flip are not ported**: both read a
  never-written word's value, which changes with the way into the race.
- **HD, 2048, Omega and Pure inherit Pulse's Cannon byte** unread.

## Next Steps

1. Take the Novice decision above. If yes, the smallest change is a floor on the trigger span
   for those three in `Mode::Eliminator`, with
   `eliminator_finish_ground_truth::an_easy_eliminator_on_the_original_driver_finishes_without_the_leader_lift`
   as the pattern for its test.
2. Sweep `ai_head_to_head_board::eliminator_ours` with `OAG_ELIM_DIFFICULTY=novice`, and read
   the logs with `scripts/eliminator-chain.py`.
