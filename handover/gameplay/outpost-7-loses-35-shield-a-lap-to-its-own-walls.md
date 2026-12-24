---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "Outpost 7 still has two corners the span 11 curvature misses; not re-measured since speed plans; 13_Track undecomposed"
---

# Outpost 7 costs this project's driver shield at corners its curvature span misses

The cause, the refuted alternatives, the span sweep and the wall law are in
[ai.md](../../docs/gameplay/ai.md#corner-speed-the-curvature-span-and-outpost-7-2026-09-06).
This concerns this project's driver (`--ai ours` or Racebox OPENANTIGRAV), not the original one.
The numbers predate the per-circuit speed plans and were not re-run since.

## Open

- **Two apexes stay understated at span 11** (indices 2,158 and 2,395). Whether a span can resolve
  them without re-breaking the field tests is unmeasured.
- **Why the wall there is short**: a sideways cast finds the left wall at line height and nothing
  within 80 units two units higher. Not chased.
- **Undecomposed wall buckets** on `07`: indices 1,900-1,949, 650-749, 2,850-2,949, 1,100-1,149.
  `13_Track`'s low end shield has never been decomposed.
- The AI corridor inverts over `07` indices 2,083-2,119 (under 1.8 units, clamped to zero in
  `spline.rs`); not a contributor, recorded so it is not chased.

## Next Steps

1. Re-run the lone-Ace `07_Track` figures on the current tree; if the two crashes remain, sweep
   the span with `ai_span_sweep.rs` and hold `test-data` green.
2. Keep `07_Track` in the circuits `race_ground_truth` expects a lone craft to get round.
