# The AI kill floor (`<AIShipKillBalancing>`)

A hit that leaves an AI-controlled craft under a race-wide floor destroys it outright, and every
such kill lowers the floor. Read 2026-12-10 (`ai-shield-floor`) in Ghidra headless
(`/hdfury/EBOOT-ps3-hdfury-eu.elf`, every function on TOC `r2 = 0x008ad4d8`,
`scripts/ps3-toc.py toc` reports each `exact`), the branch read to the instruction. The
threshold's live leg is the 2026-12-03 RPCS3 run recorded in
[particle-triggers.md](particle-triggers.md), "An AI craft is destroyed under a shield floor".
The behaviour page is [race-modes.md](../../../gameplay/race-modes.md#an-ai-craft-under-the-kill-floor-is-destroyed);
the implementation is `oag_raceplay`'s `ai_kill_floor` module.

## Names

| Address | Kind | Name | Confidence | Evidence |
| --- | --- | --- | --- | --- |
| `0x0098d690` | data | `g_AiShipKillEnergy` | 85 | `Handling_ReadGlobalClasses` stores `AIShipKillEnergy` at `0x0098d600 + 0x90 + class * 4`; `RaceManager_Construct` reads it by `g_GameState+0xd4` (TOC slot `-0x6b9c`, `0x008a693c`) |
| `0x0098d6a0` | data | `g_AiShipKillEnergyStep` | 85 | the same loop stores `AIShipKillEnergyStep` at `+0xa0 + class * 4`; `Ship_ApplyDamage` subtracts it from the floor (TOC slot `-0x4448`, `0x008a9090`, its only reader) |
| `0x0093700c` | data | `g_AiKillFloor` | 85 | `g_GameState` (`0x00936fe8`) `+0x24`: written by `RaceManager_Construct` and by `Ship_ApplyDamage`'s floor branch, compared there; read 40 live on a fresh race |

`Ship_ApplyDamage` (`0x000e7760`) and `Handling_ReadGlobalClasses` (`0x000c6af0`) are named on
[particle-triggers.md](particle-triggers.md) and [pilot-assist.md](pilot-assist.md);
`RaceManager_Construct` (`0x0005d138`) on [race-manager.md](race-manager.md).

## The data

`Handling_ReadGlobalClasses` walks each `<GlobalClass name=...>` of `/data/xml/handlingstats.xml`
and, inside it, `<AIShipKillBalancing>` (string `0x00781570`, TOC `-0x4d38`), whose loop
(`0x000c7228` onwards in the decompile) matches `AIShipKillEnergy` (`0x00781588`) and
`AIShipKillEnergyStep` (`0x007815a0`) and stores each float at `0x0098d600 + 0x90` and `+ 0xa0`,
`+ class * 4`. The EU disc authors, on all five rungs (`VECTOR` to `PHANTOM`):

```xml
<AIShipKillBalancing AIShipKillEnergy="40.0" AIShipKillEnergyStep="10.0"/>
```

## The law

**Start of a race.** `RaceManager_Construct` (`0x0005d948`, and its unused pair `0x000569f0`
at `0x00057200`) ends with
`*(g_GameState + 0x24) = g_AiShipKillEnergy[*(g_GameState + 0xd4)]`: the floor starts at the
race's speed class's `AIShipKillEnergy`, on every race the manager is built for.

**Each damage call** (`Ship_ApplyDamage`, `0x000e7760`; `param_4` is the source, `0` wall,
`1` craft, `2` weapon). After the shield is reduced (`shield - amount`, in craft states 1 and
3) and the percentage taken against the pool (`pct = shield / pool * 100`, `pool` the class
table's `+0x90`, `100.0` the literal at TOC `-0x4848`):

```text
000e827c  lbz   r0,0x0(r24)        ; the byte at 0x009384e1
000e8284  bne   -> 000e8294        ; set: skip the mode-13 test
000e8288  lwz   r0,0xe0(r27)       ; g_GameState mode
000e828c  cmpwi r0,0xd
000e8290  beq   -> 000e88ec        ; mode 13 (Zone Duel) takes its own branch
000e8294  lwz   r0,0xe0(r27)
000e8298  cmpwi r0,0xf
000e829c  bgt   -> skip            ; modes 16 and up (multiplayer): no floor
000e82a0  lfs   f11,0x24(r27)      ; the floor
000e82a4  fcmpu f30,f11            ; pct against it
000e82a8  bge   -> skip            ; at or over the floor: nothing
000e82ac  lwz   r0,0xd4(r27)       ; the speed class
000e82b0  lwz   r9,-0x4448(r2)     ; g_AiShipKillEnergyStep
000e82b8  lfs   f13,-0x47c4(r2)    ; -1.0 (0x008a8d14)
000e82bc  fsubs f12,f29,f13
000e82c4  fsel  f29,f12,f13,f29    ; shield = shield >= -1 ? -1 : shield
000e82c8  lfsx  f0,r9,r0
000e82cc  fsubs f0,f11,f0
000e82d0  stfs  f0,0x24(r27)       ; floor -= step[class]
```

The block is reached only for `ship + 0x628c == 2` (`0x000e7c6c`: the role; the local player's
is `0`, the struck rival in the RPCS3 run read `2`). The shield then stored is `-1`, and the
function's own `shield <= 0` test sets state 4 (`Ship_SetState_q(ship, 4)`), the destroyed
sequence, with the same kill bookkeeping as an emptied pool.

| # | Claim | Evidence | Confidence |
| --- | --- | --- | --- |
| F1 | A hit leaving an AI craft under `floor` % of its pool destroys it | the branch above; live: a 140 pool survived at 56.5 and 57, died at 55.2, 55 and 54 (40 % is 56) | 88 |
| F2 | Each such kill lowers the floor by `AIShipKillEnergyStep[class]` (10 on the disc) | the branch above; the parser's store; no live read of the floor after a kill | 85 |
| F3 | The floor starts each race at `AIShipKillEnergy[class]` (40) | `RaceManager_Construct`'s store; live: 40 on a fresh race | 85 |
| F4 | Any damage source, not hits only | the branch reads no source; live: the 55.2 kill was a contact (`0.03`) | 88 |
| F5 | AI role only; the player is never held to it | the `+0x628c == 2` gate; the player shows CRITICAL under 40 % on HD | 85 |
| F6 | Single-player modes only: mode ids 16 and up skip it, and mode 13 (Zone Duel) does while the byte at `0x009384e1` is clear | the branch above; mode ids per [mode-manager.md](mode-manager.md) and [ai-stats.md](ai-stats.md) | 80 |

## Census

| Title | Result | Evidence |
| --- | --- | --- |
| **2048** (v1.04) | **ported**: same law, same data | `Handling_ReadGlobalSettings` (`0x811ace10`) stores `AIShipKillEnergy` at `0x818a6288 + class * 4` and `AIShipKillEnergyStep` at `0x818a629c`; `RaceManager_Construct` (`0x8117053c`, `0x81170f28`) writes the floor `g_GameState(0x8153fc40)+0x28` from the first; `Pilot_TakeDamage` (`0x811c4a06`, `0x811c594e`-`0x811c5994`) and a second site (`0x812cce02`-`0x812cce4e`, behind a role `== 2` test) compare and step it with a `-1.0` clamp. The disc authors 40/10 on all six rungs, `SUPERPHANTOM` included ([vita-2048-eu-v104/ai-kill-floor.md](../vita-2048-eu-v104/ai-kill-floor.md)). Confidence 80 |
| **Omega** (v1.07 executable) | **ported**: same law, same data | the parser `FUN_012f1c50` stores the two attributes at `0x01a84840` and `0x01a84860 + class * 4`; the race constructor `FUN_012a16a0` (`0x012a3c10`) writes the floor at `0x02012740`; two damage sites (`FUN_01309ad0` at `0x0130a5e5`, skipping mode ids 16 to 22, and `FUN_017b6dc0` at `0x017b753a`, behind a role `== 2` test) compare, clamp with `vminss` and step. Addresses are the v1.07 executable's, so no `names.tsv` row (that file names the base `eboot.bin`). The disc authors 40/10 on all six rungs. Confidence 80 |
| **Pulse** | **checked, differs**: no floor | `Ship_Damage` (`0x088439ac`) destroys at `<= 0` only ([shield.md](../psp-pulse-usa/shield.md), confidence 84); neither the PSP nor the PS2 executable names `AIShipKill`, and `Data\XML\HandlingStats.xml` authors no `<AIShipKillBalancing>`. Confidence 85 |
| **Pure** | **checked, differs**: no floor | the executable names no `AIShipKill` string and its global file authors no such element; its damage function not re-read. Confidence 70 |

Reproduce the data census: `cargo nextest run -p oag-raceplay --run-ignored all -E
'test(which_titles_author_pilot_assist)'`; the code census with `analyzeHeadless` over the four
programs (string references of `AIShipKillEnergyStep`, then the references to its store).

## In this engine

`oag_title::destroyed::DestroyedCraft::ai_kill_floor` is the title's code fact (HD, 2048, Omega
`true`; Pulse, Pure `false`), and the numbers are read off the disc per class
(`oag_tables::handling::Global::ai_ship_kill_named`). The race holds an opponent to the floor
only where **the original driver** flies it (`RaceSim::use_original_ai`): this project's own
driver obeys the player's rules, so under `--ai ours` and in races with several people no craft
is. The test runs once a tick after every damage phase rather than inside each damage call;
the two agree because nothing raises a shield between a hit and the check, and the floor only
falls. Two opponents put under it on one tick are taken in slot order, where the original takes
them in hit order.

## What it does to the damage effects

`ShipDamageFx_Update` shows CRITICAL at a shield of 40 or less in pool units
([particle-triggers.md](particle-triggers.md)), and the floor is a percentage of the pool. On a
140 pool the floor is 56 units at the start and 42 after one kill, so **an original-driver rival
never shows CRITICAL until two opponents have gone** (the hit that would take it to 40 destroys
it first); after the second kill the floor is 28 units and a rival between 28 and 40 does. A
craft this project's own driver flies is never held to the floor, so it shows CRITICAL like the
player's. Arithmetic from the two read thresholds, not filmed; confidence 80.

## Open

- A live read of `g_AiKillFloor` after a floor kill (expected 30) would lift F2 to 90:
  `rpcs3-hd-missile-film.py` with the floor left at 40 and a rival poked under 56, then a read
  of `0x0093700c`.
