---
status: measure
titles: [pulse, 2048]
updated: 2026-12-24
summary: "Both drivers now finish a kill Eliminator at every level; left are 2048's slow score race on Cathedral and small unread terms"
---

# A parked-player Eliminator: it ends on both drivers; small terms left

Evidence: `docs/gameplay/race-modes.md`, "The chain from pad to kill, against the original"
(the table), "Who is credited with a kill", "Steering for weapon pads", "Firing on the
original's law" and "A Novice of ours fires in an Eliminator"; `docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`. Guarded by
`crates/raceplay/tests/eliminator_finish_ground_truth.rs`.

The "85 s" this thread chased for months was one early reading. Whole races logged on PPSSPP
take two to five minutes, so the target was wrong, not the mode.

## Open

- **Pad steering and the leader tether were fitted for our driver while a hit still damaged
  bystanders.** Neither acts on the original's driver now. Not re-fitted; without the tether our
  driver leaves 26 of 48 Medium races unfinished.
- **`07_Track` was slow on our driver** (median 207 s in October), starved of pickups. Not
  re-measured. `05_Track` is now 166 s at Elite over 24 seeds, near the others.
- **The Cannon's held byte is heap history.** The share wired is PPSSPP's; a real PSP is unread.
- **The Bomb and Mine `+0x4c` term and the Quake's coin flip are not ported**: both read a
  never-written word's value, which changes with the way into the race.
- **HD, 2048, Omega and Pure inherit Pulse's Cannon byte** unread.
- **2048's score Eliminator on Cathedral does not end at Novice**: none of six seeds reached 200 in
  20 minutes on our driver, four of six at Elite. Craft sit on Rockets, Missiles, Plasmas and Leech
  Beams at both levels, so the trigger is not the cause. Suspected: a field too spread out for the
  aim gates. HD's race ends.

## Next Steps

1. 2048 on Cathedral: log the distance to the craft ahead and how often `Driver::aimable` opens, at
   Novice and Elite, against HD's default circuit. If the field is spread, a stale time for the
   aimed weapons too (`ScorePaceTerms::stale_seconds`) is the first thing to try.
2. The other items are small and need a real PSP or a refit nobody has asked for.
