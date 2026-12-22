# The start gantry's clock on 2048: the countdown entry and the race manager's windows

2026-12-22 (`gantry-timing`). Program `/2048/eboot-vita-2048-eu-v104.elf`, static read
(decompile). HD's counterpart, with the live evidence, is
[gantry-clock.md](../ps3-hdfury-eu/gantry-clock.md).

| Address | Name | Confidence |
| --- | --- | --- |
| `0x8117174a` | `RaceManager_Update` | 85 |
| `0x8117569c` | `RaceManager_UpdateIntro` | 82 |
| `0x81175556` | `RaceManager_ResetGantryTime` | 80 |
| `0x8128870e` | `MeshImporter_SetTime` | 80 |
| `0x81288716` | `MeshImporter_GetTime` | 80 |

## The node is billboard slot 8

`RaceManager_Construct` (`0x811709f8`) reads `0x818c71a0` into `this+0x11b3c`. That is
entry 8 of the billboard registry at `0x818c7180` (4-byte entries). It calls
`MeshImporter_SetTime(0)` on the node's `+0x3c` and stores `+0x11b40 = 2.0` and
`+0x11b44 = 4.0`.

## The countdown entry zeroes it, 3.0 s before the release (confidence 85)

`RaceManager_UpdateIntro` dispatches on the sub-state `this+0x11d54`. Sub-states 3 and 4
both call `MeshImporter_SetTime(0)` on the slot 8 node and enter race state 1, the
countdown (`0x811743e4`, [countdown-voice.md](countdown-voice.md)). The countdown ends when
`(int)max(0, +0x11b44 - +0x11d48)` is 0 (`0x81175d12`, same page). The only store to
`+0x11b44` found (a scan for the offset's `movw`) is the constructor's `4.0`, so the release
is 3.0 s after the zero: 180 ticks at 60 Hz. This is HD's law, field for field.

`RaceManager_UpdateIntro` is called beside `RaceManager_Update` by the per-mode update
functions, mapped here by the vtable each constructor stores (slot `+12`):

| Mode | Update | Constructor |
| --- | --- | --- |
| Arcade | `0x8117b906` | `0x8117af40` |
| Zone | `0x8118720e` | `0x81186584` |
| Zone Battle (`SPNitro`) | `0x811831d0` | `0x81182148` |
| Detonator | `0x8117ee16` | `0x8117c5ce` |
| Elimination | `0x811803a0` | `0x8117fb48` |
| Free play | `0x81180e66` | `0x81180970` |
| Time trial | `0x811844e2` | `0x81183e50` |
| Tournament | `0x81185e48` | `0x811853ec` |

The 2048 campaign's own manager (`RaceManager2048`, update `0x812aef3e`) runs its own intro
(`0x812ae37e`) and zeroes the node through `RaceManager_ResetGantryTime`; it keeps the
base constructor's `4.0`. Which manager a Combat event runs under was not traced: both
paths above give 180.

The independent live anchor: 2048's native board on Vita3K plays frame 0 at release minus
180 ([start-gantry.md](../../../rendering/start-gantry.md#2048s-original-countdown-2026-12-16-2048-graffiti-gantry),
confidence 85). No mode board was captured live on 2048.

## The lap windows are HD's (confidence 85)

`RaceManager_Update` runs them in race states 2 to 4 on the same node, with `lap =
ship+0x6e50` and `total = 0x8153fc4c`:

| Condition | Window `[from, to)` s | Immediate |
| --- | --- | --- |
| `lap == 0` | `[3.83, 5.25)` | `0x40751eb8` |
| `lap == total - 1` | `[9.5, 9.9)` | `0x41180000` |
| `lap == total`, or `total <= ship+0x6e54 - 2`, with `total != 0` | `[12.35, 13.3)` | `0x4145999a` |
| any other lap | `[6.017, 9.3)` | `0x40c08b44` |

Outside the window the time is set to `from`. A mode board sits in slot 8 like `3 2 1 GO`,
so the windows hold it too.

## Wired

`oag_2048::TITLE.adverts.mode_gantries`: Zone, Zone Battle, Detonator and Combat take
`assembly_ticks` 180 and `race_windows`. Combat has no `Mode` of ours, so nothing selects its row.

**Omega: ported** ([its own read](../ps4-omega-eu/gantry-clock.md)).

The HD-lineage circuit board (`321Go_StartFinish.vex`) is zeroed by the same entry, so
`countdown_assembly_ticks` is `Some(180)` (wired 2026-12-22): frame 0 on tick 93, where its
`.vex` UV keys change to `3`, `2`, `1` and `GO` on ticks 127, 177, 228 and the release 273
(`curve_board_counts_down`). Draw only: a 421-row race trace and the countdown's audio are
byte-identical to the previous build's.

## Open

- Not seen live: any 2048 mode board against the original.
