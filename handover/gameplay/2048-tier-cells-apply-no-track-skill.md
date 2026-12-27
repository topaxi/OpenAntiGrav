---
status: ready-to-wire
titles: [2048]
updated: 2026-12-27
summary: "A 2048 downloadable tier cell launched off the map applies no AI skill scale: nothing has read the circuit stats"
size: S (50)
difficulty: easy (55)
---

# 2048's tier cells launch without their circuit's skill curve

## Open

- `Session::resolve_campaign_ai_skill_scale` takes the records from
  `preps.campaign_stats`, which only the campaign screen's read fills
  (`show_campaign`). A 2048 map tap goes `Launch::Cell` to
  `launch_tier_cell` to `launch_campaign_cell` without opening that screen, so
  the cell's scale is `None` (read in the code 2026-12-27, not run). The files
  exist and differ by direction (`docs/gameplay/ai.md`, the campaign skill
  section).

## Next Steps

1. Confirm in a run, then read the stats for a map launch and count the cells
   whose scale moves.
