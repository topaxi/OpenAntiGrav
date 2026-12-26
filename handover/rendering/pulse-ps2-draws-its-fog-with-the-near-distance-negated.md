---
status: re-first
titles: [pulse]
updated: 2026-12-25
summary: "The haze on Pulse PS2's Talon's and De Konstruct is its own fog with the near distance's sign flipped; ours follows the disc and stays as it is"
size: S (75)
difficulty: medium (60)
---

# Pulse PS2 draws its fog with the near distance negated

## Open

The PS2 original's picture has a lifted, coloured floor on some circuits (Talon's Junction White: nothing in the scene is
darker than 39,48,50). It is the circuit's own linear fog, not a tint and not a screen pass. **Measured, confidence 90:**

- The disc's `fogCube` is the same on PS2 and PSP. Talon's White: colour 197,243,255, near 450, far 1850.
- A GS dump of its grid (`talons-grid.gs`, PCSX2 2.9.39) sets `FOGCOL` 196,243,255, and the vertices' fog coefficient over
  their distance `z` runs 42 at 1480, 111 at 860 and about 205 at the eye. That is `255 * (far - z) / (far + near)`: the
  ramp of a near distance of **-450**. The authored ramp, `255 * (far - z) / (far - near)`, is unfogged up to 450.
- So the floor at the eye is `colour * near / (far + near)`. Predicted against the darkest value of six frames each:
  Talon's White 39,48,50 / 39,48,50; Arc Prime White 1,5,8 / 0,5,8; Tech de Ra White 4,3,3 / 4,2,3; Moa Therma White
  4,3,4 / 4,4,4. It is strong only where near is large against far. `BGCOLOR` is 0 and no full-screen draw adds a colour.

**Not proven:** that the sign is the game's own and not the emulator's arithmetic. The GS only applies the coefficients it
is sent, so the renderer is not the cause; the EE or VU1 code that computes them has not been read, and no
frame of a real PS2 was compared.

**Ours is not changed:** it draws the fog the disc authors, as the PSP original does.

## Next Steps

1. Read where `SCES_547.48` hands near and far to the VU1 fog constants (the PSP's `Fog_Apply` is
   `0x0891ea14`), and replay one state with PCSX2's VU1 and EE interpreters: same coefficients or not.
2. Write the result into `docs/ghidra/functions/psp-pulse-usa/fog.md` and note it on the comparison page's PS2 pairs, then close.
