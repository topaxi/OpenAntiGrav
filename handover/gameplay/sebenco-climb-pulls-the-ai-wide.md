---
status: measure
titles: [all]
updated: 2026-12-11
summary: "Sebenco Climb: Pulse handling fixed by the steering feed-forward; Pure handling's slow section 300-335, Blue Ridge and Karbonis remain"
size: M (55)
difficulty: medium (50)
---

# Sebenco Climb pulls the AI wide on the climb

Lane `pure-ai-slow-circuits`, 2026-12-10. Manor Top's half of the report is
fixed (`docs/gameplay/ai.md`, "A gap is approached at the plan's pace"); this
is the other half. Evidence: `docs/gameplay/ai.md`, "Sebenco Climb is slow for
another reason: the climb pulls the craft wide".

## Open

- Under Pulse handling Sebenco Climb is in band since the steering feed-forward
  (`docs/gameplay/ai.md`, "The steering feeds the wanted rate forward through
  the hull's steady yaw").
- Pure handling's slow section on Sebenco (300-335) is a different cause,
  unlocated: the craft runs 21-31 units right of the line at 31-47 u/s.
- Blue Ridge under Pulse handling, FLASH Elite: not looked into.
- Karbonis under Pure handling, VENOM Elite: not looked into.
- 2048 keeps a 0.03-0.09 rate shortfall under the feed-forward, from saturated
  turns; not looked into.
- The feed-forward's null-perturbation matrix has no Omega Novice cells.

## Next Steps

1. Locate Pure handling's 300-335 loss on Sebenco with
   `crates/game/tests/ai_speed_plan_sweep.rs` (`OAG_SWEEP_PROFILE`,
   `OAG_SWEEP_TRACE`), judged on the null-perturbation floor.
2. Blue Ridge and Karbonis: profile against the class band the same way.
