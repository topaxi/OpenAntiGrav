---
status: ready-to-wire
titles: [pulse]
updated: 2026-12-28
summary: "Wire the destroy camera's latched station and re-pick: ours hides the wreck at 31.6 % of Pulse places against the original rule's 5.1 %."
size: S (60)
difficulty: easy (60)
---

# The wreck camera takes the craft's latched station

Ours picks the destroy camera's node by nearest aim. The original picks the station the
player's craft last came within 60 units of, and re-picks as the wreck slides. Law, runs and
per-circuit census:
[camera.md](../../docs/ghidra/functions/psp-pulse-usa/camera.md) ("The craft's latched station").

## Open

- **Latch.** Every tick, before the craft's state is handled, for the local player only: the
  first station (in list order) whose aim is strictly within 60 units of the craft becomes its
  station; none in range leaves the old one. It is craft state from the start of the race, so it
  must run every tick while racing, not only at the wreck (`race::destroy_camera`,
  `oag_mesh::camera::destroy`). It is view state: keep it out of the simulation hash.
- **Cut.** Use the latch if there is one, else the nearest aim.
- **Re-pick.** When the current station's aim is 60 or more from the wreck and another is
  within 60, move there (the HD code path `repicks_beyond` already does this; Pulse's title data
  has it off). The module docs in `destroy_camera.rs` say a wreck does not move and so nothing
  fires: the Pulse wreck slides for seconds, so correct that with the wiring.
- **Other users of `Camera_SetSubject`** (13 callers: the finish and spectator directors among
  them) take the same latch for the player's craft. Not checked against ours.
- **Not checked:** HD, 2048, Omega, Pure and PS2 Pulse for a latch of their own. PS2 takes
  the PSP law once its station aims are wired (they are not: the port is PSP-disc only).

## Next Steps

1. Wire latch, cut and re-pick in `crates/raceplay/src/destroy_camera.rs`, with a test that
   fails on nearest-aim at Talon's `(24, -51, 129)` (station 9, not 0).
2. Re-run the census places in the table and look at frames at the two worst per circuit.
