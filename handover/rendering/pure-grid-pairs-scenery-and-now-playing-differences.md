---
status: measure
titles: [pure]
updated: 2026-12-26
summary: "Open on the Pure grid pairs: adverts seeded per load (not wired), a darker now-playing fade, a bright last row"
size: S (30)
---

# What the Pure grid pairs still show, outside the HUD's placement

Seen on the twelve `data/reference/compare-page/pure-psp/` Time Trial pairs, by eye and without a cause.

## Open

- Citta Nuova and Sol 2: the banner and the billboard show another card than the original's. Pure picks adverts with
  a generator seeded from its application clock
  ([`billboards.md`](../../docs/ghidra/functions/psp-pure-usa/billboards.md)), so no fixed order matches. Sol 2's grid
  and Citta Nuova's 33 % pair score worse than the blank screen did.
- Sinucit: the screens above the chevrons show another picture than the original's (possibly only the animation
  phase).
- Sebenco Climb: the fading now-playing lines read light grey on the original and dark with a halo on ours.
- Vineta K: ours' row 270 is lighter than the rows around it (grey about 85 against 43 at x 100); the original's is
  not.

## Next Steps

1. For card-for-card pairs: have `scripts/psp-pure-pair.py` read the seed (`0x08a8e7d0`) as it reads the world clock,
   and give ours a render flag that shuffles the pool from it. Whether a player's race should also vary from load to
   load is a separate choice.
2. For the now-playing fade, record the original's two text passes' alphas during the fade.
