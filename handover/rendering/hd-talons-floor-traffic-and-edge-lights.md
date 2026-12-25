---
status: re-first
titles: [hd]
updated: 2026-12-25
summary: "On Talon's Junction's glass straight ours draws the traffic below as bright lozenges, and lacks the teal edge light and the hexagon panel"
size: M (40)
difficulty: medium (30)
---

# Talon's Junction's glass straight: traffic, teal edge light, hexagon panel

RPCS3 pair at teleport `76.9,-46,148` (Time Trial).

## Open

- **Traffic** (`animating_traffic.rcsmaterial`, slots 399 to 401): program read, not wired; needs one more
  glow program code (`docs/formats/rcsmaterial.md`, "What shows through the glass floors").
- **Teal light along the outer road edges** is absent in ours. At screen box `(0,800)-(90,880)` the pixels
  ours draws there are the glass floor (slot 417, `etched_glass_tech`). Why the original's is teal there is
  not known: not the reflection term, no program read for it.
- **Hexagon panel under the left rail** (box `(440,450)-(600,478)`): `scroller_glow_v3.rcsmaterial`, slot
  86, three pictures (`scroller_glow_b_alpha`, `scroller_hex_b_alpha`, `scroller_multiply`) and a lightmap,
  parameters `0xe1d9e1e0` 3, `0xade9493a` 20, `0x87d769dc` -1. Ours shows a plain bright streak. Its program
  is not read.

## Next Steps

1. Wire the traffic program as `mesh::rcs::layered_ground` does its two.
2. Read slot 86's fragment and vertex blocks.
