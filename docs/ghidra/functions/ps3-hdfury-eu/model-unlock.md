# `PI_TeamModel` `<Unlock>`: the parser on HD and Omega, and what the rows count

2026-11-14, lane `hd-skin-unlocks`. Static reading (Ghidra bridge, `/hdfury/EBOOT-ps3-hdfury-eu.elf`
and `/omega/eboot-ps4-omega-eu-v107.bin`) plus a census of both discs' definitions and archives.
The evaluator was read on both titles 2026-12-27 ([below](#the-evaluator)); what the rows open is on
[race-setup.md](../../../formats/race-setup.md#hd-era-model-unlocks).

| Address | Name | Confidence |
| --- | --- | --- |
| `0x00166210` (HD) | `Definition_ParseUnlock` | 80 |
| `0x008ab8e0` (HD) | `Unlock_ConditionNameTable` | 75 |
| `0x00167fc0` (HD) | `Definition_IsUnlocked` | 88 |
| `0x00166c98` (HD) | `Unlock_ContextMet` | 80 |
| `0x00167708` (HD) | `Unlock_GridPointsMet` | 85 |
| `0x00167a08` (HD) | `Unlock_LoyaltyMet` | 80 |
| `0x00167d10` (HD) | `Unlock_MedalMet` | 75 |
| `0x0015d628` (HD) | `Campaign_CountMedalsAtLeast` | 85 |
| `0x001e3670` (HD) | `Grid_CountMedalsAtLeast` | 85 |
| `0x013f8880` (Omega **v1.07**, not renamed) | the same parser | 80 |
| `0x013f9660` (Omega **v1.07**, not renamed) | the same evaluator | 85 |

## The parser, `0x00166210` (HD)

Found by `scripts/ps3-toc.py attrib 0x00786be8 0x00786c18` (the strings `MedalCountHD` and
`Loyalty`): one function names both. Ghidra's own xrefs (`0x0047b...`) are TOC misresolutions
([memory.md](memory.md)). The decompile:

- compares the element name with `PTR_s_Unlock_008ab8b8` (`"Unlock"`); any other element goes to a
  second branch reading one attribute into the owner at `+0xaa`;
- allocates a `0x4c`-byte record, zeroes it, and walks the attributes, comparing each name against
  eighteen TOC strings in turn and storing the value pointer in its own slot (`+0x08` .. `+0x48`);
- clears the slot at `+0x30` when it reads `"None"` (Omega's same step names that slot `Grid`);
- sets `+0x00` and `+0x01` from two attribute values compared with `"true"`/`"1"`;
- appends the record to the owner's list at `+0xac`.

Pulse's `Definition_ParseUnlock` (`0x0888f094`, [race-campaign.md](../psp-pulse-usa/race-campaign.md))
is the same job; the name is reused. 80, not higher: decompile only, and the TOC slots behind
`iStack_544 - 0x1c18 .. -0x1bd4` were not resolved one by one (Omega's copy names them).

## The same parser on Omega, `0x013f8880` (v1.07)

x86, so the strings are direct operands: `strcasecmp` against `ClassIs`, `TeamIs`, `TrackIs`,
`TournamentIs`, `ModeIs`, `GridIs`, `Class`, `Team`, `Track`, `Grid`, `Tournament`, `Medal`,
`MedalCount`, `MedalCountHD`, `MedalCountFURY`, `TimePlayed`, `Loyalty`, `Purchase`, the record
`0x98` bytes. Slots (byte offsets): `Team` `+0x48`, `Track` `+0x50`, `Tournament` `+0x58`, `Grid`
`+0x60` (cleared on `"None"`), `Medal` `+0x68`, `MedalCount` `+0x70`, `MedalCountHD` `+0x78`,
`MedalCountFURY` `+0x80`, `TimePlayed` `+0x88`, `Loyalty` `+0x90`. **`Locked` is not among the
compared names**, so the `locked="true"` every skin row carries is not a condition this parser
stores under its own name. The address is the v1.07 program's; `names.tsv` holds base (v1.00)
addresses only ([patch-v107-addresses.md](../ps4-omega-eu/patch-v107-addresses.md)), and the base
address was not resolved, so no row is added for Omega.

## The condition names, `0x008ab8e0` (HD)

Twelve pointers: `Track`, `Grid`, `Tournament`, `Medal`, `MedalCount`, `MedalCountHD`,
`MedalCountFURY`, `TimePlayed`, `Loyalty`, `Purchase`, `None`, `true` (`0x00786bb0` ..
`0x00786c38`). The order is the condition order Omega's parser compares in, which reads as an enum
of unlock kinds; its readers were not located (Ghidra's xrefs to it are TOC misresolutions). 75.

## What the rows ask for, read off the data

`Data\Plugins\frontend\definition.xml` on HD's `DATA00.PSARC` (the copy the loader serves, pinned
by `selection_screens_ground_truth`) and `data\plugins\teams\Definition.xml` on Omega's
`data09.psarc` carry, for each of the twelve HD-era teams, seven model rows in this order:

| Model | `modellocation` | `texturelocation` | `<Unlock>` |
| --- | --- | --- | --- |
| `chrome_c1` | `<Team>_c1` | `livery4` | `locked="true" team="<Team>" MedalCountFURY="80"` |
| `nitro` | `<Team>_n1` | `livery1` | `grid="gridN"` (Feisar `grid8`; 8 to 15 by team) |
| `concept1` | `<Team>_c1` | `livery1` | none |
| `normal` | `<Team>` | `livery1` | none |
| `SKIN1` | `<Team>` | `livery2` | `locked="true" team="<Team>" loyalty="4000"` |
| `SKIN2` | `<Team>` | `livery3` | `locked="true" team="<Team>" loyalty="8000"` |
| `chrome` | `<Team>` | `livery4` | `locked="true" team="<Team>" MedalCountHD="87"` |

Other copies differ and are not what either game reads: HD's `DATA06` (Fury) and `DATA03` copies
write a plain `MedalCount="87"` on `chrome` and no row on `chrome_c1`; Omega's
`Definition_Demo.xml` (same archive) does the same and is the demo's file. Omega's `Tigron` and
`VanUber` name every model in one directory, `SKIN1`/`SKIN2`/`chrome` in `livery3`/`livery2`/
`livery4` (`Tigron`) or `livery2`/`livery3`/`livery4` (`VanUber`), with no `<Unlock>`.

## The evaluator

`Definition_IsUnlocked` (`0x00167fc0`, HD) takes the item and two flags (check availability, check the
trial), and answers in this order. Decompile and disassembly, 2026-12-27; every TOC string it compares
resolved with `scripts/ps3-toc.py`.

1. The item's byte `+0xa9` set: locked.
2. First flag set: the item's virtual at `+0x68` must pass. For circuits, teams and models that is
   `0x00165fa8`, the `Available` attribute at `+0xaa`.
3. Second flag set and the trial flag (`0x00b979fc`, [racebox-padlocks.md](racebox-padlocks.md)) set: only
   `01_Track`, `Feisar` and the model `normal` are open.
4. The development byte `+0x48b` of `*(0x009389a0)` set, or no `<Unlock>` row: open.
5. Each row whose `...Is` attributes match the current selection (`Unlock_ContextMet`) is tested, and every one
   must pass. A record whose first byte is set opens the item on its own; no attribute was found that
   sets it here (Pulse's `Exclusive`).

What each condition tests:

| Attribute | Test | Confidence |
| --- | --- | --- |
| `Purchase` | passes unless the trial flag is set, and is skipped when the second flag is clear. **It means "needs the bought full game"**; the full game never fails it | 88 |
| `Grid` | the named grid's `Grid_PointsEarned` (`0x001e3458`) `>=` its `RequiredPoints` (`+0xb4`), Pulse's law | 85 |
| `MedalCount`, `MedalCountHD`, `MedalCountFURY` | `Campaign_CountMedalsAtLeast(2, -1, campaign)` `>=` N, campaign -1 (all), 0 (`HD`), 1 (`Fury`) | 88 |
| `Loyalty` | the named team's own total `>=` N; `team="any"`: one single team's total `>` N, strictly | 80 |
| `Medal` | the named circuit's or tournament's stored medal `<=` `any`/`Bronze` 2, `Silver` 1, `Gold` 0 | 75 |

**The medal counts take any colour.** `Grid_CountMedalsAtLeast` counts a cell when its stored medal is `<=` the
first argument, stored as `0` gold, `1` silver, `2` bronze, `0xff` none, and all three callers here pass
`2`. Omega's evaluator settles the argument's sense: it calls the same counter (`0x013e88c0`) with `2` for the
three attributes and with `0`, `> 4`, for its hard coded `Tigron` rule. So `chrome` opens on a
bronze in each of the 87 HD cells. Those thresholds are exactly the two campaigns' cell counts
(`grid_00`..`grid_07` 6+8+10+10+10+12+14+17, `grid_08`..`grid_15` 80).

**Omega's evaluator** (`0x013f9660`, v1.07) is the same walk over the list at owner `+0x120`, with three
differences: no trial branch, `Purchase` is never read, and an item named `Tigron` ignores its rows and opens at five gold
medals over all campaigns. Its grid test is `0x013faa10`. Omega's `Tigron` rule is not wired.

As wired, `oag_raceplay::campaign::unlock::model_gate::ModelGate` evaluates `Loyalty`, the three counts and `Grid`. A row naming nothing read
never passes, and `locked="true"` is not evaluated (see the parser). No model row names
`team="any"`. The `PI_HUD` rows do (6000, 10000), and ours opens those at `>=` where this evaluator asks
for `>`: one point apart, not wired.

## A skin is a folder swap

Feisar's `ship.rcsmodel` (HD `DATA02`) names four textures, all under `data/ships/feisar/livery1/`:
`colours_flashing_glow`, `feisar_glass`, `feisarhd_skin_1024`, `feisarhd_skin_n_1024`. Each is
shipped under `livery2/`, `livery3/` and `livery4/` too; `feisar_c1`'s hull names its textures under
`textures_dlc/livery1/` and `textures_dlc/livery2..4/` ship the same names. Omega ships
`hdships/feisar/Livery1..4/` with the same names as `.gnf`. So a model is its directory's hull with
every `livery1` path read from its own `texturelocation`. Pinned on every team of both titles by
`hd_livery_ground_truth::every_hd_era_livery_folder_holds_what_its_hull_names` (48 models on HD)
and `every_omega_livery_folder_holds_what_its_hull_names` (54 on Omega, the two Tigrons' six
included).

## The wreck wears the skin

2026-12-24, static read of `Ship_ReloadModelForSkin` (`0x000dbdc8`, [renderer.md](renderer.md)) plus a
census of the HD disc and Omega. The order of the calls in an ordinary race:

| Address | Step |
| --- | --- |
| `0x000dd198`-`0x000dd1b8` | the pair `livery1` -> the entry's `texturelocation` is pushed onto the substitution table `0x00f868e0` (count at `+0x70`, [zone-craft.md](zone-craft.md)) |
| `0x000dc034` | the hull is loaded (`bl 0x00685540`) into `ship+0x6ae0` |
| `0x000dcb40`-`0x000dcb80` | `%s\shipwreck.vex` is loaded through the same call with the same arguments into `ship+0x6ae4` |
| `0x000dc2a4` | the table's count is set to `0` (`0x000dca30` on the Zone and Detonator path, also after the wreck) |

So the wreck is loaded with the hull's substitution still in place: **a skinned craft's wreck wears its
skin**, on every craft, since each one goes through this function with its own entry.
**Confidence 82**: decompile-and-disassembly only, and the table's reader is still not found
([zone-craft.md](zone-craft.md)), so that textures resolve at load rests on the hull, which the same
call loads and which is what wears the skin. No RPCS3 frame of a skinned wreck was taken.

**Data.** Every one of the 48 (HD) and 54 (Omega) re-liveried models ships its own wrecked paint in
the worn folder under the names its `livery1` wreck asks for (`feisarhd_skin_wrecked.gtf`,
`..._c1_livery_wrecked...`), one to three textures a wreck, none missing. The livery texture's bytes
differ from `livery1`'s; the glass, glow and Icaras' grill textures are identical copies.

**Wired**: `oag_livery::load` hands `wreck::load` the picked skin's folder, the one the hull takes:
the player's through `LoadContext::player_livery`, split-screen and network seats' through
`Paint::livery`. Tests, in
`crates/raceplay/tests/hd_livery_ground_truth.rs`: the three `every_*_livery_folder_holds_what_its_hull_names`,
the two split-screen tests and `feisars_skin1_races_its_hull_in_livery2`.

**Other titles.**

- **2048: ported** (data and reader). Its 48 HD-era re-liveried models swap on the wreck as well
  (`every_2048_livery_folder_holds_what_its_hull_names`). The original's order for those is not read.
  Its native craft's `NativeShip_ApplyLivery` repaints all five of a craft's models, wreck included
  ([`vita-2048-eu-v104/zone-craft.md`](../vita-2048-eu-v104/zone-craft.md)). Ours paints a native
  hull and wreck together in Zone (`Textures_4`); the `PlayerSkin` pick of `Textures_1` to `_4`
  outside Zone is not wired on either model.
- **Omega: ported** (data and reader, the 54 above). The original's order is not read there.
- **Pulse PSP: checked, differs.** `Ship_LoadModel` (`0x08843258`) calls `Skin_ApplyToModel` on the
  hull (`entity+0x8b4`) and only then loads the wreck (`+0x8b8`), with no second call, so a skinned
  Pulse craft wrecks in the model's own textures, as ours does. 80: decompile only.
- **Pulse PS2: inherited from PSP**, its wreck load unread; ours paints no skin on it.
- **Pure: checked, differs.** It ships no ship skin ([`docs/formats/README.md`](../../../formats/README.md)).

## Cross-title

- **Omega: ported.** Same rows, same parser, same folders; the same gate and swap run on it,
  pinned by `hd_ship_preview_ground_truth::omega_draws_every_teams_ps4_hull_at_the_updates_rest_pose`.
- **2048: checked, differs.** Its five teams carry no `<Unlock>` on a model (Omega's copies of them
  carry `<Unlock purchase="1">` on the team), and its craft are numbered directories, not liveries.
- **Pulse: differs.** Its variants carry `Team`/`loyalty`/`Exclusive` rows, read by
  `oag_game::unlock::loyalty_unlocked`.
