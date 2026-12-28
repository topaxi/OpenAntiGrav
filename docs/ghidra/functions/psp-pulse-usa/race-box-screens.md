# `TrackSelection` and `TeamSelection`, decompiled

Functions in `PSP_GAME/SYSDIR/BOOT.BIN` (Pulse PSP, UCUS-98712), image base
`0x08804000`.

This is the follow-up to the string archaeology on
[`docs/formats/race-setup.md`](../../../formats/race-setup.md): both screen
classes were unreachable by cross-reference until the PSP relocation patch
landed (2026-09-07, see `HANDOVER.md`'s "Traps that are live"). With it
applied, `get_xrefs_to` on both class-name strings resolves cleanly -
`s_TrackSelection_08a84a00` to `0x088ee9f8`, `s_TeamSelection_08a84688` to
`0x088eb8e8` - and both classes decompile in full. **Nothing here is
runtime-verified**; every score below is capped by the confidence rubric's
70-84 "Probable" band unless stated otherwise.

## The registration pattern

Both classes register the same way the `Movie` widget does
([frontend-video.md](frontend-video.md)): a global-constructor-style function
with no callers found by `get_xrefs_to` (consistent with a `.ctors`/init-array
table Ghidra does not track as a call), that

1. inserts the class into a name-sorted registry (`FUN_0888fc68`, confidence
   73 - full body read, but the registry's own consumer, presumably the
   screen factory that looks a class up by name when the front-end XML says
   `type="TrackSelection"`, was not traced),
2. sets the object's vtable pointer directly (`DAT_08ad0ce4` for
   `TrackSelection`, `DAT_08ad0b04` for `TeamSelection`), and
3. prepends the object to a second, generic linked list (`FUN_08971afc`,
   not renamed - it is a plain list-prepend used by every registered
   widget and screen alike, so it carries no class-specific evidence).

| Address | Name | Conf |
| --- | --- | ---: |
| `0x088ee9f8` | `TrackSelection_Construct` | 75 |
| `0x088eb8e8` | `TeamSelection_Construct` | 75 |
| `0x0888fc68` | `ScreenClass_Register` | 73 |

## The vtable: eight slots shared with `Movie`, more shared between the two screens

Both classes' vtables were read directly (`read_memory`, 128 bytes each) and
compared word-for-word against `Movie`'s (`0x08acdacc`). Every vtable in this
binary follows the same odd layout: **each slot is 8 bytes, a zero word
followed by the function pointer**, not 4 bytes as a plain MIPS vtable would
be. Confirmed identically on all three vtables inspected; the reason for the
zero word (RTTI companion word, a this-adjustor always zero for
single-inheritance calls, or a `struct { int; void*; }` pair) was not
determined.

Eight slots (word indices 3, 5, 7, 11, 15, 19, 21, 23) hold the **identical**
function pointer across `Movie`, `TrackSelection` and `TeamSelection` -
`0x089444d0`, `0x0894479c`, `0x089447a4`, `0x089447f4`, `0x0894484c`,
`0x08944864`, `0x089449a4`, `0x08944a30` - a common root class's virtuals
(destructor variants, `IsA`, and similar - none traced). Two more slots
(word indices 13 and 25: `0x08944804`, `0x08944a94`) are shared between
`TrackSelection` and `TeamSelection` but **not** `Movie`, consistent with an
intermediate `Screen` base class that `Movie` (a widget) does not inherit
from. Neither was traced either.

The remaining four slots diverge per screen, and that divergence is where
the actual screen behaviour lives:

| Slot (word idx) | `TrackSelection` | `TeamSelection` | Role |
| --- | --- | --- | --- |
| 9 | `0x088ed7dc` | `0x088eab14` | `Update`, called once a frame |
| 27 | `0x088ed4f4` | `0x088e9ab8` | scalar deleting destructor |
| 29 | `0x088ed63c` | `0x088e9c00` | `OnEnter` |
| 31 | `0x088ed6cc` | `0x088e9e5c` | `OnExit` |

## `TrackSelection`

| Address | Name | Conf | Role |
| --- | --- | --- | --- |
| `0x088ed63c` | `TrackSelection_OnEnter` | 74 | resets the cached selection index to `-1`, seeds `+0xd8` from the current `Mode` global |
| `0x088ed7dc` | `TrackSelection_Update` | 80 | up/down cycling with a 0.25 s repeat, list (re)build on a state-change flag |
| `0x088edf3c` | `TrackSelection_PopulateList` | 80 | builds the reachable-circuit list; see below |
| `0x088ee2f8` | `TrackSelection_ApplySelection` | 80 | loads the preview mesh and the per-mode stat panel for the newly selected circuit |
| `0x088ed6cc` | `TrackSelection_OnExit` | 80 | writes the chosen circuit's name into the `Track` front-end global |
| `0x088ed4f4` | `TrackSelection_Destruct` | 72 | restores the base vtable, frees |

### The info panel's three rows, read 2026-10-29 (`0x088ee2f8`'s tail, `0x088ede50`, `0x088edd60`)

Two row setters, both taking `(screen, widget name, label id, value)`:

| Address | Name | Confidence | What it does |
| --- | --- | --- | --- |
| `0x088ede50` | `TrackSelection_SetIntRow` | 88 | sets `"<name> Title"` to the label id (through `0x088cd0f4`), then the row text to `"%d"` of the value (`0x08a8491c`), or `--` (`0x08a84920`) when it is 0 |
| `0x088edd60` | `TrackSelection_SetTimeRow` | 88 | the same label write, then the row text to the formatted time (`0x088196e4`), or `-.--.--` (`0x08a84914`) when the value is `0` or `0xffff` |

`TrackSelection_ApplySelection` calls them per mode (`local_38`, the `Mode` name resolved by
`GameMode_FromName`): modes `3`/`9` and `5` put the distance in `Info1`, the lap record
(`IG_HUD_LAP_REC`, a `u16` at `+0x348`/`+0x288` of the profile's per-circuit record) in `Info2` and
the race record (`ER_RR`, a sum over five `u16`s) in `Info3`; mode `10` shows `Info1` and `Info2` with
`Info3` blanked; mode `6` (Zone) shows `Info1`, a second integer in `Info2` (label at `0x08a849dc`)
and `ER_ZONE_SCORE` in `Info3`; **every other mode moves the distance to `Info2` and blanks `Info1`
and `Info3`**. Confidence 85 (decompiled; the modes are `GameMode_FromName` indices, not named
here).

The label at `0x08a849dc` is the string `zone` (read from `BOOT.BIN` of `pulse-psp-usa`, followed
by `ER_ZONE_SCORE`); the language table keys the row `Zone`, so the lookup is not case sensitive
(confidence 75: the string is read, the lookup's folding is inferred from the label resolving).

**The label is `MSC_DISTANCE`, not the XML's `IG_HUD_DISTANCE`.** The class passes the id to the
setter, so the authored `<Text name="Info1 Title" idstring="IG_HUD_DISTANCE">` is overwritten at
run time; the English table's `MSC_DISTANCE` is `Distance(m)`. Confidence 90.

**The distance is the circuit's authored `<Physical Length>`, not a measurement.** Its value is
`*(int *)(definition + 0xdc)`; `TrackStats_Load` (`0x088c45b0`, opens `<location>\stats.xml`, or
`stats_reversed.xml` for a reversed entry) feeds each child element to `TrackStats_ParseElement`
(`0x088c46f8`), whose `Physical` branch reads the `Length` attribute with `Xml_AttributeAsInt` into
`+0xdc`. `Data\Environments\16_Track\stats.xml` authors `Length="5178"`; the three fresh-profile
circuits print `5178`, `5350` and `4419`, which `oag_raceplay::authored_length` reads exactly. This
retires the long-standing "ours is 1.7 to 2.3 per cent short of the screen" note: the screen never
summed a curve. Confidence 95 (decompile, the disc's file, and the capture agree on three circuits).

### The footer ticker's message choice, read 2026-10-29 and live-checked 2026-11-19 (`0x088d0e3c`)

`FUN_088d0e3c` (`0x088d0e3c`, `Ticker_PickMessage`, 90) builds the next message. A first call to `0x088d0fe0`
(`Ticker_FindUnseenUnlock`, 70) looks for unseen content (new tracks, skins, concept ships, grid: the
`TKR_FYI*` family, flags at `+0xd0..+0xf4`); otherwise it loops: `0x088d1384` (`Ticker_AdvanceWeighted`, 90) draws the next item with
**`rand() % total`** over per-item weight ranges (`+0xb0` width, `+0xb8` start; total at `+0x104`),
again while it is the item it drew last (a draw that failed to build counts: `+0xcc` is set before the
builder runs), then the item's class (`+0xa8`) picks a builder, and the loop repeats until a builder returns a message.
`0x088d22ac` (`Ticker_BuildStatMessage`, 90), the `GenStats` builder, formats a lifetime statistic from the profile's stat table
(`*(0x08b31774) + 0x11c + slot * 4`, slot at item `+0xac`) through the item's own `%d`/`%s`/`%.2f` string;
**a statistic that is 0 yields no message and the loop draws again**, and for the six per-mode time items (`TKR_SRTIM`, `TKR_SLTIM`,
`TKR_TTTIM`, `TKR_TOURTIM`, `TKR_ELIMTIM`, `TKR_ZTIM`) a 0 statistic is replaced by the matching `TKR_NO*` tip. Every other time item
(`TKR_HTHTIM`, `TKR_MENTIM`, ...) at 0 says nothing.

**The items are authored.** `Data\Plugins\news\Definition.xml` (`PI_News`, 124 rows on both PSP pressings, 121 on PS2 with no `TKR_FYISL`,
`TKR_FYIZONE` or concept-ship row) is the list; the loader `0x088c1ad8` (`NewsItem_ParseValues`, 90) fills the object a
constructor `0x088c18e0` (`NewsItem_Construct`, 85) zeroes (so an attribute left out is 0):

| Attribute | Field | Values |
| --- | --- | --- |
| `NewsID` | `+0xa0` | the string-table id of the message |
| `NewsFormat` | `+0xa4` | table `0x08ab1a40`: `int` 0, `float` 1, `time` 2, `floattime` 3, `percent` 4, `string` 5 |
| `NewsClass` | `+0xa8` | table `0x08ab1a78`: `GenStats` 0, `Profile` 1, `TeamStats` 2, `TrackStats` 3, `Unlockable` 4 |
| `NewsMember` | `+0xac` | the statistic slot (`GenStats`), the favourite (`Profile`), the team or track index, the unlock flag |
| `NewsFrequency` | `+0xb0` | the draw width: weight is this plus 1 |
| `NewsMax` | `+0xb4` | the divisor of a `percent` row (no row uses it) |

`0x088d0d88` (`Ticker_AssignWeights`, 90) lays the items end to end: an item's start is the running total, the total grows by
`frequency + 1`, and an `Unlockable` row gets start `-1` (`+0xb8`) and so is never drawn (its `-1` frequency adds nothing). All 124
rows author frequency 0 but `TKR_FYIZONE` and `TKR_FYISL` (1) and the four unlock rows (-1): the draw's total is **122**, which is what
`+0x104` reads live. **A row naming no class is `GenStats` member 0**: those two messages show only once the speed-pad count (`TKR_SUP`) is
above 0. Builders by class: `GenStats` `0x088d22ac`; `Profile` `0x088d142c` (`Ticker_BuildFavouriteMessage`, 85: shown unless the 32-byte
string at `profile + 0x3c + member * 0x20` is the localised `MSC_NONE`); `TeamStats` `0x088d1510` (`Ticker_BuildTeamMessage`, 80: laps,
time and loyalty of one team); `TrackStats` `0x088d16f8` (`Ticker_BuildTrackMessage`, 75: laps and time of one circuit);
`0x088d18b8` (`Ticker_FormatDuration`, 90) prints a time as `H hours M mins` over an hour, `M mins S seconds` under one, each word
singular at exactly 1 (`MSC_SEC`, `MSC_MIN`, `MSC_HOUR`).

**The favourites are derived, not counted.** `0x08808f04` (`Profile_RefreshFavourites`, 85) resets the seven favourite strings to `MSC_NONE` and
fills them from the profile's own records: `0x088092fc` the team with the greatest `+8` (`Profile_PickFavouriteTeam`, 80), `0x08809424` the
circuit with the greatest first word (`Profile_PickFavouriteTrack`, 80), `0x0880954c` the speed class (`Profile_PickFavouriteSpeedClass`, 80),
`0x0880964c` **the music track with the greatest play count** (`Profile_PickFavouriteMusic`, 90: a 4-byte record per track, a `u16` count, the
first on a tie, the name copied into a 30-character field; the same loop sums the counts into stat slot 69, `TKR_SONGS`, at `+0x230`),
`0x088097e0` the event (`Profile_PickFavouriteEvent`, 70) and `0x0880b794` the weapon (`Profile_PickFavouriteWeapon`, 80). The profile
(`0x08809e48`, `Profile_Deserialize`, 80) is: name `+0x44c` (11 bytes), **the footer tag `+0x457` (4 bytes: `AAA` on a fresh profile)**, the statistics `+0x11c`
(800 bytes, 200 words), then keyed records. `0x08b31774` holds the pointer (`g_profile`, 90).

**Where the statistics are incremented is not read.** The `u16` count of a music record and the 200 slots have writers this lane did not
trace (the menu music is a playlist, so a song counts when it starts; the profile record of a fresh profile that only sat in the menus read
`6 songs`). Open.

**The motion** (`0x088d1e04`, `Ticker_Update`, 85; set up by `0x088d1a64`, `Ticker_Init`, 75): two 0x114-byte text records from `+0x108`
(`+0x00` active, `+0x04` head x, `+0x0c` minus the text width, `+0x10` the text), a message enters at the viewport's width (370) and moves left `+0x330` =
1.0 pixel per update, the other record activates when the tail reaches `+0xb4` = `(int)(width - width * 0.25)` = 277, and a record that has
left is refilled at once with the next draw. So `+0xcc` is the item drawn **last**, which is the message waiting in the idle record, not the
one on screen. Read live from PPSSPP on Team Selection: `+0xc8` = 124, `+0x104` = 122, `+0xb4` = 277, `+0x330` = 1.0, the item array's
rows in file order (index 71 read `TKR_TOURTIM` with its tournament tip in the record), the item fields as above.

So the original's choice is **a weighted random draw among the items that have data**, not an order or a start index, and the data is a
lifetime statistics table the profile accumulates, menu music included: that is why a fresh profile that has only sat in the menus shows
`6 songs` / `Your most listened to music track is ...`. Ours: `oag_ui_screens::news` (the draw and each message),
`oag_game::records` (the counters this build can count, filed in the records file per title), `docs/tools/compare-page.md`, "`menu-team`".

### `TrackSelection_PopulateList` closes "what populates the track list is unread"

`docs/formats/race-setup.md`'s open item is answered: `FUN_088edf3c`

1. seeds `+0xd8` (the current `Mode`, read once via the `Mode` front-end
   global on first entry) if not already set,
2. frees the previous list and collects **every** `PI_Track` definition
   through a generic allocate-and-grow helper (`FUN_088895b8`, not renamed -
   its allocation tag reads `"file"`, a source-location debug tag rather than
   a class name, so it carries no evidence of being track-specific beyond
   this call site),
3. keeps an entry only if `Definition_IsUnlocked` (`FUN_0888e29c`, 72 -
   see below) passes **and**, when `Mode == 6`, a second per-track byte flag
   at `+0x16e` is also set - this is the mechanism behind
   `race-setup.md`'s "why Custom Race offers three circuits": it is not
   only the absence of `<Unlock>`, it is a *second*, mode-gated flag that
   happens to be set on exactly those same three tracks. `Mode == 6` was not
   independently confirmed to mean "Custom Race" (no enum table was located),
   so read that identification at 55, below the naming floor - the
   PopulateList mechanics that use it are read directly from code and score
   higher on their own,
4. restores the previously-chosen circuit's index by name from the `Track`
   global if it is still present in the filtered list, and
5. runs a bubble-style adjacency sort that groups a track's `Black`/`White`
   pair together and always orders the entry whose name matches `Black`
   before the one matching `White` - the first **direct evidence** for how
   the two runs end up adjacent in the wrapping list `race-setup.md`'s
   PPSSPP capture already walked.

### `Definition_IsUnlocked` and the two-axis unlock read

`FUN_0888e29c` (confidence 88, `Definition_IsUnlocked`; raised from 72 on 2026-10-02 by the full decompile below) reads:

- `+0x99`: a hard-hidden byte: nonzero always fails.
- a "cheat/dev unlock" global (`sceKernelGetGPI() & 1`, or a flag byte at
  `DAT_08b31774+0x45f`): if set, everything is unlocked. **Confirmed live
  2026-09-29**: `DAT_08b31774` holds a pointer (the profile object), and
  writing `1` to the byte at that pointer `+0x45f` in PPSSPP makes Track Select
  offer all 24 circuits - see
  [ppsspp-debugger.md](../../../reverse-engineering/ppsspp-debugger.md#every-circuit-not-three-the-dev-unlock-byte-2026-09-29).
- otherwise it walks a linked list at `+0x9c` - the `<Unlock>` rows
  `race-setup.md` already reads from `Definition.xml` - and calls nine
  callees per row: the context filter `Unlock_ContextMet` (`FUN_0888e6e8`),
  four guards (`Unlock_MedalValue`, `Unlock_MedalCountValue`,
  `Unlock_LoyaltyValue`, `Unlock_GridName`) and four predicates
  (`Unlock_MedalMet`, `Unlock_MedalCountMet`, `Unlock_LoyaltyMet`,
  `Unlock_GridPointsMet`). All nine are traced; the table and the
  combine law are under
  [The nine row-loop callees](#the-nine-row-loop-callees-traced-2026-11-20).
  (An earlier version of this passage read the combine as "named entries OR,
  empty-name entries AND"; the code is the `Exclusive` split below.)

**Traced 2026-10-02 (headless decompile of `/pulse/BOOT-psp-pulse-usa.BIN`),
confidence 88: the row combine and the `Team` row.** Per `<Unlock>` row
the loop first runs `FUN_0888e6e8`, the **context filter**
(`Unlock_ContextMet`): a row naming `ClassIs`, `TeamIs`, `TrackIs`,
`TournamentIs`, `ModeIs` or `GridIs` (row fields `+0x8..+0x1c`, see
`Definition_ParseUnlock` in `race-campaign.md`) applies only when each
matches the live front-end global of the bare name, case-insensitively; a row
that does not match is skipped. Then:

- **Non-`Exclusive` row** (`*row == 0`): each condition the row names
  (`Medal`, `MedalCount`, `Loyalty`, `Grid`) is ANDed into a running result
  that starts true.
- **`Exclusive` row**: the result is set false, then the four `*_Met`
  predicates are tried in order and **any one passing returns true at once**.
  So `Exclusive` rows are **alternatives**: a variant with an own-team row and
  a `Team="any"` row is unlocked when *either* holds. A failed `Exclusive`
  row leaves the item locked unless a later row passes.
- No rows at all: unlocked.

`Unlock_LoyaltyMet` (`0x0888ea30`, now confirmed in full): the row's
`Team` string is compared against the literal `any` (`0x08a7d5ec`).
For `any` it collects every team definition (`FUN_088892d8`, a
grow-until-it-fits enumerator over the team class, 100 entries then +20) and
returns true as soon as **one** team's per-team record word (`record+8`, the
total `Loyalty_AccumulateTotal` writes) is `>=` the row's `loyalty`. It is
therefore **the best single team, not the sum**: two teams at 40,000 do not
meet a 60,000 `any` row. For any other name it looks up that team's record by
`Libc_HashString(name)` and compares the same word. A team with no record
fails (a zero requirement is also a fail - `Unlock_LoyaltyValue` returning 0
makes the predicate false).

**How the original presents a locked variant: absent.** `TeamSelection_BuildLiveryList` (`0x088ea08c`)
builds `Team Selection`'s list as each team that passes
`Definition_IsUnlocked(team, 1)`, then a null-skin entry (`Classic`), then
each child definition that passes `Definition_IsUnlocked(child, 1)`; the
second argument of 1 also requires a class-level virtual check
(`vtable+0xd4`) that is not read. A locked skin is simply not appended, not
greyed and not priced. `TeamSelection_Update` draws the `Loyalty` block with
`FEScreen_SetStatBar(screen, "Loyalty", total, 100000, 150)` - see
`FEScreen_SetStatBar` above: the number beside the bar is the selected
team's own total and the bar is `150 * min(total, 100000) / 100000` pixels in
integer arithmetic. Not run live on PPSSPP: the static read is unambiguous
and the lane drew no breakpoint.

### The nine row-loop callees, traced 2026-11-20

Headless-bridge decompile of `/pulse/BOOT-psp-pulse-usa.BIN`. The nine callees
`Definition_IsUnlocked` (`0x0888e29c`) makes per `<Unlock>` row, in call order
(the first eight already have pages and `names.tsv` rows in `race-campaign.md`;
the new row is the first):

| Address | Name | Conf | Law |
| --- | --- | ---: | --- |
| `0x0888e6e8` | `Unlock_ContextMet` | 84 | Returns 0 unless every context field the row names equals the live front-end global of that name (`strcasecmp`, fetched by `FUN_08888de4(name, 0)`): `+0x08` `Class`, `+0x0c` `Team`, `+0x10` `Track`, `+0x14` `Tournament`, `+0x18` `Mode`, `+0x1c` `Grid`. An absent field passes. |
| `0x0888ef80` | `Unlock_MedalValue` | 85 | `Medal` string to ordinal, absent `0xff` (guard). |
| `0x0888e86c` | `Unlock_MedalMet` | 72 | `0xff` fails; a saved medal at least that good for the row's track/tournament (helpers `FUN_0888ed4c`, `FUN_0888ee54` unnamed). |
| `0x0888f034` | `Unlock_MedalCountValue` | 80 | `MedalCount` (guard, 0 = absent). |
| `0x0888e9e0` | `Unlock_MedalCountMet` | 80 | 0 fails; `required <= FUN_0888a414()` (profile total medals). |
| `0x0888f064` | `Unlock_LoyaltyValue` | 82 | `atoi(Loyalty)` at `+0x40`, 0 when absent (guard). |
| `0x0888ea30` | `Unlock_LoyaltyMet` | 82 | 0 or no team name fails; `Team="any"` (`0x08a7d5ec`) is the best single team, else that team's record word (`record+8`) `>= required`. |
| `0x0888ef1c` | `Unlock_GridName` | 82 | `Grid` at `+0x30`; `asSelected` (`0x08a7d5f0`) resolves to the live `Grid` global; null when absent (guard). |
| `0x0888ebd8` | `Unlock_GridPointsMet` | 85 | Null grid name fails; the named `PI_Grid` (case-insensitive) must have `Grid_PointsEarned >= RequiredPoints` (`+0xa4`). |

`Unlock_TeamName` (`0x0888edfc`, 78) is the same indirection for the loyalty
`Team` (`+0x24`): absent or `asSelected` is the live `Team` global.

**Combine law** (`Definition_IsUnlocked`, read from the full decompile, 88):
state `ok` starts true, `chain` starts true. Per row, after
`Unlock_ContextMet` passes:

- Row **not** `Exclusive`: for each of Medal, MedalCount, Loyalty, Grid whose
  guard returns non-empty, `ok = chain & Met(row)` and `chain = ok`. A row naming
  none of them changes nothing.
- Row `Exclusive` (the string `Exclusive` equals `true` or `1`,
  `0x08a7d688`/`0x08a7d690`, case-insensitive): `ok = chain = false`, then
  `MedalMet`, `MedalCountMet`, `LoyaltyMet`, `GridPointsMet` in that order,
  **any** passing returns true from the whole function at once. The `*Met`
  calls here are unguarded, which is safe because each re-checks its own
  field (`0xff` / 0 / null name).
- The result is `ok`. So a failed `Exclusive` row poisons `chain`: a later
  non-`Exclusive` row can no longer restore `ok`, only a later `Exclusive` row
  that passes can.
- `TimePlayed` (`+0x3c`) is parsed by `Definition_ParseUnlock` and read by no
  predicate in this loop: it never gates anything on Pulse PSP (80).

**The two-axis reading, checked against code: holds, with a refinement.**
There is one evaluator and no "circuit axis" or "craft axis" in the code. The
axes are what the data authors. Census of `Data\Plugins\PI001\Definition.xml`
on Pulse USA (`oag-wad cat data/images/pulse-psp-usa.chd:PSP_GAME/USRDIR/Data.wad
'Data\Plugins\PI001\Definition.xml' --expand`): 85 `<Unlock>` rows, every one
of two shapes: 21 `<Unlock Grid="GridN">` (non-`Exclusive`), all on `PI_Track`
(24 tracks, 3 without a row); 64 `<Unlock Team="..." loyalty="N"
Exclusive="true">`, 32 on `PI_TeamModel` and 32 on `PI_ModelSkin`, two per leaf.
No row authors a `*Is` context, `Medal`, `MedalCount` or `TimePlayed`.
Confidence 90 on the code law (decompile, two callers walked:
`TrackSelection_PopulateList` and `TeamSelection_BuildLiveryList`), 90 on the census (exact
counts from the shipped file, not runtime).

**Ours against the law (`oag_game::unlock`, `oag_raceplay::catalogue`).**
Equivalent on every shipped Pulse row; nothing to wire:

- Tracks: `Gate::offers` evaluates the one `Grid` row through
  `race_campaign::grid_points_met` (`Unlock_GridPointsMet`).
- Variants: `loyalty_unlocked` implements the `Exclusive`/non-`Exclusive`
  combine for the loyalty condition, including the poisoned `chain`
  (`unlocked = false` is never restored by a later plain row), and `any` as the
  best single team.
- Where ours would diverge on data the disc does not ship: a track with two
  rows or an `Exclusive` grid row (ours reads one `unlock_grid`); any row with a
  `*Is` context, `Medal`, `MedalCount` or `Grid="asSelected"`; a row with no
  `Team` (original: the selected team, ours: no team, locked). Pure authors
  `MedalCount`/`Track`/`Tournament` rows and is its own lane
  (`pure-campaign.md`).
- Not modelled and not traced: the `+0x99` always-hidden byte (zeroed by
  `FUN_0888e1dc` at `0x0888e218`; the other writers are in a different class)
  and the class-level `vtable+0xd4` virtual that `Definition_IsUnlocked(x, 1)`
  adds.
- PS2 and `psp-pulse-eu`: not checked, no program open on the bridge. Pulse
  EU and USA `Definition.xml` are identical (`race-setup.md`, census).

### `GSDisableEntriesBitField` and `DisableEntriesBitField`, 2026-11-20

Two attribute strings, parsed side by side by two XML element readers:

| Reader | Address | Strings | `Values` writes | `Entry` handling |
| --- | --- | --- | --- | --- |
| list widget (`ListWidget_ReadElement`, 75) | `0x088a9f3c` | `0x08a7f3d8`, `0x08a7f3f0` | `DisableEntriesBitField` to `+0xf8`, `GSDisableEntriesBitField` to `+0xfc` (both `Xml_AttributeAsIntHex`) | **tests `+0xf8`** |
| a menu-class reader (unnamed) | `0x088b5a60` | `0x08a80198`, `0x08a801b0` | same two offsets | does **not** test either; creates every entry |

In the list reader the running index is the global `DAT_08ab17d0`, reset to 0
at the end of each `Values` element and incremented per `Entry`. An `Entry`
is built only when `(+0xf8 & (1 << index)) == 0`; otherwise it is skipped (the
counter still advances). So **bit N of `DisableEntriesBitField` removes entry N
at parse time** (84; the old "read as bit N disables entry N, 72" is now code,
for the plain attribute). The consumer of `+0xfc` is **not located**: the
nearest `lw 0xfc(...)` candidate, `FUN_088a7a5c`, is a draw routine for a
different widget (it uses `+0xfc` as a depth flag). The class that holds
`+0xfc` may test it elsewhere (a hypothesis under 50, no rename).

What the disc authors, from `Data\Plugins\PI001\GUI\RaceBox_Definition.xml`
(PSP USA): **only the `GS` form, twice**: the `Mode` list's `Values`
`GSDisableEntriesBitField="0xFA"` (seven entries: Arcade 0, Head2Head 1, Time
Trial 2, Speed Lap 3, Tournament 4, Zone 5, Elimination 6) and the `RBMode`
menu's `0x06`. Zero plain `DisableEntriesBitField`; `Selection_Definition.xml`
has neither. Corroboration from play: the 2026-08-10 PPSSPP observation
(`race-setup.md`, Weapons row) reached Time Trial, Speed Lap, Zone and Head to
Head in the PSP's Single Player list, which `0xFA` would remove if the PSP
applied it as a disable mask. So on PSP **the `GS` mask does not remove the
`Mode` entries**: the entry loop tests `+0xf8` only, and `+0xf8` is never
authored (conf 80: code plus the capture). "GS" reads as a PS2 (Graphics
Synthesizer) variant; whether the PS2 build's equivalent loop tests the `GS`
value and so prunes the `Mode` list (Split Screen V's three-entry `0xFA` keeps
Arcade and Head2Head and drops Tournament, which fits) is the open question,
PS2 not checked here. Ours parses neither attribute and shows all seven modes,
which matches the PSP.

### `Top->Ship` has a confirmed referent after all

`race-setup.md` recorded `Top->Ship` as "no confirmed referent" from a
bounded live-capture probe. `TrackSelection_ApplySelection` resolves it:

```c
iVar3 = FUN_08890f30(*(int *)(param_1 + 0xf0) + 0x168, "Top->Ship", 0);
```

`param_1 + 0xf0` is **not** a static screen widget - it is the *currently
selected track definition object*, replaced every time the selection
changes (the old one is torn down via `FUN_088c4410` first). So `Top->Ship`
is a node inside **each track's own dynamically created preview scene**, not
a persistent widget on the `Track Creation` screen itself - which is exactly
why no button probe on the static widget tree ever found it. Once resolved,
the node is fed the mesh path `race-setup.md` already confirmed
(`%s\FE\%s.vex`, forward/reverse) through `FUN_089724b4` (sprintf) and
`FUN_088b9200` (a model-source setter, not independently named here).
Confidence 78 for the mechanism - unambiguous decompilation, matches the
already-confirmed path template exactly, not runtime-verified. The name
`Top->Ship` most likely survives from a shared preview-scene template also
used for an actual ship (compare `TeamSelection`'s equivalent node, named
`Info->Ship`, which *does* hold a craft) rather than describing what this
screen puts in it.

### The hexagonal window is a per-circuit `screen.xml`, and it shows stills

Read 2026-09-10, off the same function. Every branch of
`TrackSelection_ApplySelection` that changes the selection calls
`FUN_088c4410` on the definition object it just installed at `+0xf0`:

```c
FUN_088c4410(old_definition, "", 0);          // teardown of the previous one
...
if (definition->availableInZone /*+0x16e*/ == 0 || mode != 6)
    FUN_088c4410(definition, "Info", 0);
else
    FUN_088c4410(definition, "Zone", 0);
```

The strings at `0x08a84948`/`0x08a84950` are `Zone` and `Info`. The callee -
now **`TrackDefinition_EnterScreenState`** (`0x088c4410`, confidence 78) -
reads:

1. if the definition has no state machine at `+0x168`, return;
2. `StateMachine_FindState(+0x168, name)`; when the state is **not** there
   and `name` is non-empty, load a file into the machine first:
   `"%s\screen_zone.xml"` of the definition's `location` (`+0x94`) when
   `availableInZone` (`+0x16e`) is set and the `Mode` global reads `6`,
   `"%s\MP_Screen.xml"` when the third argument is set (split screen), and
   `"%s\screen.xml"` otherwise - through `FUN_08891448`, now
   **`StateMachine_LoadXml`** (`0x08891448`, 72: opens the file with
   `Xml_OpenFile`, allocates a state under the named parent and feeds every
   root element to `FUN_0889165c`);
3. `StateMachine_TransitionTo(+0x168, name, ...)`.

So the `Top->Ship` node of the previous section is a node of **that file**,
and the file is on the disc: `Data\Environments\16_Track\screen.xml`
(2,204 bytes on `pulse-psp-usa.chd`, dictionary-compressed like every other
front-end XML), plus `screen_zone.xml` and `MP_Screen.xml` beside it. Its
`<Screen name="Top">` holds the `<Mode3D><Model name="Ship">` the outline
ribbon is loaded into (`Src="%s\FE\forward.vex"`, `x=0 y=-300 z=-3700
RotX=1.5 RotY=0.1`, `OriginX=-145 OriginY=13 nearZ=1000 farZ=5000`) and,
under it, **a chain of `Info` states two seconds apart, each one nested
inside an anonymous `Screen` carrying one more `Image`**:

```text
Info -> Info2 -> Info3 -> Info4 -> Info3 Close -> Info2 Close -> Info
  1        2        3        4          3             2         cards
```

The cards are `%s\FE\image_01.mip` .. `image_04.mip` at `(50,70)`,
`(43,65)`, `(36,60)`, `(29,55)`, each card after the first over a
`Data\FE\Images\track_sel_shadow.mip` four units down and right of it,
`0xCF000000`. **The window shows stills, not a flythrough** - the reading
`race-setup.md` recorded off two captures a second apart was two different
stills, and the "stack of frames" visible in one of them is the chain three
deep. The hexagon is the still's own shape: `image_01.mip` is 256x128, 8bpp,
hex-cropped with its border baked in. Confidence 92 for the mechanism
(decompiled, and the file it names is on the disc and reads as described)
and 95 for what the window shows (the file's own content, drawn and
compared against the capture). Implemented in
`oag_ui_screens::picker::slideshow`; see `docs/ui/selection-screens.md`.

`FUN_088c4410` has four more callers (`FUN_088b09b4`, `FUN_088b12c8`,
`FUN_088ecb54`, `FUN_088ed05c`) besides `TrackSelection_OnExit`'s teardown -
untraced, presumably the tournament and split-screen track pickers, which
`MP_Screen.xml` and the PS2's `Track CreationSplit` screen both suggest.

The PS2 pressing's `screen.xml` (7,244 bytes, plain XML) is the same file
scaled onto its 640x448 grid - cards at `(67,115)`, `(57,107)` .. and the
shadow `301x211` - with **five** cards rather than four, and the `Zone`
chain (`zone_01.mip` .. `zone_05.mip`) authored in the same file rather than
in a `screen_zone.xml` of its own.

| Address | Name | Conf | Role |
| --- | --- | --- | --- |
| `0x088c4410` | `TrackDefinition_EnterScreenState` | 78 | loads `<location>\screen.xml` (`screen_zone.xml`, `MP_Screen.xml`) into the definition's state machine on first use, then transitions to the named state |
| `0x08891448` | `StateMachine_LoadXml` | 72 | opens a front-end XML file and adds its root elements as states under the named parent |

### The `Info Track %d.%d` layout hypothesis, still not settled either way

`TrackSelection_ApplySelection` switches on the `Mode` value cached at
`OnEnter` and picks one of two widget-count layouts via `FUN_088edc08`
(not traced further): a 2-widget layout for the default case (only
`Info1`/`Info3`, both cleared to blank) and a 7-widget layout for five other
`Mode` values, which additionally computes summed lap/stage records from a
handling-stats-shaped table (`FUN_088085d0`, not traced - **and that reading is
now corrected: it is the profile's saved-record store**, keyed by a definition's
name hash, so the summed figures are saved bests rather than handling stats. See
[`race-campaign.md`](race-campaign.md)). This dispatch is by
**`Mode`**, not by the circuit's own row-count property, so it neither
confirms nor refutes `race-setup.md`'s `Info Track %d.%d` = (count, index)
reading - it shows a *different* axis (which stat rows are shown) is
mode-driven, orthogonal to the still-open question of which numbered layout
template renders them.

## `TeamSelection`

| Address | Name | Conf | Role |
| --- | --- | --- | --- |
| `0x088e9c00` | `TeamSelection_OnEnter` | 72 | resets cached music-select flag, seeds `+0xd8` |
| `0x088ea08c` | `TeamSelection_BuildLiveryList` | 80 | fills the list the `skin` cycler steps and greys its arrows when it has one entry (below) |
| `0x088eab14` | `TeamSelection_Update` | 78 | craft/livery cycling, stat-bar refresh, Eliminator/Normal variant pick |
| `0x088e9e5c` | `TeamSelection_OnExit` | 74 | writes the pre-race music selection string, frees the roster list |
| `0x088e9ab8` | `TeamSelection_Destruct` | 72 | restores the base vtable, frees |
| `0x088ea6b8` | `FEScreen_SetStatBar` | 82 | shared bar-widget setter (see below) |

`TeamSelection_Update` is the single largest function in either class. Once a
team and craft are picked it:

1. resolves the four rating bars (`Speed`, `Thrust`, `Handling`, `Shield`)
   and the `Loyalty` bar through `FEScreen_SetStatBar`, reading the ratings
   off a per-craft record via `FUN_08808664` (offsets `+0xb4`/`+0xb8`/`+0xbc`/
   `+0xc0`) - a **different** table from the `<Handling>` XML
   [handling-stats.md](../../../formats/handling-stats.md) documents; this
   is a display-rating record, not the physics tuning block, and its own
   source file/struct was not located,
2. distinguishes three variant classes by comparing the screen's mode
   (`+0xd8`, seeded from `g_game_mode` by `TeamSelection_OnEnter`) against
   `6`, `8`/`0x12`, or neither. Corrected 2026-10-26: the first draft of
   this page had the strings swapped. **Mode `6` (Zone)** hides the `skin`
   cycler, shows `skin fixed` with the literal `Zone` (`0x08a8464c`), forces
   the four rating bars to `10` and previews the team's `Zone` model;
   **modes `8`/`0x12` (Eliminator)** show `skin fixed` as `Eliminator`, with
   the team's `Normal` model under the `Eliminator` skin
   ([`zone-mode.md`](zone-mode.md), [`ship-skin.md`](ship-skin.md)); every
   other mode shows the `skin` cycler, and
3. picks `"ER_SUG_SHIP"` vs `"ER_FOR_SHIP"` help text depending on whether
   the current craft appears on a per-team suggestion/forced-ship list
   (`FUN_08973424`), which is a live mechanism `race-setup.md` did not
   record at all.

`FEScreen_SetStatBar(screen, label, value, max, scale)` (confidence 82,
clean and unambiguous) sets a `<Text name="{label}">` to `%d` of `value` and
a sibling `<Image name="{label} Bar">`'s fill fraction to
`scale * min(value, max) / max` - the generic widget both `Speed`/`Thrust`/
`Handling`/`Shield`/`Loyalty` on `Team Selection` go through.

### The `skin` arrows are greyed when the list has one entry (read 2026-11-30)

`TeamSelection_BuildLiveryList` (`0x088ea08c`, headless decompile of the USA build) appends one entry per
unlocked definition and skin under the screen's `+0xe0`, counting them at `+0xfc`, writes the first entry's
name into its text, and then sets the four vertex colours (`+0xac`, `+0xb0`, `+0xb4`, `+0xb8`) of both
widgets named `skin left arrow` and `skin right arrow`:

- `*(+0xfc) == 1`: all four to **`0x1fffffff`** (white at alpha 31 of 255);
- otherwise: all four to `0xffffffff`.

Confidence **95** on the law: an unambiguous static read, and the PS2 pressing's GS dump shows both arrows
with vertex alpha 15 on the GS's 128-is-one scale on its single and split pages
([selection-screens.md](../../../ui/selection-screens.md#the-dim-skin-arrows)). Confidence **80** on the
name: what the whole function does with the list was not traced past its build.

### `Team Ship Help` is set per team from its own `HelpText` (read 2026-11-20)

`TeamSelection_Update`'s selection-changed branch (the one that rewrites the stat bars and the
`honey` counter) ends the counter write with three calls, at `0x088eb0c8`-`0x088eb0f4`:

```
state  = StateMachine_FindState(screen+0xcc, "Team Help", 1)     ; the Help screen nested in this one
widget = FUN_088906b0(state, "Team Ship Help", 1)                ; the widget by name
FUN_088cd0f4(widget, selectedTeam + 0x360, 0, 1)                 ; SetText, the helper TrackSelection_SetIntRow also uses
```

`selectedTeam + 0x360` is a 16-byte string field that `TeamDefinition_ParseElement` (`0x088c2a38`)
fills from the team's `HelpText` attribute (`Xml_AttributeAsString(attr, team + 0x360, 0x10)`, the
`HelpText` string at `0x08a810a0`): `MSC_TEAMDES_ASS` for Assegai, one id per team in
`Definition.xml` (`helpText="MSC_TEAMDES_<team>"`, 15 characters and a NUL). So the second paragraph of
`Team Help` is the **selected team's own description**, set each time the selection changes, and the
`MSC_TEAMDES_ASS` its XML authors is only the default the widget opens with. `FUN_088cd0f4` is the
same setter the screen uses for the string ids `ER_SUG_SHIP`/`ER_FOR_SHIP` and
`TrackSelection_SetIntRow` uses for a label id, so the field is an id the text widget resolves
(80), not a literal sentence. The first paragraph (`Main Help`, `MSC_HELP_RC_SS`) has no setter.

Confidence 90 that the paragraph is set per selected team from `+0x360`; 90 that `+0x360` is the team's
`HelpText`; 80 that the widget resolves the id through the string table rather than drawing it. No
function was renamed.

**PS2 (`SCES_547.48`, `/pulse/SCES_547.48-ps2-pulse-eu`): the same code, an empty field.** Its
`TeamSelection_Update` (`0x001bd368`, read as `FUN_001bd368`) picks the Help screen's name with the
split flag `DAT_002dab3c` (`Team HelpSingle` or `Team HelpSplit`, `strcpy` to `0x0027fbc8`, the
constructor `0x001bd258` seeds the same global) and ends the same way (`FUN_00182f98` finds that
state, `FUN_00181090` the `Team Ship Help` widget at `0x002b6158`, `FUN_001a8a70` sets its text
from `selectedTeam + 0x378`). `+0x378` is filled from the `HelpText` attribute by the team parser
`0x0019ea78` (`Xml_AttributeAsString(attr, team + 0x378, 0x10)`; the `HelpText` string at
`0x002afeb0`), but the PS2's `Definition.xml` authors **no** `helpText` on any of its twelve
`PI_Team`s, so every team writes an empty string: the second paragraph of the PS2's Team Help is
blank (90 for the code, 90 for the data). The XML's `MSC_TEAMDES_ASS` there is only the widget's
default before the first write. Our `Team Ship Help` follows both pressings
(`pulse_psp_team_help_describes_the_selected_team`, `pulse_ps2_team_help_has_no_team_paragraph`).

**What presents `Team HelpSplit`.** Nothing in either file: the split page has the name, the update
code checks whether it is the present screen (`strcasecmp(present, 0x27fbc8)` at `0x001bd3f8`
onward) and the XML has a `Watch` on the four directions for it, but `Team SelectionSplit` carries
no `Redirect` whose `forward` is a face button (the single page's is `forward="circle"` to `Team
HelpSingle`, six `forward="circle"` redirects in the PS2's whole selection file, none on that
screen), and no code path in the update opens it. 85 that the PS2's shared Ship Select has no Help.

### The hulls on the livery row (read running 2026-12-28)

The `skin` cycler of `Team Selection` holds the team's hulls beside its skins. There is no second
row: `TeamSelection_BuildLiveryList` (`0x088ea08c`) takes each `PI_TeamModel` of the team that
passes `Definition_IsUnlocked`, then each of its `PI_ModelSkin`s.

Read on PPSSPP v1.20.4, USA image, software renderer (the EU `Definition.xml` is byte-identical;
the EU image was not run):

- One list per team, in this order: `Classic`, `Alternative`, `Eliminator`, `Concept`, `Zone`. Left
  and right walk it and wrap at both ends. A team step goes back to `Classic`.
- Fresh profile: `Classic` alone, arrows dimmed, no padlock and no text.
- Unlocked (the dev-unlock byte): `Concept` keeps the team's four ratings, loyalty bar and help
  text, and the race flies the Concept hull (Time Trial and Single Race).
- Reopening the screen after a Concept race showed `Classic` (one walk, confidence 60).

Confidence **90** on the list, the wrap and the reset: seen on the running game and matching the
static read. Handling: Time Trial at rest, Classic against Concept, showed no difference in the
craft and body blocks beyond float jitter and timers (confidence 60; the tuning blocks behind
pointers were not compared, and `Definition.xml` gives a model only a `location`).

**PS2** (file census, nothing run): `PI001\Definition.xml` authors `Normal` and `Zone` for its 12
teams and no `Concept`, though `extra.vex` ships. A hull is offered only where the team authors a
row for it, since the unlock test passes a stem with no `<Unlock>` rows.

**Implemented** (`oag_raceplay::ship_select::livery_row::offered_hulls`, desktop, PSP and 3DS): the
row lists `Classic`, the opened skins and the opened hulls (the consoles fly no skin). A hull pick
is `race.variant`, held with no skin; a team step resets both. A network room's row holds no hull,
since the room's messages carry none.

**A hull also moves the point a Plasma bolt starts from**, not only what is drawn: the bolt
leaves from the loaded hull's `Ship Muzzle` locator, scaled by the craft's 0.75 rows
(`oag_weapons::projectile::plasma::muzzle`). Measured in the hull files (model units, distance
from the team's `ship.vex` locator, eight base teams): PSP discs at most **2.85** (Triakis
`zone01`; 2.13 world units), Concept at most 1.73. The PS2 EU disc matches except Goteki,
whose `ship.vex` authors its muzzle at z -0.73, so its `zone01` starts 7.75 model units (5.8
world) further forward. In a single-player race the opponents follow the player's hull
(`load/opponent_paint.rs`, `field_hull`), so this moves the whole field's bolts. One seeded
eight-craft race of 3600 ticks gave the same state hash on all three hulls; whether a Plasma
was fired in it was not checked. A fired Plasma starts at a different point per hull (tests
`replay_hull_plasma_ground_truth`).

**Where the original takes the point from.** `Plasma_Init` (`0x0885bd18`) seeds the bolt's
matrix from the craft's weapon node, which is the hull's authored `Ship Muzzle` locator
(confidence 85, probed on Assegai's default hull only, `plasma.md`, "The head sits on the
craft's weapon node"). That the original reads the **picked** hull's locator is **unread**:
it follows from the node coming out of the hull file the craft loads, and no Concept or Zone
craft has been probed.

**Two machines cannot differ.** A network race's options carry `hull_variant: None` for every
seat (`oag_net::race`, `oag_game::net_play`), its room row offers no hull, and the field never
takes the host's pick there (`load/opponent_paint.rs`, `follows`, `!options.network`). Split
screen is one machine; each seat holds its own pick, and the replay header records each.

The boost plume follows the picked hull too (`exhaust.md`, "The plume follows the picked
hull").

## `LeftLayer`'s own `transition` attribute is a fade duration

Both screens' info panel is wrapped in `Data\Plugins\PI001\GUI\
Selection_Definition.xml`'s own `<LeftLayer transition="0.5">` -
`docs/ui/selection-screens.md` already read that the attribute exists and
that a live capture shows a card mid-arrival, but not what the number means.
It is a fade-in/fade-out duration in seconds, on every widget kind alike,
not a slide or a scale.

**The evidence is the generic widget constructor, not the screen classes.**
Every XML element - `LeftLayer`, `Item`, `Text`, `Image` and so on -
passes through `Widget_CreateFromElement` (`0x088920fc`, confidence 72:
the attribute set matches the disc's own XML exactly and unambiguously, but
the surrounding class-dispatch machinery was read only at the call site).
It reads a fixed base-attribute set off the element - `Global`, `Focus`,
`Default`, `Transition`, `EnableTransition`, `DisableTransition`,
`OffsetX`/`OffsetY`/`OffsetZ`, `Delay`, `StartEnabled`, `PushWidth`,
`PushHeight`, `GSDisable`, `DontUsePass2` - before creating the widget
through the class registry and recursing into its children. The relevant
four lines:

```c
fVar10 = local_768;                          // EnableTransition
if ((local_768 == FLT_MIN) && (fVar10 = local_76c, local_76c == FLT_MIN)) {
    fVar10 = *(float *)(iVar7 + 0x68);       // inherited, if neither is authored
}
*(float *)(iVar7 + 0x68) = fVar10;           // the widget's own enable-fade seconds

if (local_764 == FLT_MIN) {                  // DisableTransition
    fVar10 = local_76c;                      // falls back to Transition
    if (local_76c == FLT_MIN) { fVar10 = *(float *)(iVar7 + 0x6c); }
    *(float *)(iVar7 + 0x6c) = fVar10;
} else {
    *(float *)(iVar7 + 0x6c) = local_764;    // DisableTransition, when authored
}
```

(`local_76c`/`local_768`/`local_764` are `Transition`/`EnableTransition`/
`DisableTransition`; `FLT_MIN` is this reader's sentinel for "not authored",
same idiom the rest of the function uses.) So `transition="0.5"` on a
`LeftLayer` sets both the enable- and disable-fade of every widget under it
to half a second, unless a widget declares its own `EnableTransition`/
`DisableTransition` - neither of which either selection screen's own XML
does, only the plain `transition` name.

**A live capture confirms the shape is a fade, not a slide.** Walking
`pulse-psp-usa.chd` under PPSSPP into `Track Creation` and screenshotting
every ~130ms of the first 1.2 seconds: the panel (`transition="0.5"`) and
the hexagonal window's own first card are both faint-to-invisible at 0-130ms
and fully settled by 320-480ms, while the title bar's own group
(`<LeftLayer transition="0">`) is solid from the very first frame - matching
`transition`'s reading as a duration exactly, and ruling out a position or
scale change (nothing in the frames moves or resizes; only opacity climbs).
The *curve* (linear vs eased) is not settled by four screenshots a tenth of
a second apart - implemented as a linear ramp, **chosen, not measured**.
Confidence 85 on "a per-widget alpha fade, `transition` seconds long" as the
mechanism (static decompile plus a live capture at the predicted timing);
no score on the ramp's own shape.

**The hexagonal window's own stills author no `transition` of their own** -
the circuit's per-entry `screen.xml` (`docs/ui/selection-screens.md`) has no
`LeftLayer` and no `transition` attribute anywhere in it - so their fade in
this build (`oag_game::preview::CARD_FADE_SECONDS`) reuses the panel's own
measured `0.5`s rather than inventing an unrelated number, on the strength
of the capture above showing both arrive in the same window. Implemented in
`oag_ui_screens::picker::body` (the panel, reading `Text`/`Image`/`Fill::transition`
off `oag_ui::screen`'s own `LeftLayer` inheritance) and
`oag_game::preview::fade_draw` (the cards, shared between the live picker
stage and the `--menu-page --menu-picker-seconds` still capture). See
`docs/ui/selection-screens.md`'s own "cards slide in" section, now closed.

## The per-widget fade is confirmed linear, 2026-09-28

Chasing [menus-original.md](../../../ui/menus-original.md)'s own open item on
`Tween::eased`'s invented page-transition curve. **The generic
per-widget fade ramp is exactly linear, both in the decompile and live.**
`Widget_UpdateTransitionFraction` (`0x0888d8e4`, confidence 80) is the
function every widget kind's own `Update` calls (found by intersecting
`lwc1 ...,0x68(a0)` and `lwc1 ...,0x6c(a0)` - reading both transition
durations on the same register - across the whole binary, which turns up
exactly one function):

```c
undefined4 Widget_UpdateTransitionFraction(float dt, int widget) {
    float enable_dur = widget->0x68;     // EnableTransition seconds
    if (enable_dur == 0.0) {
        // +0x90 hold, then jump straight to the enabled/disabled state -
        // only reachable when no EnableTransition is authored at all.
    } else if (widget->0x60->0xbe == 0) {         // parent says "disabled"
        float disable_dur = widget->0x6c;          // DisableTransition seconds
        widget->0x8c = clamp(widget->0x8c - dt, 0.0, disable_dur);
        widget->0x64 = disable_dur == 0.0 ? 0.0 : widget->0x8c / disable_dur;
    } else {                                        // parent says "enabled"
        if (widget->0x90 > 0.0) { widget->0x90 -= dt; }   // hold, enable branch only
        else {
            widget->0x8c = clamp(widget->0x8c + dt, 0.0, enable_dur);
            widget->0x64 = widget->0x8c / enable_dur;
        }
    }
}
```

No curve anywhere: both the enable and disable branches are `elapsed / duration`,
a plain linear ramp, clamped at the ends. `+0x64` is the fraction every widget's
own `Draw` presumably reads (not traced this pass) - it is what
`Widget_CreateFromElement`'s existing "fade duration" finding actually drives.

**Confirmed against a live capture, not just the decompile.** `pulse-psp-usa.chd`
under PPSSPP 1.20.4, breaking on this function on every hit:
across several thousand hits spanning many different widget kinds and screens
(the front end's own attract-idle timer having fired at least once mid-session,
corroborating `MainMenu_Update`'s own 60-second idle-to-demo reading elsewhere
in this doc), `dt` sat at `0.033360`-`0.033381` on every single hit - six
distinct values within 21 microseconds of each other, consistent with a
per-frame `dt` genuinely measured off the front end's own clock (`DAT_08b317b0`,
a pointer - `*DAT_08b317b0 + 0x40` is the float seconds field) rather than a
hand-tuned constant, and with real per-frame variance too small to explain any
visible curvature on its own. `+0x68`/`+0x6c` matched `CellMode_Definition.xml`'s
authored `0.5` and `0.7` durations exactly on the widgets checked, and `+0x64`
was pinned at exactly `0.0` or `1.0` on every steady-state sample - never a
partial value - which is what a ramp that reaches its endpoint and clamps there
should look like.

**This does not settle the page-level zoom-and-crossfade `Tween::eased`
exists for, and it should not be read as though it does.** Two static reads
this pass ruled out as the source of that curve:

- **`Widget_SubtreeTransitionFraction`** (`0x0889050c`, confidence 75) is a
  recursive `max()` of `Widget_UpdateTransitionFraction`'s own `+0x64` across
  a widget's active subtree, used only to answer "is anything under me still
  fading" - rate-limited to `1.0` (busy) for the first `0.1` s after a widget
  is shown (`+0xc8`, stamped by `FUN_0889007c`'s own widget-arrival handler).
  It never computes a value anything draws.
- **`Widget_DestroyIfTransitionSettled`** (`0x08890358`, confidence 72), the
  first thing `MainMenu_Update` calls every frame, is pure garbage collection:
  once the subtree fraction above reports `0.0`, it queues the widget for
  destruction. Also not a drawn value.

**A live-measured discrepancy argues against `Widget_UpdateTransitionFraction`
alone driving the outgoing page's own alpha**, even though it is the same
`transition="0.5"` mechanism `Widget_CreateFromElement` already ties to
`LeftLayer`. [menus-original.md](../../../ui/menus-original.md) measured the
outgoing page's alpha at `0.55` eleven presented frames into a `0.5` s (fifteen-
frame) transition; a raw linear disable ramp from `1.0` predicts `1 - 11/15 =
0.267` at that frame, not `0.55`. Two live-capture attempts this pass tried to
resolve this directly (breaking on `StateMachine_TransitionTo`,
`0x0889123c`, to catch the transition's own first frame with no free-running
gap) and neither landed a clean capture of the actual page-swap in progress -
the attract-mode idle timer and a stray extra button press both derailed
individual runs, and the sessions available this pass ran out before a third
attempt. **Left open, not guessed at.** A plausible unifying account - the
outgoing widget still takes the *enable* branch (with its own `+0x90` hold)
for the first frame or two, until `+0xbe` actually flips once the state's own
`OnExit` propagates down the tree - is written down here as a hypothesis for
whoever picks this up next, not as a finding: nothing in this pass traced
`+0xbe`'s setter or confirmed the timing.

`FUN_08890248` (`StateMachine_TransitionTo`'s own OnEnter/OnExit/OnLeave
dispatch) and `LeftLayerTransition` (a `Dialog`-only XML attribute name,
distinct from the generic `Transition`/`EnableTransition`/`DisableTransition`
trio) were also read this pass and are vtable dispatch and an unrelated
attribute respectively - neither is a curve either.

**`Tween::eased` (`crates/ui/src/anim.rs`) is unchanged, and its `invented`
marker (confidence 30) stays.** Nothing this pass found is evidence for *any*
particular shape of the zoom-and-crossfade curve, linear included - see the
discrepancy above. Swapping the invented `t*t` for an equally unproven `t`
would trade one unverified guess for another; the project's own rule against
tuning a curve to look right cuts against doing that on the strength of "linear
elsewhere in this engine" alone.

## `Mode3D`'s own fixed camera, and the child `Model`'s own pose, 2026-09-28

Chasing this thread's own open item - the race-box outline was framed by a
capture-read orbit (`oag_game::preview::orbit_for`), not by
`Track Creation`'s `screen.xml` own `<Screen name="Top"><Mode3D><Model>`
(`docs/ui/selection-screens.md`: `x=0 y=-300 z=-3700 RotX=1.5 RotY=0.1` on
the `Model`, `OriginX=-145 OriginY=13 nearZ=1000 farZ=5000` on the `Mode3D`
around it). The camera is now read from the disc and drawn from
(`oag_raceplay::ship_select::show::mode3d_view_projection`, `crates/raceplay/src/ship_select/show.rs`).

**The `Mode3D` widget's own attribute set is `Mode3D_ReadValues`**
(`0x088b7c8c`, confidence 85: exact attribute-name strings - `OriginX`,
`OriginY`, `nearZ`, `farZ`, `mirror`, `mode` (compared against the literal
string `orthographic`), `FirstPass` - plus a live capture at `Track
Creation` reading the exact authored values, `0.0/0/0/-145.0/13.0/1000.0
/5000.0` for `mode`/`FirstPass`/`mirror`/`OriginX`/`OriginY`/`nearZ`/`farZ`,
off the widget `Mode3D_EnterView` and `Mode3D_DrawQueued` both hit on
`0x08fcd150`, `mode3d_capture.json`). The widget's
own constructor (`FUN_088b7a04`, not renamed - clear from context but no
attribute strings of its own to anchor a name to) defaults `OriginX`/
`OriginY` to `0`, `nearZ`/`farZ` to `20.0`/`100.0` and `mode`/`mirror` to
false, matching `Mode3D_ReadValues`'s own field offsets exactly.

**No camera position or rotation exists on the `Mode3D` widget at all** -
only `Origin`/`nearZ`/`farZ`. The camera sits at the origin, always looking
down `-Z`; what moves is the child `Model`'s own authored pose.

**Two functions build the projection matrix from `nearZ`/`farZ`, and only one
of them is the one that actually reaches the polygons.** Both read cleanly as
a standard symmetric perspective frustum - `Y`-scale `1/tan(halfFovY)`,
`X`-scale that divided by a hardcoded `1.7647059` (`480/272`, the PSP's own
screen shape, not the panel's), the usual near/far terms - and both are
reached only through the widget's own `+0x38` class-info block, never called
directly (`get_xrefs_to` on either address returns nothing):

- **`Mode3D_EnterView`** (`0x088b7f24`, confidence 75) runs from
  `FUN_08944160`, the generic widget-tree draw traversal (`(**(vtable+0x34))
  (...)` on every visible widget), with a fixed half-FOV `0x3f11361e`
  (`FUN_0897e414`, a range-reduced `tanf` - confirmed by its call into
  `__rem_pio2f` - so this is the input angle, not its tangent) - `0.566896`
  rad, `~64.97 deg` full FOV. It never touches the GE viewport offset, and
  ends by calling `Gfx_Enqueue` to submit the widget for a **deferred** draw.
- **`Mode3D_DrawQueued`** (`0x088b8548`, confidence 78) runs from
  `Gfx_FlushRenderManager`'s own queue-replay loop (`(**(vtable+0x44))(item,
  manager, sort_key)`, the callback every queued `Gfx_Enqueue`d item gets at
  actual polygon-submission time, after the queue's own sort) - the return
  address sits right after that indirect call. Its own half-FOV is a fixed
  `0.5` rad exactly, `~57.30 deg` full FOV - **not** the same number
  `Mode3D_EnterView` computes. It also calls `Gu_SetOffset` (`0x08811220`,
  confidence 85: its own default-argument call passes `0x710, 0x778` =
  `1808, 1912` = `2048 - 240, 2048 - 136`, the PSP's screen half-extents
  subtracted from the GE's `2048` viewport-centre convention exactly) with
  `OriginX + 1808, OriginY + 1912` - i.e. `OriginX`/`OriginY` are a plain
  screen-pixel shift of the viewport's own centre. `Mode3D_LeaveView`
  (`0x088b8488`, confidence 75, the matrix-stack pop paired with
  `Mode3D_EnterView`) restores the same default `1808, 1912` on its own way
  out, corroborating the pair.

  Because the deferred callback is the one still running when the GE
  actually consumes the vertex buffer, **`Mode3D_DrawQueued`'s numbers -
  `0.5` rad and the `Origin` shift - are read as the ones that reach the
  screen**, and `Mode3D_EnterView`'s own `0.566896` rad is superseded before
  that happens. Not single-stepped through an entire frame to watch the
  supersession directly, so this is a call-graph reading, not a breakpoint on
  the rasteriser itself.

**The child `Model`'s own attribute set is `Model_ReadValues`** (`0x088b8cf4`,
confidence 85: exact attribute-name strings again - `X`, `Y`, `Z`, `RotX`,
`RotY`, `RotZ`, `orthoScale`, `orthoScaleX/Y/Z`, `colour`, `src`,
`startPaused`, `Ztest` - matching the disc's own `x y z RotX RotY` on this
circuit's `Model` element letter for letter). Loading a mesh
(`Model_SetSrc`-shaped, `0x088b9200`, not renamed: it calls `Vex_LoadModel`
with the read `src` and, at its own end, calls the transform builder below)
and every `Values` read both end by calling **`Model_BuildTransform`**
(`0x088b98b4`, confidence 78): builds a `4x4` from `X/Y/Z` as a translation,
then composes `RotX`, `RotY`, `RotZ` in that order via three `vmmul_q`s, each
overwriting the running matrix - `M := RotAxis * M` - then applies
`orthoScale`/`orthoScaleX/Y/Z` as a per-axis scale, then commits the result
through `FUN_08945284` (not renamed - it just copies 16 floats into the
node's own transform slot, no attribute strings of its own).

**Confirms radians, not degrees, for `RotX`/`RotY`/`RotZ`.** Each rotation's
own sine/cosine comes from `vcos_s`/`vsin_s` fed `angle * vcst_s(5)` -
`vcst_s(5)` is the Allegrex VFPU's `2/pi` constant, the standard
pre-multiply the PSP's own trig microcode needs because it treats its input
as a fraction of a half-turn rather than a plain radian - so the value
multiplied in is the angle already in ordinary radians, exactly what
`RotX="1.5" RotY="0.1"` on the disc read as.

**What this pass did not settle: the rotation's own composition order in
this renderer's convention.** `Model_BuildTransform`'s own matrix ends up
`RotZ * RotY * RotX * T` as a literal left-to-right product (`RotZ` was the
*last* `vmmul_q`, so it sits leftmost). Read as PSP code's own row-vector
convention (translation sits in the matrix's last row, the row-vector
signature), a point transforms as `v * RotZ * RotY * RotX * T` - `RotZ`
applied first, `T` last. `oag_raceplay::ship_select::show::mode3d_view_projection` instead
builds `T * RotX * RotY` in this renderer's column-vector convention (`RotZ`
dropped, since this circuit authors none) - a plausible transpose of the
row-vector reading, not one confirmed by stepping through an actual frame.
A live PSP screenshot at this reading looks right against a live PPSSPP
capture of `Track Creation`
(`track-select-psp.png`
against a live capture of the same panel) - the ribbon sits in the right
place, at the right scale, right-side up - but `RotY` on this circuit is a
small `0.1` rad, small enough that a wrong composition order would be hard
to see on this circuit alone. Left open for whoever picks up a circuit with
a larger `RotY`, or a breakpoint on `FUN_08945284` dumping the matrix it
commits.

**The PS2's own `OriginX`/`OriginY` sign was not read from `psp-pulse-eu`'s
PS2 sibling, and is inferred instead.** This circuit's two pressings author
`OriginX=-145 OriginY=13` (PSP) against `OriginX=193 OriginY=-21` (PS2) -
within rounding of `-(-145, 13) * (640/480, 448/272)`, i.e. the PS2's own
values read as the PSP's own, negated, scaled to the PS2's `640x448` grid.
Applying the PSP's own sign to the PS2's raw values landed the outline
bottom-left of the panel instead of inside it
(confirmed live, `track-select-ps2.png`
before the flip, `track-select-ps2-fixed.png` after); `oag_game::preview`
negates `OriginX`/`OriginY` on the PS2's own grid to match. No PS2 Ghidra
program was consulted for this pass - the sign comes from the two pressings'
own authored numbers agreeing on a scale factor, not from PS2 code.

## What is still open after this pass

- **Implemented 2026-10-02 (`oag_game::unlock`)**: a locked circuit is absent from
  Track Select, not greyed - the list filter above plus the 3-vs-24 live capture.
  The `+0x16e` mode-gated byte **is `availableInZone`** (2026-10-02,
  [zone-start.md](zone-start.md): the definition loader writes it from that attribute, and
  Mode 6 is `Zone`), already modelled by the Zone list. Not modelled: the `+0x99`
  always-hidden byte.
  The `Team="any"` combine was traced 2026-10-02 (above) and craft variants
  are now gated; see `oag_raceplay::campaign::unlock::loyalty_unlocked`.

- ~~Of the nine unlock-predicate functions inside `Definition_IsUnlocked`, the
  Medal/MedalCount/Loyalty/Grid ones are named and read (`race-campaign.md`);
  `FUN_0888e6e8` (the context filter above) and the four companion "has this
  unlock type" gates are still unnamed.~~ **Closed 2026-11-20**: the "four
  companion gates" are the four `*Value`/`GridName` guards `race-campaign.md`
  already named; `FUN_0888e6e8` is `Unlock_ContextMet`. See
  [the nine row-loop callees](#the-nine-row-loop-callees-traced-2026-11-20).
- `Mode == 6` reading as "Custom Race" is a 55-confidence hypothesis, not a
  finding - no enum table was located. **An enum table has since been located**
  (`0x08ab062c`, see [`race-campaign.md`](race-campaign.md)) and in *that* table
  `6` is **`Zone`**, not a custom race - which would make
  `TrackSelection_PopulateList`'s extra `+0x16e` gate "the circuits Zone is
  playable on", a reading that fits three circuits at least as well. Whether the
  `Mode` global this screen caches is the same enumeration was **not** checked,
  so this stays a lead: 60, and the `Mode == 6` identification above is
  superseded but not yet replaced.
- The per-craft rating record `FUN_08808664` resolves (`+0xb4..+0xc0`) is a
  distinct table from `HandlingStats.xml`, unlocated.
- `FUN_088edc08`'s layout dispatch and `FUN_088085d0`'s record lookup are
  read only at the call site, not decompiled themselves.
- None of this is runtime-verified. A PPSSPP capture stepping through
  `TrackSelection_PopulateList` or `TeamSelection_Update` with a breakpoint
  would move several of the 70s here into the 90s.
- **The page-level zoom-and-crossfade `Tween::eased` exists for is still
  unlocated.** `Widget_UpdateTransitionFraction` is confirmed linear but does
  not by itself explain the outgoing page's measured `0.55` alpha at frame 11
  (see above); no function that reads a widget's own scale, or that shapes
  `+0x64` into anything but a straight pass-through, has been found.
  `+0xbe`'s setter (who actually flips a widget's parent-enabled flag on a
  state exit) is untraced, which is what a live capture of the transition's
  first two or three frames - not yet landed - would settle.

## Cross-platform: one exact-hash match on `psp-pulse-eu`

Per this project's EU-preference (`psp-pulse-eu` is the Ghidra target of
record, [ADR-0048](../../../architecture/adr/0048-eu-is-the-psp-pulse-re-target-of-record.md)),
all fifteen functions named above were checked against `/pulse/BOOT-psp-pulse-eu.BIN`
using the exact-opcode-hash method
[`exact-hash-transfer.md`](../psp-pulse-eu/exact-hash-transfer.md) already
established: `get_function_hash` on each USA address, matched against a full
`get_bulk_function_hashes` pull of all 10,672 EU functions.

**Only `Definition_IsUnlocked` (`0x0888e29c` USA) has an exact hash match**,
at `0x0888e0c4` on `psp-pulse-eu`. `diff_functions` confirms it: 123/123
instructions equal, zero added, zero removed - the callee list differs only
in naming (`FUN_0888ea30` etc. on one side, differently-addressed but
logically identical callees on the other), the same asymmetry
`exact-hash-transfer.md` already documents for every one of its 115 rows.
Applied to `docs/ghidra/functions/psp-pulse-eu/names.tsv` at USA confidence
minus 5 (72 → 67, below the 70 floor so the applier suffixes it `_q`).

**The other fourteen have no exact-hash match on `psp-pulse-eu` at all**, and
a single-address fuzzy check (`find_similar_functions_fuzzy`) against the
same binary returned nothing above 0.9 and only a 0.55 candidate at 0.5 for
`FEScreen_SetStatBar` - too weak to act on under this project's rule against
renaming off a score alone. That is a real difference from
`exact-hash-transfer.md`'s collision/physics-code sweep, where 115 of 131
candidate functions matched exactly: **this front-end/menu code region
diverges more between the USA and EU pressings than the simulation code
does**, plausibly because the front end carries region-specific text and
menu wiring where the simulation does not. Confirming that with a proper
`bulk_fuzzy_match` sweep (descending thresholds, collision-filtered, each
candidate individually diffed) rather than one address at a time is left for
whoever picks EU coverage of this area up next.

## History

- 2026-09-28, `pulse-easing` lane: `Widget_UpdateTransitionFraction`
  (`0x0888d8e4`), `Widget_SubtreeTransitionFraction` (`0x0889050c`) and
  `Widget_DestroyIfTransitionSettled` (`0x08890358`) named - the per-widget
  linear fade ramp `Widget_CreateFromElement`'s own `+0x68`/`+0x6c` feed, and
  the subtree-completion/garbage-collection pair built on top of it. See "The
  per-widget fade is confirmed linear" above. Chasing
  [menus-original.md](../../../ui/menus-original.md)'s page-transition-curve
  item; did not close it - the page-level zoom-and-crossfade curve is still
  unlocated, see "What is still open" above.
- 2026-09-28, `pulse-mode3d` lane: `Mode3D_ReadValues` (`0x088b7c8c`),
  `Mode3D_EnterView` (`0x088b7f24`), `Mode3D_LeaveView` (`0x088b8488`),
  `Mode3D_DrawQueued` (`0x088b8548`), `Gu_SetOffset` (`0x08811220`),
  `Model_ReadValues` (`0x088b8cf4`) and `Model_BuildTransform` (`0x088b98b4`)
  named - the race box's fixed `Mode3D` camera and the child `Model`'s own
  pose, closing this thread's own "outline framed off the capture" item. See
  "`Mode3D`'s own fixed camera, and the child `Model`'s own pose" above and
  `oag_raceplay::ship_select::show::mode3d_view_projection`. Left open: which of the two
  projection functions actually reaches the rasteriser is a call-graph
  reading, not a breakpoint on the draw itself; the rotation composition
  order is a plausible transpose; the PS2's `Origin` sign is inferred from
  the two pressings' own numbers, not read off `psp-pulse-eu`.
- 2026-09-28: `Widget_CreateFromElement` (`0x088920fc`) named - the generic
  XML-element-to-widget constructor every front-end screen's tree goes
  through, and the one that reads `LeftLayer`'s own `transition` attribute
  as a per-widget fade-in/fade-out duration (`EnableTransition`/
  `DisableTransition`, falling back to plain `Transition`). Confirmed
  against a live PPSSPP capture: the panel and the hexagonal window's first
  card are both faint at 130ms into `Track Creation` and settled by
  320-480ms, matching the XML's own `transition="0.5"`, while the title
  bar's `transition="0"` group is solid from the first frame. Built in
  `oag_ui_screens::picker::body` and `oag_game::preview::fade_draw` - see the new
  section above and `docs/ui/selection-screens.md`.
- 2026-09-10: `FUN_088c4410` and `FUN_08891448` named, off
  `TrackSelection_ApplySelection`'s own call; the per-circuit `screen.xml`
  found and read on both pressings. The "flythrough" reading is retired.
- 2026-09-08: first pass, immediately after the PSP relocation patch
  (`HANDOVER.md`, 2026-09-07) unblocked `get_xrefs_to` on both class-name
  strings. Confirmed live before decompiling anything:
  `get_xrefs_to("TrackSelection")` → `FUN_088ee9f8`,
  `get_xrefs_to("TeamSelection")` → `FUN_088eb8e8`, both "No references
  found" as recently as 2026-09-05.
