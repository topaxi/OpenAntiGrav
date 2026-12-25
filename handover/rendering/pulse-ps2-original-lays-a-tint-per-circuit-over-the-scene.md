---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "Pulse PS2: the original lifts dark pixels by a colour of the circuit's own (Talon's White 39,48,50; De Konstruct Black 35,24,15); ours does not"
size: S (45)
difficulty: medium (45)
---

# Pulse PS2: the original lays a tint per circuit over the scene

## Open

Median of original minus ours (R, G, B) over the pixels ours draws at the given level, PS2 pairs at 160x90:

| Pair | ours 0-23 | 24-63 | 64-111 | 150-219 |
| --- | --- | --- | --- | --- |
| `talons-junction-white` | +39, +48, +50 | +33, +43, +45 | +23, +34, +38 | +6, +15, +18 |
| its five lap places | 38..46, 48..57, 49..60 | 30..36, 40..44, 44..47 | 23..25, 35..40, 37..44 | scatters |
| `de-konstruct-black` | +35, +24, +15 | +29, +17, +8 | +23, +11, +2 | +7, +7, +0 |
| `basilico-black` | +7, +8, +13 | +0, +1, +6 | -10, -9, -4 | -27, -23, -20 |
| `fort-gale-black` | +8, +9, +11 | +8, +9, +11 | +4, +5, +8 | -6, -2, +1 |
| `edgewinter-white`, `arc-prime-white` | -2, +2..3, +8..9 | -5, 0, +5 | -10, -5, 0 | -26, -16, -7 |
| `vertica-white`, `outpost-7-white`, `amphiseum-black`, `gemini-dam-white`, `orcus-white`, `platinum-rush-white` | 0 | 0 | 0 to -3 | 0 to -5 |

The lift falls evenly as ours gets brighter, which is what a blend toward one colour gives (`out = in * (1 - a) + colour * a`):
Talon's fits `a` about 0.2 with a pale cyan. It does not depend on the place in the lap or on the distance, near road and far wall
alike. The HUD's own panels do not show it, so it is under the HUD. **Not read**: which draw or register does it.

## Next Steps

1. One GS dump at Talon's White (`scripts/pcsx2-drive.py`, F9; `scripts/pcsx2-gsdump.py`): is it the fog (`FOGCOL` with a
   per-vertex `F` that is not zero at the camera) or a full-screen blend after the scene and before the HUD?
2. Read that value's source: the circuit's fog node or a table. Vertica (no lift) must come out at none.
3. PSP: the same circuits' PSP pairs show no such lift; say why (the same field read otherwise, or absent).
4. Wire it as title data; the pairs above are the evidence, dark band within 5 of the original on Talon's and De Konstruct.
