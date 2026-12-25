---
status: re-first
titles: [hd, pure]
updated: 2026-12-25
summary: "HD's sun flare law (LensFlare.cpp 0x002aee58) is unread; Pure has small unread terms and no settings row"
---

# HD's sun lens flare is not wired

Pure, 2048 and Omega draw their flare. HD does not (`Title::sun_flare` is `None`). Evidence and the
per-title census: [lens-flare.md](../../docs/rendering/lens-flare.md),
[ps4-omega-eu/lens-flare.md](../../docs/ghidra/functions/ps4-omega-eu/lens-flare.md) (the 2048/Omega
law, the likely shape to compare HD with).

## Open

- HD's `LensFlare.cpp` (`0x002aee58`) is unread, so no law is assumed. Its circuits set
  `Lighting.Use Lens Flare` on 29 of 32.
- A settings value to switch the flare off is not built.
- Pure: whether `j` and `r` are redrawn each frame (we hold `1.0` and `0.7`, flag `DAT_002883fc`,
  random source `FUN_0882f70c`), whether the depth sample is one frame old, the queue order of key
  `0x4e000000` (sort comparator `0x08936598`). DLC packs not searched.
- Split screen was checked on one capture only.
- The `shadows.md` "Pure authors no occluder" zero is in doubt: Vineta K has four `0x375`
  `Shadow_Shape` nodes, and the census there used Pulse's ids.

## Next Steps

1. Read `0x002aee58` and the rays texture; compare with the 2048/Omega law.
2. Walk `0x375` on Vineta K against Pulse's occluder payloads before trusting the zero.
