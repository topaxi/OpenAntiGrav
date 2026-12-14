# Wipeout Pure's campaign: the medal law and the unlock rows

**Binary:** `pure-psp-usa` `BOOT.BIN` (`UCUS98612`), image base `0x08804000`. Read
2026-10-12 by the `pure-campaign` lane, to build Pure's campaign list
([`docs/formats/pure-campaign.md`](../../../formats/pure-campaign.md)). The data
the law reads is on the disc; this page is the code that turns a finished race into
a medal and a medal into an open gate.

**The import trap applies** (see the first paragraphs of [ai-controls.md](ai-controls.md)):
strings and tables the decompiler prints as `0x2410f0` or `DAT_002886a0` are
addends, the loaded address being `0x08804000 +` that (segment 1). Every address
below is the loaded one.

## `Medal_Evaluate` (`0x088081d8`)

Confidence **88**: decompiled and read in full as disassembly, including the jump
table it dispatches through. Signature as read: `(profile, value, place, count)`.

It returns the medal this result earns - `0` gold, `1` silver, `2` bronze, `0xff`
none - and does three things with it:

1. **Dispatches on the game mode** (`mode - 3`, the same ordinals
   `oag_tables::race_campaign::Mode` carries) through the nine-entry table at
   `0x08a444b0`. Entries are code addends: modes 3 and 9 go to `0x088082bc`,
   4 and 10 to `0x08808480`, 5 and 11 to `0x08808314`, 6 to `0x08808424`, 7 and 8
   to the common tail `0x0880852c` with no medal.
2. **Keeps the better stored medal** per `(track, class)` or per track, writing
   it into the profile record only when the new one is better.
3. **Raises a profile counter** at the tail (`0x0880852c`): gold `+0x7c`, silver
   `+0x78`, bronze `+0x74`. See [what is not determined](#what-is-not-determined).

| Mode | Handler | What is compared | Stored at |
| --- | --- | --- | --- |
| Race (3), Head2Head (9) | `0x088082bc` | the finishing place, one-based: `place - 1 < 3` is the medal, so 1st gold, 2nd silver, 3rd bronze, 4th and below none | track record `+0x71a`, `+0x21` a class |
| Tournament (4), SpeedLap (10) | `0x08808480` | **only on the last race** (`race index == race count - 1`), the final standings rank, the same `< 3` rule | the tournament's own record, `+0x21` a class |
| TimeTrial (5), CustomGrid (11) | `0x08808314` | the time in **centiseconds** against three limits: `RaceTimes[class] * 100`, `(RaceTimes[class] + Silver) * 100` and `(RaceTimes[class] + Bronze) * 100`, taking the first limit the time does not exceed | track record `+0x654`, `+0x21` a class |
| Zone (6) | `0x08808424` | the zone count against `ZoneMedals` gold, silver, bronze (`+0xc4`, `+0xc8`, `+0xcc` of the stats object), **highest first**: a count at or above the figure earns it | track record `+0x6f9` |

The three limits and the `ZoneMedals` ints are the track `stats.xml`'s own, parsed
into the stats object by `TrackStats_ParseElement` (`0x088d9390`,
[ai-controls.md](ai-controls.md)): `RaceTimes` lands at `+0xa8` (five class floats),
its `Silver` and `Bronze` attributes at `+0xbc` and `+0xc0`, and `ZoneMedals` at
`+0xc4`. So the silver and bronze figures are **offsets in seconds from the class's
gold time**, not absolute times.

**Checked against the running engine, 2026-10-12.** The lone autopilot flew Vineta K
at Venom in 111.78 s. The disc's figures there are gold 105, silver +3, bronze +6:
111.78 s sits just past the 111 s bronze limit, which only holds if the unit is a
whole race of the title's default three laps in seconds. Had it been one lap, or
hundredths misread, the number would be off by a factor, not by seconds
(`pure_chain_walk_ground_truth`).

## Tournament points

`FUN_0880f4a4` returns a leg's points for a craft: a table lookup at
`DAT_002886a0` (`0x08a8c6a0`), indexed by finishing place. The table reads
`[0, 8, 6, 5, 4, 3, 2, 1, 0]`: 1st 8 points down to 8th 0. That is
[`oag_race::tournament::POINTS_BY_POSITION`](../../../../crates/race/src/tournament.rs)
unchanged, which Pulse measured; Pure shares it. Confidence **85** (a static read of the
table and of the single caller's index).

## `Unlock_ParseElement` (`0x088b4568`)

Confidence **80**. Allocates a `0x3c`-byte record per `<Unlock>` and walks its
attributes through a thirteen-way chain of name compares. The strings are at
`0x08a52340`..`0x08a523c8` (`MedalCount` is `0x08a523b4`). The fields it fills:

| Offset | Attribute | Offset | Attribute |
| --- | --- | --- | --- |
| `+0x00` | `Exclusive` (a bool) | `+0x24` | `Team` |
| `+0x04` | next pointer | `+0x28` | `Track` |
| `+0x08`..`+0x1c` | six context filters (`ClassIs`..`GridIs` in Pulse) | `+0x2c` | `Tournament` |
| `+0x20` | `Class` | `+0x30` | `Medal` |
| | | `+0x34` | `MedalCount` |
| | | `+0x38` | `TimePlayed` |

Pulse's same record has `GridIs` where Pure has `LeagueIs`, a `Grid` field Pure lacks
and a `Loyalty` field Pure lacks, so every field from `Medal` on sits one slot earlier
(Pulse: `Medal` `+0x34`, `MedalCount` `+0x38`;
[the Pulse table](../psp-pulse-usa/race-campaign.md)). The accessor for `Class`
(`0x088b4f88`) resolves the literal `asSelected` (`0x08a52400`) to the class being
played: a row with `class="asSelected"` is **per class**.

## `Definition_IsUnlocked` (`0x088b43d4`) and the dev-unlock byte

Confidence **90**. Pure's counterpart of Pulse's `Definition_IsUnlocked`
([race-box-screens.md](../psp-pulse-usa/race-box-screens.md), "`Definition_IsUnlocked` and the
two-axis unlock read"), found by following `Unlock_ParseElement`'s record to its consumer: the `Class`
accessor `0x088b4f88` (`asSelected`) has one caller `0x088b4dcc`, and that has one caller, this
function. It has thirty callers (`0x0880e0d0`, `0x088b17c4`.. `0x08a420ac`), none read individually here.

What it does, read off the disassembly:

1. `+0xa1` nonzero (a hard-hidden definition) returns `false` at once.
2. `sceKernelGetGPI() & 1` (the import stub `FUN_08a4302c`, `jal 0x0023f02c` unrelocated), else **`*(*0x08b17794 + 0x381)`**: a nonzero
   byte returns `true` for every definition. The loaded code reads `lui a0, 0x08b1; lw a0, 0x7794(a0);
   lbu a0, 0x381(a0)` (read out of PPSSPP's RAM at `0x088b4404`, `0x088b442c`, `0x088b4430`: `0x3c0408b1`, `0x8c847794`,
   `0x90840381`); the pointer reads `0x08e759a0` on the USA disc after the Main Menu (two boots).
3. A null list (`+0xa4`) returns `true`. Otherwise it walks the `<Unlock>` records (`next` at `+0x04`): a
   row whose context filter `0x088b4c80` returns `0` is skipped; for a row with byte `+0x00` (`Exclusive`)
   clear it ANDs the class check `0x088b4dcc` (when `0x088b5168` does not return `0xff`) and the medal check
   `0x088b4f2c` (when `0x088b5248` is nonzero) into a running result; for a row with it set, the first of
   those two checks that passes returns `true`. As decompiled; the rows' combine was not run live.
   The shape is Pulse's, with the `Loyalty` and `Grid` checks absent.

**Confirmed live (2026-11-11, `gallery-pure`, PPSSPP v1.20.4, USA disc, one profile, one boot).** With
the byte `0`, League Selection lists ALPHA only. Written to `1` through the debugger (a plain memory write
with the CPU running) and the screen rebuilt, it lists ALPHA, BETA and CLASSIC, and Track Selection lists
Beta's Sinucit, Citta Nuova, Sebenco Climb and Sol 2 and the Classic league's Karbonis, Sagarmartha, Manor
Top and Mandrashee; all eight were raced in Time Trial and paired against ours
([compare-page.md](../../../tools/compare-page.md), "Pure: eight more circuits through the dev-unlock
byte"). The byte lives in the loaded profile, so it has to be written after the profile loads and before
League Selection is built, and a boot or profile load clears it. `scripts/psp-pure-walk.py --unlock`
does it.

Not read: the gate's `sceKernelGetGPI` branch (a devkit pin PPSSPP reads as zero), the three predicates
`0x088b4c80`, `0x088b5168`, `0x088b5248` beyond what their call sites show, and the profile object's own
layout (`+0x381` is the only field of it named here).

## A `Track` row (`0x088b4dcc`)

Confidence **88** (decompiled headless and through the bridge; the branch was not run live). The
function `Definition_IsUnlocked` calls for a row carrying a `Medal`: it takes the medal tier the
row asks (`0x088b5168`, comparing the four strings at `0x08a5240c` on: `any` and `Bronze` 2, `Silver` 1, `Gold`
0, anything else 3) and the row's class
(`0x088b4f88`: `asSelected` is the class being played, no `Class` is `0`, Vector), then:

1. a `Tournament` row (`+0x2c`, `0x088b50f8`) passes when that tournament's record at the class
   (`record + class * 0x21`) holds a byte at or below the tier;
2. else a `Track` row (`+0x28`, `0x088b5088`) passes when the circuit's record holds such a byte
   in **any of** the time trial at that class (`+0x654 + class * 0x21`), the race at that class
   (`+0x71a + class * 0x21`) or the Zone slot (`+0x6f9`, which has no class).

A fresh record reads `0xff`, so nothing passes. The disc's own `Track` rows name Zone circuits,
whose race and time trial slots stay empty; the packs' tournaments name race circuits with
`class="asSelected"` ([pure-campaign.md](../../../formats/pure-campaign.md), "The packs").
`oag_tables::pure_campaign::Unlock::met` follows this.

## Confirmed shape, and the one thing the executable does not say

The shipped file authors 17 rows and no `Exclusive` attribute, so they are ANDed
within a row and across rows (Pulse's `Definition_IsUnlocked` combine, which Pure's
parser shares by layout). Seventeen rows, three conditions, all modelled by
`oag_tables::pure_campaign::Unlock::met`.

## What is not determined

- **Settled 2026-12-08**: `MedalCount` counts stored golds, see
  [`MedalCount` counts golds](#medalcount-counts-golds-profile_countgolds-0x088b25e0). Earlier reading:
  **How the profile counts medals for `MedalCount`.** The tail raises the three
  counters on every award, repeat or not; whether `MedalCount` reads their sum, and
  whether a replay raises them again, was not traced (the evaluator of the
  `MedalCount` field was not found). The list counts each event's best medal once
  (**chosen, not measured**), so a replay cannot farm a gate.
- **Settled 2026-12-08**: a Championship medal at the class before, see
  [The class gate](#the-class-gate-classselection_build-0x0894b0f0). Earlier reading:
  **Which class opens when.** A fresh profile's `Class Selection` lists only Vector
  and Venom (PPSSPP capture, 2026-09-10); the gate is in code, not in
  `Definition.xml`. Read 2026-10-12 (`pure-campaign-authored`): the strings
  `Unlock Track`, `Unlock Liveries`, `Unlock Flash Class`, `Unlock Rapier Class` and
  `Unlock Phantom Class` (`0x08a7c800`..`0x08a7c85c`) are entries 6 to 10 of an
  eleven-entry reward-name pointer table at `0x08ab4a0c` (the pointers read `0x2787a0`..`0x278848`
  as addends), whose one code reference is `FUN_08951538` (`0x08951538`), a per-frame routine
  that shows the entry its index names and advances the index when one button (index 5) is
  pressed: the reward reveal. So the classes open as **rewards** (confidence 60). The
  menu attribute that hides an entry, `DisableEntriesBitField`, is parsed in the menu
  reader `FUN_088c76a0`; **what raises a reward, and who sets the class menu's bitfield,
  was not traced** (confidence under 50, so no renames). This build offers Vector and
  Venom from `Campaign::classes_at_start` and opens a later class on any tournament medal
  in the class before it (**chosen, not measured**).
- **The time trial's lap count.** `RaceTimes` is a whole-race figure; the list
  races a time trial at the mode's own default laps, which the 111.78 s check above
  agrees with, not a measured Pure figure.
- **The profile counters' own persistence** and the `Medal_%d` and `%s&Medal=%d`
  save strings (`0x08a7c41c`, `0x08a7db78`): the original saves through PSP
  save data; this project does not (modern saves).

## 2026-12-08 (`pure-unlock-re`): the class gate, the reward reveal and `MedalCount`

Read headless (`analyzeHeadless -readOnly -noanalysis` on `/pure/BOOT-psp-pure-usa.BIN`), then confirmed
on PPSSPP v1.20.4 (USA disc, software renderer, one boot from a Time Trial save state of a fresh profile,
debugger memory writes with the CPU running). Addresses are loaded ones. **Ghidra's data addends are not
`0x08804000 +` for this segment**: the class word the decompiler prints as `_DAT_00053530` is
`*(0x08b173c8 + 0x18)` = `0x08b173e0` in RAM (read off the relocated `lui a1,0x08b1; addiu a1,0x73c8;
lw a1,0x18(a1)` at `0x088b27ac`), and it read `1` during a Venom race.

### The profile's records (`Profile_FindRecord`, `0x088057ac`)

Confidence **88**. `(profile, name, out, unused)`: hashes `name` (`0x088947f0`) and walks the profile's
record list at `profile + 0x360` (`0x08805778`: node `+0x00` the hash, `+0x50` next), returning the node
`+ 0x64`; the fourth argument is never read (`0x0880571c` saves only `a2`). Walked live: each node carries
its name at `+0x04`, and the list holds the options (`Language`, `Skin`, ...), the 16 circuits, the teams,
the four tournaments **`Alpha`, `Beta`, `Classic`, `Championship`** and the music tracks. A tournament's
record is five class slots of `0x21` bytes; byte `+0` of a slot is the best medal at that class
(`0` gold, `1` silver, `2` bronze, `0xff` none; `Medal_Evaluate`'s tournament handler writes it), so
`record + class * 0x21`, class `0` Vector to `4` Phantom. On a fresh profile all five read `0xff`
(Championship record at `0x08fdb4c4` this boot).

### The class gate (`ClassSelection_Build`, `0x0894b0f0`)

Confidence **95**: decompiled, read as disassembly, and confirmed live. It is `Class Selection`'s build
(it looks up `Class Selection` and its `Single Player Redirect`/`Multiplayer Redirect` by name, then fills
the `Class` list). For class `i` from `0` to `4` it adds the row when any of these hold:

- the dev-unlock byte `*(*0x08b17794 + 0x381)` (or the devkit GPI bit) is set;
- `i < 2` (Vector and Venom are always offered);
- **`Championship`'s record at class `i - 1` holds any medal**: `lbu a0,-0x21(s3); slti a0,a0,3`
  (`0x0894b240`), with `s3` walking the record from `+0x21` in steps of `0x21`.

So **Flash opens on a Championship (Ascension) medal at Venom, Rapier on one at Flash, Phantom on one at
Rapier.** Gold, silver and bronze all count. The disc's rows chain the tournaments per class (`Beta` needs
an `Alpha` medal at the class being played, `Championship` a `Beta` one), so per class the route is Alpha,
then Beta, then the Championship.

**Confirmed live** (screens rebuilt by going back one screen and forward again; frames at 960x544):

| Written | `Class Selection` listed |
| --- | --- |
| nothing (fresh profile) | Vector, Venom |
| `2` at `Alpha + 0x21` and `Beta + 0x21` (bronze at Venom in both) | Vector, Venom (`Tournament Selection` at Venom now lists Alpha, Beta, Ascension) |
| `2` at `Championship + 0x21` | Vector, Venom, Flash |
| `2` at `Championship + 0x42` | Vector, Venom, Flash, Rapier |
| `0` at `Championship + 0x63` | all five |

The second row is the one that refutes the rule this build chose ("any tournament medal in the class
before"): two Venom tournament medals do not open Flash.

### The reward reveal (`ShowUnlocks_Build`, `0x089516b8`; `ShowUnlocks_Update`, `0x08951538`)

`ShowUnlocks_Build`, confidence **92** (decompiled; class, league and track entries confirmed live). The `Show Unlocks` screen's build
(vtable `0x08ac3980`, slot `0x08ac3a08`; it finds `Main Menu Redirect` and `Show Unlocks Root->Text`). It
clears a list of up to 32 `(definition, kind)` pairs at `screen + 0xe8` (count `+0x1e8`, shown index
`+0x1ec`) and fills it:

1. **Kinds 0 to 6** (`Unlock Billboard`, `League`, `Music`, `Skin`, `Team`, `Tournament`, `Track`, the
   entries of the name table at `0x08ab4a0c`): seven walkers `0x08a41734`..`0x08a420ac`, one per definition
   kind, each pushing every definition whose `Definition_IsUnlocked` result now differs from the byte it
   stored at `definition + 0xa0` before the race, and which carries a `PID` attribute (`0x088e0964`
   with `"PID"`, `0x08a7c860`).
2. **Kind 7, `Unlock Liveries`**: `Championship`'s record at Flash (`+0x42`) holds a medal now and did not
   before the race.
3. **Kinds 8 to 10, the classes**: with the class word `c` in `1..3`, `Championship`'s record at `c`
   holds a medal now and did not before: kind `7 + c` (Venom names Flash, Flash names Rapier, Rapier names
   Phantom). Only the class just raced is checked.
4. With the dev byte clear only; a devkit branch (`DAT_08aac8b0 == 0` and the GPI bit changed) pushes 7 to
   10 at once.

The "before" is `Unlocks_SnapshotBeforeRace` (`0x088b2770`, confidence **85**), called from `0x0880c068`
(the race object's constructor, reached from `0x088baeec`, which also writes the class word): it stores the
GPI bit at `0x08aafce6`, `Championship + 0x42 < 3` at `0x08aafce4`, `Championship + class * 0x21 < 3` at
`0x08aafce5`, and the seven `+0xa0` bytes (`0x08a39d54`..`0x08a3a5ac`). Read live at the start of an Alpha
Venom race with `Championship + 0x42` already written: `0x08aafce4 = 1`, `0x08aafce5 = 0`.

`ShowUnlocks_Update` (confidence **80**) shows entry `+0x1ec`: a class or livery entry (no definition) as
its table name alone, a definition entry as the table name joined with the definition's `+0x7c` name; the
button the input map calls `5` advances; past the last entry it sets the screen's redirect flag
(`+0x2c |= 2`).

**Confirmed live.** In that Venom race (snapshot `0x08aafce5 = 0`), `2` written at `Championship + 0x21`
mid-race, then pause, Quit: the game showed `CONGRATULATIONS!` / `YOU HAVE UNLOCKED:` / `FLASH CLASS` with
one `Confirm`, and Confirm went to `Main Menu`. **A quit from the pause menu passes through the reveal
too**, so it runs on every way out of a race, not only a finish.

### `MedalCount` counts golds (`Profile_CountGolds`, `0x088b25e0`)

Confidence **92** (decompiled, read as disassembly, confirmed live). `Unlock_MedalCountMet`
(`0x088b4f2c`, confidence **88**) is the `MedalCount` check of `Definition_IsUnlocked`:
`MedalCount <= Profile_CountGolds()`. That counter walks every tournament record's five class slots and
every circuit record, counting **gold only** (`sltiu a3,a3,1`, a byte equal to `0`, at `0x088b2660`,
`0x088b2700`, `0x088b2708`, `0x088b272c`): per class the time trial (`+0x654`) and the race (`+0x71a`) of a
race circuit, and the Zone slot (`+0x6f9`) of a Zone circuit (`definition + 0xf8 & 3 == 0`). It never reads
the `+0x74/+0x78/+0x7c` counters `Medal_Evaluate` raises. So a gate's `MedalCount` is a count of distinct
`(event, class)` golds, and a replay cannot raise it. **This corrects this build's reading** (any medal
counted): the Classic league needs 10 golds, not 10 medals.

**Confirmed live** (same boot, Vector, the Alpha circuits' records at node `+ 0x64`: Vineta K
`0x08fca0e4`, Modesto Heights `0x08fcac54`, Chenghou Project `0x08fcb7c4`, Blue Ridge `0x08fcc334`;
slots `+ class * 0x21 + 0x71a` race and `+ 0x654` time trial; every other record holding no gold):

| Written | `League Selection` (Single Race, Vector) |
| --- | --- |
| `1` (silver) in 12 slots | Alpha |
| `0` (gold) in 9 slots, the rest `0xff` | Alpha |
| a Vector race started with those 9, the 10th gold (`0x08fcb2a8`, Modesto Heights' time trial) written mid-race, pause, Quit | `Show Unlocks`: `CLASSIC LEAGUE`, Confirm, `KARBONIS TRACK`, Confirm, `Main Menu` |

So silvers do not count, the threshold is `>=` (`MedalCount <= golds`), and a reveal entry of a definition
kind reads `<name> <kind>`: the Classic league (`MedalCount="10"`) and Karbonis, the first Classic circuit
(`10`), in table order (league before track). The Classic tournament (`60`) did not appear.

### Liveries' gate, second reader (`FUN_08952504`)

Confidence **60**, not renamed (only its tail was read). A front-end build (two callers, `0x089520d8`,
`0x0895227c`) sets a flag at `screen + 0xe1` to `Championship + 0x42 < 3`, ANDs it in multiplayer with a
per-circuit `definition + 0xf8 & 1` test, ORs the dev byte, and when the flag is clear hides an item
(`+0x2c &= ~6` on the entry named at `0x08a7cb78`). That agrees with the reveal's kind 7: **liveries open
with a Championship medal at Flash**. Which item it hides was not read.

### Not read

- The PSP's `sceKernelGetGPI` devkit branches (PPSSPP reads zero).
- The real path, a Championship medal earned by racing: rests on `Medal_Evaluate`'s tournament handler
  (88, static) writing the slot this section read. To run it: at Venom, podium the Alpha, Beta and
  Championship tournaments (12 legs), then read `Championship + 0x21` and `Class Selection`.
- The EU pressing, statically only: its `Class Selection` build `FUN_0894ac68` carries the same test
  (`lbu a0,-0x21(s3); slti a0,a0,3` at `0x0894adb8`, 0x488 bytes before USA's). Not run live on EU.
