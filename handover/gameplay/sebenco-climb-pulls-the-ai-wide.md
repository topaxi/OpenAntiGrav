---
status: measure
titles: [all]
updated: 2026-12-11
summary: "Sebenco Climb: the hull yaw feed-forward fixes Pulse handling but is parked on branch ai-planar-steering by 06_Track PHANTOM's plan floor at a drop"
size: M (55)
difficulty: medium (50)
---

# Sebenco Climb pulls the AI wide on the climb

Lane `pure-ai-slow-circuits`, 2026-12-10. Manor Top's half of the report is
fixed (`docs/gameplay/ai.md`, "A gap is approached at the plan's pace"); this
is the other half. Evidence: `docs/gameplay/ai.md`, "Sebenco Climb is slow for
another reason: the climb pulls the craft wide".

## Open

- The steering feed-forward puts Sebenco Climb (Pulse handling) in band, but
  it is parked on branch `ai-planar-steering`. With it, `06_Track` PHANTOM's
  adapted plan floors the run-up to the drop at sample 1200, and
  `ai_clean_lap_gate::track_06_phantom` fails. Gating it on ground contact
  does not close that (`docs/gameplay/ai.md`, "Parked: `06_Track` PHANTOM's
  hull plan floors the run-up to a drop").
- With the feed-forward, two disc fixtures also need new witnesses: the
  `05_Track` pit fall in `arena_beneath_ground_truth`, and the seat 1 tag in
  `split_screen_ground_truth`.
- Pure handling's slow section on Sebenco (300-335) is a different cause,
  unlocated: the craft runs 21-31 units right of the line at 31-47 u/s.
- Blue Ridge under Pulse handling, FLASH Elite: not looked into.
- Karbonis under Pure handling, VENOM Elite: not looked into.
- 2048 keeps a 0.03-0.09 rate shortfall under the feed-forward, from saturated
  turns; not looked into.
- The feed-forward's null-perturbation matrix has no Omega Novice cells.

## Next Steps

1. Read PHANTOM's adaptation on `06_Track` around the takeoff at about sample
   1195: the feed-forward's command on the approach and why landing at 1230
   touches the wall. Then re-run the gate and the matrix rows.
2. Locate Pure handling's 300-335 loss on Sebenco with
   `crates/game/tests/ai_speed_plan_sweep.rs` (`OAG_SWEEP_PROFILE`,
   `OAG_SWEEP_TRACE`), judged on the null-perturbation floor.
3. Blue Ridge and Karbonis: profile against the class band the same way.
