---
status: ready-to-wire
titles: [hd, omega]
updated: 2026-11-30
summary: "HD's and Omega's sRGB decode and CPU encodes are wired; left: the adaptation's encode and per-circuit spread"
difficulty: easy (60)
---

# The sRGB pair's leftovers

2026-11-10, `hd-contrast`. HD's scene now decodes texels and stores draws with the piecewise sRGB
curve (`docs/rendering/hd-track-tone.md`, "The texture unit's decode is the sRGB curve"). What that
lane measured and did not ship:

## Open

1. **The adaptation's encode** in `hd_bloom.wesl` `fs_reduce_first` is the `2.2` power; the bytes the
   original averages are sRGB. Swapped: Anulpha mean grey 3.79 to 4.09 with its mean bias moving
   toward zero. Read the original's adapted value (`FunkLayer + 0x25c`) beside ours' on one frame
   before choosing.
2. **Per-circuit spread that is left**: Metropia +1.9, +2.3, +1.0, Sebenco +1.8, +1.0, -0.8,
   Moa Therma -0.7, -1.1, -0.9 (stddev bias, ours minus theirs).

## Next Steps

1. Item 1: one RPCS3 pause with the PPU readback and the scene dump, then one shader line.
