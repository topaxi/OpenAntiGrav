# The six-vs-four `GameModeChoice` tiles are not `GameModeChoice` at all - DLC1/DLC2 add hotspots to `FE3DCanvas` instead

Functions in `eboot.elf` (Wipeout 2048, Vita, `PCSF00007` patch v1.04), image
base `0x81000000`. Found chasing
[2048-frontend.md](../../../formats/2048-frontend.md)'s open question of why the
Vita3K capture showed six tiles on the `GameModeChoice` grid when
`NEWGUI/Definition.xml` declares four. A second, independent Ghidra project
(`/2048/eboot-vita-2048-eu-v104.elf`) was opened alongside the live
`/hdfury/EBOOT-ps3-hdfury-eu.elf` session another lane already had open,
per that page's own note on why this was deferred; both stayed open for the
whole pass and every write below named `program` explicitly.

## The answer: they are not `GameModeChoice` tiles

`HD CAMPAIGN` and `FURY CAMPAIGN` are not injected into `GameModeChoice`'s own
four-`<TouchButton>` grid. They are hotspots added to the persistent 3D
campaign map (`FE3DCanvas`, `2048-frontend.md`'s own "the literal explorable
city campaign map") by two symmetric functions, one per DLC:

- **`FE3DCanvas_AddHDCampaignEventButtons`** (`0x810f817c`), confidence 78
- **`FE3DCanvas_AddFuryCampaignEventButtons`** (`0x810f5000`), confidence 78

Both walk the same node array (`param_1+0xa0`, count `param_1+0xa4` - the
campaign map's own list of event nodes, the runtime shape of the ~50
`<CanvasLabel>` hotspots `2048-frontend.md` already reads out of
`Team_Definition.xml`/the canvas XML) and, for each node whose type index at
`+0x164` falls in this function's tier (`< 8` for HD, `>= 8` for Fury),
project the node's stored position (`+0x15c`/`+0x160`, cached to
`+0x168`/`+0x16c` on first use via a `-999` sentinel) through a per-tier
scale/offset table into a **401x120** local space, bounds-check it, and if it
fits, heap-allocate an 84-byte (`0x54`) button object tagged with the literal
string `"HD campaign event"` / `"Fury campaign event"` at field `+0x2c`
(`piVar6[0xb]`). Both log a count on completion:

```c
SceLibc_9A004680("Added %d HD canvas buttons\n", iVar19);   // 0x810f817c
SceLibc_9A004680("Added %d Fury canvas buttons\n", iVar18); // 0x810f5000
```

Both functions construct the identical button class - same two-phase vtable
assignment (`&PTR_FUN_8106fab4_1_8150ab88` then `&PTR_FUN_8106fab4_1_8150abb8`,
byte-identical in both decompilations) - so the two tiers are the same widget
type filtered to a different node range and given a different tag, not two
different classes. Immediately after this pass, the caller loads
`Data/FE/NewImages/canvasTextureHD.gxt` - the shared texture atlas both
tiers' icons and highlight states draw from.

**That atlas is real and decodes today.** It ships only in
`patch-v104/PSP2/data2.psarc` (not the base package, and not either DLC
archive - `psarc_list` against all five finds it nowhere else), a
2048x2048 PVRTC-II sheet of HD/Fury circuit wordmarks (`WARPED`, `FRENZY`,
`VERTIGO`, `MELTDOWN`, `DROPZONE`, `BLITZED`, `IMPACT`, `VOLTAGE`,
`TURBULENCE`, `VORTEX`, `NUKED`, `CORRUPTION`, `AFTERMATH`) and
bronze/silver/gold medal hexagons, plus the `WIPEOUT HD`/`WIPEOUT HD FURY`
wordmarks - exactly the badge set two DLC-gated campaign-event tiers would
need. Decoded via `cargo run -p oag-texture --example gxt_to_png --
canvasTextureHD.gxt` (`crates/texture`'s existing PVRTC-II support, see
[`docs/formats/2048-frontend.md`](../../../formats/2048-frontend.md#the-front-end-is-a-touch-icon-grid-not-feglobalsmenuskin)
for the base package's sibling atlas, `canvasTexture.gxt`, decoded the same
way).

**This resolves `2048-frontend.md`'s open six-vs-four question outright, not
just the "plausibly" it was written with.** The count discrepancy was never a
`GameModeChoice` fact - `GameModeChoice`'s own four `<TouchButton>`s are the
whole of that screen; `HD CAMPAIGN`/`FURY CAMPAIGN` are the map's own
DLC-conditional decoration, sharing the same touch-grid visual language but a
different object entirely. Neither function has a resolved caller this pass
(see Open, below), so which screen or refresh path invokes them is still
unmeasured - what is measured is what they build and what gates them.

## The gate is DLC-mount detection, not a guess

`2048-frontend.md` called the DLC-mount theory "plausibly." It is now
measured: both tier functions gate on a global byte
(`g_bDlc1Mounted`/`g_bDlc2Mounted`, at `0x8153fc34`/`0x8153fc38`) that has
exactly one writer in the whole binary.

**`Boot_CheckDlcPackageFlags`** (`0x810039fc`), confidence 75 - a boot-time
function whose tail (after unrelated `SceSysmodule`/`SceNet`/`SceScreenShot`
bring-up) checks three literal add-on content IDs via `SceAppUtil_2DB7BE3B`
(a Sce AppUtil "does this add-on content exist" call, matched only by its
argument shape - no NID/name recovered) and latches a flag per hit:

```c
SceLibc_9F87712D(auStack_48, "DLC1W2048PACKAGE", 0x10);
if (SceAppUtil_2DB7BE3B(auStack_48, 0) == 0) { g_bDlc1Mounted = 1; }

SceLibc_9F87712D(auStack_34, "DLC2W2048PACKAGE", 0x10);
if (SceAppUtil_2DB7BE3B(auStack_34, 0) == 0) { g_bDlc2Mounted = 1; }

SceLibc_9F87712D(auStack_20, "W2048DLC3PACKAGE", 0x10);
if (SceAppUtil_2DB7BE3B(auStack_20, 0) == 0) { g_bDlc3Mounted = 1; }
```

`g_bDlc1Mounted`/`g_bDlc2Mounted` are each read at dozens of sites across the
front end (front-end screen construction, HUD/canvas code); `g_bDlc3Mounted`
(`0x8153fc3c`, `W2048DLC3PACKAGE` - a third add-on this project has not
otherwise named) is set the same way but this pass did not trace any reader
for it. Confidence 75, not higher: decompilation and the literal ID strings
are unambiguous, but nothing here is a runtime trace, and `SceAppUtil_2DB7BE3B`
itself is identified by call shape rather than a resolved import name.

## 2026-09-20: the vtable's owner is `TouchCampaignFury_Item`/`TouchCampaignHD_Item`, not `FE3DCanvas`

**Confidence 82.** The vtable-shaped table the previous pass found by byte
pattern (`0x8150ea74`/`0x8150eae0`, 27 slots apart) is actually **two** back
to back 27-slot vtables, starting at `0x8150ea48` (containing the
`0x810f5001` Thumb pointer at slot 11, `+0x2c` = `0x8150ea74`) and
`0x8150eab4` (containing `0x810f817d` at slot 11, `0x8150eae0`) - the
"27 slots apart" reading was two mid-table hits, not one table's span. Of
the 15 slots read for both tables (relative slots 0-14 - slots 15-26 of the
HD table were not captured this pass, so the full divergence picture is
incomplete), most are byte-identical (inherited, unmodified), and seven
diverge: relative slots 3, 5, 7, 9, 11 and **10, 14** - the shape of two
sibling classes each overriding a handful of virtual methods of a shared
base, not one class's multiple-inheritance thunk pair (which would put the
*same* two function pointers in both tables). Slots 10 and 14 are the
payoff: they hold `TouchCampaignFury_Item_Construct`/`_Create`
(`0x813cf5e5`/`0x813cf605`, Thumb bit set) in the Fury table and
`TouchCampaignHD_Item_Construct`/`_Create` (`0x813cf749`/`0x813cf769`) in
the HD table - **the vtable's own contents name its owner's constructors**,
independent corroboration of the class-name finding below from a second
direction, not just "xrefs happened to point here." Slots 3, 5, 7 and 9 are
further per-class overrides, not identified this pass. Both tables' own
"offset-to-top"/typeinfo words (the two words immediately before each table
start) are zero - this binary has no RTTI (`-fno-rtti`), so the
"typeinfo string" approach the previous pass proposed finds nothing; the
class name had to come from the constructor instead.

`get_xrefs_to` on the table *start* addresses (not the slot-11 mid-table
addresses the byte search found) turns up real constructors:

- `0x8150ea48` (Fury): `TouchCampaignFury_Item_Construct` (`0x813cf5e4`,
  was `FUN_813cf5e4`) and `TouchCampaignFury_Item_Create` (`0x813cf604`,
  was `FUN_813cf604`).
- `0x8150eab4` (HD): `TouchCampaignHD_Item_Construct` (`0x813cf748`) and
  `TouchCampaignHD_Item_Create` (`0x813cf768`), byte-identical in shape to
  their Fury counterparts.

`TouchCampaignFury_Item_Create` writes the literal string
`"Frontend/Items/TouchCampaignFury_Item.cpp"` into the new object's field
`[0xb]` (a debug/leak-tracking "creation site" tag, the same convention as
the button object's own `"HD campaign event"`/`"Fury campaign event"` tag at
a different offset); `TouchCampaignHD_Item_Create` writes
`"Frontend/Items/TouchCampaignHD_Item.cpp"` into the identical field. These
are the original developers' own source paths, not an inferred name - as
strong as evidence gets short of a shipped symbol table. The object is
0xec (236) bytes, base class `LinkObj` (`Memory_Alloc(0xec, "Unknown
LinkObj", 0x1ef, 0)`, matching the `System\LinkObj.h` string found near the
vtable data). Capped at 82 rather than higher because this is decompilation
evidence, not a runtime trace or a second binary - see the confidence
rubric's ceiling table.

**Still open: no caller found for either constructor.** `get_xrefs_to` on
`0x813cf604`/`0x813cf768`/`0x813cf5e4`/`0x813cf748` all return nothing,
same as the tier functions before them. Given the vtable pointer is stored
by direct assignment rather than a virtual call and nothing statically
calls the constructor, the likeliest explanation is a C++ global/static
object constructor invoked from the PRX's `.init_array` (a data table the
loader walks, not a `BL` site) rather than dead code - consistent
with, not proven by, this pass. **The screen/refresh path that dispatches
the two tier functions is therefore still unnamed** - naming the
`.init_array` entry (or confirming this reading some other way) is the
concrete next step, not a class name anymore.

**Bonus, while chasing this: the two "tag" constants below are resolved
(see the dated section after Open) and turned out to name the actual
tap-handler for each button**, which itself forwards into what reads as a
race-launch sequence (`FUN_810f7060`/`FUN_810f3fa4`, not renamed this pass -
reads the tapped node's Class/Track/Weapons/Opponents/Damage/SkillLevel/
Tournament fields and ends with a call shaped like "start this race").

## 2026-09-20: the per-tier tables, the tag constants, the NID, and DLC3

**The per-tier scale/offset tables (confidence 84 - exact, reconstructed
from the initializer's own immediate operands).** Both tables are `.bss`:
zero in the static image, populated at runtime by inline initializer code
immediately adjacent to each tier's `TouchCampaign*_Item` construction
(`~0x810f6e80`-`0x810f7044` for Fury, `~0x810fa0f0`-`0x810fa1b8` for HD) -
there is no live emulator in this pass, so the values below come from
reading the `mov`/`movw`/`movt` immediates the initializer stores, not from
a memory dump (a dump of the static image at either address is all zero,
confirmed). Both tiers share the *same* scale/bias quad:

| Field | HD (`0x818808d4`) | Fury (`0x81880660`) |
| --- | --- | --- |
| X scale | 3.0 | 3.0 |
| Y scale | 2.0 | 2.0 |
| X bias | 55.0 | 55.0 |
| Y bias | 25.0 | 25.0 |

Per-type (X,Y) pixel-offset table, stride 8 bytes (two `i32`), immediately
after each scale/bias quad - HD's own table (`0x818808e4`, node type field
0-7, matching the `iVar8 < 8` gate) reads:

| Type | X | Y |
| --- | --- | --- |
| 0 | 1 | 1 |
| 1 | 20 | 6 |
| 2 | 44 | 4 |
| 3 | 68 | 6 |
| 4 | 64 | 16 |
| 5 | 37 | 17 |
| 6 | 6 | 18 |
| 7 | 37 | 27 |

Fury's own layout mirrors HD's exactly - a scale/bias quad at `0x81880660`
followed by its own 8-entry table at `0x81880670` (`+0x10`, same as HD) -
but the *source* indexes it by the raw node-type field (8-15, matching the
`7 < iVar8` gate) rather than `type - 8`, so the compiler folded that `-8`
into the base pointer instead of emitting a subtraction: `&DAT_81880630` is
simply `0x81880670 - 8*8`, a computed address 64 bytes before the real
table, not a second, wider array with unused low slots (and it does not
alias HD's table - HD's is a distant, unrelated block at `0x818808e4`). The
table itself (node type field 8-15) reads:

| Type | X | Y |
| --- | --- | --- |
| 8 | 1 | 1 |
| 9 | 21 | 3 |
| 10 | 42 | 0 |
| 11 | 61 | 5 |
| 12 | 75 | 11 |
| 13 | 52 | 16 |
| 14 | 28 | 16 |
| 15 | 5 | 17 |

16 total node types across both tiers (8 each). The type field selects which
(X,Y) offset gets added to the node's own projected position before the
401x120/`< 401.0`/`< 120.0` bounds check both tier functions already share -
i.e. it is a per-event-badge layout slot inside that bounded area, not a
name or a category. Reconstructed by hand-tracing register-held immediates
across two Thumb disassembly windows rather than a clean decompile (Ghidra
has not created a `Function` over either init block, so `decompile_function`
was not available for it). Both tiers' identical scale/bias values
cross-validate each other, and both blocks stop writing at `+0x3c` (bounding
each table at 8 entries independent of any assumption); still capped at 84
rather than 95 because the method itself (manual register-liveness tracing)
is weaker than a decompile or a runtime trace even when, as here, it holds
up. `create_function` at each init block's entry followed by
`decompile_function` would be the clean confirmation - not done this pass.

**The "tag" constants are not a hash - they are Thumb function pointers
(confidence 90).** `-0x7ef08b35` as `u32` is `0x810f74cb`; `-0x7ef0bbf1` is
`0x810f440f`. Both are exactly the Thumb-bit-set entry addresses of two real
functions already in this binary: `0x810f74ca` and `0x810f440e`. Tested
against this project's own documented name-hash style first
(`wad::hash_name`, `~crc32(name)`, lower-cased/`\`->`/`-normalized) against
36 candidate strings - the button tags, both source paths, both DLC content
IDs, both atlas filenames, `FE3DCanvas`, `TouchCampaign`, `Launch 2048`, and
assorted casing/spacing variants of "HD/Fury campaign event" - **no
candidate matches either constant.** The address reading fits far better and
is exact, not a guess: renamed `0x810f74ca` to `TouchCampaignHD_Item_OnTap`
and `0x810f440e` to `TouchCampaignFury_Item_OnTap`. Both check
`param_1+0x3c == 2` (a stored event-type field, "tap"/"select" hypothesised
but not confirmed) and `param_1+0x14 != 0`, then forward to `FUN_810f7060`/
`FUN_810f3fa4` respectively - both of which read the tapped node's own
race-setup fields (string tags "Class", "Track", "Weapons", "Opponents",
"Damage", "SkillLevel", a `"Tournament"`/`"yourTourney"` branch) and end in
a call shaped like "start this race or tournament." Capped at 90 rather than
the 95+ "runtime trace" band because the address match, while exact
arithmetic, is still read from static decompilation - not a breakpoint. Not
renamed this pass: `FUN_810f7060`/`FUN_810f3fa4` themselves (the race-launch
handlers), left as a concrete next step with the evidence above.

**`SceAppUtil_2DB7BE3B` is `sceAppUtilDrmOpen` (confidence 90).** Looked up
against the vitasdk/vita-headers NID database
(`db/360/SceAppUtil.yml` at
`github.com/vitasdk/vita-headers`, firmware 3.60 - the only firmware
directory in that repo carrying `SceAppUtil.yml`): NID `0x2DB7BE3B` is
`sceAppUtilDrmOpen`. Its siblings in the same function
(`Boot_CheckDlcPackageFlags`) resolve too and corroborate each other: NID
`0xDAFFE671` (called once, first, before any content-ID check) is
`sceAppUtilInit`, and NID `0x6A140498` (called right after the first
`sceAppUtilDrmOpen`, on the `"W2048NETWORKPASS"` check only) is
`sceAppUtilDrmClose` - exactly the init-once / open+close-per-ticket shape
the names imply. All three renamed in Ghidra at their own thunk-stub addresses
(`SceAppUtil_2DB7BE3B` at `0x813f2b90`->`sceAppUtilDrmOpen`,
`SceAppUtil_6A140498` at `0x813f2bc0`->`sceAppUtilDrmClose`,
`SceAppUtil_DAFFE671` at `0x813f2c40`->`sceAppUtilInit`) per this project's own
`names.tsv` convention that a NID-resolved import keeps its real API name
rather than the `Subsystem_VerbNoun` scheme (see `ps4-omega-eu/names.tsv`'s
header comment for the precedent). Not capped by the decompilation-only
ceiling: this is agreement with an independently-authored, external
database across three separate identifiers, each fitting its call-site role
exactly.

**`W2048DLC3PACKAGE`/`g_bDlc3Mounted` *does* have a reader (confidence 85) -
the earlier "no known reader" claim was wrong.** `get_xrefs_to` on
`g_bDlc3Mounted` (`0x8153fc3c`) finds two reads inside `FUN_810a19e0`, an
unnamed ~0x148-field object constructor (references `"ONL_CRJ_GLIST"` and
`data/fe/newimages/callout/cross.gxt` - not identified further this pass).
It combines all three DLC flags into one new global:
`g_bNoDlcMounted` (`0x8151d504`, renamed this pass) =
`!g_bDlc1Mounted && !g_bDlc2Mounted && !g_bDlc3Mounted` - i.e. a single "no
add-on content mounted at all" flag, plausibly gating a placeholder/upsell
shown on whatever screen `FUN_810a19e0` builds (one caller,
`FUN_813c8d14`, not chased). `FUN_810a19e0` itself was not renamed - not
enough evidence yet for what screen it is.

## 2026-09-21: the base tier has its own `TouchCampaign_Item`; `M_X`/`M_Y` are real fields after all, one step removed from the DLC tiers' own cached position

**Confidence 82 for the class, same evidence shape as the DLC pair.** The
Fury/HD constructors' own literal source-path tag
(`"Frontend/Items/TouchCampaignFury_Item.cpp"`/`"...HD_Item.cpp"`) has a
sibling: `search_strings` for `Frontend/Items/` in this binary also turns up
`"Frontend/Items/TouchCampaign_Item.cpp"` at `0x81458018`. Its only xref
(`get_xrefs_to` on the string address) lands in a function that allocates a
**0x180-byte** object (nearly double the DLC button's 0xec), zeroes it, sets
a *different* vtable (`&PTR_LAB_81221a9e_1_8150e958`, distinct from both
`0x8150ea48`/`0x8150eab4`) and tags field `+0x2c` with the string - the same
two-call shape (a `_Construct` that only assigns the vtable and calls two
base-class initialisers, then a `_Create` that allocates, zeroes and tags)
the DLC pair already established. Renamed:

- **`TouchCampaign_Item_Construct`** (`0x813cf478`), confidence 82.
- **`TouchCampaign_Item_Create`** (`0x813cf498`), confidence 82.

Same open item as the DLC pair: `get_xrefs_to` on either address finds no
static caller - consistent with `.init_array` construction, not chased
further this pass.

**The object is bigger because it is not a thin tag on someone else's node -
it carries the event's own gameplay fields directly**, unlike the DLC
button which only points back at a shared `FE3DCanvas` node. `Frontend/
NEWGUI/Definition.xml`'s own `<TouchCampaign>` tag is a **single** widget
(`<Values redirect="Launch 2048" x="0" y="0">`, one instance, no per-event
repetition) - confirming this is native code that builds one
`TouchCampaign_Item` per `SP.xml` event at runtime, not XML-authored
per-marker the way the DLC's `<CanvasLabel>`s nearly look but (per
`2048-frontend.md`) are not either.

**Correction, same pass: `m_x`/`m_y` are real runtime fields too - the
`parentid="0"` reading above was wrong.** The first read of `FUN_812b0e2a`'s
decompile treated two of its 36 `FUN_812dab08` calls as unnamed (the name
and type-name arguments printed as `&DAT_814dc344`/`&DAT_814dc140` rather
than string literals, because Ghidra's ASCII analyzer never auto-created a
`String` data item there - both are 4 bytes including the terminator,
below its minimum length, the same reason `search_strings` with
`min_length=1` still found nothing for `^m_x$`/`^m_y$`). `read_memory` at
`0x814dc344` (16 bytes) reads `"m_x\0m_y\0m_pNextE"` and at `0x814dc140`
reads `"int\0..."` - so the two calls are:

```c
FUN_812dab08(&DAT_81965950,4,0x2c4,"m_x","int",1,0,0,0);
FUN_812dab08(&DAT_81965950,4,0x2c8,"m_y","int",1,0,0,0);
```

`m_x`/`m_y` **are** registered, at `GameModeBase` struct offsets `0x2c4`/
`0x2c8`, type `int` - genuine fields the executable deserialises `SP.xml`
into, the same as `m_buttonShape` (`0x19c`) and `m_canvasTweak_x`/`_y`
(`0x314`/`0x318`). The `parentid="0"` argument is also independently
falsified as "outside the runtime hierarchy": this same pass's own dump of
a `WeaponSetDefinition` instance (`"Rockets Only"`) shows
`M_WEAPONAVAILABLEBITS` carrying `parentid="0"` too, and that field is
unquestionably read at runtime (it is the weapon-loadout bitmask). `parentid`
most likely means "declared on this concrete typedef rather than inherited
from a named base", not "editor-only" - the whole "Mjolnir node-graph
canvas position" theory this section originally proposed does not survive
this correction and is withdrawn.

**So `M_X`/`M_Y` are back in play, one level removed from where the DLC
tiers read their own cached position.** `FE3DCanvas_AddHDCampaignEventButtons`'s
full decompile (this pass) reads a node's position from `+0x15c`/`+0x160`
unconditionally - no sentinel guards *that* read, only the `+0x168`/`+0x16c`
scratch cache derived from it - meaning `+0x15c`/`+0x160` are assumed
already populated by the time this function runs. Those offsets are well
inside `GameModeBase`'s own `0x328`-byte size (the size argument
`m_pNextEvent`'s own registration carries) but are **not** `0x2c4`/`0x2c8` -
i.e. `+0x15c`/`+0x160` is a second, distinct position field from the raw
authored `m_x`/`m_y`, not the same storage read twice. The most likely shape:
`m_x`/`m_y` are the raw authored ints, some unfound conversion step copies
(and probably scales) them into `+0x15c`/`+0x160` at load or construction
time, and *that* is what both the DLC tier functions and (plausibly)
`TouchCampaign_Item` itself read. **No function that writes `+0x15c`/`+0x160`
was found this pass** - the same kind of caller-not-found wall the DLC tier
constructors already hit, one layer deeper. Concrete next step: search for
writers to that offset pair, most plausibly inside `TouchCampaign_Item_Create`
or a shared "build the campaign node list" function neither DLC function's
caller resolved either.

**The empirical falsification lower in this section still stands, for a
different reason than first written.** Correlating the 47 `<CanvasLabel
linkedevent="...">` positions against their linked events' own `M_X`/`M_Y`
(`crates/tools/examples/campaign_map_dump.rs`, this pass) found no affine
fit - not because `M_X`/`M_Y` are unread, but because `<CanvasLabel>` is a
different, unrelated widget (`2048-frontend.md`'s own trophy-shelf corner
cluster), never a candidate for the map's own marker positions regardless of
`m_x`/`m_y`'s runtime status.

**Still open, and now the concrete next step**: finding what writes
`GameModeBase+0x15c`/`+0x160` from `m_x`/`m_y` (almost certainly involving a
scale/bias the same shape as the DLC's own per-tier table, since the DLC
functions apply a *second* scale/bias on top of whatever this produces).
`m_buttonShape`'s own `CanvasButtonShape` enum (11 distinct non-empty values
measured across `SP.xml`'s 115 events) remains a plausible *icon* selector
independent of position; `m_canvasTweak_x/y` (measured range `-2..2`) reads
more like a small hand-authored pixel nudge on top of whatever `+0x15c`/
`+0x160` resolves to. A Vita3K capture correlated against measured `m_x`/
`m_y` values (not `<CanvasLabel>`) is the concrete next empirical check, in
`docs/formats/2048-frontend.md`'s own campaign-map section.

## 2026-11-10: the base tier's position is answered

The "still open" item above is closed on [campaign-map-projection.md](campaign-map-projection.md):
the base tier keeps no cached position. Every use recomputes the event's lattice cell from
`m_x`/`m_y` and `m_canvasTweak_x/_y` through the quad `(4, 2, 55, 25)` at `0x81880448` and projects it
through the canvas camera; the tile is six painted cells of the canvas. `m_canvasTweak` is a nudge
in cells, as guessed; `m_buttonShape` was not needed for the position.

## The odd-column row (2026-12-21, confidence 92)

After the scale, bias and per-grid offset, both tier functions add **one row to a node whose authored `x` is odd**:
`ldr r0, [r6, #0x168]; add r1, r0, r0, lsr #31; asrs #1; lsls #1; subs r0, r0, r1; beq; adds r7, #1` at
`0x810f839a..0x810f83aa` (HD) and `0x810f5224..0x810f5234` (Fury), the same instructions in both, read with a Thumb
disassembly of the v1.04 `eboot.elf`. `r7` is the row the button stores at `+0x20`; `+0x24/+0x28` are 3 and 2, the
base hexagon's six cells. All sixteen grid offsets have an even coordinate sum, so with this row every node has
`col + row` even: a hexagon centred on a lattice vertex, and neighbouring columns 3 units apart interlock as a
honeycomb.

**On screen** (Vita3K v0.2.1, EU v1.04, both packs, 960x544, a fresh campaign; the HD map on two boots, the Fury map on one): the flat top
edge of a face is 62 to 64 px (ours 63), so the face is about 120 px wide; adjacent columns are 91 px apart and
offset 47 px (half a face), same-column nodes 95 px apart. Width over column pitch is 1.31, over same-column
pitch 1.25, the same in ours before and after. Uplift (`grid0`)
face centres: (329.5, 437) (420.5, 390) (514.5, 344) (509, 437) (599.5, 390) (693.5, 344); Blitzed (`grid8`):
(514, 296) (507.5, 390) (599.5, 343) (595.5, 437) (693, 296) (686.5, 390) (682, 485). Ours before had the
same width and pitch with no offset, so neighbours overlapped. Wired as `oag_title::NodeMap::odd_column_drop`
(1 for the downloadable campaigns, 0 for the native map, whose 4-column step keeps every cell even); pinned by
`the_first_grid_of_each_campaign_is_the_originals_honeycomb` and `every_downloadable_node_is_centred_on_a_lattice_vertex`.

**Omega: checked, differs.** Omega reaches HD's and Fury's campaigns through HD's `PI001` list front end, not
through this map ([omega-frontend.md](../../../formats/omega-frontend.md)), so it has no node to drop a row.

## A tap on a mode tile leaves on one tap (measured 2026-10-26, confidence 90)

Vita3K v0.2.1 4095, EU `PCSF00007` v1.04 with both packs mounted, a
touch is `mousedown`, 0.3 s, `mouseup` on the 960x544 game window
(`vita3k-capture.md`). Frames were read at 960x544 from a fresh boot and from a
grid left idle.

| Input | Result |
| --- | --- |
| one touch of SINGLE PLAYER `(295, 162)`, grid idle for minutes | campaign map within 1.2 s; never a marked tile waiting for the tick |
| the same, 0.7 s after the grid's first frame (fresh boot) | map already up |
| one touch of HD CAMPAIGN `(477, 162)` | the `HD` map ("uplift" group) within 1.5 s |
| d-pad right, then cross, on the grid | nothing for 5 s: the grid answers touch only |

So the tile is `toggle="true"` in the XML but a touch on it chooses and
leaves in one go; the unlabelled `Icon_Tick` is not needed after a tile touch.
This corrects the "two taps" reading taken off the screen XML's shape
(`touch.rs` before 2026-10-26) and an earlier capture note that the first tap
"highlights" it. The Fury tile was not touched on the emulator (same widget
class as HD; ours is tested on both). Why the earlier note said two taps is
unmeasured; the second tap of that walk lands on the campaign map.

Ours: `Frontend::activate_touch` fires the tick on a `GameModeChoice` toggle at
once (`GameModeChoice` only, so `Team_Definition.xml`'s toggles never
auto-fire); the tick stays tappable. The pad cursor and cross are this build's
own (the original has none here) and take the same one-press path.
Tests: `a_click_on_a_tile_is_the_tap...` in `crates/ui/src/frontend/tests/`
and `one_tap_on_a_tile_opens_its_campaign` in
`crates/game/tests/vita_2048_dlc_menus_ground_truth.rs`.

Omega: its front end is HD's, not 2048's `GameModeChoice`, so there is no
forward-port. Status: **not applicable, checked** (Omega's mode choice is
HD's `PI001` front end, a different widget set).

## Open

- **The screen/refresh path that dispatches the two tier functions is still
  unnamed.** Neither `TouchCampaignFury_Item_Construct`/`_Create` nor their
  HD siblings have a resolved static caller; the likeliest explanation is a
  `.init_array`-driven global/static-object constructor (see the dated
  section above). Confirming that reading, or finding the real caller some
  other way, is the concrete next step - it is also probably the way to
  find what the DLC1/DLC2 gate actually decides at a screen level, not just
  a function level.
- **`FUN_810f7060`/`FUN_810f3fa4` (the race-launch handlers the two on-tap
  callbacks forward to) are not renamed.** They read a tapped campaign-map
  node's own race-setup fields (Class/Track/Weapons/Opponents/Damage/
  SkillLevel/Tournament) and end in what looks like "start this race" -
  worth a dedicated pass, and likely relevant to whatever eventually reads
  `Team_Definition.xml`-style per-event race config for this screen.
- **`FUN_810a19e0` (the `g_bNoDlcMounted` reader) is unnamed.** One caller,
  `FUN_813c8d14`, not chased. The `"ONL_CRJ_GLIST"` string and
  `callout/cross.gxt` texture suggest an online/leaderboard-adjacent screen
  with a DLC-upsell callout, not confirmed.

## See also

- [2048-frontend](../../../formats/2048-frontend.md) - the page this corrects
- [2048-hud](../../../formats/2048-hud.md) - `DemoRaceManager_Construct`, found
  the same way (decompiled, string-corroborated, no runtime trace)
- [game-boot](game-boot.md) - `Game_Main`'s own boot-mode selector, the other
  function in this binary keyed off a literal string table the same way
