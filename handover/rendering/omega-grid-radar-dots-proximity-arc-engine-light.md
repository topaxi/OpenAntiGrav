---
status: re-first
titles: [omega, 2048]
updated: 2026-12-11
summary: "Grid craft box leftovers: Omega HD-mode proximity arc (gate undecoded); radar dots wired, unchecked against an opponent-behind capture"
difficulty: medium (50)
categories: [frontend]
---

# Omega grid craft box: radar dots, the HD-mode proximity arc, the engine light

2026-11-16, lane `grid-ring-glow`. The white ring on the 2048-mode grid is the HUD radar and is drawn
(`docs/ghidra/functions/ps4-omega-eu/hud-radar.md`). Two things in the same box stay open; the engine light moved to its own thread.

## Open

- ~~Radar dots (`RadarDot0`-`7`).~~ Wired 2026-11-19 on Omega and 2048 by `oag_hud::radar`
  (law and 2048's `FUN_81194cfa` check on the evidence page, "The dots"). Still open: no capture of
  the original with an opponent behind the player, so the sign of `x` (right of the player draws
  left of the origin) is read, not seen; and a craft's state word (`!= 1` hides its dot) is not
  mapped, so a wrecked or finished craft still draws its dot.
- **Omega HD-mode proximity arc.** Wired 2026-12-11 with HD's law (inherited from HD:
  `docs/ghidra/functions/ps3-hdfury-eu/hud-readouts.md`, "The proximity indicator"). Still open: Omega's own
  update (`FUN_0126b030`, `0x01278fb6`, `0x012792cb`) gates the group under a state test on
  `DAT_01a78e98[0x3364]` and `+0x17861` that is not decoded, and its `Prox0`-`4` law is not read on the
  Omega executable.

## Next Steps

1. Radar dots: capture a 2048 or Omega frame with an opponent behind (Vita3K) to check the sign of
   `x`, and read the state word the loop tests (`ship+0x6a10 == 1`) to hide wrecked craft.
2. HD-mode arc: decode the group's state test in `FUN_0126b030` and check the lit law against it.
