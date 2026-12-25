---
status: blocked-hardware
titles: [pulse, pure, omega]
updated: 2026-12-25
summary: "Size-gated prepass for Pulse and Pure, per-view gate for Omega, and the Deck's before-after run at 4K"
---

# 4K/8K cost: two prepass gates and the Deck runs are left

Evidence and numbers: [high-resolution-cost.md](../../docs/rendering/high-resolution-cost.md).

## Open

- **Size-gated prepass for Pulse and Pure.** Forced on, Pulse's race pass falls 24% at 4K and its 8K
  pipelined frame 3.4 to 2.6 ms; at 1080p it is a wash. Needs a gate (view area or GPU-bound) and a
  picture comparison; the PSP fragment shader is not HD's.
- **Per-view gate for Omega's prepass:** a four-view 640x400 split costs +20% (about 0.35 ms, CPU).
  Unmeasured on a GPU-bound adapter.
- **Blur gather (5.6 ms at 8K) and FSR 3 render-extent dispatches (7.1 ms)** are the biggest opt-in
  costs; `motion_blur_resolution = half` is the existing lever.
- **No windowed 4K or 8K surface measured** (this host's RADV cannot present on Xvfb).
- **Steam Deck:** Omega prepass before/after, the resolve at a steady 1,600 MHz, GPU memory, a
  windowed run on a real 4K display, and Omega, Pure and 2048 at scale 67.

## Next Steps

1. Run the Deck's Omega whole race (`bench-render.py run omega --size 3840x2160`) with a binary from
   before the Omega prepass commit, for the before (the after is in the doc).
2. If Pulse/Pure's prepass is wanted, gate it on view pixels and compare 12 stills byte for byte.
