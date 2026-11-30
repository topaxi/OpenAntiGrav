---
status: measure
titles: [hd, 2048, omega]
updated: 2026-11-30
summary: "Open: 2048/Omega score Eliminators run longer on HD's inherited roster and terms; their own draws are unread; HD's weapons screen is unbuilt"
size: S (40)
difficulty: medium (45)
---

# HD's pickup draw still differs from ours beyond the roster

Evidence: [pickup-draw.md](../../docs/ghidra/functions/ps3-hdfury-eu/pickup-draw.md). 2048 and
Omega draw HD's roster with HD's score pace terms by lineage.

## Open

- **2048's and Omega's score Eliminators got longer with HD's roster, and HD's terms do not win it
  back** (2048 Novice median 501 to 673 s, Elite 525 to 967 s; Omega Novice 536 to 744 s, Elite 826
  to the 1,000 s cap). Omega already ran longer than HD on Vineta K before the change, why unread.
  Figures and shields:
  [race-modes.md](../../docs/gameplay/race-modes.md#2048-and-omega-take-hds-roster-and-terms-by-lineage-2026-11-30).
- **2048's and Omega's own draw and mask are unread**: the roster, the person's pass-on, the AI's
  repeat rule and the exclusions on both are inherited from HD.
- **HD's Cannon limit of 2 on a 2048 event is inherited and unmeasured on 2048** (2050 Event 5,
  `Cannons Only`). Where the exclusions would leave an event's set with no weapon, ours lifts them
  (chosen). Grants per craft-minute there: 1.33 before the roster, 0.20 with the exclusions as
  inherited, 1.33 with the lift.
- **HD's weapons screen toggles bits 0 to 10** for a custom or online race, with an "at least 4"
  line. This project has no such screen.
- `0x000168b0` copies the masks from an imported record whose source is unread.

## Next Steps

1. Decide whether 2048 and Omega get pace terms of their own (chosen), and if so sweep them with
   `sweep_race_length`: a sweep of 72 seeds takes under a minute. Neither has a measured race length
   to tune toward, and Elite's 20 s hold (`HARD_HOLD_SECONDS`) is shared with HD, so Elite does not
   move with `ScorePaceTerms`.
2. Read 2048's or Omega's draw (static, half a day).
