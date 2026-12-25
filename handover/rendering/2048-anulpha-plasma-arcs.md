---
status: ready-to-wire
titles: [2048]
updated: 2026-12-25
summary: "2048's Anulpha plasma arcs are read but not drawn: a scrolled tap plus a view-dependent rim, needing a shader mode of its own."
size: S (60)
difficulty: medium (55)
---

# 2048's Anulpha plasma arcs

`cf_plasma_glow2` (`dlc1.psarc`, `Anulpha_Pass`, 10 submeshes) and `cf_plasma_glow3` (8) draw no arcs: ours shows the ambient-lit
slab where the original has blue lightning crawling up the tower. State 41, additive.

## The read law

Fragment program #14 of each (`scripts/vita-usse.py disasm`, literal records; a literal's index plus 4 is its `sa` register).
`t` is `time`, `N.V` the unit normal against the unit view, both from the interpolants; `fog` is the common lerp.

| File | Taps | Added | Constants |
| --- | --- | --- | --- |
| `glow2` | `a = tex(u, 0.3 v)`, `n = a.g`; `b = tex(u + n, v + n - t)` | `b^2 + sat(4 N.V - 3) * 0.5 * (0.119, 0.369, 0.820)` | the rim equals HD's `(0.0596, 0.184, 0.410)` |
| `glow3` | the fetched `a` at the uv; `b = tex(u + n, v + 0.5 t + n)` with `n = a.g` | `b^2 + (1 - N.V) * (0.000057, 0.00169, 0.0303)` | rate 0.5 per second, positive |

Confidence: `glow2` 80 (HD's law, `docs/formats/rcsmaterial.md`, "The Anulpha tower's ribbons"), `glow3` 70 (the `.g` channel of
the first tap is inferred from the register it is read out of).

## What wiring needs

- A shader mode of its own (the rim is view dependent): ask for the number. 49-51, 53 and 54 are taken, 55 upwards belong to
  other work.
- The still part alone was tried and reverted (commits `bec4de9a06`, `0359a6fde5`): unlit, no scroll, no rim scored lap-17
  0.06701 to 0.06688, lap-67 0.06264 to 0.06293, lap-83 0.07076 to 0.07079 on the Anulpha Pass pairs, and lightning that stands
  still is not the original's look.
- Omega ships `cf_plasma_glow2` with HD's law in GCN (`rcsmaterial.md`, same section); `glow3` there is not read.
