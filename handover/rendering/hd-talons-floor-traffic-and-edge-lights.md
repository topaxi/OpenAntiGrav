---
status: re-first
titles: [hd, omega]
updated: 2026-12-25
summary: "Talon's glass straight lacks the teal edge light and the hexagon panel; a white Amphiseum panel; Omega's cloud plate"
size: M (40)
difficulty: medium (40)
---

# Talon's Junction's glass straight and The Amphiseum: what still differs

RPCS3 pairs at teleport `76.9,-46,148` (Talon's) and `262,-47,121` (The Amphiseum), Time Trial.

## Open

- **Teal light along the outer road edges** is absent in ours. At screen box `(0,800)-(90,880)` the pixels
  ours draws are the glass floor: slot 417, chunks 731, 759, 766, 801 to 803, `etched_glass_tech.rcsmaterial`,
  fragment block `0x5ef0`. Why the original's is teal there is not known.
- **Hexagon panel under the left rail** (box `(440,450)-(600,478)`): material ordinal 86,
  `scroller_glow_v3.rcsmaterial`, fragment block `0x54d0`, vertex block `0x5320`, pictures
  `scroller_glow_b_alpha`, `scroller_hex_b_alpha`, `scroller_multiply` and a lightmap, parameters
  `0xe1d9e1e0` 3, `0xade9493a` 20, `0x87d769dc` -1. No chunk of `track.rcsmodel`'s mesh table names
  ordinal 86, so the chunk is not identified. Ours shows a plain bright streak.
- **A white panel at The Amphiseum** (bottom right, box `(1540,920)-(1600,960)`): slot 125, chunks 157 to
  167 (odd), `diffuse.rcsmaterial` (`clamp3.gtf` and its lightmap), fragment block `0x25a0`. The original
  draws it grey, ours near white.
- **Omega's Talon's Junction** draws its glass floor opaque, and under it the `clouds` plate as solid white
  slabs. Its programs are not decoded.

## Next Steps

1. Read block `0x54d0` of `scroller_glow_v3` and find the chunk that draws it.
2. Read block `0x25a0` of `diffuse`.
