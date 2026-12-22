# Cross-play: 2048 with the HD and Fury packs against HD/Fury

Measured 2026-12-22. The requirement is that a 2048 player with the HD and Fury
packs can race HD/Fury players over the network. This page records whether the
two copies can simulate the same race, and what the originals' front ends say.

**Answer: no, not from each player's own copy, even under one rule set.** The
two copies differ bit for bit in collision, spline, pads and muzzles on every
shared circuit or craft. Two natively loaded races already disagree at tick 0.

## What was compared, and how

Sources: the HD/Fury EU disc (unpatched; its update chain adds no model, table
or physics file, [hd-updates](../formats/hd-updates.md)) and 2048 `PCSF00007`
(base, patch 1.04, both DLC packs). Both were read through this engine's own
loader (`load_sim`), with the same mode, team, class, people and seed, and the
resulting `SimSetup` compared value by value. A difference below is one in what
**our readers** hand the simulation. It is not a byte comparison of the files and
not a reading of either original's loaded memory.

Coverage: all 8 HD and 4 Fury circuits in both directions and Zone 1 to 4 (28
layouts, present on both), and 12 teams, three skins and four classes (72 craft
loads a side).

## Inputs that differ (confidence 90 that our readers see them)

| Input | Difference |
| --- | --- |
| Collision | 2048 ships each circuit's collision as `track_col.col`, HD as `.vex` nodes. No layout is bit-identical; most vertices differ by rounding, up to about 0.01 units. |
| Collision, larger | Surface-distance gaps above 1 unit on Chenghou Project (forward, maximum 105), Metropia (both, 93), Moa Therma (forward, 4.6), Modesto Heights (both, 340), Sebenco Climb (both, 174), Talon's Junction (forward 12, reverse 1406) and Tech De Ra (both, 898). The cause (authored change, or a gap in one of our two readers) is not established. |
| Collision, surface tag | Chenghou Project reverse: 540 triangles sit in the same place with a different surface type (MagFloor among them). |
| Racing line and spline | 2048 is AiTrack version 263, HD 262. Positions differ by rounding (maximum 3e-5, half widths 1.3e-4). 2048 lacks HD's per-point band and speed floor bytes. |
| Pads | Counts and pad sets are equal on all 28. Order differs on most, box floats are rarely bit-identical, and some origins move: Sebenco Climb up to 80 units, Moa Therma about 35, Anulpha Pass 13, Chenghou 11. |
| Muzzles | Differ on all 72 craft loads, up to 2.5 units. |
| Handling | Identical, parsed, in all 72 loads. The `_c1` `handlingstats.xml` of Assegai, EG-X, Feisar and Icaras differ only by an `<Assist>` block that 2048 adds. |
| Armament, chase camera, class, zone and cannon flash values | Identical in all 72. |
| Class gravity, start boost, wall restitution, weapon pad refresh, AI kill floor, finished thrust, start position | Identical. |

`original_tables` also differs: 2048 authors a split-screen throttle multiplier
of 0.94 and four law switches. These are a title's rules, not circuit data.

### State hash (confidence 90)

A natively loaded HD race and a natively loaded 2048 race of the same circuit and
craft have different tick-0 state hashes (`vineta_k`: `0x62c813a9673e5fa0`
against `0xb25fa0da68411463`; `anulpha_pass` differs too). `crates/net`'s client
refuses a join at exactly that comparison (`client.rs`, "this race starts at
state").

Swapping one 2048 input group at a time into an HD race and holding thrust for
600 ticks with eight craft gives an order of sensitivity (two circuits, a
scratch run, not a committed test): collision alone parts at tick 1 on Anulpha
Pass and not within 600 on Vineta K; the spline alone parts at tick 416 and 281;
pad state parts at tick 1. No weapon was fired, so the muzzle and weapon groups
were not exercised.

## Weapon tables: 2048 ships HD's own (confidence 90)

2048 ships five `WeaponStats` files: `Race`, `Elimination` and `Detonator` with
no suffix, and `Race_2048` and `Elimination_2048`.

The unsuffixed `Race` and `Elimination` tables **parse equal to HD/Fury's** in
every value, apart from one extra `SuperPhantom` pickup row
(`crossplay_tables_ground_truth`). `Detonator` differs additionally in the first
EMP speed (1.0 in HD, 2.0 in 2048).

The 2048 executable loads all five into one array (`FUN_81012980`, at
`0x81577748`) and indexes it with a global at `0x8157775c`. The HD-lineage race
managers that `RaceManager_ConstructByMode` (`0x8115f3de`) builds, multiplayer
ones included, write index 0 (race), 1 (elimination) or 2 (detonator). Indices 3
and 4, the `_2048` pair, are written by `FUN_812af3e6` and `FUN_812bf3f0` and
code at `0x812c35a2`; the two functions that call into them sit in vtables
(slot 36) of classes built apart from the race managers, one of them by
`GameModeAttract_Construct`. **So an HD-lineage multiplayer race reads the
unsuffixed, HD-equal tables (confidence 70: static, when those virtual methods
run was not traced).**

This engine's 2048 title picks `_2048` for every race
(`crates/2048/src/lib.rs`), HD-lineage ones included. Against HD, that pair
halves most slowdown times, raises the leech beam repair from 2 to 30, lowers
Eliminator rocket damage from 30 to 20 and adds a gift cannon.

## What 2048's cross-play offers (confidence 85 unless noted)

From `data2.psarc`'s `NEWGUI/Definition.xml` and English `entries.xml`, and the
build's own code.

- The tutorial text: "play online Multiplayer games against PlayStation Vita
  system and PlayStation 3 system players in the same game".
- Race types (`CP_RaceType`): Single Race, Tournament, Eliminator, Zone Battle.
  No Zone, Time Trial or Detonator.
- Speed classes (`CP_SpeedClass`): D, C, B, A.
- Eliminator target 200 to 600, Zone Battle target 15 to 55, laps 3 to 20.
- **Eliminator and Zone Battle are removed from the list unless DLC pack 2
  (Fury) is mounted** (`FUN_810a529e`, the `g_bDlc2Mounted` test).
- The `GameModeChoice` screen places the `crossplay` tile whether or not either
  pack is mounted (`FUN_811237c0`, layout only; confidence 60, its greying by the
  online check is in [game-mode-choice-layout](../ghidra/functions/vita-2048-eu-v104/game-mode-choice-layout.md)).
- The tile's click handler (`0x81124bee`) writes 1 to `0x8153fee8` and 3 to
  `0x8153feec`. The HD and Fury campaign builders write the same 1, the
  `multiplayer` tile (`0x81124870`) writes 0 and 1. The team screen reads the
  first word to pick HD against 2048 craft. **So cross-play selects the HD
  content set (confidence 70, static).**
- Zone-family handling for a team under `hdships` comes from
  `data\art\published\hdships\Zone\handlingstats.xml`, and Zone Battle from
  `Zone Battle\handlingstats.xml` (`Team_LoadHandlingStats`, `0x810bfd54`,
  confidence 85). This engine's 2048 title reads no Zone table
  (`zone_handling: None`).

Not read: the track grid's circuit list, the grid size, and whether either
original predicted other craft or only exchanged their state.

## HD 2.51's side

The disc executable has no cross-play string; 2.51 adds `CrossPlayVITA`
(`0x0063f9c8`, pointer slot `0x0072fa78`, TOC `0x00727408`), which fits the
[patch listing](../formats/patches.md). It sits in a table beside `Mode`,
`Track`, `Class`, `Weapons` and `GameAvailability`, so it may be a session
attribute (below 50). Its reader was not found: TOC-relative and `lis` pair
searches over the code returned nothing, and the Ghidra program is read-only, so
no script could list references. 2.51 ships an executable only, so it changes no
circuit, craft or table.

## Omega

Omega's executable holds the same five `WeaponStats` paths and the string
`crossplay`. **Checked, applies**: the same file set ships, and this engine's
Omega title already reads the unsuffixed race table. Omega's own index selector
was not read.
