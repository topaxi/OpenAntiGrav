---
status: measure
titles: [pure]
updated: 2026-11-30
summary: "Pure's laws are on; open: residual Novice gap, a live inertia-frame capture, unseparated laws, other classes"
size: S (40)
difficulty: medium (35)
---

# Pure's measured craft laws: what still waits for our AI

2026-10-20. Lane `pure-physics` diffed Pure's craft update against Pulse's and measured each
difference live in PPSSPP ([pure-physics.md](../../docs/physics/pure-physics.md); the addresses
are in [psp-pure-usa/craft-physics.md](../../docs/ghidra/functions/psp-pure-usa/craft-physics.md)).
Lane `pure-laws-on` then judged each law against a noise distribution of our AI's gates.

**On:** the speed pair (no engine doubling, grounded drag `-0.0025`), the launch boost, the
sideshift `200`, and the pitch (`0.1`/`0.4`, damping `1.5`, `0.6` on the grid). The page's "What
is on and what is held" section has the method, the verdict table and the tip's per-lap and
end-of-run shields.

## Open

- **Novice's residual gap** with the no-mistakes-into-tight-corners rule on both sides: walls median
  `520 -> 598` (p `0.067`) and a `+1.1` s Novice lap (p `0.019`)
  ([ai.md](../../docs/gameplay/ai.md#mistakes-are-never-into-a-tight-corner-2026-11-03-pure-ai-measured-laws)).
- **The inertia frame is world-axis at 85**, read off Pure's own `Body_Integrate`
  ([pure-physics.md](../../docs/physics/pure-physics.md#the-inertia-frame-is-pulses-world-axes-2026-10-21-deviations-to-original)).
  A Pure capture with the up axis well off world Y (a banked corner or a ramp) would make it a
  measurement.
- **Not separated live:** the brakes, lateral grip, weathervane and speed-pad functions (Pulse's
  laws, by reading). The EU pressing was not compared.
- **Classes beyond Vector and Venom were not run.** Both available profiles are rookie saves.

## Next Steps

1. Judge any later driver change on Pure with the bar in
   [pure-physics.md](../../docs/physics/pure-physics.md#the-noise-bar) (the scratch `OAG_X_EPS`
   knob, one `it_m_o` binary copied per state and run directly, about 20 s a sample). Keep it
   only when no metric regresses at `P < 0.01` against the law-on base.
2. To measure another class: unlock it in a profile and rerun `scripts/psp-pure-force-capture.py`.
   30 minutes once unlocked.
