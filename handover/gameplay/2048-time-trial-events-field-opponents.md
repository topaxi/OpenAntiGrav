---
status: ready-to-wire
titles: [2048]
updated: 2026-12-04
summary: "2048's 13 campaign TIME TRIAL events launch as single_race with seven opponents; the original races them against the clock"
size: S (60)
difficulty: easy (60)
---

# 2048's Time Trial events field seven opponents

Found by lane `2048-grid-field` (2026-12-04) beside its own claim, not fixed.

## Open

- `oag_2048::campaign::engine_mode` maps a `GameMode_SpeedLapRace` event with laps above `0` to
  `single_race`. The 13 such events are `TIME TRIAL` on the original's card (a `BEAT M:SS` pass,
  [2048-campaign.md](../../docs/formats/2048-campaign.md)) and author no grid
  ([2048-grid-field.md](../../docs/gameplay/2048-grid-field.md)).
- `--race --event "2048 - Event 3"` on ours reports `grid: 0 of 7 AI slot(s) authored`, so seven
  drawn opponents race it. Whether the campaign launch does the same was not walked.
- That the original shows no opponents there was not watched (Metro Park's Time Trial never
  finished loading on Vita3K in an earlier lane); the card kind and the empty grid are the evidence.

## Next Steps

1. Watch one Time Trial event on the original ("2048 - Event 3-1", Queens Mall, loads), confidence for
   "no rivals".
2. Map those events to `time_trial` in `engine_mode`, with its medal law (total time) checked
   against what the speed-lap branch assumes.
