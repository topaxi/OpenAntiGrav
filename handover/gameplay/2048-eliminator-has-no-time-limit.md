---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-26
summary: "2048's own Eliminator events end when their authored 120 to 300 s run out; ours has no clock and ends at the elite score"
size: M (45)
difficulty: medium (60)
---

# 2048's Eliminator has no time limit

A 2048 campaign Eliminator is a score run against a clock. Ours is a race to the elite score, with no
clock and nothing on the HUD about time.

## What the original does

2048 v1.04, static, 85. Omega 1.07 has the same branches and its `SP.xml` authors the same values.

- **The field.** `GameMode_EliminatorRace` registers `m_timeLimit` at `+0x414` (`0x812bee08`). The mode's
  start (`0x812bf3f0`) copies it to the running clock at `+0x418`; the mode's tick (`0x812be77c`) counts
  that down and holds it at 0.
- **The end.** The tick ends the race when a limit is authored and the clock is at 0. It marks every
  craft finished and writes the result.
- **The score does not end it.** An event with a score objective and `m_bSoloScoring` runs in win kind 4,
  whose arm of the tick only changes the HUD's target mark (pass value `+0x1b4`, elite value `+0x1cc`).
  All 15 single-player events are in that kind.
- **The other end.** The tick also ends the race when `FUN_811bb4c6` returns 2 for the player's craft.
  What that state means is unread.
- **The grade.** Pass or elite is judged on the score afterwards (`0x812bf0e4`, case 2).
- **Omega.** Field at `+0x528`, clock at `+0x52c`, start `0x015dd826`, end test `0x015dc359`, win kind at
  `0x015de3b9` (solo flag times 4).

| Limit | Events |
| --- | --- |
| 120 s | 2049 6-2; 2050 3-2, 6-3 |
| 150 s | Auricom P Ship Challenge |
| 180 s | 2048 4-2, 5-1, 5-2, 6; 2049 2-1, 3-1, 3-3, 7; 2050 3, 8 |
| 300 s | Qirex P Ship Challenge |

The 11 multiplayer events leave it empty.

## What ours does

`oag_tables::mjolnir::campaign` names `M_TIMELIMIT` in a comment only; nothing reads it.
`oag_2048::campaign::race_terms` sends the elite value as `score_target`, and the race ends on it
(marked chosen in `docs/formats/2048-campaign.md`, "The objective law").

## Open

- Read `M_TIMELIMIT` and carry it into the race beside `score_target`, in the rules hash and replays.
- With a limit, end on the clock and stop ending on the score; `evaluate_tier` already grades the score.
- Show the clock: the score-over HUD hides `TimeLimitParent` today (`crates/hud/src/score_over.rs`).
- Decide what a Racebox and a network Eliminator do: neither has an authored limit.

## Next Steps

1. Confirm on a running 2048 that Event 4-2 ends at 180 s and plays on past its elite score.
2. Read `FUN_811bb4c6`'s state 2, so the second way to end is known before wiring.
3. Wire the first two open items red first, then replace the "end test is unread" text in
   `docs/formats/2048-campaign.md`.
