---
status: measure
titles: [pulse]
updated: 2026-09-25
summary: "Weapon slowdown is ported from static reads; capture craft+0x2e0 in PPSSPP through a real hit and compare"
---

# Weapon slowdown: the runtime check and the loose ends

The slowdown law is ported (`oag_weapons::slowdown`, `oag_physics::slowdown`) from static reads at
88-92, on [engine.md](../../docs/ghidra/functions/psp-pulse-usa/engine.md), "The slowdown
mechanic, recovered end to end". Nothing has been watched in PPSSPP with a craft taking a hit.

## Open

- **No runtime capture.** `scripts/psp-trace.py` already carries `craft+0x2e0` as `timer_2e0`.
  `weapon_slowdown_ground_truth` only asserts that the port agrees with itself.
- **The `4.0` clamp on the hover-target subtraction** is unreachable on the shipped disc (ported
  as `hover::SLOWDOWN_ADJUST_MAX`); why it exists is not determined. The subtraction takes
  seconds off a height with no conversion; ported as written.
- **`entity+0x138`** (set with every credit to the pending slot `+0x130`) is unnamed, and **five
  of the nine writers** of `+0x130` are unidentified. A HUD or kill-attribution feature would
  need them. The Mine/Bomb blast writer is inherited from
  [mine.md](../../docs/ghidra/functions/psp-pulse-usa/mine.md), a read of a different table.
- **The `0x0885bff0` contradiction**: mine.md reads it as one entry per weapon type, `Ship_Damage`
  indexes it with an attacker index (engine.md, contact-response.md: "keyed by craft"?).
  `Weapon_PostBlastImpulse`'s stats identification, so the Mine's whole blast, rests on it.
- **The PS2 build's table is unread** (the parser is only fed PSP data).

## Next Steps

1. Capture `timer_2e0` through a real hit: the decay per craft update, and saturation on a second
   hit inside the window (a Plasma's `slowdown_time` equals the global cap).
2. Settle the `0x0885bff0` contradiction.
