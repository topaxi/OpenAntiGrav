---
status: measure
titles: [all]
updated: 2026-12-25
summary: "Anti-lag: whether wgpu-hal 30 allows a device extension is unchecked; read the acquire hoist on a real display"
---

# Input latency: measure the acquire hoist, then VK_AMD_anti_lag

Background, the RADV swapchain floor and where the call belongs:
[frame-pacing.md](../../docs/rendering/frame-pacing.md), "VK_AMD_anti_lag (not wired)".

## Open

- **The acquire hoist is not measured** (`Gpu::acquire` before the clock read,
  [engine-lifecycle.md](../../docs/architecture/engine-lifecycle.md), "Frame structure").
- **The Deck:** if gamescope offers no `Mailbox`, `smooth` falls back to `Fifo` and pays up to two
  queued frames.
- **wgpu 30 does not expose anti-lag**: it needs a device extension through wgpu-hal (unchecked
  whether a caller may add one) and a raw `ash` call. Optional and detected, AMD Vulkan only.
- No input-to-photon number exists for any mode.

## Next Steps

1. On a real display, one minute of racing with `vsync = "on"` and `RUST_LOG=info,oag_game=debug`,
   on builds of `3f4dbd06a` and `7e0081d00` or later: read the `frame timing` lines. Maintainer, ten
   minutes.
2. On the Deck, look for "this surface offers ..., so vsync smooth falls back to Fifo".
3. Check wgpu-hal 30 for a device-creation hook taking extra extensions (30 minutes), then wire the
   call behind detection, `smooth` and `on` first (about a day without a fork).
