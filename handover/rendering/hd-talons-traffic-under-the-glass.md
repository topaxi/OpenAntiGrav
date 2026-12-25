---
status: ready-to-wire
titles: [hd]
updated: 2026-12-25
summary: "Traffic under Talon's glass floor draws as bright lozenges: animating_traffic's program is read, not wired"
size: S (25)
difficulty: medium (25)
---

# `animating_traffic`: the cars under Talon's Junction's glass

Talon's Junction, slots 399, 400, 401 (chunks 185, 188 to 204 for 399). RPCS3 pair at teleport
`76.9,-46,148`: the original shows faint small cars, ours bright lozenges.

## Open

Fragment block `0x1630`, vertex block `0x1460` (read with `scripts/ps3-microcode.py fp-file`, block #3):

- colour = picture `0xfd669142` (`traffic_atoc.gtf`, unit 0) x `0x1ead5c60`, lit by ambient and sun;
  alpha = the picture's alpha.
- specular = sun, exponent `0x05fec07d`, weighted by `0x576c4bf3` (`trafficspec_atoc.gtf`, unit 1).
- plus `0x3bdc0403` (`traffic_emmisive_atoc.gtf`, unit 2) x `0x7611a2d8`. Ours does not bind this picture.
- the vertex block scrolls `u` by the clock at `0x549310b8`.

| slot | `0x1ead5c60` | `0x05fec07d` | `0x7611a2d8` | `0x549310b8` |
| --- | --- | --- | --- | --- |
| 399 | 0.3 | 50 | (80, 78.8, 45.5) | 0.7 |
| 400 | 1.0 | 10 | (100, 98.5, 56.9) | 0.3 |
| 401 | 0.648 | 30 | (100, 98.5, 56.9) | 0.5 |

A throwaway build with the specular off matches the original's faint cars, so the generic path's
unweighted specular is the visible fault.

## Next Steps

Wire it as `mesh::rcs::layered_ground` does its two surfaces, glow program code 60 (`specialise.rs`
keeps a 64 bit mask and bit 63 stands for every code from 62.5 up, so 62 is the last with its own bit).
