---
status: blocked-hardware
titles: [all]
updated: 2026-12-25
summary: "FSR 3.1 nobody has judged in motion; read FSR3 REN and OUT on the S24 and the Deck"
---

# FSR 3.1: nobody has judged it in motion

The port and its traps: [fsr3.md](../../docs/rendering/fsr3.md) (ADR-0012; upstream pinned at
FidelityFX `v1.1.4`, `just fsr-reference`).

## Open

- **Not judged from play.** The one capture sat between bilinear and FSR 1 in sharpness and is
  nearly static (240 of 300 ticks stationary), the worst case. Also in doubt: RCAS at its default
  sharpness, accumulation in gamma (ghost trail behind a dark object is where it would show), what
  a camera cut looks like through the reset.
- **S24** (Xclipse 940) read `FSR3 REN` 3 ms and `FSR3 OUT` 7 ms before the narrow formats and the
  `f16` history; the prediction from RDNA is about 2.2 and 6.5. Its format path (`info` line `FSR
  3.1 intermediates (... formats)`, `adb logcat`) is unread.
- **Deck:** `FSR3 REN` against `OUT` and the intermediates' MiB line (93.8 against upstream's 70.2
  at 1080p/50 %) are unread.
- Nothing is compared against upstream's own output. A compute-less adapter's fall to FSR 1 cannot
  be exercised on these machines.
- Whether `fsr3` should be a default anywhere (unlike FSR 1 it is not inert at 100 % scale).
- The comment on the respawn path in `crates/raceplay/src/respawn.rs` says the camera is snapped;
  no call snaps it there. Stale comment or a real feel gap.

## Next Steps

1. S24: `[graphics] perf_overlay = dev`, UPSCALER = FSR 3, render scale 50; read both rows and the
   `info` line.
2. Play `just play --race --upscaler fsr3 --render-scale 50` with the dev overlay and watch ghosting
   behind the craft and shimmer on barrier slats. On the Deck, the same two rows.
