---
status: measure
titles: [pulse]
updated: 2026-10-13
summary: "Does the original's relaunched craft clear 05_Track's first jump and at what lip speed; air acceleration 5-8 percent off"
---

# A relaunched craft cannot clear 05_Track's first jump

The reset relocation is ported and matches the original on `13_Track`
([ai.md](../../docs/gameplay/ai.md#after-a-reset-the-relaunch-falls-short-2026-10-13), which holds
the re-baselined rows: the port stays, decided 2026-10-13). On `05_Track` a reset sends a craft
back 50-100 samples before the first jump; it reaches sample 150 at 107-117 u/s where the jump
needs about 120.

## Open

- Whether the original's relaunched craft clears `05_Track`'s first jump, and
  its lip speed. `05_Track` authors no no-crumb flag around that jump, so the
  original relaunches before it too.
- The air acceleration: ours is `-95 - 0.25 * vy` against the original's -89
  to -93 at `13_Track` (confidence 60), a 5-8 % gap near the apex. Not moved.
- Lion's Den on Pulse physics: its start jump is not cleared at any speed seen.

## Next Steps

These are what would restore the old bounds: `05_Track` RAPIER contact
ticks 0, field dead stops VENOM 1 / FLASH 3 / PHANTOM 1, lone RAPIER 0, RAPIER
seed 2 forward 1 destroyed, Lion's Den 2 laps.

1. Capture whether the original's relaunched craft clears `05_Track`'s first
   jump, and its lip speed: `scripts/psp-fall-drive.py` (pure-pursuit at a
   speed cap, the reset ring read every tick) with the dev-unlock byte, on
   de Konstruct Black.
2. If the original clears: a jump-physics lane, chasing the 5-8 % gravity gap
   and the acceleration after a relaunch. If it falls too, the six rows'
   re-baseline is the original's behaviour and this step closes.
3. Lion's Den on Pulse physics: why its start jump is not cleared, importer or
   physics.
