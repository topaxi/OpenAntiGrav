---
status: re-first
titles: [pulse]
updated: 2026-11-30
summary: "Reset distance trigger (0x08841cec) and the shield charge are ported; 05_Track autopilot grinds a wall at samples 1605-1675"
---

# The original resets a craft airborne for four seconds, and ours now does

2026-09-29. What is left after the sunk-craft port landed (branch
`sunk-craft-2`). The full write-up, with every number:
[docs/gameplay/leaving-the-track.md](../../docs/gameplay/leaving-the-track.md);
the reset state's reading:
[shield.md](../../docs/ghidra/functions/psp-pulse-usa/shield.md#state-3-is-the-reset-and-four-things-enter-it-2026-09-29).

**Landed**: the original's three sunk-craft mechanisms together (floor hull
contacts, `Collision_AddContact`'s projection gate, `Body_StepWorld`'s pass 1);
its **airborne reset** (four seconds with no hover probe touching,
`FUN_088418e0` at `0x08841d30`, watched firing in PPSSPP on `01_Track`), which is
the original's rescue for a craft on its back or flank and what stops the floor
contacts softlocking a player; and, chosen not measured (maintainer decision),
an AI that does not brake for a bend over a gap, so it flies `01_Track`'s lip
the way the original's field does (21 of 21 crossings at 69-111 u/s, logged
live). Same-pose trials at the lip match the original to the tick (reset at 371
against 372). Survey: 589 rescue events to 9.

**How the original was reached**: every circuit is selectable with the
dev-unlock byte (`*(u32 *)0x08b31774 + 0x45f = 1`), recipe in
[ppsspp-debugger.md](../../docs/reverse-engineering/ppsspp-debugger.md#every-circuit-not-three-the-dev-unlock-byte-2026-09-29).
Basilico Black is `01_Track`.

## Open

- **The Eliminator's state-8 return** reads the same crumb ring as the reset and is not ported to it
  ([reset-relocation.md](../../docs/ghidra/functions/psp-pulse-usa/reset-relocation.md)).
- **The distance trigger's locate** is windowed from the previous record in the original, global nearest
  here. `Beneath` and `Stalled` stay invented. The fourth trigger (`0x0884239c`,
  `FUN_0883191c(..) == 2`) is not read.
- **`05_Track` samples ~1605-1675**: the player's autopilot at every tier grinds a wall at 1-3 u/s until
  its shield runs out (lap 1 after 6,000 ticks; Novice and Skilled eliminated there). Opponents are
  freed by the invented `Stalled` dwell. Not a lip, not airborne, so the airborne reset does not fire.
- **Wall contact rose** with the port on `13_Track` (RAPIER 515 to 1,453 contact ticks) and `07_Track`
  (VENOM clean-lap board shield per lap 19.9 to 22.7-25.9); `13_Track` PHANTOM no longer records a clean
  lap before it dies. Attributed only as far as "the hull port alone does the 13 PHANTOM one".
- **`06_Track`'s join at 1196-1200** (upper floor ending, 24-unit drop, no `Reset`) was not measured in
  the original.

## Next Steps

1. Log a Vertica Single Race through the join at 1196 with the dev-unlock byte
   ([ppsspp-debugger.md](../../docs/reverse-engineering/ppsspp-debugger.md#every-circuit-not-three-the-dev-unlock-byte-2026-09-29)).
2. Compare the original's `01_Track` grid at tick 0 against `grid_poses` (a fresh Single Race log; the
   left-side grid capture `grid.md` says does not exist).
