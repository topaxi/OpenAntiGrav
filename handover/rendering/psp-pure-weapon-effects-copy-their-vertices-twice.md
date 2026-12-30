---
status: ready-to-wire
titles: [pure, pulse]
updated: 2026-12-30
summary: PSP, Sinucit with weapons, second 129 is at 24 pictures a second; particle vertices are copied twice, about 6 ms a picture to win.
categories: [rendering]
size: M (40)
kind: debt
---

# The PSP's particle vertices are copied twice

Deferred by decision on 2026-12-30; nothing is started.

## Open

- Second 129 of Pure's weapons race on Sinucit takes 42.0 ms a picture on the real PSP, 27.1 without
  effects (`docs/rendering/particle-fill.md`, "What the effects cost a console's processor").
  It is the slowest second left. Drawing its effects takes about 4.4 ms, for some 500 quads.
- 0.97 ms of that is copying, by the PSP model's profile of ticks 7740 to 7800:
  - `Quad::lay` and `Quad::lay_profile` (`crates/fx/src/psys/`) build a quad's vertices on the stack
    and copy them into the layer's list: 0.54 ms.
  - `Effects::draw` (`ports/psp/race/src/effects.rs`) copies that list into the GE's block: 0.43 ms.
- Expected gain: about 6 ms a picture for both, to about 36 ms. An estimate and an upper end, not
  measured: near that second one millisecond of work lengthens a picture by about six.
- What the other 9 ms or so of the effects' share are is not known.

## Next Steps

1. Split second 129 by cause once more with `psp-model` (`ports/psp`), ticks 7680 to 7800.
2. Write each vertex once into the list, without an array on the stack. The code is shared with the
   3DS; the vertices must stay the same.
3. Lay straight into the GE's block. PSP only; how many quads fit has to be known before.
4. Time each step on the real PSP: `front image=pure race=08_Sinucit`. The hash at tick 1800
   stays `4ccea6d9ee198063`.
