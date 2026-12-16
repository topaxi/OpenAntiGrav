---
status: re-first
titles: [pulse, pure]
updated: 2026-12-16
summary: "Pulse's Missile runs a fifth glance, a wall blast and no laid charges, which its executable does not; PS2 and Pure inherit it"
---

# Missile endings: Pulse and Pure

## Open

- Pulse allows a fifth glance (the original tests the count after raising it), blasts on the last wall (the original's
  teardown calls neither damage nor push) and flies past Mines and Bombs (`0x08869bd0` ends it on them). PS2 and
  Pure inherit all three; Pure's `Missile_Update` is unread.
- What a charge's own teardown spends when a Missile sets it off (2048 flag `0x80`) is inherited from the Rocket's sweep.

Evidence: [missile-endings.md](../../docs/ghidra/functions/vita-2048-eu-v104/missile-endings.md).

## Next Steps

1. Confirm the fourth glance live on PPSSPP (watch `round+0x6c` through a corner), then give Pulse glances 4, the wall
   `GlanceCue` and `laid_charges` true: `MissileEndings::HD` with a life of 3.0.
2. Read Pure's `Missile_Update` and its pool's update for the same three, and change Pure only on what they show.
