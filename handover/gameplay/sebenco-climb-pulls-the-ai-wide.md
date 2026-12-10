---
status: blocked-maintainer
titles: [all]
updated: 2026-12-10
summary: "Sebenco Climb, Pulse handling: Elite laps 1.12-1.21 of reference; pursuit divides by the 3D aim distance, so a climbing bend under-turns"
size: M (55)
difficulty: medium (50)
---

# Sebenco Climb pulls the AI wide on the climb

Lane `pure-ai-slow-circuits`, 2026-12-10. Manor Top's half of the report is
fixed (`docs/gameplay/ai.md`, "A gap is approached at the plan's pace"); this
is the other half. Evidence: `docs/gameplay/ai.md`, "Sebenco Climb is slow for
another reason: the climb pulls the craft wide".

## Open

- Under Pulse handling, Elite on Sebenco Climb laps at 1.12-1.21 of the
  reference (class median 1.05-1.09). The craft runs 6-7 units right of the
  line over samples 1040-1110, the learner meets walls there at any speed and
  the adapted hull plan lowers its ceilings until the craft crawls (6.7 u/s at
  1107).
- The steering is not saturated. The aim vector is 14-31 % vertical, and the
  pure-pursuit curvature divides by the 3D distance. Dividing by the in-plane
  distance fixed Sebenco (48.6 to 44.8 s lone VENOM) but moved other circuits
  both ways (07_Track 49.3 to 51.7 s, Chenghou +5 %): the gains were tuned
  against the 3D distance.
- Pure handling's slow section on Sebenco (300-335, 21-31 units right of the
  line, aim under 10 % vertical) is a different cause, unlocated.
- Blue Ridge under Pulse handling, FLASH Elite, 1.21-1.23: not looked into.
- Karbonis under Pure handling, VENOM Elite, 1.22-1.24: not looked into.

## Next Steps

1. Decide: a controller lane (in-plane pursuit distance plus a gain audit
   across every title, judged on the full sweep and the lone Pulse board), or
   a local law for climbs.
2. Before/after with `crates/game/tests/ai_speed_plan_sweep.rs`
   (`OAG_SWEEP_TITLE=pure OAG_SWEEP_EVERY=1 OAG_SWEEP_CRAFT=pulse`, seeds 0-3)
   and the Pulse sweep; the trace window `OAG_SWEEP_TRACE=1000,1120` with the
   `LAT` lines shows the drift.
