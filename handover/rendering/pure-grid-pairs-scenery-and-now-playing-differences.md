---
status: measure
titles: [pure]
updated: 2026-11-30
summary: "Open on the Pure grid pairs: a missing banner and billboard, other screen pictures, a darker now-playing fade, a bright last row"
size: S (30)
---

# What the Pure grid pairs still show, outside the HUD's placement

Seen on the twelve `data/reference/compare-page/pure-psp/` Time Trial pairs, by eye and without a cause.

## Open

- Citta Nuova: the original draws a blue and white banner behind the centre building; ours does not.
- Sol 2: the original draws a billboard top left, behind the `CURRENT` clock; ours draws sky there.
- Sinucit: the screens above the chevrons show another picture than the original's (possibly only the animation
  phase).
- Sebenco Climb: the fading now-playing lines read light grey on the original and dark with a halo on ours.
- Vineta K: ours' row 270 is lighter than the rows around it (grey about 85 against 43 at x 100); the original's is
  not.

## Next Steps

1. For the banner and billboard, find the batches in a GE list of each state (`scripts/psp-ge-dump.py`) and check
   whether ours' draw list carries them.
2. For the now-playing fade, record the original's two text passes' alphas during the fade.
