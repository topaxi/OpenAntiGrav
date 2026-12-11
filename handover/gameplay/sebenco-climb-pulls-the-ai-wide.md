---
status: ready-to-wire
titles: [all]
updated: 2026-12-11
summary: "Sebenco Climb, Pulse handling: Elite 1.09-1.12 of reference; the rate loop's standing 11-14 % shortfall; a hull yaw feed-forward is the candidate"
size: M (55)
difficulty: medium (50)
---

# Sebenco Climb pulls the AI wide on the climb

Lane `pure-ai-slow-circuits`, 2026-12-10. Manor Top's half of the report is
fixed (`docs/gameplay/ai.md`, "A gap is approached at the plan's pace"); this
is the other half. Evidence: `docs/gameplay/ai.md`, "Sebenco Climb is slow for
another reason: the climb pulls the craft wide".

## Open

- Under Pulse handling, Elite on Sebenco Climb laps above the class band.
  Over samples 1000-1090 the craft holds a steady 6-7 units right of the line.
  The cause is the proportional rate loop's standing shortfall (11-14 % on
  every held turn, every circuit), not the 3D aim distance: the 3D distance is
  the law and no gain compensates for it (`docs/gameplay/ai.md`, "The 3D
  distance is the law, and the rate loop's standing error is the cause").
- The planar distance is not wired: it is a gain boost that moves Chenghou
  Project +3-5 % and Pulse 06_Track +1-2.5 % beyond the null-perturbation floor.
- Pure handling's slow section on Sebenco (300-335) is a different cause,
  unlocated.
- Blue Ridge under Pulse handling, FLASH Elite: not looked into.
- Karbonis under Pure handling, VENOM Elite: not looked into.

## Next Steps

1. Lane `ai-planar-steering`: a steering feed-forward from the hull's measured
   steady yaw at full lock (`pace::hull_yaw_ceiling`), judged on the
   null-perturbation matrix and the lone Pulse board.
2. Before/after with `crates/game/tests/ai_speed_plan_sweep.rs`, base and
   change each under six null perturbations of the steering curvature.
