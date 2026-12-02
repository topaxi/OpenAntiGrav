# Which race managers grade the launch (HD/Fury EU)

Wipeout HD/Fury EU `EBOOT.elf`, read statically from a headless Ghidra pass and
`scripts/ps3-toc.py` (every address below resolves through the function's own TOC,
`0x008ad4d8`). No emulator run: the question is a call-site flag, which the code answers.
Pulse's counterpart: [`zone-start.md`](../psp-pulse-usa/zone-start.md), "Zone never calls the
launch grader".

## The grader, and what gates it

| Address | Role | Confidence |
| --- | --- | --- |
| `0x00055160` `Race_UpdateLaunchGrade` | Per race manager, once per racing frame. Clock `+0x13e0`; windows from the settings block `0x0098d600 + 0x14 / 0x18 / 0x1c / 0x20` (`windowStart`, `windowEnd`, `stallEnd`, `overallDuration`: TOC slots `0x008a6880`-`0x008a688c`, loaded by this function only). Writes the craft's grade `+0x6290` (`1` before the perfect window, `2` inside it with the engine-flare call `FUN_0029fad0`, `3` for a non-human craft, `0` after the stall window); no game mode is read in its body | 80 |
| `0x0005dd78` (unnamed, the shared racing update) | `if (param_3 != 0) Race_UpdateLaunchGrade(param_1)` at the top, then the rest of the frame. `param_3` is the grade flag | 85 |
| `0x000cf7a8` `Ship_UpdateTurboFlag` | Also the start-boost writer: its timer `+0x6a98` runs `overallDuration` and writes the craft multiplier `+0x2dc` from the grade (`1` stall `0x008a8bd0`, `0` normal `0x008a8bd4`, `2` boost `0x008a8bd8`, `3` the AI table); no mode read, called through the craft vtable (`0x008746b8`) | 85 |

The base multiplier therefore opens for every craft in every mode, and only the grade that
selects among the three figures depends on the flag. Whether HD's Zone thrust path reads
the multiplier `+0x2dc` was **not traced**: `Craft_UpdateThrottle` (`0x000efb50`) does not, and the
Zone auto-speed's own consumer was not followed; Pulse's does (`Ship_UpdateEngine`'s shared tail,
`0x0884c918`, confidence 88).

## Who passes the flag

`li r5, N` before `bl 0x0005dd78`, read at all ten call sites:

| Call site | Caller | `r5` | Mode |
| --- | --- | --- | --- |
| `0x000765c0`, `0x00076674` | `SPZone_UpdateRacing` (`0x00076548`) | **0** | **Zone** |
| `0x00067cbc` | `Detonator_UpdateRace` (`0x00067b40`) | **0** | **Detonator** |
| `0x0006db1c` | `FUN_0006d958` | **0** | between `SPFreePlay` and `SPNitro` by address (not tied to either) |
| `0x0006a810` | `FUN_0006a800` | 1 | not identified |
| `0x0007019c` | `FUN_00070178` | 1 | not identified |
| `0x00060940`, `0x00069180`, `0x00072450`, `0x0007d478` | `FUN_00060908`, `FUN_00069130`, `FUN_00072418`, `FUN_0007d398` | set before the prologue, not read | not identified |

`Race_UpdateLaunchGrade` also has three direct callers (`0x000410dc`, `0x000415f8`,
`0x000478c0`) that never go through the flag. They are not Zone's: their functions
(`0x000410c0`, `0x00041510`, `0x00047888`) sit between `MPArcade_RaceManager`
(`0x0003d620`) and the multiplayer base class (`0x00044780`/`0x00045178`) and its
subclasses ([race-manager.md](race-manager.md), "The eleventh pair"), and the one whose vtable
slot was found (`0x00041510`, slot `0x0086266c`) is in a different table from `SPZone`'s
(`SPZone_Update`, slot `0x00862c7c`). There is no `MPZone` among the fifteen race managers. The
direct callers' class is tied by address range, not by a constructor read (confidence 70).

**HD's Zone race manager never runs the grader, and neither does Detonator's** (`SPZone_UpdateRacing`
and `Detonator_UpdateRace` are the two named managers, both `r5 = 0`). So in the original a
Zone craft's first thrust is graded nothing: no grade 2, no `FUN_0029fad0` engine-flare call
(the plume), no `TURBO`, no `Boost start` award, and the speed it flies is the grade-0
`normalMul` whatever its thrust does (the speed half rests on Pulse's engine tail, above). Confidence **80**: the flag is read off the disassembly
and the grader's body from the decompile; no Zone launch was run on the emulator.

## Cross-title check (CLAUDE.md, "A 2048 finding is checked against Omega")

- **Pulse PSP**: same shape, same answer: [`zone-start.md`](../psp-pulse-usa/zone-start.md). **Ported.**
- **Pulse PS2, Omega, 2048**: ported through the mode, not the title: `Mode::grades_launch` is false
  for Zone and Detonator on every title. 2048 (`eboot-vita-2048-eu-v104.elf`) has the same
  shape: `Race_UpdateLaunchGrade` (`0x81175fc8`) is reached through `FUN_811764b2(craft, flag)`,
  which skips it on a zero flag, and three of its ten call sites load `r1 = 0`
  (`0x8117ec0c`, `0x81182f0e`, `0x81187196`), the last inside `FUN_811870e4`, which sits beside
  `SPZoneRaceManager_Construct` (`0x81186584`). The call-site-to-manager tie is not made
  (no vtable xref), confidence **55** for 2048's Zone specifically. Omega's eboot (in Ghidra) was **not
  censused**: the recipe is `overallDuration` string, its reader, the settings block's `+0x14`
  slot, the grader and its flagged caller, as above (about 20 minutes); Omega inherits HD's law
  ([`omega-status.md`](../../../formats/omega-status.md)) and the mode rule applies to it.
  Checked, applies; the Zone Battle mode of HD/Omega/2048 is not a mode of this engine's race
  layer, so nothing is wired for it.
