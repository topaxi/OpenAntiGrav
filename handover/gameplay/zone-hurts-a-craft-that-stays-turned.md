---
status: re-first
titles: [pulse, pure, hd]
updated: 2026-12-24
summary: "In Zone a craft facing back for more than 5 s loses 15 shield a second on Pulse, Pure and HD; ours does nothing"
---

# Zone hurts a craft that stays turned

Read in `PlayerStatus_Update` on three titles, not ported:
[wrong-way.md](../../docs/gameplay/wrong-way.md), "Not ported".

## Open

- Pulse `0x0883b3b8` and Pure `0x0892195c`: `5.0` s and `dt * 15.0`. HD `0x000cb928` has the same
  block for modes 6, 13, 14 and 21; its two numbers are TOC loads not resolved.
- 2048's and Omega's status updates are not read for it.

## Next Steps

1. Resolve HD's two floats and read 2048's `Player_UpdateHudData` (`0x811b2674`).
2. A counter in the simulation (hashed), damage through the ship's ordinary damage path, per-title
   data, and a test on the 5 s and the 15 a second.
