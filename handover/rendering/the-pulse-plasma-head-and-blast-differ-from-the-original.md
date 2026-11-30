---
status: measure
titles: [pulse]
updated: 2026-11-30
summary: "Plasma head and release point match; left: blast onset re-score and fits, head residuals, flight gates, Pure, a craft-hit capture"
---

# The Pulse Plasma head and blast differ from the original's

2026-10-30 (`pulse-plasma-fidelity`, measure lane). Matched pairs on Talon's Junction, Time
Trial, Venom, Assegai, fire at GO + 120 (speed 106.2), original on PPSSPP software, ours at tick
`391 + k`, a no-fire control each side, three original restarts. The ranked table, method and
numbers are in `docs/ghidra/functions/psp-pulse-usa/plasma.md`, "2026-10-30: the Plasma matched
against the original". Pairs: `data/reference/pulse-plasma-pairs/`. Scoring tool:
`scripts/weapon-pair-score.py`. The craft trajectory matches to about 3 units through fire+180,
so these are effect gaps, not scene gaps.

## Open

The laws and what is wired are in `docs/ghidra/functions/psp-pulse-usa/plasma.md` (draw lists,
per-frame laws, confidence scores, replay evidence).

1. **Blast**:
   - re-score the onset (shots k76-92, 4.02 M against 3.69 M): the early detonation that skewed it is
     fixed, so the score can run now;
   - the ease targets (135.3, 112.75, 320) and the 0.025 model unit are fitted (conf 70-75), and the
     halo's end (0.65 s) is chosen inside 0.55-0.717;
   - the frame is the nearest spline sample's, inferred from `PlasmaBlast_Construct`'s track fit;
   - the tint multiplies vertex colour where the original's lit pass ignores it.
2. **Head**:
   - the draw-time severity read is inferred from the extents, not probed on
     `ParticleSystem_DrawParticle` (conf 70);
   - box luminance overshoots at k36 and k44 (4 and 2 after the node placement);
   - a 1.3-unit pre-release arc gap at k56 (single random draws).
3. **Flight**: what gates the first three updates (the Rocket shows it too), the speed ramp's age
   being one update behind, and the Missile and Shuriken ride height.
4. **The release**: the 3.1-unit craft-start lead at the release frame (a standing-start difference
   under the matched script, not this weapon's law).
5. **Other titles**: Pure's `Plasma_Init` is unread, so Pure keeps the old arcs; Pure's candidate
   muzzle locator (class `0x394`, `(0, 0, 6.068)` on Assegai's v4 hull) is unconfirmed (no name
   table), so Pure's bolt keeps the hold point. HD's hulls author no locator; 2048's and Omega's are
   `.rcsmodel` hulls with no locator reader. PS2 authors the same locator (ported), and its head and
   blast have no pair yet (`scripts/pcsx2-pulse-pair.py`).
6. **Craft hit**: the second blast is wired and still uncaptured on the original (needs a craft ahead
   on the bolt line).

## Next Steps

- Re-run `scripts/weapon-pair-score.py` over k76-92.
- A compare render wanting a clean HUD needs a one-shot grant rather than `--give`'s top-up: `--give
  plasma` refills the slot every tick, so ours draws the pickup hexagon through k20-k76 and the pair
  says nothing about the Plasma's own icon. Whether a natural press clears the held id on the press
  frame or the release is unread (`pickup-colour.md`).
