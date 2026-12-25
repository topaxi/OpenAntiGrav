---
status: re-first
titles: [pulse]
updated: 2026-12-25
summary: "Unread: what swallows confirm on a locked tile, the RECORD time store, Status and Group attributes, EU and PS2 grids"
---

# Pulse's Race Campaign: what is still unread

The authored grids, the medal and points laws, the unlock gate, the launch path, tournament
scoring and the loyalty award are read, and the campaign plays:
[race-campaign.md](../../docs/ghidra/functions/psp-pulse-usa/race-campaign.md),
[race-campaign format](../../docs/formats/race-campaign.md),
[tournament.md](../../docs/ghidra/functions/psp-pulse-usa/tournament.md).

## Open

- **What swallows the confirm press on a locked tile.** `ConfirmButton_Update` (`0x088c8e88`)
  never sees button 4 on a locked frame; the suppressor upstream of its `Input_IsPressed`
  (`Input_ConsumePress` or similar) is not found (race-campaign.md, "`0x088d7e1c` ruled out").
- **`RECORD` on the HUD's medal tier** needs a per-team, per-track split-time record store
  (`FUN_088091a0`); ours has none. Whether our `race_ticks`/`lap_ticks` start on the same
  instant as the original's clock is also open
  ([race-progress.md](../../docs/ghidra/functions/psp-pulse-usa/race-progress.md)).
- `FUN_088085d0` and `FUN_08808624` are unnamed: Ghidra recovers three parameters where call
  sites pass four.
- Untraced: `PI_Cell`'s `Status`, the consumer of `Group="1"` (`grid12`-`grid15`), whether an
  absent `Locked` defaults to true (72), the cell d-pad movement rule (ours is a chosen
  nearest-neighbour search), whether a launch ever takes `CellMode_Definition.xml`'s
  `Launch Game` redirect, and the fifth class-name entry for `class="Zone"`.
- No test reads the EU or PS2 Pulse grids (PS2 already differs on the custom grid: twelve
  `Tournament C` slots against four).
- `data/images/pulse-psp-usa.chd` boots as `UCUS-98712` but carries a `SCEE` volume id.

## Next Steps

1. Break on the input-consumption path with a locked tile selected.
2. One `oag-wad cat` of `Data\Plugins\grids\Definition.xml` per EU and PS2 image and compare.
